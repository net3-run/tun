# itun

Biblioteca de fachada de NIC virtual IPv6 multiplataforma baseada em [hio](https://atomgit.com/net3/hio).

Oculta das camadas de aplicação as diferenças de interfaces de kernel entre Linux, macOS e Windows; fornece loops de envio/recepção fixados a núcleos, pools de pacotes mono-núcleo, controle de endereços e rotas em tempo de execução, além da capacidade de uma NIC virtual hospedar múltiplas redes virtuais.

Implementações que cubram protocolos de rede, túnel e transporte dependem apenas deste crate, sem a necessidade de selecionar diretamente um backend de plataforma.

## Avaliação de desempenho

${ ./bench.md }

## Estrutura de módulos

- [itun_trait](https://crates.io/crates/itun_trait): controle de dispositivo IPv6, mudanças dinâmicas de endereço/rota, contratos assíncronos de `TunQueue` e `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` mono-núcleo com limpeza zero (reserva padrão de 128 bytes de cabeçalho e 32 bytes de rodapé), análise e filtragem IPv6, verificação de integridade RFC 1071 e motor GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): filas independentes por núcleo com `IFF_MULTI_QUEUE`, offload de GSO/GRO TCP/UDP com `IFF_VNET_HDR`, controle via `AF_NETLINK` e `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` com `recvmsg_x` / `sendmsg_x` para I/O vetorizado em lote e `ioctl` / `PF_ROUTE` BSD.
- [itun_win](https://crates.io/crates/itun_win): anel de memória compartilhada Wintun conectado ao IOCP para espera de pacotes, IP Helper configura `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): NIC simulada bidirecional determinística sem privilégios.
- [itun_mux](https://crates.io/crates/itun_mux): tabela de verificação de sobreposição de prefixos, deltas de controle mínimos e despachador de cache de fluxo mono-núcleo (habilitado por padrão com o recurso `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): escalonamento de privilégios e serviços de sistema multiplataforma, supervisão de hot upgrade de bibliotecas dinâmicas e executáveis, e descarte assíncrono de versões anteriores (habilitado com o recurso `hot`).

Os backends de plataforma são selecionados por aliases de tempo de compilação `PlatCtl`, `PlatQueue` e `open_plat`; nem o caminho de pacotes nem o caminho de controle usam despacho `dyn`.

## Relação com hio

O runtime, os canais e o tratamento de sinais foram unificados no [hio](https://atomgit.com/net3/hio), e a alocação de blocos de pacotes foi unificada no [hio_buf](https://crates.io/crates/hio_buf).

Este crate ativa os recursos `chan` e `signal` do hio:

- `CtlHandle` utiliza o canal MPMC sem lock do `hio::chan` e unidades de reconhecimento descartáveis para enviar comandos de controle de qualquer núcleo ao núcleo do dispositivo.
- `stop::ctrl_c` usa a observação de parada descartável do `hio::signal`, compartilhando o mesmo latch com o backend de sinais do processo.

Cada backend de plataforma ativa o recurso `watch`, usando `hio::watch::wait_raw_fd` para aguardar a prontidão de descritores TUN, soquetes de controle ou eventos Wintun, sem polling ocioso.

O código de aplicação depende apenas de `itun`, sem necessidade de selecionar ou configurar diretamente os drivers de plataforma do hio.

## Modos de execução

`run_pinned` recebe `&TunCfg` e um closure que “cria uma rede virtual por índice”; `serve_local` recebe filas já abertas, plano de controle, pool de pacotes e uma rede virtual.

### `serve_local`

A thread atual detém exclusivamente uma fila; envio e recepção são intercalados na mesma rodada, adequado para encaminhamento mono-núcleo, testes ou cenários em que o chamador gerencia as threads por conta própria.

O canal de controle é impulsionado de forma concorrente no mesmo núcleo; portanto, comandos de controle submetidos localmente ou entre núcleos acordam o núcleo de controle sem depender de polling periódico.

### `run_pinned`

Executa fixado por `queue_cnt`. A rede virtual de cada núcleo é criada pelo closure por índice; o closure é chamado duas vezes: antes de abrir o dispositivo, apenas `Vnet::spec` é lido para rejeitar geometrias que não cabem, em seguida uma instância em execução real é criada naquele núcleo. O construtor não deve adquirir recursos exclusivos, pois a instância de sondagem é descartada imediatamente.

Correspondência entre número de filas e número de núcleos:

- Quando o número de filas retornado pelo backend é igual ao número de núcleos, cada núcleo detém exclusivamente uma fila, impulsionando o dispositivo diretamente.
- Quando o backend expõe apenas uma fila (`utun`, Wintun), o núcleo 0 detém o dispositivo e faz fan-out dos pacotes para os demais núcleos com base no hash de fluxo.
- Quando o número de filas não é nem o número de núcleos nem 1 (0, ou mais de uma mas não igual ao número de núcleos), é tratado como não suportado pelo backend, retornando erro diretamente, em vez de dividir forçadamente as filas restantes entre múltiplos núcleos.

A chave de roteamento do fan-out é um hash unidirecional de 5-tupla; as duas direções da mesma conexão caem em núcleos diferentes, portanto o estado por fluxo deve ser separado por direção.

Quando o canal do caminho de fan-out está cheio, trata-se como descarte de pacotes na NIC, sem bloquear o núcleo de controle. As respostas de subida ocupam no máximo cerca de `64 - 64/(núcleos+1)` por lote, reservando espaço para a própria saída do núcleo local.

A saída em conexão direta, owner de fan-out e núcleos de trabalho faz polling concorrente com recepção/baixada: quando `poll_tun_tx` permanece `Pending` por tempo prolongado, ainda é possível receber pacotes e responder à parada; ele deve ser cancelável. Após retornar `Ok(0)`, aguarda o próximo evento de recepção, resposta ou baixada antes de fazer polling novamente.

### Validação de geometria

A geometria do buffer de recepção é determinada por `TunCfg`; `Vnet::spec` só pode solicitar menos. Quando a reserva de cabeçalho, reserva de rodapé ou MTU excede os valores configurados, `run_pinned` rejeita a rede antes de abrir o dispositivo, sem entregar um bloco mais estreito do que o prometido.

`serve_local` não tem acesso a `TunCfg`; essa comparação é responsabilidade do chamador.

### Parada e erros

A finalização de qualquer núcleo (erro ou stop) propaga a parada aos demais núcleos; o comportamento em conexão direta e fan-out é idêntico.

Após todas terminarem, retorna o erro do núcleo falho com o menor índice, não o mais antigo em termos de tempo; `Closed` serve apenas como fallback, e um erro real é retornado quando existe.

`run_pinned` em si não tem parâmetro de parada; a fonte de stop nunca completa, portanto só pode terminar com erro. Para parada limpa, use `run_pinned_with_stop`; ao final, cada núcleo executa o `on_detach` normal e retorna `Ok(())`.

## Parada graciosa

`run_pinned_with_stop` recebe uma fábrica de parada. A fábrica é chamada uma vez por núcleo, mas assim que **qualquer** future completar, o runner propaga o evento de parada aos demais núcleos; o permiso armazenado de `Notify::notify_one` é suficiente para cobrir a janela “ainda não polido”, enquanto `notify_waiters` perde eventos quando não há waiters.

`itun::stop::ctrl_c` completa no primeiro Ctrl+C e também responde a `SIGTERM` em Unix. Deve ser polido pela primeira vez dentro do runtime do hio para armar; backends que não conseguem armar sinais deixarão o future pendurado para sempre, mantendo o dispositivo em execução, em vez de transformar a ausência de infraestrutura de sinais em uma parada silenciosa.

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // A fábrica é chamada uma vez por núcleo; qualquer future que completar para todos os núcleos.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

O plano de controle existe apenas no núcleo que detém o handle de controle. Esse núcleo continua processando comandos até que o `on_detach` dos demais núcleos termine; a espera pelo fechamento da porta tem um limite de 5 segundos, portanto cada núcleo pode limpar endereços e rotas no detach. No entanto, o retorno da chamada ainda depende de o future de cada núcleo terminar; se a rede em si nunca retornar, não será cancelada forçadamente.

`serve_local` também aceita um future de `stop`. Um exemplo completo de parada em simulação local está em `examples/ctrl_c.rs`.

Quando for necessário fazer polling em um loop de renderização sem aguardar um future, use o latch `CtrlC` do [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Arma Ctrl+C e SIGTERM Unix dentro do runtime do hio.
  if !sig.watch_shutdown() {
    // A thread atual não está dentro do runtime do hio; sinais não armados.
    return;
  }
  loop {
    // Renderiza um frame; cada frame faz apenas uma leitura atômica, sem criar future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` e `hio_ctrl_c` compartilham o mesmo backend de sinais. Desde que `watch` / `watch_shutdown` não sejam chamados, deter o latch em si não instala handlers de processo nem produz efeitos colaterais globais.

## Controle dinâmico

Cada ponto de entrada entrega um `CtlHandle` clonável à rede virtual. Tarefas a jusante podem adicionar/remover endereços e rotas IPv6 virtuais, ou ajustar o MTU, durante a execução do dispositivo.

O handle envia um comando e aguarda o núcleo de controle aplicá-lo: sem locks durante todo o processo, o comando em si é movido em vez de copiado, e a fila é alocada apenas em caso de expansão.

- Um handle criado para uma execução já finalizada retorna `Closed` imediatamente.
- Um handle criado quando nenhum runner detém o serviço de controle aguardará a próxima execução, pois é somente então que o núcleo de controle existe e processa comandos.
- O serviço de controle fecha a geração atual no fim da execução e abre uma nova geração vazia, portanto submissões tardias em condição de corrida também recebem `Closed`, em vez de nunca serem respondidas.

## Demonstração de uso

### Rede virtual personalizada e controle dinâmico

Implemente `Vnet` para processar pacotes IPv6 vindos do kernel e use `CtlSink` para adicionar/remover endereços, rotas ou ajustar MTU em tempo de execução:

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // Escreve o endereço IPv6 virtual inicial no momento do mount.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Acrescenta marcadores de encapsulamento na reserva de rodapé in-place, sem mover dados de payload.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // No primeiro pacote, adiciona endereços, rotas e ajusta MTU de uma vez; lotes subsequentes não repetem chamadas de sistema.
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

Um exemplo completo e executável está em `examples/echo_mock.rs`.

### Execução local

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` está em `itun::mock`, não reexportado na raiz do crate; `CtlServer`, `serve_local` e `run_pinned_with_stop` são importados diretamente da raiz de `itun`.

### Distribuição de múltiplas redes virtuais em uma única NIC

O módulo `mux`, habilitado por padrão, usa `ClaimTable` para verificar sobreposição de prefixos e emitir deltas de controle mínimos, distribuindo via cache de fluxo de `MuxRouter` à rede virtual correspondente:

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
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

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // O terceiro parâmetro é o MTU próprio do dispositivo: a última rede que declarou MTU o usa para restaurar ao sair.
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

Um exemplo completo está em `examples/mux_demo.rs`.

## Interface

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

Impulsiona uma fila e uma rede virtual no núcleo atual. Primeiro valida que `Vnet::spec` pode ser suportado pelos blocos do pool, em seguida monta a rede, intercala envio/recepção e executa `on_detach` após parada ou erro. Falha no loop é reportada em primeiro lugar; caso contrário, falha no detach é reportada.

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

Executa fixado por `queue_cnt`, uma rede virtual por núcleo. `Placement` seleciona CPUs, com preferência padrão para núcleos físicos de desempenho. Sem fonte de parada, só retorna em caso de erro no dispositivo ou finalização do núcleo de trabalho de fan-out.

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

Idêntico a `run_pinned`, exceto que cada núcleo recebe um future de parada; a conclusão de qualquer um propaga a parada e termina com `Ok(())`. O número de núcleos, topologia e geometria são verificados antes de abrir o dispositivo.

### `CtlServer::new`

Encapsula um handle síncrono de controle de dispositivo já aberto. Cada núcleo de dispositivo deve ter apenas uma instância de serviço.

### `CtlServer::handle`

Cria um `CtlHandle` apontando para a geração de controle atual. Após o fim da execução, a submissão de comandos por esse handle retorna `Closed`; um handle criado antes do início de uma execução aguarda a próxima.

### `CtlServer::ctl`

Empresta o handle síncrono de dispositivo detido pelo serviço, utilizável para configuração pré-execução ou leitura pós-execução.

### `CtlHandle`

Implementa `CtlSink`, `'static + Send + Sync + Clone`. `submit` enfileira `CtlCmd` na fila sem lock e completa após a aplicação pelo núcleo de controle; métodos convenientes para endereços, rotas e MTU são fornecidos por `CtlSink`.

### `stop::ctrl_c`

Aguarda o primeiro Ctrl+C e, em Unix, também aguarda `SIGTERM`. Usado como fábrica para `run_pinned_with_stop` ou como future de stop para `serve_local`. Pendura permanentemente quando não há backend de sinais disponível.

### `open_plat`

Abre o dispositivo conforme a plataforma de destino e retorna `(PlatCtl, Vec<PlatQueue>)`. O Linux ativa a interface; o macOS abre as filas primeiro e depois estabelece o plano de controle pelo nome; o Windows abre ou cria o adaptador e a sessão Wintun.

### `PlatCtl` / `PlatQueue`

Tipos de handle de controle e fila de plataforma selecionados em tempo de compilação: Linux é `LinuxTunCtl` / `LinuxTunQueue`, macOS é `MacTunCtl` / `MacTunQueue`, Windows é `WinTunCtl` / `WinTunQueue`. Estes implementam `TunCtl` e `TunQueue<Batch = PktBatch>` respectivamente.

### `Error`

Erros da camada de fachada: `Tun(TunError)` repassa falhas de contrato, `Io(std::io::Error)` repassa falhas de sistema operacional do runtime ou do dispositivo.

### `Result`

`Result<T>` é um alias de `std::result::Result<T, Error>`, utilizado por `serve_local`, `run_pinned` e `run_pinned_with_stop`.

## Recursos opcionais

- `mux` (padrão): reexporta `itun_mux` como `itun::mux`, usando uma única NIC para hospedar múltiplas redes virtuais.
- `mock`: reexporta `itun_mock` como `itun::mock`, fornecendo dispositivo de teste sem privilégios. `MockTunPair` só pode ser importado daqui.
- `hot`: reexporta `elev` inalterado; reexporta `hotup` como `itun::hot` e `hotup::abi` como `itun::abi`, para escalonamento de privilégios, serviços de sistema e hot upgrade de bibliotecas dinâmicas e executáveis.
- `full`: ativa simultaneamente `mux`, `hot` e `mock`.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }
