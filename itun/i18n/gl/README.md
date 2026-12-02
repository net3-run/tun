# itun

Biblioteca de fachada multiplataforma para tarxetas de rede virtuais IPv6 baseada en [hio](https://atomgit.com/net3/hio).

Oculta ao código de negocio as diferenzas entre as interfaces do núcleo de Linux, macOS e Windows, e ofrece bucles de transmisión e recepción fixados a núcleos, unha reserva de paquetes por núcleo, control de enderezos e rutas en tempo de execución e a capacidade de aloxar varias redes virtuais nunha única tarxeta de rede virtual.

As implementacións de protocolos de rede, túneis e transporte só precisan depender deste crate, sen escoller directamente un backend de plataforma.

## Avaliación do rendemento

${ ./bench.md }

## Estrutura dos módulos

- [itun_trait](https://crates.io/crates/itun_trait): control de dispositivos IPv6, cambios dinámicos de enderezos e rutas e contratos asíncronos de `TunQueue` e `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` por núcleo sen inicialización a cero (por defecto, 128 bytes de reserva de cabeceira e 32 bytes de reserva final), análise e filtrado de IPv6, suma de verificación RFC 1071 e motores GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): colas independentes por núcleo con `IFF_MULTI_QUEUE`, descarga de GSO/GRO para TCP/UDP con `IFF_VNET_HDR`, control mediante `AF_NETLINK` e `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): transmisión e recepción vectorizadas por lotes con `utun`, `recvmsg_x` e `sendmsg_x`, ademais de `ioctl` e `PF_ROUTE` de BSD.
- [itun_win](https://crates.io/crates/itun_win): o anel de memoria compartida de Wintun intégrase con IOCP para agardar paquetes, e IP Helper configura `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): tarxeta de rede simulada, bidireccional, determinista e sen privilexios.
- [itun_mux](https://crates.io/crates/itun_mux): táboa de validación de solapamentos de prefixos, incrementos mínimos de control e distribuidor con caché de fluxos por núcleo (activado por defecto coa característica `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): elevación de privilexios multiplataforma e servizos do sistema, supervisión de actualizacións en quente de bibliotecas dinámicas e executables e reciclaxe asíncrona das versións antigas (activado coa característica `hot`).

Os alias en tempo de compilación `PlatCtl`, `PlatQueue` e `open_plat` seleccionan o backend da plataforma; non hai despacho `dyn` nin na ruta dos paquetes nin na de control.

## Relación con hio

O tempo de execución, as canles e o tratamento de sinais xa se unificaron en [hio](https://atomgit.com/net3/hio), e a asignación de bloques de paquetes unificouse en [hio_buf](https://crates.io/crates/hio_buf).

Este crate activa as características `chan` e `signal` de hio:

- `CtlHandle` usa a canle MPMC sen bloqueos de `hio::chan` e celas de resposta dun só uso para enviar instrucións de control desde calquera núcleo ata o núcleo do dispositivo.
- `stop::ctrl_c` usa a observación de parada dun só uso de `hio::signal` e comparte o mesmo pestillo co backend de sinais do proceso.

Cada backend de plataforma activa a característica `watch` e usa `hio::watch::wait_raw_fd` para agardar a que estean listos os descritores TUN, os sockets de control ou os eventos de Wintun, sen sondeos activos.

O código de negocio só depende de `itun`, sen necesidade de seleccionar nin configurar directamente os controladores de plataforma de hio.

## Modo de execución

`run_pinned` recibe `&TunCfg` e unha clausura que crea redes virtuais por índice; `serve_local` recibe unha cola xa aberta, un plano de control, unha reserva de paquetes e unha rede virtual.

### `serve_local`

O fío actual posúe unha cola en exclusiva e a transmisión e a recepción intercálanse na mesma iteración, o que resulta adecuado para o reenvío nun só núcleo, as probas ou os escenarios nos que o chamante xestiona os seus propios fíos.

A canle de control execútase de forma concurrente no mesmo núcleo, polo que tanto as instrucións de control locais como as enviadas entre núcleos poden espertar o núcleo de control, sen depender de sondeos periódicos.

### `run_pinned`

Execútase con fixación a núcleos segundo `queue_cnt`. A clausura crea por índice a rede virtual de cada núcleo e chámase dúas veces: antes de abrir o dispositivo só se le `Vnet::spec` para rexeitar xeometrías que non caben, e despois créase nese núcleo a instancia que realmente se executa. O construtor non pode ocupar recursos exclusivos, porque a instancia de exploración descártase inmediatamente.

Correspondencia entre o número de colas e o de núcleos:

- Cando o número de colas devolto polo backend é igual ao número de núcleos, cada núcleo posúe unha cola en exclusiva e controla directamente o dispositivo.
- Cando o backend só expón unha cola (`utun`, Wintun), o núcleo 0 posúe o dispositivo e distribúe os paquetes ao resto dos núcleos segundo o hash do fluxo.
- Se o número de colas non coincide co número de núcleos nin é 1 (0, ou máis dunha sen igualar o número de núcleos), considérase que o backend non o admite e devólvese un erro directamente, en lugar de repartir á forza as colas restantes entre varios núcleos.

A chave de encamiñamento da distribución é un hash unidireccional da tupla de cinco elementos; as dúas direccións dunha mesma conexión van a núcleos distintos, polo que o estado de cada fluxo debe separarse por dirección.

Cando a canle do enlace de distribución está chea, o paquete trátase como unha perda na tarxeta de rede e non se bloquea o núcleo de control. As respostas ascendentes ocupan por lote, como máximo, aproximadamente `64 - 64/(núcleos+1)`, para deixar espazo á saída do propio núcleo.

As saídas da conexión directa, do propietario da distribución e dos núcleos de traballo sondeánse de forma concurrente coa recepción de paquetes e o tráfico descendente: aínda que `poll_tun_tx` permaneza `Pending` durante moito tempo, aínda se poden recibir paquetes e responder á parada; ademais, debe poder cancelarse. Despois de devolver `Ok(0)`, só se volve sondear cando ocorra a seguinte recepción, resposta ou evento descendente.

### Validación da xeometría

A xeometría do búfer de recepción determínaa `TunCfg`, e `Vnet::spec` só pode solicitar menos. Se a reserva de cabeceira, a reserva final ou a MTU superan os valores configurados, `run_pinned` rexeita a rede antes de abrir o dispositivo e non lle entrega bloques máis estreitos do prometido.

Como `serve_local` non ten acceso a `TunCfg`, o chamante é o responsable desta comparación.

### Parada e erros

Cando calquera núcleo remata (por erro ou por stop), difúndese a parada ao resto; o comportamento é o mesmo na conexión directa e na distribución.

Unha vez que todos remataron, devólvese o erro do núcleo fallido co índice máis baixo, non o que ocorreu antes no tempo; `Closed` só serve como valor de reserva e, se existe un erro real, devólvese ese erro.

`run_pinned` non ten parámetro de parada e a fonte stop nunca remata, polo que só pode terminar cun erro. Para unha parada limpa, úsese `run_pinned_with_stop`; ao rematar, cada núcleo executa o `on_detach` normal e devólvese `Ok(())`.

## Parada elegante

`run_pinned_with_stop` recibe unha fábrica de paradas. A fábrica chámase unha vez por núcleo, pero en canto remate **calquera** future, o runner difunde o evento de parada ao resto dos núcleos; o permiso almacenado de `Notify::notify_one` abarca a xanela na que «aínda non se fixo poll», mentres que `notify_waiters` perde o evento se non hai agardantes.

`itun::stop::ctrl_c` complétase no primeiro Ctrl+C e, en Unix, tamén responde a `SIGTERM`. Só se arma no primeiro poll dentro do tempo de execución de hio; un backend no que non se poidan armar os sinais deixará o future suspenso permanentemente, mantendo o dispositivo en execución en lugar de converter a ausencia de sinais nunha parada silenciosa.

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
  // A fábrica chámase unha vez por núcleo; calquera future que remate deterá todos os núcleos.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

O plano de control só existe no núcleo que posúe o identificador de control. Ese núcleo procesará ordes ata que remate o `on_detach` do resto; a espera do peche dos portos ten un límite de 5 segundos, polo que todos os núcleos poden limpar os enderezos e as rutas en detach. Non obstante, o retorno da chamada segue dependendo de que rematen os futures de cada núcleo; se a propia rede non retorna nunca, non se cancela á forza.

`serve_local` tamén acepta un `stop` future. Pódese consultar un exemplo completo de parada local simulada en `examples/ctrl_c.rs`.

Se precisa sondear nun bucle de renderización sen agardar un future, use o pestillo `CtrlC` de [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Arma Ctrl+C e Unix SIGTERM dentro do tempo de execución de hio.
  if !sig.watch_shutdown() {
    // O fío actual non está dentro do tempo de execución de hio; os sinais non están armados.
    return;
  }
  loop {
    // Renderiza un fotograma; só fai unha lectura atómica por fotograma e non crea ningún future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` e `hio_ctrl_c` comparten o mesmo backend de sinais. Mentres non se chame a `watch` ou `watch_shutdown`, posuír o pestillo non instala por si só un xestor de proceso nin produce efectos secundarios globais.

## Control dinámico

Cada punto de entrada entrega un `CtlHandle` clonable á rede virtual. As tarefas posteriores poden engadir ou eliminar enderezos IPv6 virtuais e rutas durante a execución do dispositivo, ou axustar a MTU.

O identificador envía unha instrución e agarda a que a aplique o núcleo de control: todo o proceso é sen bloqueos, a instrución móvese en lugar de copiarse e a cola só asigna memoria ao ampliarse.

- Os identificadores creados para unha execución xa rematada devolven `Closed` inmediatamente.
- Os identificadores creados cando ningún runner posúe aínda o servizo de control agardan á seguinte execución, porque é nese momento cando existe o núcleo de control e se procesan as instrucións.
- Ao rematar a execución, o servizo de control pecha a xeración actual e abre unha nova baleira, de modo que incluso os envíos que cheguen tarde nunha condición de carreira obteñen `Closed`, en lugar de non recibir nunca unha resposta.

## Demostración de uso

### Redes virtuais personalizadas e control dinámico

Implemente `Vnet` para procesar paquetes IPv6 procedentes do núcleo e use `CtlSink` para engadir ou eliminar enderezos e rutas, ou axustar a MTU, en tempo de execución:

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
    // Ao montar, escribe o enderezo IPv6 virtual inicial.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Engade a marca de encapsulación directamente na reserva final, sen mover os datos da carga útil.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // No primeiro paquete, engade o enderezo e a ruta e axusta a MTU unha soa vez; os lotes posteriores non repiten as chamadas ao sistema.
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

Pódese consultar un exemplo completo e executable en `examples/echo_mock.rs`.

### Execución local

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

`MockTunPair` atópase en `itun::mock` e non se reexporta na raíz do crate; `CtlServer`, `serve_local` e `run_pinned_with_stop` impórtanse directamente desde a raíz de `itun`.

### Distribución de varias redes virtuais que comparten unha única tarxeta de rede

O módulo `mux`, activado por defecto, usa `ClaimTable` para validar os solapamentos de prefixos e aplicar incrementos mínimos de control, e distribúe os paquetes ás redes virtuais correspondentes mediante `MuxRouter` e unha caché de fluxos:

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
  // O terceiro argumento é a MTU do propio dispositivo: úsase para restaurala cando desaparece a última rede que declarou unha MTU.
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

Pódese consultar o exemplo completo en `examples/mux_demo.rs`.

## Interfaces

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

Controla unha cola e unha rede virtual no núcleo actual. Primeiro valida que `Vnet::spec` caiba nos bloques da reserva, despois monta a rede, intercala a transmisión e a recepción e executa `on_detach` ao parar ou producirse un erro. Os fallos do bucle teñen prioridade; en caso contrario, infórmase do fallo de desmontaxe.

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

Execútase con fixación a núcleos segundo `queue_cnt`, cunha rede virtual por núcleo. `Placement` selecciona a CPU e, por defecto, dá prioridade aos núcleos físicos de rendemento. Sen unha fonte de parada, só pode retornar se se produce un erro no dispositivo ou remata un núcleo de traballo da distribución.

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

Funciona igual que `run_pinned`, pero cada núcleo recibe un future de parada; en canto un remate, difúndese a parada e finalízase con `Ok(())`. O número de núcleos, a topoloxía e a xeometría compróbanse antes de abrir o dispositivo.

### `CtlServer::new`

Envolve un identificador de control de dispositivo síncrono xa aberto. Só debería haber unha instancia de servizo por núcleo de dispositivo.

### `CtlServer::handle`

Crea un `CtlHandle` que apunta á xeración de control actual. Despois de rematar a execución, as instrucións enviadas mediante ese identificador devolven `Closed`; os identificadores creados antes de comezar a execución agardan á seguinte.

### `CtlServer::ctl`

Toma prestado o identificador síncrono do dispositivo que posúe o servizo; pode usarse para configurar antes da execución ou para ler de novo os valores despois.

### `CtlHandle`

Implementa `CtlSink`, `'static + Send + Sync + Clone`. `submit` envía `CtlCmd` á cola sen bloqueos e complétase despois de que o aplique o núcleo de control; `CtlSink` fornece métodos abreviados para enderezos, rutas e MTU.

### `stop::ctrl_c`

Agarda o primeiro Ctrl+C e, en Unix, tamén `SIGTERM`. Úsase como fábrica para `run_pinned_with_stop` ou como stop future de `serve_local`. Se non hai ningún backend de sinais dispoñible, queda suspenso permanentemente.

### `open_plat`

Abre o dispositivo segundo a plataforma de destino e devolve `(PlatCtl, Vec<PlatQueue>)`. Linux activa a interface; macOS abre primeiro a cola e despois crea o plano de control a partir do seu nome; Windows abre ou crea o adaptador e a sesión de Wintun.

### `PlatCtl` / `PlatQueue`

Tipos de identificador de control e de cola da plataforma seleccionados en tempo de compilación: `LinuxTunCtl` / `LinuxTunQueue` en Linux, `MacTunCtl` / `MacTunQueue` en macOS e `WinTunCtl` / `WinTunQueue` en Windows. Os identificadores implementan `TunCtl` e as colas, `TunQueue<Batch = PktBatch>`.

### `Error`

Erros da capa de fachada: `Tun(TunError)` propaga os fallos do contrato e `Io(std::io::Error)` propaga os fallos do sistema operativo no tempo de execución ou no dispositivo.

### `Result`

`Result<T>` é un alias de `std::result::Result<T, Error>` e úsano `serve_local`, `run_pinned` e `run_pinned_with_stop`.

## Características opcionais

- `mux` (por defecto): reexporta `itun_mux` como `itun::mux` para aloxar varias redes virtuais nunha única tarxeta de rede.
- `mock`: reexporta `itun_mock` como `itun::mock` e fornece un dispositivo de proba sen privilexios. `MockTunPair` só se pode importar desde aquí.
- `hot`: reexporta `elev` tal cal; reexporta `hotup` como `itun::hot` e `hotup::abi` como `itun::abi`, para a elevación de privilexios, os servizos do sistema e as actualizacións en quente de bibliotecas dinámicas e executables.
- `full`: activa á vez `mux`, `hot` e `mock`.

## Detalles da avaliación do rendemento

${ ./bench/detail.md }
