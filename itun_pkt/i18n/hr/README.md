# itun_pkt

Pakirajući bazen, parsiranje zaglavlja, filtriranje šuma, zbrojevi provjere i GRO/GSO za čisto IPv6 virtualne mrežne kartice.

Platformski backend koristi ga za primanje i slanje paketa, virtualna mreža ga koristi za enkapsulaciju i segmentaciju; obje strane dijele istu geometriju bufera, izbjegavajući premješavanje ili ništovanje opterećenja na vrućem putu.

Jednoprocesorski memorijski bazen temeljen na [hio_buf](https://crates.io/crates/hio_buf), s distribucijom po stranicama poravnanih blokovima razvrstanih po veličinama.

## Procjena performansi

${ ./bench.md }

## Ključne sposobnosti

### Buferi bez ništavanja

`PktPool` sužava `hio_buf::BufPool` na četiri razreda veličina potrebna za pakete, a jednim pozivom `alloc_one` obavlja alokaciju.

`PktBuf` bilježi početak opterećenja, duljinu i inicijalizirano područje `init_lo..init_hi`. Novi blokovi se ne ništaju; granice se dopunjuju jedino kada API mora izložiti neinicijalizirane byteove kao `&[u8]`, pa put primanja paketa potpuno izbjegava promet ništavanja.

Rezervacije zaglavlja i repa su pokazivačke pomake: uređivanja `push_head` / `pull_head` i `push_tail` / `pull_tail` ne premještavaju opterećenje, a `spare_head_mut` i `spare_tail_mut` pišu izravno u rezervirano područje prije potvrde.

Zadana rezervacija zaglavlja je 128 bajtova, repa 32 bajta, a jedna serija predalocira 64 slota. `block_byte` vraća veličinu bloka bazena u koju dana geometrija spada, `block_cap` vraća kapacitet opterećenja istog bloka nakon oduzimanja rezervacija zaglavlja i repa, `cfg_fits_block` određuje može li geometrija primanja stati u najveći blok bazena (uključujući IPv6 fiksno zaglavlje), a `max_block_byte` daje gornju granicu bloka bazena.

### Parsiranje i filtriranje

`Ipv6View::parse` obavlja jednu provjeru granica za fiksno IPv6 zaglavlje i isječe prikaz prema deklariranoj duljini opterećenja u zaglavlju; vraća `None` ako inačica nije 6 ili deklarirana duljina premašuje bufer.

`flow_hash` hašira samo polja koja se ne mijenjaju s pojedinim paketom: oznaku struje, izvor/odredišnu adresu, sljedeće zaglavlje te TCP/UDP/SCTP porte odmah nakon fiksno zaglavlja. Duljina opterećenja, razred prometa i broj skokova ne sudjeluju, pa paketi iste struje različitih veličina padaju u isti red.

Čitanje portova pretpostavlja da transportno zaglavlje slijedi neposredno za fiksno zaglavlje; pri proširenim zaglavljima `src_port` i `dst_port` vraćaju `None`, bez obilaska zaglavlja.

`should_keep` filtrira samo prema adresi odredišta, jer adresa odredišta određuje ide li paket na ovaj stroj. `FilterCfg::strict` odbacuje i `fe80::/10` i `ff00::/8`; ne-IPv6 paketi se uvijek odbacuju.

### Identitet struje

`FlowKey` je identitet struje koji dijele GRO i mux. `FlowKey::new(src, dst)` gradi ključ s parom adresa iz dva `u128` argumenta, `addr_hash` vraća hash para adresa, a keš struja za mux ga koristi za odabir grupe. Polja su interni implementacijski detalji i ne ulaze u javno sučelje.

### Zbroj provjere

Implementacija zbroja provjere prema RFC 1071 zbraja 32-bitne riječi s izvornim poretkom krajnosti na 8 paralelnih `u64` akumulacijskih kanala, a zatim presija u 16-bitni, izbjegavajući dugačke lance ovisnosti i olakšavajući automatsku vektorizaciju.

- `inet_csum` akumulira segment byteova u početni zbroj koji pozivatelj zada.
- `ipv6_pseudo_sum` akumulira IPv6 pseudo-zaglavlje; `compute_partial_csum` vraća djelomični zbroj koji offload uređaj može izravno nastaviti računati.
- `fill_l4_csum` prima TCP/UDP pakete s fiksnim IPv6 zaglavljem, ništava polje zbroja provjere na mjestu i upisuje punu vrijednost; vraća `false` i ne mijenja paket ako je zaglavlje odsječeno, polje duljine kontradiktorno ili protokol nije podržan.
- Kada je rezultat računa 0, upisuje se `0xffff`, da primatelj ne protumači nulu u polju kao "zbroj provjere nije aktiviran".

### Agregacija primanja

`GroTable::coalesce` u jednoj seriji linearno spaja segmente iste struje prema šestorci (uključujući `NetId`), zadržava izvorni redoslijed preživjelih paketa i vraća broj spojenih.

Spajaju se samo TCP ACK segmenti s podacima; rukepritisak, odvajanje i segmenti s drugim zastavicama ne sudjeluju. UDP se po zadani ne spaja, uključuje se tek s `coalesce_with(batch, true)`, za put slanja s pregovaranim UDP segmentiranim offloadom.

Agregacija poštuje gornju granicu 16-bitne duljine opterećenja IPv6 i gornju granicu bloka bazena: pri prekoračenju trenutna agregacija završava, a slijedeći segmenti postaju novo zaglavlje agregacije. Transportni zbroj provjere za svaki izmijenjeni agregat preračunava se tek jednom na kraju serije, a nepromijenjeni paketi zadržavaju izvorni zbroj.

`UDP_GSO_SEG_MAX` je gornja granica broj segmenta koje jezgra prihvata u jedinstvenom UDP GSO superpaketu (starije jezgre: 64); agregacija na strani slanja ne bi smjela premašiti tu granicu.

### Segmentacija slanja

`gso_split` dijeli TCP/UDP superpaket po `PktMeta::gso_size` i dodaje segmente na izlaznu seriju; zadnji segment dobiva preostale byteove. Svaki segment nasljeđuje `net_id` i `flow_hash` izvor paketa te uklanja GSO deskriptor. `gso_split_with` omogućuje zadavanje rezervacija zaglavlja i repa po segmentu, za redove koji realiziraju svoju geometrijsku obavezu.

`GSO_SEG_MAX` ograničava broj segmenta po jednoj ekspanziji, izbjegavajući da vrlo mali `gso_size` proširi jedan paket u stotine tisuća alokacija. Superpaket s nulom opterećenja i dalje generira jedan običan paket. TCP segmenti inkrementiraju serijski broj, a `FIN`/`PSH` zadržava se samo na zadnjem segmentu; prvi segment zadržava `CWR`.

Pri neuspjehu segmentacije, predvodni segmenti već dodani na izlaznu seriju i dalje postoje; pozivatelj mora poništiti ili odbaciti tu seriju, ne može objaviti poluizrađeni rezultat.

`wire_ready` prepisuje cijelu seriju u oblik koji offload uređaj može izravno poslati: superpaketi se zamjenjuju segmentima u izvornom redoslijedu, a zbroj provjere u izradi dovršava se na mjestu. Pakete koje se ne mogu prepisati uklanja se iz serije, umjesto da cijela rundu propadne, jer preostali paketi svi moraju moći izravno na žicu. Kad serija nema offload paketa, obavlja se samo jedna provjera deskriptora po paketu, bez dodira podataka.

### Testni alati

`test-util` funkcija pruža `udp6`, `udp6_flow`, `tcp6` graditelje paketa s ispravnim zbrojevima provjere te `echo_swap` koji zamjenjuje adrese i porte te ponovno računa zbroj provjere, za zajedničku upotrebu u testovima, primjerima i benchmark suiti.

## Korištenje

Sljedeći tok odgovara `examples/pkt_pool.rs`: alokacija jednog paketa iz bazena, upis IPv6/UDP opterećenja, parsiranje zaglavlja te dopuna zbroja provjere.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("nije IPv6 paket")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Polje zbroja provjere izvorno je nula; fill_l4_csum ga dopunjuje na mjestu.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("računanje zbroja provjere nije uspjelo".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Sučelje

### `PktPool::alloc_one`

Prema `headroom + tailroom + cap` odabire se najmanja dostupna razina veličine i alocira se prazan paket. Ako su sva tri nula, zbroj prelijevanje ili nema razine koja stane, vraća `NoSpace`. Razina može biti veća od zahtijevane; suvišak se uključuje u rezervaciju repa.

### `PktBuf::rx_buf_mut`

Vrača upisivu ploču od `head - prefix` do kraja bloka; byteovi ostaju u stanju "mogu biti neinicijalizirani". Backend postavlja jezgrin pokazivač za čitanje izravno u ovaj prozor, bez prethodnog ništavanja.

### `PktBuf::commit_rx`

Nakon povratka poziva za primanje, stvarno upisanih `total` byteova potvrđuje se kao opterećenje, a početak se pomakne za `prefix`. Ovo je `unsafe` metoda: kada vraća `true`, jezgra je morala već inicijalizirati prvih `total` byteova tog prozora.

### `PktBuf::put_payload`

Dodaje segment byteova na rep opterećenja, piše izravno u ciljno područje bez prethodnog ništavanja. Nedovoljno mjesta vraća `false`, paket ostaje nepromijenjen.

### `PktBatch`

`new` predalocira seriju slotova, `with_capacity` prilagođava kapacitet; `drain` i `drain_prefix` zadržavaju podlogu vektora i prazne elemente; `retain` na mjestu zadržava pakete koji zadovoljavaju uvjet. Serija također implementira `TunBatch`, pa `alloc_one` može izravno alocirati iz matičnog bazena.

### `Ipv6View::parse`

Parsira fiksno IPv6 zaglavlje i provjerava deklariranu duljinu opterećenja. Povratni prikaz posuduje prefiks paketa; naknadno čitanje i pisanje trebaju završiti posudbu što ranije.

### `Ipv6View::should_keep`

Procijenjuje zadržavanje prema adresi odredišta. Ekvalentno je s odvojenom `should_keep(pkt, cfg)`, koja je samo kombinacija parsiranja i prosuđivanja.

### `Ipv6View::flow_hash`

Vraća hash struje, za odabir reda i održavanje strujnog afiniteta. Proširena zaglavlja ne izazivaju grešku, samo se portovi tretiraju kao nečitljivi.

### `FlowKey`

Identitet struje koji dijele GRO i mux. `FlowKey::new(src, dst)` gradi ključ s parom adresa iz dva `u128` argumenta, `addr_hash` vraća hash para adresa, za bucketiranje keša struja za mux. Polja su interni implementacijski detalji, ne pripadaju javnom sučelju.

### `fill_l4_csum`

Dopunjuje zbroj provjere za TCP/UDP pakete s fiksnim IPv6 zaglavljem. Prihvaća samo transportna zaglavlja koje ovaj crate može u potpunosti dekodirati; drugi protokoli ili deformirani paketi vraćaju `false`.

### `GroTable::coalesce`

Spaja na mjestu i vraća broj spojenih. `coalesce_with(batch, udp)` kontrolira spaja li se UDP; put slanja s nepregovaranim UDP segmentiranim offloadom trebao bi proslijediti `false`.

### `gso_split` / `gso_split_with`

Dijeli superpaket prema deskriptoru i dodaje na izlaznu seriju. Zadano koristi 128/32 bajt rezervacije; kada red obećava drugu geometriju koristi se `gso_split_with`.

### `GSO_SEG_MAX`

Gornja granica segmenta po jednoj `gso_split` ekspanziji, fiksno 2048.

### `wire_ready`

Prepisuje sve pakete u seriji s GSO ili čekajućim zbrojem provjere u obične pakete koje se izravno može objaviti. Kad nema offload paketa, trošak je samo jedna provjera deskriptora po paketu.

### Pomožne funkcije zbroja provjere

- `inet_csum(data, initial)`: akumulira segment byteova prema RFC 1071 u 64-bitni početni zbroj pozivatelja.
- `csum_fold(acc)`: presije 64-bitni akumulator u 16-bitni jedinični komplementarni zbroj.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: djelomični zbroj IPv6 pseudo-zaglavlja.
- `compute_partial_csum(...)`: vraća sjeme zbroja provjere koje offload uređaj može izravno nastaviti računati.

### Protokolske konstante

`IPV6_HDR_LEN` je 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` su 6, 17, 58, za upotrebu u gradnji i parsiranju paketa.

### Pomožne funkcije geometrije i filtriranja

- `block_byte(headroom, tailroom, mtu)`: vraća broj bajtova bloka bazena u koju dana geometrija spada; vraća `None` ako ne stane.
- `block_cap(headroom, tailroom, mtu)`: vraća kapacitet opterećenja tog bloka nakon oduzimanja rezervacija zaglavlja i repa; vraća `None` ako ne stane.
- `cfg_fits_block(headroom, tailroom, mtu)`: određuje može li geometrija primanja stati u najveći blok bazena, već uključuje IPv6 fiksno zaglavlje.
- `max_block_byte()`: gornja granica bloka bazena.
- `should_keep(pkt, cfg)`: parsira i određuje treba li paket zadržati; `FilterCfg::strict()` odbacuje link-lokalne i multicast adrese odredišta.

### Testni graditelji paketa

`test-util` funkcija izvozi `udp6`, `udp6_flow`, `tcp6` i `echo_swap`. Generiraju pakete s ispravnim zbrojevima provjere, za zajedničku upotrebu u testovima, primjerima i benchmark suiti, ne ulaze u release izgradnje.

## Ovisnosti

- [itun_trait](https://crates.io/crates/itun_trait): ugovori za pakete i serije, `PktMeta` i `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): stranicama poravnani blok bazen i razredi veličina.
- [ihash](https://crates.io/crates/ihash): strujni hash.

## Detalji procjene performansi

${ ./bench/detail.md }
