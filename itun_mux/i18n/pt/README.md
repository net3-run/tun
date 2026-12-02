# itun_mux

Permite que várias redes virtuais independentes compartilhem o mesmo dispositivo TUN.

O plano de controle primeiro comprova que os endereços e os prefixos de rota das redes não se sobrepõem e, em seguida, condensa cada alteração no delta mínimo; o plano de dados distribui o tráfego pela correspondência do prefixo mais longo do endereço de destino e usa um cache de fluxos limitado para fixar os fluxos validados na rede correspondente.

Adequado para cenários em que várias redes de sobreposição são executadas no mesmo host e se deseja que todo o tráfego compartilhe uma única placa de rede virtual e um único loop de transmissão e recepção com afinidade de núcleos.

## Avaliação de desempenho

${ ./bench.md }

## Recursos principais

### Declarações mutuamente exclusivas

`MuxClaim` descreve os endereços locais, as rotas e a MTU que uma rede pretende ocupar. As listas de ambos os lados são tratadas como conjuntos: são ordenadas e desduplicadas antes da comparação, e a ordem fornecida pelo chamador não afeta o delta.

Dentro da mesma declaração, apenas o prefixo mais abrangente é mantido para um mesmo endereço, e apenas a métrica mais baixa é mantida para um mesmo prefixo de destino; isso é consistente com as entradas que o kernel acaba por reter.

`ClaimTable::upsert` realiza primeiro todas as validações e só depois efetiva tudo de uma vez:

- Os endereços devem ser declaráveis; endereços de enlace local, multicast, de loopback e não especificados retornam `NotSupported`.
- A origem preferencial de uma rota deve pertencer aos endereços desta rede; caso contrário, retorna `Conflict`. O kernel desvincula a origem preferencial da rota quando o endereço desaparece; se outra rede remover esse endereço, a declaração ficará permanentemente à frente do dispositivo, sem que nenhum delta posterior consiga corrigir isso.
- A nova declaração não pode se sobrepor aos endereços nem aos prefixos de rota das demais redes; caso contrário, retorna `Conflict`. Uma declaração rejeitada não é aplicada parcialmente.

A alteração do prefixo de um endereço reescreve também as rotas fixadas a ele, fazendo com que a origem preferencial seja restaurada após a reinstalação do endereço; quando um endereço é removido permanentemente, as rotas dessa rede fixadas a ele têm a origem preferencial removida.

### Deltas mínimos e recuperação de falhas

`MuxDelta` transporta apenas as entradas que realmente mudaram: adições e remoções de endereços, adições e remoções de rotas, a nova MTU mínima ou um marcador indicando que “a última rede que declarava uma MTU já saiu”.

`ClaimTable::sync_ctl` reproduz o delta no handle síncrono do dispositivo; o terceiro parâmetro é a MTU usada na abertura do dispositivo, restaurada por meio dele quando a última rede que declarava uma MTU sai.

- Antes da reprodução, valida se o delta ainda corresponde à tabela atual, inclusive à MTU compartilhada. Se novas declarações tiverem gerado deltas nesse intervalo, o delta antigo retorna `Superseded` e não faz o dispositivo regredir a um estado anterior.
- Os endereços e as rotas são aplicados primeiro, e a MTU é enviada por último; se o dispositivo rejeitar uma MTU, isso não impedirá a aplicação dos endereços e das rotas do mesmo delta.
- As remoções precedem as adições, de modo que um endereço não aparece duas vezes, nem por um instante; as entradas que já correspondem ao dispositivo são ignoradas, tornando idempotente a reprodução do mesmo delta.
- A remoção de um endereço limpa a origem preferencial das rotas fixadas; portanto, o instantâneo das rotas é lido após a fase de endereços, para que as adições seguintes possam reescrever essa linha.

Qualquer falha em uma etapa marca a tabela como pendente de reparo. A próxima alteração de declaração volta a informar todas as entradas atuais e acrescenta as remoções não concluídas do delta que falhou; caso contrário, os endereços ou as rotas de uma rede já removida permanecerão para sempre no dispositivo.

`ClaimTable::submit` envia por meio do `CtlSink` assíncrono, reutilizando as mesmas validações de atualidade e a contabilização de falhas. `MuxDelta::submit` é o ponto de entrada para envio direto quando não há uma tabela disponível: ele não consegue comparar o instantâneo do dispositivo nem validar se o delta ainda é atual, e só se aplica a locais onde não é possível obter um `ClaimTable`.

### Distribuição sem bloqueios

`MuxRouter` cria buckets de hash por comprimento de prefixo e consulta do prefixo mais longo ao mais curto; se o endereço de origem de um mesmo fluxo não estiver dentro do prefixo de destino, ele também deverá pertencer à rede encontrada pela correspondência.

Os caminhos de transmissão e recepção não adquirem bloqueios, não acessam variáveis atômicas, não fazem alocações de heap por pacote e não passam por lotes intermediários de armazenamento temporário:

- `dispatch_rx` seleciona a rede pelo endereço de destino, valida a procedência do endereço de origem, grava `PktMeta::net_id` e entrega os pacotes ao callback na ordem original.
- `collect_tx` valida apenas se o endereço de destino pertence à rede remetente. As redes virtuais são código no mesmo processo que possui handles do dispositivo; a falsificação do endereço de origem não é uma fronteira que esta camada possa proteger. Verificar apenas o destino também permite que as redes usem legitimamente endereços de origem de enlace local.

