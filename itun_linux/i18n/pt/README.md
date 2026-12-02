# itun_linux

Backend TUN nativo do Linux com aceleração por multi-filas e offloading.

Por meio de `IFF_MULTI_QUEUE`, vincula-se um descritor de fila independente a cada núcleo; por meio de `IFF_VNET_HDR`, lê-se e escreve-se in-place os cabeçalhos virtio de offloading na área reservada do cabeçalho do pacote; e, por meio de `AF_NETLINK` nativo, gerenciam-se endereços e rotas IPv6.

Indicado para programas de redes overlay ou de encaminhamento no Linux que exijam filas exclusivas por núcleo, offloading GSO/GRO e baixo overhead de chamadas de sistema.

## Avaliação de desempenho

${ ./bench.md }

## Capacidades principais

### Dispositivo e filas

`LinuxTun::open` cria uma interface TUN e retorna o manipulador de controle e as filas abertas conforme a quantidade configurada. A primeira fila é responsável pela criação da interface, e o nome é atribuído pelo kernel; as demais filas são anexadas à mesma interface; o limite de filas é 256.

Com `vnet_hdr` ativado, cada fila lê e escreve 10 bytes de `virtio_net_hdr` na área reservada do cabeçalho do pacote; a reserva de cabeçalho deve ter pelo menos 10 bytes.

Na abertura do dispositivo, negocia-se as capacidades de offloading:

- Solicitam-se `TUN_F_CSUM`, `TUN_F_TSO6` e `TUN_F_USO6`.
- Quando kernels antigos rejeitam `TUN_F_USO6`, há fallback para offloading apenas de TCP; o dispositivo ainda abre normalmente; `LinuxTunCtl::udp_gso` relata se o offloading de segmentação UDP está disponível.
- Ao desativar `vnet_hdr`, a máscara de offloading em nível de dispositivo é zerada para evitar que interfaces persistentes herdem a configuração do processo anterior.

Na abertura, usa-se `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` para limitar o tamanho máximo de agregação do dispositivo a "bloco de pool − reserva de cabeçalho − reserva de sobrecarga", evitando que uma leitura agregada próxima de 64 KiB não tenha onde ser alocada. Kernels antigos que não aceitam essa propriedade simplesmente a ignoram, perdendo apenas uma agregação próxima do limite, sem afetar a abertura.

### Recebimento de pacotes

Os descritores das filas são abertos com `O_NONBLOCK`. Cada tentativa de recepção faz uma leitura não bloqueante; filas vazias entregam o descritor ao `wait_raw_fd` do `hio` e leem novamente quando estiver pronto, sem polling ocioso.

Com `vnet_hdr` ativado, usa-se `readv` em duas etapas: a primeira lê diretamente na área reservada do cabeçalho do pacote; a segunda usa um buffer de overflow reutilizável de 64 KiB. Superpacotes GSO que excedem o primeiro iovec são copiados apenas uma vez para um bloco de pool que os contenha, e então são enviados normalmente.

Após receber o pacote:

- Decodifica-se o cabeçalho virtio e remove-se a moldura de 10 bytes; molduras que não podem ser analisadas são descartadas diretamente.
- Pacotes com descritor GSO são divididos em segmentos comuns de acordo com a geometria da fila; em caso de falha na divisão, os segmentos já acrescentados são revertidos.
- Pacotes com `needs_csum` têm o verificador de integridade completado in-place e a marcação é limpa.
- Filtra-se por endereço de destino (link-local/multicast) e calcula-se o hash de fluxo.

Filas que acabaram de receber pacotes fazem algumas tentativas imediatas adicionais antes de suspender e aguardar, reduzindo uma ida-e-volta de agendamento por lote; filas ociosas suspendem após a primeira leitura vazia.

Sem o runtime do `hio`, as filas retornam `NotSupported` e não causam panic.

### Transmissão de pacotes

Sem `vnet_hdr` ativado, usa-se `wire_ready` para reescrever pacotes GSO e pacotes com verificação de integridade pendente em pacotes comuns prontos para a linha.

Com `vnet_hdr` ativado:

