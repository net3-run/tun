# itun_mux

Habilita que múltiples redes virtuales independientes reutilicen el mismo dispositivo TUN.

El plano de control primero demuestra que los prefijos de direcciones y rutas de cada red no se solapan, y luego comprime cada cambio en el delta mínimo; el plano de datos conmuta por coincidencia de prefijo más largo sobre la dirección de destino y usa una caché de flujos acotada para fijar los flujos verificados en su red correspondiente.

Apto para escenarios en los que varias redes de superposición se ejecutan en el mismo host y se desea que todo el tráfico comparta una única NIC virtual y un conjunto de bucles de I/O atados a núcleos.

## Evaluación de rendimiento

${ ./bench.md }

## Capacidades principales

### Declaraciones mutuas excluyentes

`MuxClaim` describe las direcciones locales, rutas y MTU que una red pretende ocupar. Ambas listas se tratan como conjuntos: se ordenan, se deduplican y luego se comparan; el orden que aporte el llamador no influye en el delta.

Dentro de la misma declaración, de una misma dirección solo se conserva el prefijo más amplio y de un mismo prefijo de destino solo se conserva la métrica más baja; esto coincide con las entradas que el kernel retiene al final.

`ClaimTable::upsert` realiza todas las validaciones y luego las aplica de una sola vez:

- Las direcciones deben ser declarables; las direcciones de enlace local, multicast, loopback y no especificadas devuelven `NotSupported`.
- La fuente preferida de una ruta debe pertenecer a las direcciones de esta red; de lo contrario se devuelve `Conflict`. El kernel desvincula la fuente preferida de una ruta cuando la dirección desaparece; si otra red elimina dicha dirección, esta declaración queda permanentemente por delante del dispositivo y no hay ningún delta posterior que pueda repararlo.
- La nueva declaración no debe solaparse con las direcciones ni los prefijos de ruta de las demás redes; de lo contrario se devuelve `Conflict`. Una declaración rechazada no se aplica a medias.

Un cambio de prefijo de dirección reescribe también las rutas que la fijan, de modo que la fuente preferida se restaure cuando la dirección se reinstale; cuando una dirección se elimina de forma permanente, las rutas de esa red que la fijan limpian la fuente preferida.

### Delta mínimo y reparación de fallos

`MuxDelta` solo transporta las entradas que realmente cambiaron: alta/baja de direcciones, alta/baja de rutas, un nuevo MTU mínimo o el indicador de que «la última red que declaraba MTU ha salido».

`ClaimTable::sync_ctl` reproduce el delta sobre el descriptor de dispositivo síncrono; el tercer argumento es el MTU con el que se abrió el dispositivo: se emplea para restaurarlo cuando la última red que declaraba MTU se retira.

- Antes de reproducir, se verifica que el delta aún corresponda a la tabla actual, incluido el MTU compartido. Si entre tanto una nueva declaración ha generado otro delta, el anterior devuelve `Superseded` y no revierte el dispositivo a un estado obsoleto.
- Las direcciones y rutas se aplican primero y el MTU se envía al final; si el dispositivo rechaza un MTU, no bloquea en cascada las direcciones y rutas del mismo delta.
- Las eliminaciones van antes que las altas, para que una dirección no aparezca brevemente dos veces; las entradas ya presentes en el dispositivo se omiten, de modo que reproducir el mismo delta es idempotente.
- Eliminar una dirección limpia la fuente preferida de las rutas que la fijan, por lo que la instantánea de rutas se lee después de la fase de direcciones para que las altas subsiguientes puedan reescribir esa fila.

Cualquier paso fallido marca la tabla como pendiente de reparación. El próximo cambio de declaración reenvía todas las entradas actuales y completa las eliminaciones que el delta fallido no acabó; de lo contrario, las direcciones o rutas de una red ya desvinculada permanecerían en el dispositivo de forma permanente.

`ClaimTable::submit` envía el delta a través de un `CtlSink` asíncrono, reutilizando el mismo mecanismo de verificación de vigencia y registro de fallos. `MuxDelta::submit` es una entrada de envío sin tabla: no puede comparar la instantánea del dispositivo ni verificar que el delta sea aún el vigente; solo es apta para contextos donde no se dispone de `ClaimTable`.

### Conmutación sin bloqueos

`MuxRouter` organiza cubos de hash por longitud de prefijo y consulta de la más larga a la más corta; si la dirección de origen de un flujo no está dentro del prefijo de destino, además debe pertenecer a la red que resultó del match.

Ninguna de las rutas de envío/recepción adquiere locks, no toca variables atómicas, no realiza asignaciones en el montón por paquete ni pasa por un lote intermedio de buffering:

- `dispatch_rx` selecciona la red por dirección de destino, verifica la pertenencia de la dirección de origen, escribe en `PktMeta::net_id` y entrega al callback en el orden original.
- `collect_tx` solo verifica que la dirección de destino pertenezca a la red emisora. Las redes virtuales son código del mismo proceso que posee el descriptor del dispositivo; el falsificado de dirección de origen no es un límite que esta capa pueda imponer; verificar solo el destino también permite que una red use legítimamente direcciones de origen de enlace local.

`FlowCache` usa el par de direcciones de `itun_pkt::FlowKey` como clave, selecciona el grupo con `addr_hash`, emplea asociatividad de 4 vías con un límite fijo de `FLOW_CACHE_LIMIT` (4096 entradas); las entradas caducan tras `FLOW_TTL_SEC` (180 s) sin uso. El tipo lo define `itun_pkt`; `itun_mux` ya no exporta un tipo de nombre idéntico. La limpieza total de la tabla se realiza en tiempo constante mediante un número de generación, sin tocar el montón.

