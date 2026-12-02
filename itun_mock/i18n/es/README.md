# itun_mock

Emulador bidireccional de interfaz de red virtual sin privilegios.

Conecta dos enlaces virtuales en memoria y permite ejecutar el flujo completo de recepción, filtrado, distribución, backpressure y plano de control sin permisos de administrador, controladores de kernel ni dispositivos reales.

Apto para pruebas unitarias, ejemplos y suites de referencia; también se puede ejecutar bajo Miri.

## Capacidades principales

### Pares de extremos

`MockTunPair::new` crea ambos extremos según `TunCfg`. Cada extremo cuenta con un plano de control independiente y `queue_cnt` colas; si el nombre está vacío, los extremos se nombran `mock0` y `mock1` respectivamente; si se configura un nombre, ambos extremos comparten el mismo nombre, ya que describen el mismo enlace virtual.

Las colas se basan en `Rc<RefCell<..>>`; el objeto completo es `!Send`, coherente con el runtime de un solo hilo que sustituye, y debe permanecer en el hilo que lo creó.

### Plano de datos

Los paquetes enviados a un extremo pasan primero por su propio filtrado de ruido y MTU y luego se distribuyen mediante hash de la 5-tupla IPv6 a una de las colas del extremo opuesto, simulando el comportamiento RSS de una NIC multicolos real.

Los bloques de la memoria compartida se traspasan directamente entre los extremos; un viaje de ida y vuelta solo mueve un puntero, sin copiar bytes de payload; cuando el último poseedor de un bloque lo libera, este regresa a la memoria de la que provino.

Cada cola almacena como máximo `QUEUE_CAP` (64) paquetes:

- `send_batch` solo acepta el prefijo que cabe y que ya está ruteado en orden; si ni el primer paquete cabe, devuelve 0 y el resto permanece en el lote.
- `recv_batch` se bloquea en una cola vacía hasta que el extremo opuesto escribe y lo despierta; sirve para verificar el backpressure y la seguridad ante cancelaciones.

Tanto el extremo emisor como el receptor aplican filtrado de ruido y de paquetes que superan el MTU; los backends reales solo filtran en el lado de recepción; el emulador es más estricto.

La recepción reutiliza directamente el `PktMeta` del emisor, incluidos `net_id` y los descriptores GSO, sin simular la reconstrucción de descriptores que hacen los dispositivos reales. Las pruebas que dependen de metadatos entre dispositivos solo son válidas en el emulador.

El número de colas por extremo es exactamente `queue_cnt`, por lo que los casos de distribución multicolos solo representan Linux; los backends reales de macOS y Windows solo abren una cola.

### Plano de control

`MockTunCtl` mantiene en memoria el MTU, la dirección IPv6 virtual y la tabla de rutas, permitiendo una lectura en tiempo real para verificar el efecto del control dinámico. La semántica está alineada con los backends reales:

- Un prefijo por dirección, una ruta por prefijo de destino; la eliminación se aplica por identidad.
- Las direcciones link-local, multidifusión, loopback y no especificadas devuelven `NotSupported`.
- Eliminar una dirección borra la fuente preferida de las rutas ancladas.
- `add_route` solo sustituye la fila cuando el metric cambia, coherente con Linux y Windows; macOS conserva la fila anterior; para cambiar el metric se necesita una eliminación más una adición a través de `sync_route_li`.
- `del_route` elimina por prefijo de destino, coherente con macOS y Windows; Linux elimina por destino más metric y solo borra la fila del snapshot.
- Modificar el prefijo no borra la fuente preferida, coherente con macOS y Windows; Linux sí la borra.
- `norm_route` pliega el metric `0` a `1024` según Linux.

El emulador adopta la regla de plegado de metric de Linux para que una misma declaración sea comparable entre los tres backends; `del_addr` borra la fuente preferida de las rutas ancladas, coherente con Linux y macOS. Cuando se requiera la semántica estricta de eliminación de rutas de Linux, use el emulador de dispositivo de las pruebas mux.

Al abrirse, se valida la reserva de cabecera de 10 bytes de `vnet_hdr` y el límite de 256 colas, alineado con Linux. `set_mtu` rechaza valores inferiores al mínimo IPv6 o superiores al MTU del momento de la apertura: la ventana de recepción queda determinada al abrir y, al igual que en los dispositivos reales, solo se puede ampliar reabriendo.

## Uso

El siguiente flujo coincide con `examples/pair_echo.rs`: se añade una dirección a un extremo, se envía un paquete IPv6/UDP desde el otro y luego se recibe en el extremo opuesto y se lee de vuelta el plano de control.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Construye un paquete IPv6/UDP; el dispositivo simulado solo filtra y distribuye por la cabecera IPv6.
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

    // El extremo opuesto distribuye por hash de la 5-tupla IPv6; con una sola cola, el paquete cae necesariamente en esta.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Enviados {sent} paquetes, recibidos {got} paquetes, primer payload de {} bytes",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, dirección={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interfaz

### `MockTunPair::new`

Crea ambos extremos según la configuración. Devuelve error si la configuración es inválida, si la geometría de recepción no cabe en un bloque de memoria, si la reserva de cabecera de `vnet_hdr` es inferior a 10 bytes, o si el número de colas es 0 o supera 256; no deja objetos a medio construir.

### `MockSide`

Dos campos públicos por extremo: `ctl` es el plano de control y `queue_li` son las colas ordenadas por `queue_idx`.

### `MockTunQueue::rx_len`

Devuelve el número de paquetes en espera en esta cola. Las pruebas pueden confirmar que la cola no está vacía antes de que `recv_batch` se bloquee.

### `QUEUE_CAP`

Capacidad de una cola de recepción, fija en 64.

### `MockTunCtl`

Implementa `TunCtl` y ofrece `name`, `if_idx`, `mtu`, `set_mtu`, adición/eliminación y lectura de direcciones y rutas, así como `norm_route`. Las operaciones de adición y eliminación son idempotentes; `sync_addr_li` y `sync_route_li` convergen sin casos especiales.

## Dependencias

- [itun_trait](https://crates.io/crates/itun_trait): contratos de dispositivo, colas, plano de control y red virtual.
- [itun_pkt](https://crates.io/crates/itun_pkt): bloques de memoria, análisis IPv6 y filtrado de ruido.
- [hio](https://atomgit.com/net3/hio): primitiva de despertamiento de un solo hilo proporcionada por el trait `sync`.