- Primeiro, descartam-se descritores inválidos que o kernel rejeitaria, evitando que um único pacote torne a rodada de escrita inteira falha.
- Quando há pelo menos dois pacotes no lote, faz-se agregação de mesmo fluxo: segmentos pequenos são combinados em um superpacote, segmentado de uma vez pelo kernel.
- A agregação UDP só é ativada após negociação bem-sucedida de `TUN_F_USO6`.
- Cada pacote usa um cabeçalho scratch permanente de 10 bytes para `writev`, sem modificar o pacote original.

Ao encontrar `EAGAIN` na transmissão, suspende-se para aguardar a prontidão de escrita. Uma escrita parcial indica que alguns bytes já chegaram à linha; o pacote é descartado junto com o erro, sem nova tentativa.

### Plano de controle

`LinuxTunCtl` adiciona e remove endereços IPv6 e rotas estáticas via `AF_NETLINK` nativo, sem chamar `ip` ou `ifconfig`.

- Ao injetar endereços, ativa-se `IFA_F_NODAD` para pular o atraso da detecção de endereços duplicados.
- Os snapshots de endereços e rotas são atualizados na abertura, ao ligar/desligar a interface e em conflito de prefixo; adições comuns são contabilizadas conforme a confirmação do kernel; após a remoção de um endereço, o snapshot de rotas é relido, pois o kernel simultaneamente desvincula a fonte preferida de rotas fixadas.
- Cada endereço mantém apenas um prefixo; um prefixo diferente para o mesmo endereço é primeiro removido e depois adicionado, e a remoção limpa a fonte preferida de rotas fixadas.
- A métrica `0` é normalizada para a prioridade padrão do kernel, `1024`.
- Somente rotas registradas no snapshot são removidas; rotas com o mesmo destino criadas pelo sistema ou por outros processos não são erroneamente excluídas.
- Ao desativar o offloading, a máscara do dispositivo é zerada.

## Uso

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Endereços e rotas só têm efeito após a interface estar no estado up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // O kernel não negociou offloading de segmentação UDP; o lado transmissor não combina datagramas UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Cada fila deve ser vinculada ao seu próprio núcleo; aqui demonstra-se apenas a chamada de recepção de uma única fila.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

Adicionar/remover endereços e rotas no plano de controle:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // A fonte preferida deve ser um endereço já declarado nesta interface.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Permissões

Abrir `/dev/net/tun`, `TUNSETIFF`, modificar MTU e flags da interface, e adicionar/remover endereços e rotas via netlink exigem `CAP_NET_ADMIN`; normalmente executa-se como root.

Com permissão insuficiente, o erro do sistema operacional é mapeado para `TunError::PermissionDenied`. O crate não eleva privilégios por conta própria; quando necessário, pode-se usar o recurso `hot` do `itun` em conjunto com [elev](https://crates.io/crates/elev).

## Interface

### `LinuxTun::open`

Cria o dispositivo e retorna `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Retorna erro em caso de configuração inválida, número de filas acima de 256, reserva de cabeçalho insuficiente para o cabeçalho virtio, geometria excedendo o bloco de pool ou falha na chamada do sistema operacional.

### `LinuxTunQueue`

Implementa `TunQueue<Batch = PktBatch>`, fornecendo `queue_idx`, `recv_batch`, `send_batch`. Cada fila deve ser vinculada a um núcleo independente.

### `LinuxTunCtl::set_up`

Usa `SIOCGIFFLAGS` / `SIOCSIFFLAGS` para alternar apenas `IFF_UP`, preservando as demais flags e atualizando os snapshots de endereços e rotas.

### `LinuxTunCtl::udp_gso`

Relata se o dispositivo aceita `TUN_F_USO6`. Somente quando verdadeiro, o lado transmissor combina segmentos UDP.

### Implementação de `TunCtl` para `LinuxTunCtl`

Fornece `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. O MTU não pode ser maior que o valor de abertura; a remoção de endereços e rotas é correspondida pela identidade do dispositivo, e itens já inexistentes são tratados como sucesso.

## Dependências

- [itun_trait](https://crates.io/crates/itun_trait): tipos de fila, plano de controle e endereço.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, análise IPv6, verificação de integridade e GRO/GSO.
- [hio](https://atomgit.com/net3/hio): espera de prontidão de descritor de arquivo fornecida pelo recurso `watch`.
- [libc](https://crates.io/crates/libc): ioctls de TUN e chamadas de sistema netlink.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }
