# itun_linux

Backend TUN con multicolas nativo y aceleración de offload en Linux.

Se vincula un descriptor de cola independiente a cada núcleo mediante `IFF_MULTI_QUEUE`, se leen y escriben in situ las cabeceras de offload virtio en la zona reservada de la cabecera del paquete mediante `IFF_VNET_HDR`, y se gestionan direcciones IPv6 y rutas mediante `AF_NETLINK` nativo.

Adecuado para construir en Linux programas de red superpuesta o de reenvío con colas exclusivas por núcleo, que necesiten offload GSO/GRO y baja sobrecarga de llamadas al sistema.

## Evaluación de rendimiento

${ ./bench.md }

## Capacidades principales

### Dispositivo y colas

`LinuxTun::open` crea una interfaz TUN y devuelve un manejador de control junto con las colas abiertas según la cantidad configurada. La primera cola se encarga de crear la interfaz y el kernel le asigna un nombre; las demás colas se adjuntan a la misma interfaz; el número máximo de colas es 256.

Con `vnet_hdr` habilitado, cada cola lee y escribe un `virtio_net_hdr` de 10 bytes en la zona reservada de la cabecera del paquete; la reserva de cabecera debe ser de al menos 10 bytes.

Al abrir el dispositivo se negocian las capacidades de offload:

- Se solicitan `TUN_F_CSUM`, `TUN_F_TSO6` y `TUN_F_USO6`.
- Si un kernel antiguo rechaza `TUN_F_USO6`, se retrocede a solo offload TCP y el dispositivo se puede abrir con normalidad de todos modos; `LinuxTunCtl::udp_gso` informa si está disponible el offload de segmentación UDP.
- Al desactivar `vnet_hdr` se pone a cero la máscara de offload a nivel de dispositivo, para evitar que una interfaz persistente reutilice la configuración de un proceso anterior.

Al abrir, se usa `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` para fijar el límite de agregación del dispositivo en “bloque del pool − reserva de cabecera − reserva de cola”, evitando que una agregación cercana a 64 KiB se quede sin contenedor tras la lectura. Si un kernel antiguo no acepta ese atributo, se omite: solo se pierde una agregación muy próxima al límite y no afecta a la apertura.

### Recepción de paquetes

Los descriptores de cola se abren con `O_NONBLOCK`. Cada recepción intenta una lectura no bloqueante; si la cola está vacía, se entrega el descriptor a `wait_raw_fd` de `hio`, se vuelve a leer cuando está listo y no se hace sondeo en vacío.

Con `vnet_hdr` habilitado se usa un `readv` de dos segmentos: el primero lee directamente en la zona reservada de la cabecera del paquete y el segundo recibe en un búfer de desbordamiento reutilizable de 64 KiB. Un superpaquete GSO que exceda el primer iovec se copia una sola vez a un bloque del pool que pueda contenerlo y luego se entrega con normalidad.

Tras recibir un paquete:

- Se decodifica la cabecera virtio y se elimina el marco de 10 bytes; los marcos que no se pueden analizar se descartan directamente.
- Los paquetes con descriptor GSO se dividen en segmentos normales según la geometría de la cola; si la división falla, se revierten los segmentos ya añadidos.
- Los paquetes con `needs_csum` completan el checksum in situ y borran la marca.
- Se aplica filtrado de link-local/multicast por dirección de destino y luego se calcula el hash de flujo.

Las colas que acaban de recibir un paquete realizan algunos reintentos inmediatos adicionales antes de suspenderse, para reducir el ida y vuelta de planificación que se produce una vez por lote; las colas inactivas se suspenden tras la primera lectura vacía.

Sin el entorno de ejecución de `hio`, la cola devuelve `NotSupported` y no provoca un panic.

### Envío de paquetes

Si `vnet_hdr` no está habilitado, primero se usa `wire_ready` para reescribir los paquetes con GSO y los que tienen checksum pendiente como paquetes normales listos para transmitirse directamente.

Con `vnet_hdr` habilitado:

- Primero se descartan los descriptores inválidos que el kernel rechazaría, para evitar que un solo paquete haga fallar toda la ronda de escritura.
- Cuando el lote tiene al menos dos paquetes, se agrupan los del mismo flujo, los segmentos pequeños se combinan en un superpaquete y el kernel lo segmenta de una sola vez.
- La fusión UDP solo se habilita tras negociar correctamente `TUN_F_USO6`.
- Cada paquete usa una cabecera scratch residente de 10 bytes para `writev`, sin modificar el paquete original.

