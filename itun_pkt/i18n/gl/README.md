# itun_pkt

Pool de paquetes, análise de cabeceiras, filtrado de ruído, sumas de verificación e motor GRO/GSO para tarxetas de rede virtuais puramente IPv6.

O backend da plataforma úso para recibir e enviar paquetes; a rede virtual úo para implementar encapsulación e segmentación; ambos os lados comparten a mesma xeometría de búfer, evitando movementos ou limpeza a cero da carga no camiño crítico.

Poo de memoria mononúcleo baseado en [hio_buf](https://crates.io/crates/hio_buf), cunha asignación por rangos de bloques aliñados a páxina.

## Avaliación de rendemento

${ ./bench.md }

## Capacidades centrais

### Búferes sen limpeza a cero

`PktPool` reduza `hio_buf::BufPool` aos catro rangos de tamaño necesarios para os paquetes; un único `alloc_one` completa a solicitude.

`PktBuf` rexistra o punto de inicio da carga, a lonxitude e o intervalo inicializado `init_lo..init_hi`. Os novos bloques non se limpian a cero; só cando unha API debe expoer bytes non inicializados como `&[u8]` se completan os límites correspondentes, polo que o camiño de recepción non xera ningún tráfico de limpeza.

As reservas de cabeceira e de rabo son offsets de punteiro: as edicións de `push_head` / `pull_head` e `push_tail` / `pull_tail` non moven a carga; `spare_head_mut` e `spare_tail_mut` escriben directamente na zona reservada antes do compromiso.

Reserva de cabeceira predeterminada de 128 bytes, reserva de rabo de 32 bytes, un lote preasignado de 64 slots. `block_byte` devolve o tamaño do bloque do poo no que cae a xeometría dada; `block_cap` devolve a capacidade de carga dese mesmo bloque descontando as reservas de cabeceira e rabo; `cfg_fits_block` determina se a xeometría de recepción cabe no bloque máximo do poo (incluída a cabeceira de lonxitude fixa de IPv6); `max_block_byte` dá o límite do bloque do poo.

### Análise e filtrado

`Ipv6View::parse` fai unha comprobación de límites sobre a cabeceira IPv6 de lonxitude fixa e corta a vista segundo a lonxitude de carga declarada na cabeceira; se a versión non é 6 ou a lonxitude declarada excede o búfer, devolve `None`.

`flow_hash` só fai hash de campos que non cambian por paquete individual: etiqueta de fluxo, enderezos de orixe/destino, seguinte cabeceira, e portos TCP/UDP/SCTP inmediatamente despois da cabeceira de lonxitude fixa. A lonxitude da carga, a clase de tráfico e a contaxe de saltos non participan, polo que paquetes de distintos tamaños do mesmo fluxo caen na mesma cola.

A lectura de portos require que a cabeceira da capa de transporte sexa inmediatamente despois da cabeceira de lonxitude fixa; cunha cabeceira de extensión, `src_port` e `dst_port` devolven `None` sen percorrer cabeceiras.

`should_keep` filtra só polo enderezo de destino, porque o enderezo de destino determina se o paquete vai ao nodo local. `FilterCfg::strict` descarta tanto `fe80::/10` coma `ff00::/8`; os paquetes non IPv6 descárzanse sempre.

### Identidade de fluxo

`FlowKey` é a identidade de fluxo compartida entre GRO e mux. `FlowKey::new(src, dst)` constrúe unha clave que só contén o par de enderezos a partir de dous enderezos `u128`; `addr_hash` devolve o hash do par de enderezos, que a caché de fluxo de mux usa para seleccionar grupos. Os campos son parte da implementación interna e non entran na API pública.

### Sumas de verificación

A implementación da suma de verificación segue o RFC 1071, sumando palabras de 32 bits en orde nativa de extremos en 8 canais paralelos de acumulación `u64`, e despois colapsando a 16 bits, evitando cadeas de dependencia longas e facilitando a vectorización automática.

- `inet_csum` acumula unha secuencia de bytes nunha suma inicial proporcionada polo chamador.
- `ipv6_pseudo_sum` acumula o cabezale pseudo de IPv6; `compute_partial_csum` devolve unha suma parcial que o dispositivo de descarga pode continuar directamente.
- `fill_l4_csum` acepta paquetes TCP/UDP con IPv6 de lonxitude fixa, pon a cero in situ o campo da suma de verificación e escribe o valor completo; se a cabeceira está truncada, os campos de lonxitude son contradictorios ou o protocolo non é compatible, devolve `false` e non modifica o paquete.
- Cando o resultado do cálculo é 0, escríbese `0xffff` para evitar que a outra parte interprete o campo a cero como «suma de verificación desactivada».

### Agregación de recepción

`GroTable::coalesce` une linealmente segmentos do mesmo fluxo por sexteta (incluído `NetId`) dentro dun lote, preservando a orde orixinal dos paquetes superviventes, e devolve a cantidade unida.

Só se unen segmentos TCP ACK con datos; as fases de aperto de man, separación de enlace e segmentos con outras bandexas non participan. UDP non se une por defecto; `coalesce_with(batch, true)` actívao, para camiños de envío que xa teñan negociado a descarga de segmentación UDP.

A agregación respeta o límite de lonxitude de carga de 16 bits de IPv6 e o límite do bloque do poo: ao superalo, a agregación actual remata e os segmentos seguintes convértense nunha nova cabeceira de agregación. Cada agregación modificada recalcula a suma de verificación da capa de transporte unha soa vez ao final do lote; os paquetes non modificados manteñen a súa suma orixinal.

`UDP_GSO_SEG_MAX` é o límite de segmentos que o núcleo acepta nun superpaquete UDP GSO individual (nos núcleos antigos era 64); a agregación no lado do envío non debe superalo.

### Segmentación de envío

`gso_split` corta un superpaquete TCP/UDP segundo `PktMeta::gso_size` e engádoo ao lote de saída; o último segmento toma os bytes restantes; cada segmento herda `net_id` e `flow_hash` do paquete orixe e limpa o descriptor GSO. `gso_split_with` permite especificar as reservas de cabeceira e rabo de cada segmento, para que a cola cumpra a súa propia promesa de xeometría.

`GSO_SEG_MAX` limita o número de segmentos despregados nunha única operación, evitando que un `gso_size` moi pequeno faga crecer un paquete a decenas de miles de asignacións. Un superpaquete con carga cero xera aínda un paquete normal. Os segmentos TCP incrementan o número de secuencia e só manteñen `FIN`/`PSH` no último segmento; o primeiro segmento retén `CWR`.

Cando a segmentación falla, o segmento inicial que xa se engadiu ao lote de saída segue presente; o chamador debe reverter ou descartar ese lote, e non pode publicar un produto a medio facer.

`wire_ready` reescribe o lote completo á forma que un dispositivo sen descarga pode enviar directamente: os superpaquetes substitúense polos seus segmentos na orde orixinal, e as sumas de verificación pendentes completánsen in situ. Os paquetes que non se poden reescribir elimínanse do lote en vez de falir a ronda completa, porque cada paquete restante debe poder saír á rede tal cal. Cando non hai paquetes de descarga no lote, só se fai unha comprobación de descriptor, sen tocar os datos.

### Ferramentas de proba

A característica `test-util` proporciona construtores de paquetes `udp6`, `udp6_flow`, `tcp6` con sumas de verificación correctas, e `echo_swap` que intercambia enderezos e portos e recalcula a suma de verificación, compartidos entre probas, exemplos e suites de referencia.

## Uso

O seguinte fluxo coincide con `examples/pkt_pool.rs`: asínase un paquete do poo, escríbese unha carga IPv6/UDP, analízase a cabeceira e complétase a suma de verificación.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("non é un paquete IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // O campo da suma de verificación orixinalmente era cero; fill_l4_csum o completa in situ.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("fallou o cálculo da suma de verificación".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interface

### `PktPool::alloc_one`

Segundo `headroom + tailroom + cap`, selecciónase o rango de tamaño máis pequeno dispoñible e asígnase un paquete baleiro. Se os tres son cero, hai desbordoamento aditivo ou ningún rango cabe, devólvese `NoSpace`. O rango de tamaño pode ser maior que a solicitude; o excedente incorpórase á reserva de rabo.

### `PktBuf::rx_buf_mut`

Devolve unha fiestra escribible desde `head - prefix` ata o final do bloque; os bytes manteñen o estado de «posiblemente non inicializados». O backend coloca o punteiro de lectura do núcleo directamente nesta fiestra, sen limpala a cero primeiro.

### `PktBuf::commit_rx`

Tras o retorno da chamada de recepción, comprométanse como carga os `total` bytes realmente escritos e o punto de inicio avanza `prefix`. Este é un método `unsafe`: cando devolve `true`, o núcleo debe ter xa inicializado os primeiros `total` bytes desa ventá.

### `PktBuf::put_payload`

Engade unha secuencia de bytes ao final da carga, escribindo directamente na zona obxectivo sen limpala a cero primeiro. Se non hai espazo suficiente, devolve `false` e o paquete non se modifica.

### `PktBatch`

`new` preasigna un lote de slots; `with_capacity` define a capacidade a medida; `drain` e `drain_prefix` manteñen o vector subxacente e baleiran os elementos; `retain` mantén in situ os paquetes que cumpren a condición. O lote implementa tamén `TunBatch`, polo que `alloc_one` pode asignar directamente do seu poo de orixe.

### `Ipv6View::parse`

Analiza a cabeceira IPv6 de lonxitude fixa e verifica a lonxitude de carga declarada. A vista devolta presta o prefixo do paquete; as lecturas e escrituras subsecuentes deben rematar o prestado o antes posible.

### `Ipv6View::should_keep`

Determina se se retén segundo o enderezo de destino. Equivalente ao independente `should_keep(pkt, cfg)`, que é simplemente a combinación de análise e xuízo.

### `Ipv6View::flow_hash`

Devolve o hash do fluxo, usado para seleccionar a cola e manter a afección de fluxo. As cabeceiras de extensión non xeraran erro; só a parte dos portos trátase como non lida.

### `FlowKey`

Identidade de fluxo compartida entre GRO e mux. `FlowKey::new(src, dst)` constrúe unha clave que só contén o par de enderezos a partir de dous enderezos `u128`; `addr_hash` devolve o hash do par de enderezos, usado polo mux para repartir en cubos a súa caché de fluxo. Os campos son parte da implementación interna e non pertencen á API pública.

### `fill_l4_csum`

Completa a suma de verificación para paquetes TCP/UDP con IPv6 de lonxitude fixa. Só acepta cabeceiras de capa de transporte que este crate pode decodificar completamente; outros protocolos ou paquetes malformados devolven `false`.

### `GroTable::coalesce`

Agrega in situ e devolve a cantidade unida. `coalesce_with(batch, udp)` controla se se unen paquetes UDP; os camiños de envío sen descarga de segmentación UDP negociada deben pasar `false`.

### `gso_split` / `gso_split_with`

Corta o superpaquete segundo o descriptor e engádoo ao lote de saída. Por defecto úsanse reservas de 128/32 bytes; cando a cola prometou outra xeometría, úsase `gso_split_with`.

### `GSO_SEG_MAX`

Límite de segmentos despregados nunha única `gso_split`, fixado en 2048.

### `wire_ready`

Reescribe todos os paquetes do lote que teñan GSO ou sumas de verificación pendentes a paquetes normais listos para saír á rede. Sen paquetes de descarga, o sobrecusto é só unha comprobación de descriptor por paquete.

### Funcións auxiliares de sumas de verificación

- `inet_csum(data, initial)`: acumula unha secuencia de bytes segundo o RFC 1071 nunha suma inicial de 64 bits proporcionada polo chamador.
- `csum_fold(acc)`: colapsa o acumulador de 64 bits nunha suma de complemento a 16 bits.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: suma parcial do cabezale pseudo de IPv6.
- `compute_partial_csum(...)`: devolve unha semente de suma de verificación que o dispositivo de descarga pode continuar directamente.

### Constantes de protocolo

`IPV6_HDR_LEN` é 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` son 6, 17, 58 respectivamente, para uso na construción e análise de paquetes.

### Funcións auxiliares de xeometría e filtrado

- `block_byte(headroom, tailroom, mtu)`: devolve o número de bytes do bloque do poo no que cae a xeometría; se non cabe, devolve `None`.
- `block_cap(headroom, tailroom, mtu)`: devolve a capacidade de carga dese bloque do poo descontando as reservas de cabeceira e rabo; se non cabe, devolve `None`.
- `cfg_fits_block(headroom, tailroom, mtu)`: determina se a xeometría de recepción cabe no bloque máximo do poo, xa coa cabeceira de lonxitude fixa de IPv6 contada.
- `max_block_byte()`: límite superior do bloque do poo.
- `should_keep(pkt, cfg)`: analiza e determina se se debe retener un paquete; `FilterCfg::strict()` descarta enderezos de destino de enlace local e multicast.

### Construtores de paquetes de proba

A característica `test-util` exporta `udp6`, `udp6_flow`, `tcp6` e `echo_swap`. Xeran paquetes con sumas de verificación correctas para reutilización en probas, exemplos e suites de referencia, sen entrar na compilación de publicación.

## Dependencias

- [itun_trait](https://crates.io/crates/itun_trait): contratos de paquetes e lotes, `PktMeta` e `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): poo de bloques aliñados a páxina e rangos de tamaño.
- [ihash](https://crates.io/crates/ihash): hash de fluxo.

## Detalle da avaliación de rendemento

${ ./bench/detail.md }