Una actualización en caliente que no modifica la lista de prefijos (p. ej., solo ajusta el MTU) conserva la caché de flujos; cualquier cambio de prefijos vacía la caché, porque la red almacenada puede haber perdido ya la dirección de destino que la fijaba.

### Fachada

`Mux` mantiene simultáneamente `ClaimTable` y `MuxRouter`. Un cambio de declaración actualiza a la vez la tabla de control, los prefijos de enrutado y el delta, evitando actualizar solo la tabla y olvidar la ruta, lo cual haría que el tráfico siguiera dirigido a una red ya desvinculada.

Ambos objetos también se pueden usar de forma independiente: cuando se necesita impulsar el plano de control y el de datos desde distintos núcleos, basta con componer `ClaimTable` y `MuxRouter` directamente.

## Uso

El flujo siguiente es coherente con `examples/claim_router.rs`: se declaran dos prefijos sin solapamiento, se verifica que una declaración en conflicto sea rechazada y luego los paquetes se entregan a la red correspondiente según el prefijo de destino.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Construye un paquete IPv6/UDP; la conmutación solo lee las direcciones, no verifica el checksum de capa de transporte.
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
    "net_a +{} direcciones +{} rutas; net_b +{} direcciones +{} rutas; MTU efectivo={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Una dirección o ruta solo puede pertenecer a una red; una declaración solapada es rechazada antes de su aplicación.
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
    println!("Ruta hacia {net:?}, carga de {} bytes", pkt.payload().len());
  });
  Ok(())
}
```

Al aplicar el delta al dispositivo, se usa el descriptor síncrono:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // El tercer argumento es el MTU con el que se abrió el dispositivo; se usa para restaurarlo cuando la última declaración de MTU se retira.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interfaz

### `ClaimTable::upsert`

Sustituye la declaración completa de una red y devuelve el delta mínimo. Si la validación falla, ni la tabla ni el dispositivo se modifican.

### `ClaimTable::add_addr` / `del_addr`

Añade o elimina una dirección en la declaración existente y devuelve el delta. Si la dirección ya está declarada o ya no existe, devuelve un delta vacío sin generar llamadas al sistema.

### `ClaimTable::add_route` / `del_route`

Añade o elimina una ruta en la declaración existente y devuelve el delta. La ruta se normaliza primero según las direcciones de la red antes de participar en la comparación.

### `ClaimTable::remove`

Desvincula una red y devuelve todas las direcciones y rutas que libera.

### `ClaimTable::claim` / `effective_mtu`

Lee la declaración actual de una red, así como el MTU mínimo declarado por todas las redes montadas.

### `ClaimTable::sync_ctl`

Reproduce el delta sobre `TunCtl`. Primero se comprueba la vigencia; en caso de fallo se registra el estado pendiente de reparación; el MTU se envía al final.

### `ClaimTable::submit`

Envía el delta de forma asíncrona a través de `CtlSink`, con la misma verificación de vigencia y registro de fallos que `sync_ctl`.

### `MuxDelta::is_empty`

Determina si el delta no contiene ninguna operación sobre el dispositivo.

### `MuxDelta::submit`

Envía el delta directamente sin `ClaimTable`: primero eliminaciones, luego altas y por último MTU. No es posible verificar la vigencia; un envío repetido converge solo gracias a la idempotencia de las operaciones del dispositivo.

### `MuxRouter::upsert`

Instala o sustituye los prefijos de destino de una red. La lista de prefijos se normaliza antes de compararse; solo un cambio en la lista reconstruye los cubos y vacía la caché de flujos.

### `MuxRouter::remove`

Desvincula la red y vacía los flujos fijados.

### `MuxRouter::dispatch_rx`

Coincide el prefijo más largo de la dirección de destino, verifica la pertenencia de la dirección de origen, escribe `net_id` y entrega al callback. Los paquetes sin coincidencia o cuya dirección de origen no pertenezca a esa red se descartan.

### `MuxRouter::collect_tx`

Fusiona en el lote de salida de la NIC los paquetes cuya dirección de destino pertenezca a `net`, escribiendo `net_id`; los demás paquetes se descartan.

### `MuxRouter::flow_len`

Devuelve el número actual de flujos fijados, útil para observar la inestabilidad de la caché.

### `FlowCache::get` / `insert`

Interfaz pública de consulta y escritura de la caché; el tipo de clave proviene de `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Clave con solo el par de direcciones; los demás campos son implementación interna de itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` no actualiza la marca de tiempo; `insert` sobreescribe una entrada caducada o la más antigua cuando el grupo está lleno.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` actualiza a la vez la tabla de declaraciones y los prefijos de enrutado; si se rechaza, ninguna de las dos partes se modifica.

## Dependencias

- [itun_trait](https://crates.io/crates/itun_trait): direcciones, rutas, `TunCtl`, `CtlSink` y `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): análisis IPv6, lotes de paquetes y la clave de caché de flujos `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash de la tabla de prefijos y de la caché de flujos.
- [coarsetime](https://crates.io/crates/coarsetime): reloj de granularidad gruesa para la caché de flujos.

## Detalle de la evaluación de rendimiento

${ ./bench/detail.md }