Cuando el envío encuentra `EAGAIN`, se suspende a la espera de que la escritura esté lista. Una escritura corta indica que parte de los bytes ya se han transmitido; el paquete se descarta junto con el error y no se reintenta.

### Plano de control

`LinuxTunCtl` añade y elimina direcciones IPv6 y rutas estáticas mediante `AF_NETLINK` nativo, sin invocar a `ip` ni a `ifconfig`.

- Al inyectar direcciones se habilita `IFA_F_NODAD` para omitir el retraso de la detección de direcciones duplicadas.
- Las instantáneas de direcciones y rutas se refrescan al abrir, al activar o desactivar la interfaz y ante conflictos de prefijo; las adiciones normales se registran según la confirmación del kernel, y tras eliminar una dirección se vuelve a leer la instantánea de rutas, porque el kernel libera a la vez la fuente preferida de las rutas fijadas.
- Una dirección conserva un solo prefijo; otro prefijo de la misma dirección se elimina primero y se añade después, y la eliminación borra la fuente preferida de las rutas fijadas.
- La métrica `0` se normaliza a `1024`, la prioridad predeterminada del kernel.
- Solo se eliminan las rutas registradas en la instantánea; las rutas con el mismo destino creadas por el sistema u otros procesos no se borran por error.
- Al desactivar el offload se pone a cero la máscara del dispositivo.

## Uso

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Las direcciones y rutas solo surten efecto una vez que la interfaz está en estado up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // El kernel no ha negociado el offload de segmentación UDP; el lado de envío no fusionará datagramas UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Cada cola debe vincularse a su propio núcleo; aquí solo se demuestra la llamada de recepción de una sola cola.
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

El plano de control añade y elimina direcciones y rutas:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // La fuente preferida debe ser una dirección ya declarada en esta interfaz.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Permisos

Abrir `/dev/net/tun`, `TUNSETIFF`, modificar el MTU y las flags de la interfaz, y añadir o eliminar direcciones y rutas mediante netlink requiere `CAP_NET_ADMIN`; normalmente se ejecuta como root.

Cuando los permisos son insuficientes, los errores del sistema operativo se asignan a `TunError::PermissionDenied`. El crate no eleva privilegios por sí mismo; cuando se necesite elevación de privilegios o ejecución como servicio, se puede usar [elev](https://crates.io/crates/elev) junto con la característica `hot` de `itun`.

## Interfaz

### `LinuxTun::open`

Crea el dispositivo y devuelve `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Se devuelve un error cuando la configuración es inválida, el número de colas supera 256, la reserva de cabecera no puede alojar la cabecera virtio, la geometría excede el bloque del pool o falla una llamada al sistema operativo.

### `LinuxTunQueue`

Implementa `TunQueue<Batch = PktBatch>` y proporciona `queue_idx`, `recv_batch` y `send_batch`. Cada cola debe vincularse a un núcleo independiente.

### `LinuxTunCtl::set_up`

Con `SIOCGIFFLAGS` / `SIOCSIFFLAGS` solo se conmuta `IFF_UP`, se conservan las demás flags y se refrescan las instantáneas de direcciones y rutas.

### `LinuxTunCtl::udp_gso`

Informa si el dispositivo acepta `TUN_F_USO6`. Solo cuando es verdadero, el lado de envío fusiona segmentos UDP.

### Implementación de `TunCtl` para `LinuxTunCtl`

Proporciona `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li` y `norm_route`. El MTU no puede ser superior al valor de apertura; la eliminación de direcciones y rutas se empareja por identidad del dispositivo, y si ya no existen se considera éxito.

## Dependencias

- [itun_trait](https://crates.io/crates/itun_trait): tipos de cola, plano de control y direcciones.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, análisis de IPv6, checksum y GRO/GSO.
- [hio](https://atomgit.com/net3/hio): espera de disponibilidad de descriptores de archivo proporcionada por la característica `watch`.
- [libc](https://crates.io/crates/libc): ioctl de TUN y llamadas al sistema netlink.

## Detalles de la evaluación de rendimiento

${ ./bench/detail.md }
