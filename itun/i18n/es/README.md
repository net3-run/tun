# itun

Fachada para una tarjeta de red virtual IPv6 multipataforma basada en [hio](https://atomgit.com/net3/hio).

Oculta al código de negocio las diferencias de interfaces del kernel entre Linux, macOS y Windows, y ofrece un ciclo de envío y recepción fijado al núcleo, un pool de paquetes por núcleo, control de direcciones y rutas en tiempo de ejecución, y la capacidad de que una única tarjeta virtual soporte múltiples redes virtuales.

Para implementar protocolos de red, túnel y transporte basta con depender de este crate; no es necesario seleccionar directamente el backend de plataforma.

## Evaluación de rendimiento

${ ./bench.md }

## Estructura de módulos

- [itun_trait](https://crates.io/crates/itun_trait): control de dispositivos IPv6, cambios dinámicos de direcciones/rutas, contratos asíncronos de `TunQueue` y `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` por núcleo con ceros implícitos (128 bytes de reserva en cabecera y 32 bytes en cola por defecto), filtrado de análisis IPv6, suma de verificación RFC 1071 y motor GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): colas independientes por núcleo con `IFF_MULTI_QUEUE`, descarga de GSO/GRO para TCP/UDP con `IFF_VNET_HDR`, control mediante `AF_NETLINK` y `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` con `recvmsg_x` / `sendmsg_x` para envío y recepción vectorial por lotes, y `ioctl` / `PF_ROUTE` de BSD.
- [itun_win](https://crates.io/crates/itun_win): anillo de memoria compartida de Wintun conectado a IOCP para la espera de paquetes; IP Helper con `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): tarjeta de red simulada bidireccional, determinista y sin privilegios.
- [itun_mux](https://crates.io/crates/itun_mux): tabla de validación de solapamiento de prefijos, incrementos de control mínimos y un divisor de flujos por núcleo con caché (activado por defecto con el feature `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): supervisión de elevación de privilegios y servicios del sistema multipataforma, actualización en caliente de bibliotecas dinámicas y ejecutables, y recuperación asíncrona de versiones obsoletas (activado con el feature `hot`).

La plataforma backend se selecciona mediante los alias en tiempo de compilación `PlatCtl`, `PlatQueue` y `open_plat`; ni la ruta de paquetes ni la ruta de control utilizan despacho `dyn`.

## Relación con hio

El runtime, los canales y el manejo de señales se han unificado en [hio](https://atomgit.com/net3/hio); la asignación de bloques de paquetes se ha unificado en [hio_buf](https://crates.io/crates/hio_buf).

Este crate habilita los features `chan` y `signal` de hio:

- `CtlHandle` utiliza el canal MPMC sin bloqueos de `hio::chan` y una unidad de respuesta de uso único para enviar instrucciones de control desde cualquier núcleo al núcleo del dispositivo.
- `stop::ctrl_c` emplea la observación de parada de uso único de `hio::signal` y comparte el mismo candado con el backend de señales del proceso.

Cada backend de plataforma habilita el feature `watch` y usa `hio::watch::wait_raw_fd` para esperar a que el descriptor TUN, el socket de control o los eventos de Wintun estén listos, sin sondeo en vacío.

El código de negocio depende únicamente de `itun` y no necesita seleccionar ni configurar directamente los drivers de plataforma de hio.

## Modos de ejecución

`run_pinned` recibe `&TunCfg` y un closure que crea la red virtual por índice; `serve_local` recibe la cola ya abierta, el plano de control, el pool de paquetes y una red virtual.

### `serve_local`

El hilo actual monopoliza una cola; el envío y la recepción se intercalan en la misma ronda, lo cual resulta apropiado para reenvío en un solo núcleo, pruebas o escenarios donde el llamador gestiona los hilos por su cuenta.

El canal de control se impulsa de forma concurrente en el mismo núcleo, por lo que las instrucciones de control enviadas localmente o entre núcleos despiertan al núcleo de control sin depender de sondeo periódico.

### `run_pinned`

Ejecución fijada a núcleos según `queue_cnt`. La red virtual de cada núcleo se crea mediante el closure por índice; el closure se invoca dos veces: antes de abrir el dispositivo solo se lee `Vnet::spec` para descartar geometrías que no caben, y luego en ese núcleo se crea la instancia de ejecución real. El constructor no puede ocupar recursos exclusivos porque la instancia de sondeo se descarta inmediatamente.

Correspondencia entre número de colas y número de núcleos:

- Cuando el backend devuelve un número de colas igual al de núcleos, cada núcleo monopoliza una cola y controla el dispositivo directamente.
- Cuando el backend expone solo una cola (`utun`, Wintun), el núcleo 0 retiene el dispositivo y distribuye los paquetes al resto de núcleos según el hash del flujo.
- Un número de colas que no sea ni el número de núcleos ni 1 (0, o más de una sin coincidir con los núcleos) se considera no soportado por el backend y se emite un error directo, en lugar de forzar la división de las colas restantes entre varios núcleos.

La clave de enrutamiento de distribución es un hash unidireccional de la 5-tupla; ambos sentidos de una misma conexión caen en núcleos distintos, por lo que el estado por flujo debe separarse por dirección.

Cuando el canal de la ruta de distribución se satura, se trata como pérdida de paquetes en la NIC sin bloquear el núcleo de control. Las respuestas de subida ocupan por lotes como máximo `64 - 64/(número de núcleos + 1)`, dejando espacio para la salida propia de este núcleo.

La salida de la conexión directa, del owner de distribución y de los núcleos de trabajo se sondea de forma concurrente junto con la recepción/descenso: cuando `poll_tun_tx` permanece `Pending` durante mucho tiempo, aún se reciben paquetes y se responde a la parada; debe ser cancelable. Tras devolver `Ok(0)`, se vuelve a sondear en la próxima recepción, respuesta o evento de descenso.

### Validación de geometría

La geometría del búfer de recepción la define `TunCfg`; `Vnet::spec` solo puede exigir menos. Si la reserva de cabecera, la reserva de cola o el MTU superan el valor configurado, `run_pinned` rechaza esa red antes de abrir el dispositivo, sin entregarle un bloque más estrecho del comprometido.

`serve_local` no tiene acceso a `TunCfg`; esa comparación corresponde al llamador.

### Parada y errores

Cuando cualquier núcleo termina (por error o stop), se difunde la parada al resto de núcleos; el comportamiento es idéntico en conexión directa y en distribución.

Al terminar todos, se devuelve el error del núcleo fallido con el índice menor, no el que falló primero en el tiempo; `Closed` solo actúa como recurso de último refugio y, si hay un error real, se devuelve ese error real.

`run_pinned` por sí mismo no admite parámetro de parada; la fuente de stop nunca se completa, por lo que solo puede terminar en error. Para una parada limpia, use `run_pinned_with_stop`; al terminar, cada núcleo ejecuta `on_detach` con normalidad y devuelve `Ok(())`.

## Parada elegante

`run_pinned_with_stop` recibe una fábrica de parada. La fábrica se invoca una vez por núcleo, pero en cuanto **cualquiera** de los futures se completa, el runner difunde el evento de parada al resto de núcleos; el permiso almacenado de `Notify::notify_one` basta para cubrir la ventana de "aún no se ha sondeado", mientras que `notify_waiters` pierde el evento cuando no hay nadie esperando.

`itun::stop::ctrl_c` se completa en el primer Ctrl+C y, en Unix, también responde a `SIGTERM`. Debe sondearse por primera vez dentro del runtime de hio para armarse; un backend que no pueda armar señales hará que el future se suspenda permanentemente, manteniendo el dispositivo en ejecución, en lugar de convertir la ausencia de un mecanismo de señales en una parada silenciosa.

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
  // La fábrica se invoca una vez por núcleo; cuando cualquier future se completa, se detienen todos los núcleos.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

El plano de control solo existe en el núcleo que detenta el control de la interfaz. Ese núcleo seguirá procesando comandos hasta que `on_detach` de los demás núcleos termine; la espera del cierre del puerto tiene un límite de 5 segundos, de modo que cada núcleo puede limpiar direcciones y rutas en su detach. No obstante, el retorno de la llamada depende de si los futures de cada núcleo terminan; si la red no devuelve jamás, no se la cancela forzosamente.

`serve_local` también acepta un future `stop`. Un ejemplo completo de parada en simulación local se encuentra en `examples/ctrl_c.rs`.

Si necesita sondear en un bucle de renderizado sin esperar un future, use el candado `CtrlC` de [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Arma Ctrl+C y SIGTERM de Unix dentro del runtime de hio.
  if !sig.watch_shutdown() {
    // El hilo actual no está dentro del runtime de hio; las señales no están armadas.
    return;
  }
  loop {
    // Renderiza un frame; por frame se hace una sola lectura atómica, sin crear un future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` y `hio_ctrl_c` comparten el mismo backend de señales. Mientras no se invoque `watch` / `watch_shutdown`, el hecho de sostener el candado por sí mismo no instala un manejador de proceso ni produce efectos secundarios globales.

## Control dinámico

Cada punto de entrada entrega un `CtlHandle` clonable a la red virtual. Las tareas aguas abajo pueden añadir o eliminar direcciones IPv6 virtuales y rutas durante la ejecución del dispositivo, o ajustar el MTU.

El controlador envía una instrucción y espera a que el núcleo de control la aplique: todo el proceso es sin bloqueos, la instrucción se mueve en lugar de copiarse, y la cola solo se asigna al expandirse.

- Un controlador creado para una ejecución ya finalizada devuelve `Closed` de inmediato.
- Un controlador creado cuando aún no hay un runner que sostenga el servicio de control espera la próxima ejecución, pues solo entonces existe el núcleo de control para procesar instrucciones.
- El servicio de control, al terminar la ejecución, cierra la generación actual y abre una nueva generación vacía; así, los envíos tardíos en condiciones de carrera reciben `Closed` en lugar de quedar sin respuesta.

## Demostraciones de uso

### Red virtual personalizada y control dinámico

Implemente `Vnet` para procesar paquetes IPv6 provenientes del kernel y use `CtlSink` para añadir o eliminar direcciones, rutas o ajustar el MTU en tiempo de ejecución:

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
    // Al montar, escribe la dirección IPv6 virtual inicial.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Añade la marca de encapsulado in situ en la cola reservada, sin mover datos de carga útil.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // En el primer paquete, añade direcciones y rutas y ajusta el MTU de una sola vez; los lotes posteriores no repiten la llamada al sistema.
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

Un ejemplo completo y ejecutable se encuentra en `examples/echo_mock.rs`.

### Ejecución local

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

`MockTunPair` reside en `itun::mock` y no se reexporta desde la raíz del crate; `CtlServer`, `serve_local` y `run_pinned_with_stop` se importan directamente desde la raíz de `itun`.

### Distribución de múltiples redes virtuales sobre una única NIC

El módulo `mux`, activado por defecto, usa `ClaimTable` para validar solapamiento de prefijos y emitir incrementos de control mínimos, y reparte por caché de flujos hacia la red virtual correspondiente mediante `MuxRouter`:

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
  // El tercer parámetro es el MTU propio del dispositivo: se usa para restaurarlo cuando la última red que declaró un MTU se desconecta.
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

Un ejemplo completo se encuentra en `examples/mux_demo.rs`.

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

Controla una cola y una red virtual en el núcleo actual. Primero valida que `Vnet::spec` quepa en los bloques del pool, luego monta la red, intercala envío y recepción, y ejecuta `on_detach` tras una parada o error. Se prioriza el informe de fallo del bucle; en su defecto, se informa el fallo de desmontaje.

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

Ejecución fijada a núcleos según `queue_cnt`, una red virtual por núcleo. `Placement` selecciona la CPU; por defecto da prioridad a los núcleos de rendimiento físicos. Sin fuente de parada, solo puede devolver al final por error del dispositivo o terminación de un núcleo de trabajo en distribución.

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

Igual que `run_pinned`, pero cada núcleo recibe un future de parada; cuando cualquiera se completa, se difunde la parada y termina con `Ok(())`. El número de núcleos, la topología y la geometría se comprueban antes de abrir el dispositivo.

### `CtlServer::new`

Envuelve un control de dispositivo síncrono ya abierto. Cada núcleo de dispositivo solo debe tener una instancia de servicio.

### `CtlServer::handle`

Crea un `CtlHandle` que apunta a la generación de control actual. Tras terminar la ejecución, enviar una instrucción por ese controlador devuelve `Closed`; los controladores creados antes de iniciar una ejecución esperan hasta la próxima.

### `CtlServer::ctl`

Presta el control de dispositivo síncrono que detenta el servicio; puede usarse para configuración previa a la ejecución o para lectura posterior.

### `CtlHandle`

Implementa `CtlSink`, `'static + Send + Sync + Clone`. `submit` envía `CtlCmd` a una cola sin bloqueos y se completa cuando el núcleo de control lo aplica; los métodos abreviados para direcciones, rutas y MTU los proporciona `CtlSink`.

### `stop::ctrl_c`

Espera el primer Ctrl+C y, en Unix, también `SIGTERM`. Se usa como fábrica para `run_pinned_with_stop` o como future de stop para `serve_local`. Si no hay un backend de señales disponible, se suspende permanentemente.

### `open_plat`

Abre el dispositivo según la plataforma destino y devuelve `(PlatCtl, Vec<PlatQueue>)`. Linux pone la interfaz en línea; macOS abre primero la cola y luego establece el plano de control por su nombre; Windows abre o crea el adaptador y la sesión de Wintun.

### `PlatCtl` / `PlatQueue`

Tipos de control de plataforma y cola seleccionados en tiempo de compilación: en Linux son `LinuxTunCtl` / `LinuxTunQueue`, en macOS `MacTunCtl` / `MacTunQueue`, y en Windows `WinTunCtl` / `WinTunQueue`. Cada par implementa respectivamente `TunCtl` y `TunQueue<Batch = PktBatch>`.

### `Error`

Errores en la capa de fachada: `Tun(TunError)` reenvía un fallo de contrato; `Io(std::io::Error)` reenvía un fallo del sistema operativo del runtime o del dispositivo.

### `Result`

`Result<T>` es un alias de `std::result::Result<T, Error>`; lo usan `serve_local`, `run_pinned` y `run_pinned_with_stop`.

## Features opcionales

- `mux` (por defecto): reexporta `itun_mux` como `itun::mux`, permitiendo que una NIC soporte múltiples redes virtuales.
- `mock`: reexporta `itun_mock` como `itun::mock`, proporcionando un dispositivo de prueba sin privilegios. `MockTunPair` solo puede importarse desde aquí.
- `hot`: reexporta `elev` tal cual; reexporta `hotup` como `itun::hot` y `hotup::abi` como `itun::abi`, para elevación de privilegios, servicios del sistema y actualización en caliente de bibliotecas dinámicas y ejecutables.
- `full`: habilita simultáneamente `mux`, `hot` y `mock`.

## Detalle de la evaluación de rendimiento

${ ./bench/detail.md }
