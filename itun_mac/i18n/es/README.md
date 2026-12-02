# itun_mac

Backend nativo BSD para control y transmisión/recepción vectorial por lotes en `utun` de macOS.

Mediante `recvmsg_x` / `sendmsg_x` de XNU, transfiere hasta 64 paquetes en una sola llamada al sistema y utiliza dos segmentos de `iovec` para separar la cabecera de familia de protocolo de 4 bytes del payload IPv6; la ruta de recepción no traslada ni pone a cero el payload.

El plano de control utiliza directamente `ioctl` de BSD y mensajes de enrutado de `PF_ROUTE`, sin lanzar procesos de `ifconfig` ni `route`.

## Evaluación de rendimiento

${ ./bench.md }

## Capacidades principales

### Transmisión y recepción por lotes

Un único socket de control de `utun` es una sola cola, independientemente del número de colas configurado; cuando se requiere multinúcleo, la capa superior realiza el abanico en esa cola mediante hash por flujo.

`MacTunQueue` detecta los símbolos privados `recvmsg_x` y `sendmsg_x` al abrir:

- Si los símbolos están disponibles, una sola llamada mueve hasta 64 paquetes.
- Si el sandbox oculta los símbolos, se realiza automáticamente una retrocesión a un `recvmsg` / `sendmsg` por paquete.

Los slots de recepción preasignan paquetes del pool; el segundo iovec apunta directamente al payload del paquete y el primero a la zona scratch de familia de protocolo de 4 bytes. Una vez que el kernel termina de escribir, solo se confirma la longitud real: sin copia ni puesta a cero.

En el envío, cada slot restaura el marcador de familia IPv6 y luego envía con dos segmentos iovec; una ronda de recepción sobrescribe estos slots scratch, por lo que cada envío los reescribe.

Las colas vacías se suspenden mediante la espera de disponibilidad de kqueue de `hio`; las colas que acaban de recibir paquetes realizan algunos reintentos inmediatos antes de suspenderse. Sin el runtime de `hio`, se devuelve `NotSupported`.

La longitud de marco que puede alojar un slot de recepción la determina el tamaño del bloque del pool menos las reservas de cabecera y cola; por ello, `mtu_bound` puede ser menor que el tamaño del bloque; los marcos que superen el límite no se recibirán.

### Plano de control

`MacTunCtl` gestiona la activación/desactivación de interfaces, el MTU, las direcciones IPv6 y las rutas:

- Las banderas de interfaz y el MTU se gestionan mediante `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Las direcciones se gestionan mediante `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, incluyendo `IN6_IFF_NODAD` al añadir.
- Las rutas se gestionan mediante `RTM_ADD` / `RTM_DELETE` en sockets de `PF_ROUTE`.

Al cambiar el prefijo de una dirección, primero se elimina la forma antigua y luego se añade, porque Darwin acepta un alias secundario pero conserva la máscara anterior. Eliminar una dirección no reescribe las entradas de ruta del kernel; solo se limpia la fuente preferida fijada en la instantánea: el kernel conservará la entrada y el sistema elegirá otra dirección de origen; reescribirla podría incluso eliminar la ruta.

Al cambiar el prefijo de una dirección, las rutas que la fijan se capturan primero y se reinstalan una vez que la dirección se restaura:

- Si la eliminación falla: la instantánea se cambia a la forma sin fuente.
- Si la eliminación tiene éxito pero la reañadición con fuente falla: se intenta reañadir una ruta sin fuente para evitar un agujero negro del destino; solo si esta retrocesión también falla se elimina la entrada de la instantánea.

La instantánea de rutas conserva solo una entrada por prefijo de destino, porque los sockets de enrutado hacen coincidir por destino más máscara. Si al añadir se encuentra `EEXIST`, indica que ya existe una ruta con ese prefijo, pero no está garantizado que la haya instalado este controlador; por ello no se registra en la instantánea. La eliminación solo envía los destinos registrados en la instantánea, evitando eliminar por error las rutas del propio host.

## Uso

El kernel asigna los nombres de unidad de `utun`, por lo que primero se abre la cola para obtener el nombre y luego se pasan el nombre, el MTU y el límite máximo que la cola puede soportar al plano de control:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // El plano de control aplica primero el MTU y activa la interfaz.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

El envío y recepción de paquetes es consistente con otros backends:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Permisos

La creación de sockets de control de `utun`, la modificación de banderas de interfaz y MTU, y la adición/eliminación de direcciones y rutas requieren privilegios de root.

Si los permisos son insuficientes, los errores se mapean a `TunError::PermissionDenied`. El crate no se autoeleva; cuando se necesite ejecutar como servicio del sistema o elevar privilegios, puede usarse junto con el rasgo `hot` de `itun` en combinación con [elev](https://crates.io/crates/elev).

## Interfaz

### `MacTunQueue::open`

Abre una cola de `utun` según `TunCfg`. Un nombre vacío o `utun` permite que el kernel asigne la unidad; `utun<N>` solicita una unidad específica. Devuelve un error si la configuración es inválida, la geometría de recepción no cabe en los bloques del pool o la configuración del socket falla; un fallo en el ajuste de búferes no afecta a la apertura.

### `MacTunQueue::name`

Devuelve el nombre de interfaz asignado por el kernel.

### `MacTunQueue::mtu_bound`

Devuelve el MTU máximo que puede recibirse con el bloque del pool actual y sus reservas. El plano de control lo utiliza para rechazar MTUs que serían truncados en la recepción.

### `MacTunCtl::open`

Abre el plano de control, aplica el MTU y activa la interfaz. `max_mtu` normalmente se pasa como `queue.mtu_bound()`; un MTU por debajo del mínimo de IPv6 devuelve `InvalidMtu`, y uno por encima del límite devuelve `NoSpace`.

### Implementación de `TunCtl` en `MacTunCtl`

Proporciona `name`, `if_idx`, `mtu`, `set_mtu`, adición/eliminación de direcciones y rutas y lectura de estado. La eliminación de direcciones y rutas es idempotente; las rutas se hacen coincidir por destino.

## Dependencias

- [itun_trait](https://crates.io/crates/itun_trait): colas, plano de control y tipos de dirección.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, análisis IPv6, sumas de verificación y segmentación.
- [hio](https://atomgit.com/net3/hio): espera de disponibilidad de kqueue proporcionada por el rasgo `watch`.
- [libc](https://crates.io/crates/libc): sockets de control de Darwin, ioctl y mensajes de enrutado.

## Detalle de la evaluación de rendimiento

${ ./bench/detail.md }
