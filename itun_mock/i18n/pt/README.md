# itun_mock

Simulador de interface de rede virtual bidirecional sem privilégios.

Conecta dois links virtuais em memória; sem privilégios de administrador, drivers de kernel nem dispositivos reais, permite executar fluxos completos de recepção de pacotes, filtragem, balanceamento, backpressure e plano de controle.

Adequado para testes unitários, exemplos e suítes de benchmark; também pode ser executado sob Miri.

## Capacidades principais

### Pontos finais em par

`MockTunPair::new` cria as duas extremidades conforme `TunCfg`. Cada extremidade tem um plano de controle independente e `queue_cnt` filas; com nome vazio, as extremidades são nomeadas `mock0` e `mock1` respectivamente; com nome configurado, ambas compartilham o mesmo nome, pois descrevem o mesmo link virtual.

As filas são baseadas em `Rc<RefCell<..>>`; o objeto inteiro é `!Send`, consistente com o runtime de thread única que substitui, e deve permanecer na thread que o criou.

### Plano de dados

Pacotes enviados a uma extremidade passam primeiro pela filtragem de ruído e MTU local, e depois são distribuídos por hash da 5-tupla IPv6 para uma fila na extremidade oposta, simulando o comportamento RSS de uma NIC multi-fila real.

Os blocos de pool são transferidos diretamente entre as extremidades; o ida-e-volta move apenas um ponteiro, sem copiar bytes de payload; quando o último detentor do bloco o libera, ele retorna ao pool original.

Cada fila armazena no máximo `QUEUE_CAP` (64) pacotes:

- `send_batch` aceita apenas o prefixo que cabe e já foi roteado em ordem; se o primeiro pacote não cabe, retorna 0 e os demais permanecem no lote.
- `recv_batch` suspende em filas vazias até que a extremidade oposta escreva e desperte; pode ser usado para validar backpressure e segurança de cancelamento.

Ambos os lados (envio e recepção) aplicam filtragem de ruído e MTU excedido; backends reais filtram apenas no lado de recepção, o stub é mais estrito.

A recepção reutiliza diretamente o `PktMeta` do remetente, incluindo `net_id` e descritores GSO, sem simular a reconstrução de descritores por dispositivos reais. Testes que dependem de metadados entre dispositivos só são válidos para o stub.

O número de filas em cada lado é estritamente igual a `queue_cnt`; portanto, casos de balanceamento multi-fila representam apenas Linux; os backends reais do macOS e Windows abrem apenas uma fila.

### Plano de controle

`MockTunCtl` mantém em memória MTU, endereço IPv6 virtual e tabela de roteamento, permitindo leitura em tempo real para validar efeitos de controle dinâmico. A semântica é alinhada com os backends reais:

- Um endereço por prefixo, uma rota por prefixo de destino; a exclusão é por identidade.
- Endereços link-local, multicast, loopback e não especificados retornam `NotSupported`.
- Excluir um endereço remove a origem preferencial de rotas fixadas.
- `add_route` substitui a linha apenas quando a métrica difere, consistente com Linux e Windows; macOS preserva a linha antiga, e mudar a métrica requer uma exclusão mais uma adição em `sync_route_li`.
- `del_route` exclui por prefixo de destino, consistente com macOS e Windows; Linux exclui por destino mais métrica e remove apenas a linha do snapshot.
- Alterar o prefixo não limpa a origem preferencial, consistente com macOS e Windows; Linux limpa.
- `norm_route` converte a métrica `0` para `1024`, seguindo a regra do Linux.

O stub adota a regra de conversão de métrica do Linux, mantendo a mesma declaração comparativamente consistente nos três backends; `del_addr` remove a origem preferencial de rotas fixadas, consistente com Linux e macOS. Para a semântica estrita de exclusão de rotas do Linux, use o stub de dispositivo nos testes mux.

Na abertura, valida os 10 bytes de reserva no cabeçalho do `vnet_hdr` e o limite de 256 filas, mantendo consistência com Linux. `set_mtu` rejeita valores abaixo do mínimo IPv6 ou acima do MTU na abertura: a janela de recepção já é determinada na abertura e, como em dispositivos reais, só é possível reabrir para ampliar.

## Uso

O fluxo abaixo é idêntico ao de `examples/pair_echo.rs`: adicionar um endereço a uma extremidade, enviar um pacote IPv6/UDP da outra, e receber na extremidade oposta e ler de volta o plano de controle.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Constrói um pacote IPv6/UDP; o dispositivo simulado só filtra e balanceia pelo cabeçalho IPv6.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(1500);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg)?;
  let local: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  side_a.ctl.add_addr(local)?;

  let mut server = side_a.queue_li.remove(0);
  let mut client = side_b.queue_li.remove(0);
  let peer: Ipv6Addr = "2001:db8:1::2".parse()?;
  let rt = Runtime::new()?;

  rt.block_on(async {
    let raw = udp_packet(peer, local.addr(), b"ping");
    let mut tx = PktBatch::new(PktPool::new());
    let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    tx.push(pkt);
    let sent = client.send_batch(&mut tx).await?;

    // A extremidade oposta distribui por hash da 5-tupla IPv6; com fila única, o pacote cai necessariamente nesta fila.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Enviados {sent} pacotes, recebidos {got} pacotes, primeiro payload de {} bytes",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, endereços={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interface

### `MockTunPair::new`

Cria as duas extremidades conforme a configuração. Retorna erro se a configuração for inválida, se a geometria de recepção não couber em um bloco de pool, se a reserva do cabeçalho do `vnet_hdr` for inferior a 10 bytes, ou se o número de filas for 0 ou exceder 256, sem deixar objetos parcialmente construídos.

### `MockSide`

Os dois campos públicos de uma extremidade: `ctl` é o plano de controle, `queue_li` são as filas ordenadas por `queue_idx`.

### `MockTunQueue::rx_len`

Retorna o número de pacotes atualmente em espera nesta fila. Testes podem verificar se a fila não está vazia antes de suspender em `recv_batch`.

### `QUEUE_CAP`

Capacidade de uma fila de recepção, fixada em 64.

### `MockTunCtl`

Implementa `TunCtl`, fornecendo `name`, `if_idx`, `mtu`, `set_mtu`, adição/exclusão e leitura de endereços e rotas, além de `norm_route`. Adição e exclusão são idempotentes; `sync_addr_li` e `sync_route_li` convergem sem casos especiais.

## Dependências

- [itun_trait](https://crates.io/crates/itun_trait): contrato de dispositivos, filas, plano de controle e rede virtual.
- [itun_pkt](https://crates.io/crates/itun_pkt): blocos de pool, análise de IPv6 e filtragem de ruído.
- [hio](https://atomgit.com/net3/hio): primitivas de despertar de thread única fornecidas pela feature `sync`.
