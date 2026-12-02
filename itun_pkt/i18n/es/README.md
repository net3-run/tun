# itun_pkt

Motor de pool de paquetes, análisis de cabeceras, filtrado de ruido, sumas de verificación y GRO/GSO para tarjetas virtuales exclusivamente IPv6.

El backend de plataforma lo usa para transmitir y recibir paquetes, y la red virtual lo emplea para implementar encapsulación y segmentación; ambos comparten la misma geometría de buffers, evitando mover o inicializar a cero la carga en el camino crítico.

Pool de memoria de núcleo único basado en [hio_buf](https://crates.io/crates/hio_buf), con asignación por tramos de bloques alineados a página.

## Evaluación de rendimiento

${ ./bench.md }

## Capacidades esenciales

### Buffer sin inicialización a cero

`PktPool` reduce `hio_buf::BufPool` a los cuatro tamaños necesarios para los paquetes y completa la asignación en una sola llamada a `alloc_one`.

`PktBuf` registra el inicio de la carga, la longitud y el intervalo inicializado `init_lo..init_hi`. Los bloques nuevos no se inicializan a cero; solo cuando la API debe exponer bytes no inicializados como `&[u8]` se rellenan las correspondientes fronteras, por lo que la ruta de recepción puede evitar por completo el tráfico de inicialización a cero.

La reserva de cabecera y cola son desplazamientos de puntero: las ediciones de `push_head` / `pull_head` y `push_tail` / `pull_tail` no mueven la carga; `spare_head_mut` y `spare_tail_mut` escriben directamente en las zonas de reserva antes de confirmar.

Por defecto, la reserva de cabecera es de 128 bytes y la de cola de 32 bytes, con una asignación anticipada de 64 ranuras por lote. `block_byte` devuelve el tamaño del bloque del pool en el que encaja la geometría dada; `block_cap` devuelve la capacidad de carga de ese mismo bloque tras restar las reservas de cabecera y cola; `cfg_fits_block` determina si la geometría de recepción cabe en el bloque del pool más grande (incluyendo la cabecera IPv6 fija); `max_block_byte` indica el límite del bloque del pool.

### Análisis y filtrado

`Ipv6View::parse` realiza una comprobación de límites sobre la cabecera IPv6 de longitud fija y recorta la vista según la longitud de carga declarada en la cabecera; devuelve `None` si la versión no es 6 o si la longitud declarada excede el buffer.

`flow_hash` solo hashea los campos que no cambian entre paquetes individuales: etiqueta de flujo, direcciones de origen/destino, siguiente cabecera y puertos TCP/UDP/SCTP adyacentes a la cabecera fija. La longitud de carga, la clase de tráfico y el TTL no participan, por lo que los paquetes de distintos tamaños de un mismo flujo caen en la misma cola.

La lectura de puertos requiere que la cabecera de capa de transporte esté inmediatamente después de la cabecera fija; si hay cabeceras de extensión, `src_port` y `dst_port` devuelven `None` sin recorrer cabeceras.

`should_keep` filtra únicamente por dirección de destino, ya que es la que determina si el paquete va dirigido a este host. `FilterCfg::strict` descarta tanto `fe80::/10` como `ff00::/8`; los paquetes que no son IPv6 se descartan siempre.

### Identidad de flujo

`FlowKey` es la identidad de flujo compartida entre GRO y mux. `FlowKey::new(src, dst)` construye una clave que solo contiene el par de direcciones a partir de dos `u128`; `addr_hash` devuelve el hash del par de direcciones, que la caché de flujos de mux usa para seleccionar grupos. Los campos pertenecen a la implementación interna y no forman parte de la interfaz pública.

### Sumas de verificación

La implementación de la suma de verificación sigue RFC 1071 y suma palabras de 32 bits en orden nativo sobre 8 canales paralelos de acumulación `u64`, luego pliega el resultado a 16 bits, evitando cadenas de dependencia largas y facilitando la vectorización automática.

- `inet_csum` acumula un tramo de bytes en la suma inicial proporcionada por el llamador.
- `ipv6_pseudo_sum` acumula el prefijo pseudo de IPv6; `compute_partial_csum` devuelve la suma parcial que el dispositivo de offload puede continuar directamente.
- `fill_l4_csum` acepta paquetes TCP/UDP con cabecera IPv6 fija: pone a cero el campo de suma de verificación in situ y escribe el valor completo. Devuelve `false` sin modificar el paquete si la cabecera está truncada, los campos de longitud son contradictorios o el protocolo no está soportado.
- Si el resultado del cálculo es 0, se escribe `0xffff` para evitar que el extremo opuesto interprete el campo cero como «suma de verificación no activada».

### Agregación de recepción

`GroTable::coalesce` combina linealmente segmentos del mismo flujo dentro de un lote según la sexteta (incluyendo `NetId`), preservando el orden original de los paquetes supervivientes y devolviendo la cantidad combinada.

Solo se combinan segmentos TCP ACK con datos; los segmentos de handshake, de descolgado y con otras banderas no participan. UDP no se combina por defecto; `coalesce_with(batch, true)` lo activa para la ruta de envío con offload de segmentación UDP negociado.

La agregación respeta el límite de longitud de carga de 16 bits de IPv6 y el límite del bloque del pool: al excederlos, la agregación actual termina y los segmentos siguientes inician una nueva cabecera de agregación. Cada agregación modificada recalcula la suma de verificación de capa de transporte solo una vez al final del lote; los paquetes no modificados conservan su suma original.

`UDP_GSO_SEG_MAX` es el límite de segmentos que el kernel acepta en un solo superpaquete UDP GSO (64 en kernels antiguos); la agregación del lado de envío no debe superarlo.

### Segmentación de envío

`gso_split` divide un superpaquete TCP/UDP según `PktMeta::gso_size` y lo añade al lote de salida; el último segmento toma los bytes restantes. Cada segmento hereda `net_id` y `flow_hash` del paquete origen y limpia el descriptor GSO. `gso_split_with` permite especificar las reservas de cabecera y cola por segmento, para que la cola cumpla sus compromisos geométricos.

`GSO_SEG_MAX` limita el número de segmentos expandidos en una sola operación, evitando que un `gso_size` muy pequeño multiplique un paquete en decenas de miles de asignaciones. Un superpaquete con carga cero genera igualmente un paquete normal. La segmentación TCP incrementa el número de secuencia y conserva `FIN`/`PSH` solo en el último segmento; el primero conserva `CWR`.

Si la segmentación falla, los segmentos primos ya añadidos al lote de salida siguen presentes; el llamador debe deshacer o descartar ese lote, no puede poner en producción un producto incompleto.

`wire_ready` reescribe el lote completo a una forma directamente enviable sin dispositivo de offload: los superpaquetes se sustituyen por segmentos en su orden original y las sumas de verificación pendientes se completan in situ. Los paquetes que no pueden reescribirse se eliminan del lote en lugar de hacer fallar toda la pasada, porque cada paquete restante debe poder enviarse tal cual. Si el lote no contiene paquetes de offload, solo se realiza una comprobación de descriptor y no se tocan los datos.

### Utilidades de prueba

La feature `test-util` proporciona constructores de paquetes `udp6`, `udp6_flow` y `tcp6` con sumas de verificación correctas, así como `echo_swap`, que intercambia direcciones y puertos y recalcula la suma de verificación, para compartir entre pruebas, ejemplos y suites de referencia.

## Uso

El siguiente flujo coincide con `examples/pkt_pool.rs`: se asigna un paquete del pool, se escribe la carga IPv6/UDP, se analiza la cabecera y se completa la suma de verificación.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("no es un paquete IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // El campo de suma de verificación está inicialmente a cero; fill_l4_csum lo completa in situ.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("fallo en el cálculo de la suma de verificación".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interfaz

### `PktPool::alloc_one`

Selecciona el menor tramo de tamaño disponible según `headroom + tailroom + cap` y asigna un paquete vacío. Devuelve `NoSpace` si los tres son cero, si la suma desborda o si ningún tramo puede contenerlo. El tramo de tamaño puede ser mayor que lo solicitado; el excedente se absorbe en la reserva de cola.

### `PktBuf::rx_buf_mut`

Devuelve una ventana escribible desde `head - prefix` hasta el final del bloque; los bytes permanecen en estado «posiblemente no inicializado». El backend coloca el puntero de lectura del kernel directamente en esta ventana sin inicializar a cero primero.

### `PktBuf::commit_rx`

Tras el retorno de la llamada de recepción, se comprometen los `total` bytes efectivamente escritos como carga y el punto de inicio se avanza `prefix`. Es un método `unsafe`: al devolver `true`, el kernel debe haber inicializado los primeros `total` bytes de esa ventana.

### `PktBuf::put_payload`

Añade un tramo de bytes al final de la carga escribiendo directamente en la zona objetivo sin inicializar a cero previamente. Devuelve `false` si no hay espacio suficiente y el paquete queda intacto.

### `PktBatch`

`new` preasigna un lote de ranuras; `with_capacity` permite capacidad personalizada; `drain` y `drain_prefix` conservan el vector subyacente y vacían los elementos; `retain` mantiene in situ los paquetes que cumplen la condición. El lote implementa también `TunBatch`, por lo que `alloc_one` puede asignar directamente desde su pool de origen.

### `Ipv6View::parse`

Analiza la cabecera IPv6 de longitud fija y verifica la longitud de carga declarada. La vista devuelta presta el prefijo del paquete; las lecturas y escrituras posteriores deberían finalizar el préstamo lo antes posible.

### `Ipv6View::should_keep`

Determina si conservar el paquete según la dirección de destino. Es equivalente al `should_keep(pkt, cfg)` independiente, que es simplemente la combinación de análisis y decisión.

### `Ipv6View::flow_hash`

Devuelve el hash de flujo, usado para seleccionar cola y mantener afinidad de flujo. Las cabeceras de extensión no provocan error; solo se trata la parte de puertos como no legible.

### `FlowKey`

Identidad de flujo compartida entre GRO y mux. `FlowKey::new(src, dst)` construye una clave que solo contiene el par de direcciones a partir de dos `u128`; `addr_hash` devuelve el hash del par de direcciones para el encestado de la caché de flujos de mux. Los campos son de implementación interna y no pertenecen a la interfaz pública.

### `fill_l4_csum`

Completa la suma de verificación para paquetes TCP/UDP con cabecera IPv6 fija. Solo acepta cabeceras de capa de transporte que este crate puede decodificar completamente; otros protocolos o paquetes malformados devuelven `false`.

### `GroTable::coalesce`

Agrega in situ y devuelve la cantidad combinada. `coalesce_with(batch, udp)` controla si se combinan paquetes UDP; las rutas de envío sin offload de segmentación UDP negociado deben pasar `false`.

### `gso_split` / `gso_split_with`

Divide el superpaquete según el descriptor y lo añade al lote de salida. Por defecto usa reservas de 128/32 bytes; si la cola compromete otra geometría, usar `gso_split_with`.

### `GSO_SEG_MAX`

Límite de segmentos expandidos en una sola `gso_split`, fijo en 2048.

### `wire_ready`

Reescribe todos los paquetes del lote con GSO o con suma de verificación pendiente a paquetes normales directamente publicables. Sin paquetes de offload, el coste es solo una comprobación de descriptor por paquete.

### Funciones auxiliares de suma de verificación

- `inet_csum(data, initial)`: acumula un tramo de bytes en la suma inicial de 64 bits del llamador según RFC 1071.
- `csum_fold(acc)`: pliega el acumulador de 64 bits a una suma de 16 bits en complemento a uno.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: suma parcial del prefijo pseudo de IPv6.
- `compute_partial_csum(...)`: devuelve la semilla de suma de verificación que el dispositivo de offload puede continuar directamente.

### Constantes de protocolo

`IPV6_HDR_LEN` es 40; `PROTO_TCP`, `PROTO_UDP` y `PROTO_ICMPV6` son 6, 17 y 58 respectivamente, para la construcción de paquetes y el análisis.

### Funciones auxiliares de geometría y filtrado

- `block_byte(headroom, tailroom, mtu)`: devuelve el número de bytes del bloque del pool al que encaja la geometría; devuelve `None` si no cabe.
- `block_cap(headroom, tailroom, mtu)`: devuelve la capacidad de carga del bloque del pool tras restar las reservas de cabecera y cola; devuelve `None` si no cabe.
- `cfg_fits_block(headroom, tailroom, mtu)`: determina si la geometría de recepción cabe en el bloque del pool más grande, considerando la cabecera IPv6 fija.
- `max_block_byte()`: límite del bloque del pool.
- `should_keep(pkt, cfg)`: analiza y decide si un paquete debe conservarse; `FilterCfg::strict()` descarta direcciones de destino enlazadas al enlace y de multidifusión.

### Constructores de paquetes de prueba

La feature `test-util` exporta `udp6`, `udp6_flow`, `tcp6` y `echo_swap`. Generan paquetes con sumas de verificación correctas para reutilizar en pruebas, ejemplos y suites de referencia; no entran en el build de publicación.

## Dependencias

- [itun_trait](https://crates.io/crates/itun_trait): contrato de paquetes y lotes, `PktMeta` y `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): pool de bloques alineados a página y tramos de tamaño.
- [ihash](https://crates.io/crates/ihash): hash de flujo.

## Detalles de la evaluación de rendimiento

${ ./bench/detail.md }
