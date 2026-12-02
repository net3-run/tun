# itun_pkt

Pakpoŝo, kap-parsado, brua filtrado, kontrolsumo kaj GRO/GSO-motoro por puraj IPv6-virtualaj retadaptiloj.

Platformaj malantaŭoj uzas ĝin por tranporti send- kaj ricevpaketojn; virtualaj retoj uzas ĝin por enkapsuligo kaj segmentado; ambaŭ flankoj komuntas la saman bufergeometrian, evitante movadon aŭ nuligon de ŝarĝo sur varmvojoj.

Ununuklea memuaro bazita je [hio_buf](https://crates.io/crates/hio_buf), disdonata en gradoj laŭ paĝalignigitaj blokoj.

## Presto-taksado

${ ./bench.md }

## Nukleaj kapabloj

### Buferoj sen nuligo

`PktPool` reduktas `hio_buf::BufPool` al kvar grandaj klasoj bezonataj por paketoj; unu `alloc_one` plenumas la disdonpeton.

`PktBuf` registras la ŝarĝan komencecon, longon kaj la enicialitan intervalon `init_lo..init_hi`. Novaj blokoj ne estas nuligitaj; nur kiam API devas eksponi neenicialitajn bajtojn kiel `&[u8]` estas la korespondaj limoj kompletigitaj, do la ricevvojo povas tute eviti nuligan trafikon.

Kap- kaj vualzonoj ambaŭ estas montrilaj deplasoj: redaktadoj per `push_head` / `pull_head`, `push_tail` / `pull_tail` ne translokas la ŝarĝon; `spare_head_mut` kaj `spare_tail_mut` skribas rekte en la rezervitajn zonon antaŭ komito.

Defaŭte la kaporzono estas 128 bajtoj, la vualzono 32 bajtoj; unu batch antaŭdisdonas 64 ujojn. `block_byte` revenigas la puŝblokan grandon en kiun la donita geometrio falas, `block_cap` revenigas la ŝarĝkapacitaton de tiu bloko post detrakto de kap- kaj vualzonoj, `cfg_fits_block` juĝas ĉu la ricevgeometrio eniras en la plej grandan puŝblokon (inkluzive de la fiksa IPv6-kapo), `max_block_byte` donas la puŝblokan maksimumon.

### Parsado kaj filtrado

`Ipv6View::parse` faras unuan liman kontrolon de la fiksa IPv6-kapo kaj eltrenas la vidon laŭ la ŝarĝlongo deklara en la kapo; se la versio ne estas 6 aŭ la deklara longo superas la bufron, revenas `None`.

`flow_hash` hasigas nur kampojn neŝanĝitajn per unuopa paketo: fluonometkon, font- kaj celadreson, sekvan kapon, kaj TCP/UDP/SCTP-pordojn tuje post la fiksa kapo. Ŝarĝlongo, trafikklaso kaj saltolimo ne partoprenas, do paketoj de diversaj grandecoj en la sama fluo falas en la saman vicon.

Pordo-legado postulas ke la transporta kapo tuje sekvas la fiks-ŝarĝitan kapon; kun etendaj kapoj, `src_port` kaj `dst_port` revenas `None`, sen kap-traversado.

`should_keep` filtru nur laŭ celo-adreso, ĉar la celo-adreso decidas ĉu la paketo sendiĝas al ĉi tiu gastigilo. `FilterCfg::strict` forĵetas ambaŭ `fe80::/10` kaj `ff00::/8`; ne-IPv6 paketoj ĉiam forĵetote.

### Flu-identeco

`FlowKey` estas la flu-identeco komumata inter GRO kaj mux. `FlowKey::new(src, dst)` konstruas ŝlosilon enhavanta nur la adresan paron el du `u128`-adresoj; `addr_hash` revenigas la adresparan hashon, kiun la mux-flua kajo uzas por elekti la grupon. La kampoj apartenas al la interna realigo kaj ne eniras la publikan interfaco.

### Kontrolsumo

La kontrolsuma realigo sumas 32-bitajn vortojn en natura ĝusteco sur 8 paralaj `u64`-akumulaj kanaloj laŭ RFC 1071, poste falde ilin al 16 bitoj, evitante longajn dependecajn ĉenojn kaj faciligante aŭtomatan vektorigon.

- `inet_csum` akumuligas bajtojn en la komencan sumon donitan de la vokanto.
- `ipv6_pseudo_sum` akumuligas la IPv6 pseŭdokapon; `compute_partial_csum` revenigas partan sumon, kiun ofŝarĝaj aparatoj povas rekte daŭralkuli.
- `fill_l4_csum` akceptas TCP/UDP-paketojn kun fiksa IPv6, nuligas la kontrolsuman kampon in situ kaj skribas la plenan valoron; revenas `false` kaj ne tuŝas la paketon se la kapo estas trankonita, la longaj kampoj mem-kontradikas, aŭ la protokolo ne subtenate.
- Kiam la kalkula rezulto estas 0, skribi `0xffff`, por eviti ke la interaga flanko interpretu nulan kampon kiel "kontrolsumo ne aktivigita".

### Riveva agregado

`GroTable::coalesce` ene de unu batch lineare kunfandas samfluajn segmentojn laŭ la ses-tuplo (inkluzive `NetId`), konservas la originalan ordon de la survivantaj paketoj, kaj revenigas la kunfanditan kvanton.

Nur TCP-ACK segmentoj portantaj ŝarĝon estas kunfanditaj; kaptitaj, malkonektitaj kaj segmentoj kun aliaj flagoj ne partoprenas. UDP ne estas kunfandata per defaŭlto; `coalesce_with(batch, true)` aktivigas ĝin, por sendvojoj kiuj jam negosis UDP-segmentan ofŝarĝon.

La agregado observas la IPv6 16-bitan ŝarĝlongan limon kaj la puŝblokan limon: se la limo superatas, la aktuala agregado finiĝas kaj posteaj segmentoj iĝas novaj agregadaj kapoj. Ĉiu modifita agregado rekalkulas la transportan kontrolsumon nur foje je la batch-fino; nemodifitaj paketoj retenas la originalan kontrolsumon.

`UDP_GSO_SEG_MAX` estas la segmenta limo kiun la kerno akceptas en unuopa UDP GSO super-paketo (en malnovaj kernoj: 64); sendflanka agregado ne devas superi ĝin.

### Senda segmentado

`gso_split` disdividas TCP/UDP super-paketon laŭ `PktMeta::gso_size` kaj aldonas ĝin al la elfa batch; la lasta segmento prenas la restantajn bajtojn; ĉiu segmento heredas la `net_id`-n kaj `flow_hash`-on de la fontpaketo, kaj forigas la GSO-deskriptoron. `gso_split_with` permesas specifi kap- kaj vualzonojn por ĉiu segmento, por ke la vico plenumu sian propre geometrian promeson.

`GSO_SEG_MAX` limas la segmentan kvanton per unuopa elvolvo, evitante ke tre malgranda `gso_size` enflosu unu paketon al dekoj da miloj da disdonoj. Nul-ŝarĝa super-paketo produktas unu normalan paketon. TCP-segmentoj pliigas la sekvencan numeron, kaj nur la lasta segmento konservas `FIN`/`PSH`; la unua segmento konservas `CWR`.

Se segmentado malsuccesas, la jam aldonitaj antaŭaj segmentoj en la elfa batch daŭre ekzistas; la vokanto devas ruli malantaŭen aŭ forĵeti la batch-n, ne permesante al duonfinitaĵo iri al la drato.

`wire_ready` reŝanĝas la tutan batch-n al formo rekte sendebla sen ofŝarĝaj aparatoj: super-paketoj anstataŭate per segmentoj en la originala ordo, pendaj kontrolsumoj kompletigitaj in situ. Paketoj kiujn ne eblas reŝanĝi forigitas el la batch, ne permesante al la tuta rondo malsukcesi, ĉar ĉiu restanta paketo devas povi iri al la drato sen ŝanĝo. Se la batch ne havas ofŝarĝajn paketojn, nur unuopala deskriptora kontrolo faratas, ne tuŝante datumojn.

### Testaj iloj

La `test-util`-trajto provizas kontrolsumo-korektajn `udp6`, `udp6_flow`, `tcp6` pakto-konstruilojn, kaj `echo_swap` kiu interŝanĝas adresojn kaj pordojn kaj rekalkulas la kontrolsumon, komumata de testaj, ekzemplaj kaj bazliniaj kolektaroj.

## Uzado

La sekvanta fluo kongruas kun `examples/pkt_pool.rs`: disdoni paketon el la puŝo, skribi IPv6/UDP-ŝarĝon, parsi la kapon, kaj poste kompletigi la kontrolsumon.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("Ne IPv6-paketo")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // La kontrolsuma kampo estis origene nula; fill_l4_csum kompletigas ĝin in situ.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Kontrolsuma kalkulo malsukcesis".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interfaco

### `PktPool::alloc_one`

Laŭ `headroom + tailroom + cap` elekti la minimume haveblan grandklason kaj disdoni unu malplenan paketon. Reveni `NoSpace` kiam ĉiuj tri estas nulaj, la adicio superfluas, aŭ neniu klaso eniras. La grandklaso povas esti pli granda ol petita; la pluskvo enfluas al la vualzono.

### `PktBuf::rx_buf_mut`

Reveni skribeblan fenestron de `head - prefix` ĝis la bloka fino; la bajtoj restas en "eble neenicialita" stato. La malantaŭo metas la kernan legmontrilon rekte en ĉi tiu fenestro, ne antaŭe nuligante.

### `PktBuf::commit_rx`

Post la rivev-voko revenas, komiti la rekte skribitajn `total` bajtojn kiel ŝarĝon kaj movi la komencecon antaŭen je `prefix`. Ĉi tio estas `unsafe` metodo: kiam revenas `true`, la kerno devas jam eniciali la unuajn `total` bajtojn de la fenestro.

### `PktBuf::put_payload`

Aldodiri bajtojn al la ŝarĝa vualo, skribante rekte en la celo-zonon sen antaŭa nuligo. Reveni `false` kiam spaco ne sufiĉas; la paketo restas neŝanĝita.

### `PktBatch`

`new` antaŭdisdonas batch-n da ujoj; `with_capacity` propras la kapacitaton; `drain` kaj `drain_prefix` retenas la suban vektoron kaj malplenigas la elementojn; `retain` in situ retenas la kongruajn paketojn. La batch samtempe realigas `TunBatch`, do `alloc_one` povas rekte disdoni el la posedanta puŝo.

### `Ipv6View::parse`

Parsi la fiks-ŝarĝitan IPv6-kapon kaj kontroli la deklarat ŝarĝlongon. La revenita vido pruntas la paketa antaŭsufikson; posteaj leg-skrivoj devus kiel eble plej frue fini la pruntadon.

### `Ipv6View::should_keep`

Juĝi ĉu konservi laŭ celo-adreso. Ekvivalenta al la sendependa `should_keep(pkt, cfg)`, kiu estas nur kombino de parsado kaj juĝo.

### `Ipv6View::flow_hash`

Reveni la flu-hashon, uzatan por vicselektado kaj flu-afiniteco. Etendaj kapoj ne kaŭzas erarojn; la porda parto simple traktatas kiel nelegebla.

### `FlowKey`

Flu-identeco komumata de GRO kaj mux. `FlowKey::new(src, dst)` konstruas ŝlosilon kun nur la adresa paro el du `u128`-adresoj; `addr_hash` revenigas la adresparan hashon por mux-flua kajo butizado. La kampoj estas interna realigo, ne apartenas al la publika interfaco.

### `fill_l4_csum`

Kompleti la kontrolsumon por TCP/UDP-paketoj kun fiksa IPv6. Akcepti nur transportajn kapojn kiujn ĉi tiu crate povas tute dekodi; aliaj protokoloj aŭ malformaj paketoj revenas `false`.

### `GroTable::coalesce`

Agregadi in situ kaj revenigi la kunfandan kvanton. `coalesce_with(batch, udp)` kontrolas ĉu UDP estas kunfandata; sendvojoj sen negosita UDP-segmenta ofŝarĝo devas transdoni `false`.

### `gso_split` / `gso_split_with`

Disdividi super-paketojn laŭ deskriptoroj kaj aldoni al la elfa batch. Defaŭte uzi 128/32 bajtajn rezervojn; uzi `gso_split_with` kiam la vico promesas aliajn geometriojn.

### `GSO_SEG_MAX`

La segmenta limo por unuopa `gso_split`-elvolvo, fiksita ĉe 2048.

### `wire_ready`

Reŝanĝi ĉiujn paketojn en la batch kun GSO aŭ pendanta kontrolsumo al normalaj paketoj rekte pretaj por la drato. Sen ofŝarĝaj paketoj, la kostoj estas nur unuopala deskriptora kontrolo per paketo.

### Kontrolsumaj helpfunkcioj

- `inet_csum(data, initial)`: Akumuligi bajtojn en la 64-bitan komencsumon de la vokanto laŭ RFC 1071.
- `csum_fold(acc)`: Falde la 64-bitan akumulatoron al 16-bita unu-komplementa sumo.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: Parta sumo de la IPv6 pseŭdkapo.
- `compute_partial_csum(...)`: Reveni kontrolsuman semon kiun ofŝarĝaj aparatoj povas rekte daŭralkuli.

### Protokolaj konstantoj

`IPV6_HDR_LEN` estas 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` estas 6, 17, 58 respektive, por pakto-konstruo kaj parsadaj juĝoj.

### Geometria kaj filtra helpfunkcioj

- `block_byte(headroom, tailroom, mtu)`: Reveni la puŝblokan bajtgrandon en kiun tiu geometrio falas; reveni `None` kiam ne eniras.
- `block_cap(headroom, tailroom, mtu)`: Reveni la ŝarĝkapacitaton de tiu puŝbloko post detrakto de kap- kaj vualzonoj; reveni `None` kiam ne eniras.
- `cfg_fits_block(headroom, tailroom, mtu)`: Juĝi ĉu la ricevgeometrio eniras en la plej grandan puŝblokon, jam kalkulinte la fiks-ŝarĝitan IPv6-kapon.
- `max_block_byte()`: Puŝbloka maksimumo.
- `should_keep(pkt, cfg)`: Parsi kaj juĝi ĉu paketo devas esti konservita; `FilterCfg::strict()` forĵetas lig-lokalajn kaj grupdisdonajn celo-adresojn.

### Testaj pakto-konstruiloj

La `test-util`-trajto eksportas `udp6`, `udp6_flow`, `tcp6` kaj `echo_swap`. Ili produktas kontrolsumo-korektajn paketojn, reuzeblaj de testaj, ekzemplaj kaj bazliniaj kolektaroj; ili ne eniras la eldonan konstruaĵon.

## Dependencoj

- [itun_trait](https://crates.io/crates/itun_trait): Pakto- kaj batch-kontraktoj, `PktMeta` kaj `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): Paĝalignigita bloka puŝo kaj grandaj klasoj.
- [ihash](https://crates.io/crates/ihash): Flu-hasho.

## Presto-taksadaj detaloj

${ ./bench/detail.md }