`FlowCache` usa como chave o par de endereços de `itun_pkt::FlowKey`, seleciona o conjunto com `addr_hash` e adota uma organização associativa por conjuntos de 4 vias, com limite fixo `FLOW_CACHE_LIMIT`（4096 entradas）; as entradas expiram após ficarem sem uso por `FLOW_TTL_SEC`（180 segundos）. Os tipos são definidos por `itun_pkt`, e `itun_mux` não exporta mais tipos com os mesmos nomes. A limpeza de toda a tabela é feita em tempo constante por meio de um número de geração, sem tocar no heap.

Uma atualização a quente que não altere a lista de prefixos（por exemplo, apenas ajustar a MTU）preserva o cache de fluxos; qualquer alteração nos prefixos limpa o cache, pois a rede armazenada nele pode já não possuir o endereço de destino ao qual o fluxo está fixado.

### Fachada

`Mux` mantém simultaneamente `ClaimTable` e `MuxRouter`. Uma única alteração de declaração atualiza a tabela de controle, os prefixos de roteamento e o delta ao mesmo tempo, evitando que apenas a tabela seja atualizada e as rotas sejam esquecidas, o que faria o tráfego continuar sendo encaminhado a uma rede já removida.

Os dois objetos também podem continuar sendo usados de forma independente: quando for necessário acionar o plano de controle e o plano de dados a partir de núcleos diferentes, basta combinar diretamente `ClaimTable` e `MuxRouter`.

## Uso

O fluxo abaixo corresponde a `examples/claim_router.rs`: declara dois prefixos que não se sobrepõem, verifica se uma declaração conflitante é rejeitada e, em seguida, entrega os pacotes à rede correspondente conforme o prefixo de destino.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Constrói um pacote IPv6/UDP; a distribuição lê apenas os endereços e não valida a soma de verificação da camada de transporte.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} endereços +{} rotas; net_b +{} endereços +{} rotas; MTU efetiva={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Um endereço ou rota só pode pertencer a uma rede; declarações sobrepostas são rejeitadas antes de serem aplicadas.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("Roteado para {net:?}, carga útil de {} bytes", pkt.payload().len());
  });
  Ok(())
}
```

Ao aplicar o delta ao dispositivo, use o handle síncrono:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // O terceiro parâmetro é a MTU usada na abertura do dispositivo; ela é restaurada quando a última rede que declarou MTU sai.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interface

### `ClaimTable::upsert`

Substitui a declaração completa de uma rede e retorna o delta mínimo. Se a validação falhar, nem a tabela nem o dispositivo são alterados.

### `ClaimTable::add_addr` / `del_addr`

Adiciona ou remove um endereço de uma declaração existente e retorna o delta. Se o endereço já estiver na declaração ou já não existir, retorna um delta vazio, sem gerar chamadas de sistema.

### `ClaimTable::add_route` / `del_route`

Adiciona ou remove uma rota de uma declaração existente e retorna o delta. A rota é primeiro normalizada com base nos endereços da rede e só depois participa da comparação.

### `ClaimTable::remove`

Remove uma rede e retorna todos os endereços e rotas que ela liberou.

### `ClaimTable::claim` / `effective_mtu`

Lê a declaração atual de uma rede e a MTU mínima entre as declarações de todas as redes anexadas.

### `ClaimTable::sync_ctl`

Reproduz o delta em `TunCtl`. Verifica primeiro a atualidade e, em caso de falha, registra o estado de reparo pendente; a MTU é enviada por último.

### `ClaimTable::submit`

Envia o delta de forma assíncrona por `CtlSink`, com as mesmas validações e contabilização de falhas de `sync_ctl`.

### `MuxDelta::is_empty`

Determina se o delta não contém nenhuma operação de dispositivo.

### `MuxDelta::submit`

Sem um `ClaimTable`, envia o delta diretamente: primeiro as remoções, depois as adições e, por último, a MTU. Não é possível validar a atualidade; envios repetidos dependem apenas da idempotência das operações do dispositivo para convergir.

### `MuxRouter::upsert`

Instala ou substitui os prefixos de destino pertencentes a uma rede. A lista de prefixos é comparada após a normalização; os buckets só são reconstruídos e o cache de fluxos só é limpo quando a lista muda.

### `MuxRouter::remove`

Remove a rede e limpa os fluxos fixados.

### `MuxRouter::dispatch_rx`

Faz a correspondência do prefixo mais longo pelo endereço de destino, valida a procedência do endereço de origem, grava `net_id` e entrega o pacote ao callback. Pacotes sem correspondência ou cuja origem não pertença à rede são descartados.

### `MuxRouter::collect_tx`

Acrescenta ao lote de saída da placa de rede os pacotes cujo endereço de destino pertence a `net` e grava `net_id`; os demais pacotes são descartados.

### `MuxRouter::flow_len`

Retorna o número atual de fluxos fixados, para monitorar a rotatividade do cache.

### `FlowCache::get` / `insert`

Interfaces públicas de consulta e gravação do cache; o tipo da chave vem de `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Chave que contém apenas o par de endereços; os demais campos são detalhes internos de implementação de itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` não atualiza a marca de tempo; `insert`, quando o conjunto está cheio, sobrescreve uma entrada expirada ou a mais antiga.

### `Mux`

`new`、`upsert`、`remove`、`router_mut`. `upsert` atualiza simultaneamente a tabela de declarações e os prefixos de rota; se for rejeitado, nenhuma das duas metades é alterada.

## Dependências

- [itun_trait](https://crates.io/crates/itun_trait): endereços, rotas, `TunCtl`, `CtlSink` e `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): análise de IPv6, lotes de pacotes e a chave de cache de fluxos `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash para a tabela de prefixos e o cache de fluxos.
- [coarsetime](https://crates.io/crates/coarsetime): relógio de baixa resolução para o cache de fluxos.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }
