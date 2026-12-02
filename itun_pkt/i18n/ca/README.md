# itun_pkt

Motor de piscina de paquets, anàlisi d'encapçalaments, filtratge de soroll, sumes de verificació i motor GRO/GSO per a targetes de xarxa virtuals purament IPv6.

Els darrers de la plataforma l'utilitzen per gestionar la recepció i l'enviament de paquets, i les xarxes virtuals l'utilitzen per implementar l'encapsulament i la segmentació; ambdós costats comparteixen la mateixa geometria de búfers, evitant desplaçaments o posades a zero de la càrrega a les vies calentes.

Piscina de memòria mononucleu basada en [hio_buf](https://crates.io/crates/hio_buf), amb assignació per trams de blocs alineats per pàgines.

## Avaluació de rendiment

${ ./bench.md }

## Capacitats principals

### Búfers sense posada a zero

`PktPool` restringeix `hio_buf::BufPool` als quatre trams de mida necessaris per als paquets, completant la sol·licitud amb una única crida a `alloc_one`.

`PktBuf` registra el punt d'inici, la longitud i el interval inicialitzat `init_lo..init_hi` de la càrrega. Els blocs nous no es posen a zero; només quan la API ha d'exposar bytes no inicialitzats com a `&[u8]` es completen les fronteres corresponents, de manera que la via de recepció de paquets no genera cap tràfic de posada a zero.

Les reserves de capçalera i de cua són desplaçaments de punter: les edicions de `push_head` / `pull_head` i `push_tail` / `pull_tail` no desplacen la càrrega, i `spare_head_mut` i `spare_tail_mut` escriuen directament a la zona reservada abans del compromís.

Per defecte, la reserva de capçalera és de 128 bytes i la de cua de 32 bytes, amb un lot preassignat de 64 cèl·lules. `block_byte` retorna la mida del bloc de piscina en què cau la geometria indicada, `block_cap` retorna la capacitat de càrrega d'aquell bloc en restar-hi les reserves de capçalera i cua, `cfg_fits_block` comprova si la geometria de recepció cabe al bloc de piscina més gran (incloent-hi l'encapçalament IPv6 de mida fixa), i `max_block_byte` indica el límit màxim del bloc de piscina.

### Anàlisi i filtratge

`Ipv6View::parse` fa una comprovació de límits sobre l'encapçalament IPv6 de mida fixa i retalla la vista segons la longitud de càrrega declarada a l'encapçalament; retorna `None` si la versió no és 6 o si la longitud declarada excedeix el búfer.

`flow_hash` només fa hash dels camps que no canvien entre paquets individuals: etiqueta de flux, adreces d'origen/destinació, capçalera següent i ports TCP/UDP/SCTP immediatament després de l'encapçalament de mida fixa. La longitud de càrrega, la classe de trànsit i el nombre de salts no hi participen, de manera que paquets de diferents mides del mateix flux cauen a la mateixa cua.

La lectura de ports requereix que l'encapçalament de capa de transport sigui immediatament després de l'encapçalament de mida fixa; amb encapçalaments extendids, `src_port` i `dst_port` retornen `None`, sense fer recorregut d'encapçalaments.

`should_keep` només filtra per adreça de destinació, ja que és aquesta qui determina si el paquet va destinat a aquest host. `FilterCfg::strict` descarta tant `fe80::/10` com `ff00::/8`; els paquets no IPv6 sempre es descarten.

### Identitat de flux

`FlowKey` és la identitat de flux compartida entre GRO i mux. `FlowKey::new(src, dst)` construeix una clau que només conté el parell d'adreces a partir de dues adreces `u128`; `addr_hash` retorna el hash del parell d'adreces, que la memòria cau de fluxos del mux utilitza per triar el grup. Els camps són part de la implementació interna i no formen part de la interfície pública.

### Sumes de verificació

La implementació de la suma de verificació, conforme a la RFC 1071, suma en 8 canals paral·lels d'acumulació `u64` amb paraules de 32 bits en endianness nativa i després redueix a 16 bits, evitant cadenes de dependència llargues i facilitant la vectorització automàtica.

- `inet_csum` acumula un tros de bytes en la suma inicial proporcionada pel cridanter.
- `ipv6_pseudo_sum` acumula el capçal fals IPv6; `compute_partial_csum` retorna la suma parcial que un dispositiu d'ofload pot continuar directament.
- `fill_l4_csum` accepta paquets TCP/UDP amb encapçalament IPv6 de mida fixa, posa a zero el camp de suma de verificació in situ i hi escriu el valor complet; si l'encapçalament està truncat, els camps de longitud són contradictoris o el protocol no és compatible, retorna `false` sense modificar el paquet.
- Quan el resultat és 0, s'escriu `0xffff` per evitar que el remot interpreti el camp zero com a «sumes de verificació no activades».

### Agregació de recepció

`GroTable::coalesce` fusiona linealment, dins d'un lot, segments del mateix flux segons la 6-tupla (inclòs `NetId`), conserva l'ordre original dels paquets supervivents i retorna el nombre de segments fusionats.

Només es fusionen segments TCP ACK amb dades; la negociació, el tancament i els segments amb altres banderes no hi participen. Per defecte, UDP no es fusiona; `coalesce_with(batch, true)` l'activa, destinat a vies d'enviament on s'ha negociat l'ofload de segmentació UDP.

L'agregació respecta el límit de longitud de càrrega de 16 bits d'IPv6 i el límit del bloc de piscina: en superar-lo, l'agregació actual finalitza i els segments posteriors esdevé un capd'agregació nou. Cada agregació modificada només recalcula la suma de verificació de cap

`UDP_GSO_SEG_MAX` és el límit de segments que el nucli accepta en un únic superpaquet GSO UDP (en nuclis antics era 64); l'agregació del costat d'enviament no hauria de superar-lo.

### Segmentació d'enviament

`gso_split` parteix un superpaquet TCP/UDP segons `PktMeta::gso_size` i l'afegeix al lot de sortida; l'últim segment rep els bytes restants. Cada segment hereta `net_id` i `flow_hash` del paquet origen i esborra el descriptor GSO. `gso_split_with` permet especificar les reserves de capçalera i cua de cada segment, perquè la cua compleixi el seu compromís geomètric propi.

`GSO_SEG_MAX` limita el nombre de segments en una única expansió, evitant que un `gso_size` molt petit infla un paquet en desenes de milers d'assignacions. Un superpaquet de càrrega zero genera tot un paquet comú. La segmentació TCP incrementa el número de seqüència i només conserva `FIN`/`PSH` a l'últim segment; el primer segment conserva `CWR`.

En cas de fallida de la segmentació, els segments primers ja afegits al lot de sortida encara existeixen; el cridanter ha de fer revertir o descartar el lot, no pot posar en servei un producte a mig fer.

`wire_ready` reescriu tot el lot a la forma que un dispositiu sense ofload pot enviar directament: els superpaquets es substitueixen pels seus segments en l'ordre original, i les sumes de verificació pendents es completen in situ. Els paquets que no es poden reescriure s'eliminen del lot, en lloc de fer fallar tota la passada, ja que cada paquet restant ha de poder posar-se en servei tal qual. Si el lot no conté paquets d'ofload, només es fa una comprovació de descriptor i no es toca la dada.

### Eines de prova

El caràcter `test-util` ofereix constructors de paquets `udp6`, `udp6_flow` i `tcp6` amb sumes de verificació correctes, així com `echo_swap`, que intercanvia adreces i ports i recalcula la suma de verificació, compartits entre proves, exemples i suites de referència.

## Ús

El següent flux coincideix amb `examples/pkt_pool.rs`: s'assigna un paquet de la piscina, s'escriu la càrrega IPv6/UDP, s'analitza l'encapçalament i es completa la suma de verificació.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("No és un paquet IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // El camp de suma de verificació era zero; fill_l4_csum el completa in situ.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Fallida en el càlcul de la suma de verificació".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interfície

### `PktPool::alloc_one`

Es tria el tram de mida disponible més petit segons `headroom + tailroom + cap` i s'assigna un paquet buit. Si els tres valors són zero, s'hi produeix desbordament a l'addició o cap tram pot contenir-ho, es retorna `NoSpace`. El tram pot ser més gran que la sol·licitud; l'excés s'incorpora a la reserva de cua.

### `PktBuf::rx_buf_mut`

Retorna una finestra escripturable des de `head - prefix` fins al final del bloc; els bytes es mantenen en estat de «possiblement no inicialitzats». El darrer col·loca el punter de lectura del nucli directament a aquesta finestra, sense posar-ho primer a zero.

### `PktBuf::commit_rx`

Un cop retorna la crida de recepció, es compromet els `total` bytes realment escrits com a càrrega i es desplaça el punt d'inici `prefix` cap endavant. Això és un mètode `unsafe`: en retornar `true`, el nucli ha d'haver inicialitzat els primers `total` bytes d'aquesta finestra.

### `PktBuf::put_payload`

Afegeix un tros de bytes al final de la càrrega, escrivint directament a la zona objectiu sense posar-ho primer a zero. Si no hi ha espai prou, retorna `false` i el paquet es queda immudit.

### `PktBatch`

`new` preassigna un lot de cèl·lules; `with_capacity` personalitza la capacitat; `drain` i `drain_prefix` conserven el vector subjacent i esbuaden els elements; `retain` conserva in situ els paquets que compleixen la condició. El lot juga `TunBatch`, de manera que `alloc_one` pot assignar directament de la piscina a què pertany.

### `Ipv6View::parse`

Analitza l'encapçalament IPv6 de mida fixa i verifica la longitud de càrrega declarada. La vista retornada pren per préstec el prefix del paquet; les lectures i escriptures posteriors haurien d'acabar el préstec el més aviat possible.

### `Ipv6View::should_keep`

Decideix si conservar el paquet segons l'adreça de destinació. Equival a `should_keep(pkt, cfg)` independent, que és només la combinació d'anàlisi i decisió.

### `Ipv6View::flow_hash`

Retorna el hash del flux, utilitzat per triar cua i mantenir l'afinitat de flux. Els encapçalaments extendids no generen error; simplement la part de ports es tracta com a no llegible.

### `FlowKey`

Identitat de flux compartida entre GRO i mux. `FlowKey::new(src, dst)` construeix una clau que només conté el parell d'adreces a partir de dues adreces `u128`; `addr_hash` retorna el hash del parell d'adreces, utilitzat per la memòria cau de fluxos del mux per assignar compartiments. Els camps són part de la implementació interna i no formen part de la interfície pública.

### `fill_l4_csum`

Completa la suma de verificació de paquets TCP/UDP amb encapçalament IPv6 de mida fixa. Només accepta encapçalaments de capa de transport que aquest crate pot decodificar íntegrament; altres protocols o paquets malformats retornen `false`.

### `GroTable::coalesce`

Fa l'agregació in situ i retorna el nombre de fusionats. `coalesce_with(batch, udp)` controla si s'agreguen paquets UDP; les vies d'enviament on no s'ha negociat l'ofload de segmentació UDP haurien de passar `false`.

### `gso_split` / `gso_split_with`

Parteix el superpaquet segons el descriptor i l'afegeix al lot de sortida. Per defecte s'usen reserves de 128/32 bytes; si la cua compromet una altra geometria, cal usar `gso_split_with`.

### `GSO_SEG_MAX`

Límit de segments en una única expansió de `gso_split`, fixat en 2048.

### `wire_ready`

Reescriu tots els paquets del lot que porten GSO o sumes de verificació pendents com a paquets comuns que es poden posar en servei directament. Si no hi ha paquets d'ofload, el cost és només una comprovació de descriptor per paquet.

### Funcions auxiliars de suma de verificació

- `inet_csum(data, initial)`: acumula un tros de bytes, conforme a la RFC 1071, en la suma inicial de 64 bits del cridanter.
- `csum_fold(acc)`: redueix l'acumulador de 64 bits a una suma de 16 bits en complement a u.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: suma parcial del capçal fals IPv6.
- `compute_partial_csum(...)`: retorna la llavor de suma de verificació que un dispositiu d'ofload pot continuar directament.

### Constants de protocol

`IPV6_HDR_LEN` és 40; `PROTO_TCP`, `PROTO_UDP` i `PROTO_ICMPV6` són respectivament 6, 17 i 58, emprats en la construcció i l'anàlisi de paquets.

### Funcions auxiliars de geometria i filtratge

- `block_byte(headroom, tailroom, mtu)`: retorna el nombre de bytes del bloc de piscina en què cau aquesta geometria; si no hi cabe, retorna `None`.
- `block_cap(headroom, tailroom, mtu)`: retorna la capacitat de càrrega d'aquest bloc de piscina en restar-hi les reserves de capçalera i cua; si no hi cabe, retorna `None`.
- `cfg_fits_block(headroom, tailroom, mtu)`: comprova si la geometria de recepció cabe al bloc de piscina més gran, ja inclòs l'encapçalament IPv6 de mida fixa.
- `max_block_byte()`: límit màxim del bloc de piscina.
- `should_keep(pkt, cfg)`: analitza i decideix si un paquet ha de conservar-se; `FilterCfg::strict()` descarta adreces de destinació d'abast de enllaç i de difusió múltiple.

### Constructors de paquets per a proves

El caràcter `test-util` exporta `udp6`, `udp6_flow`, `tcp6` i `echo_swap`. Generen paquets amb sumes de verificació correctes, reutilitzables en proves, exemples i suites de referència, i no s'incorporen a la compilació d'alliberament.

## Dependències

- [itun_trait](https://crates.io/crates/itun_trait): contracte de paquets i lots, `PktMeta` i `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): piscina de blocs alineats per pàgines i trams de mida.
- [ihash](https://crates.io/crates/ihash): hash de flux.

## Detalls de l'avaluació de rendiment

${ ./bench/detail.md }
