# itun_pkt

Poesel-pooi, kopontleding, geraasfiltering, kontrolesom en GRO/GSO-enjin vir 'n suiwer IPv6-virtuele netwerkkaart.

Die platform-agterkant gebruik dit om pakkette aan te vat en te stuur; die virtuele netwerk gebruik dit om inkapseling en segmentering toe te pas. Beide kante deel dieselfde buffergeometrie om laai-opskuwings of nulstellings op die hotpad te vermy.

'n Enkeldraad-geheuepool gebaseer op [hio_buf](https://crates.io/crates/hio_buf), met toewysing in blokklasse wat aan bladsye gelyk is.

## Prestasie-evaluasie

${ ./bench.md }

## Kernvermoëns

### Buffere sonder nulstapping

`PktPool` versmalm `hio_buf::BufPool` tot die vier grootteklasse wat pakkette benodig; 'n enkele `alloc_one` voltooi die toewysing.

`PktBuf` registreer die laaibegin, -lengte en die geïnisialiseerde interval `init_lo..init_hi`. Nuwe blokke word nie genulstel nie; slegs wanneer die API ongeïnisialiseerde byte as `&[u8]` moet blootstel, word die ooreenkomsnde grense aangevul. Die pakketaanvangsraak produseer dus heeltemal geen nulstellingsverkeer nie.

Kop- en stelspase is pointerofsette: `push_head` / `pull_head`- en `push_tail` / `pull_tail`-bewerkings skuif die laai nie; `spare_head_mut` en `spare_tail_mut` skryf direk in die spasie voor die vastelegging.

Die verstek-kopspasie is 128 byte en die verstek-stelspasie 32 byte; 'n batch word met 64 slofies vooraf toegewys. `block_byte` gee die poolblokgrootte terug na wat die gegewe geometrie val; `block_cap` gee die laaikapasiteit van dieselfde blok na die aftrekking van kop- en stelspase; `cfg_fits_block` bepaal of die pakketaanvangsgeometrie in die grootse poolblok (insluitend die vasgebonde IPv6-kop) inpas; `max_block_byte` gee die poolblokkap.

### Ontleding en filtering

`Ipv6View::parse` voer 'n randtoets op die vasgebonde IPv6-kop uit en sny die aansig af volgens die in die kop gedeclareerde laailegte; dit gee `None` terug as die weergawe nie 6 is nie of die gedeclareerde lengte die buffer oorskry.

`flow_hash` hash slegs velde wat nie per enkele pakket verander nie: stroometiket, bron/bestemmingsadresse, volgende kop, en die TCP/UDP/SCTP-porte wat direk na die vasgebonde kop volg. Laailegte, stroomkategorie en hop-tel word nie ingesluit nie, sodat pakkette van verskillende groottes in dieselfde stroom in dieselfde spysif beland.

Portlees vereis dat die oordraglaak-kop direk na die vasgebonde kop volg; met uitbreidingskoppe gee `src_port` en `dst_port` `None` terug, sonder kop-patrolling.

`should_keep` filter slegs op bestemmingsadres, aangesien die bestemmingsadres bepaal of die pakket na hierdie masien gestuur word. `FilterCfg::strict` verwerp beide `fe80::/10` en `ff00::/8`; nie-IPv6-pakkette word altyd verwerp.

### Stroomidentiteit

`FlowKey` is die stroomidentiteit wat deur GRO en mux gedeel word. `FlowKey::new(src, dst)` bou 'n sleutel wat slegs die adresspaar bevat met twee `u128`-adresse; `addr_hash` gee die adresspaar-hash terug, wat die mux-stroomkas gebruik om groepe te kies. Die velde behoort aan die interne implementasie en tree nie in die openbare koppelvlak op nie.

### Kontrolesom

Die kontrolesom-implikasie som in ooreenstemming met RFC 1071 met 32-bits woorde in plaaslike eindvolgorde oor 8 parallelle `u64`-akkumulasiekanaals op en vou toe na 16 bit, om lang afhanklikheidskettings te vermy en outomatiese vektoring te fasiliteer.

- `inet_csum` akkumuleer 'n reeks byte in die deur die aanroeper verskafde beginwaarde.
- `ipv6_pseudo_sum` akkumuleer die IPv6-pseudokop; `compute_partial_csum` gee 'n deelsom terug wat 'n ontlaaide toestel direk kan voortstel.
- `fill_l4_csum` aanvaar TCP/UDP-pakkette met vasgebonde IPv6, nulstel die kontrolesomveld op plekke en skryf die volledige waarde; dit gee `false` terug en verander die pakket nie as die kop afgesny is, die lengtevelde onder mekaar stry, of die protokol nie ondersteun word nie.
- As die berekende resultaat 0 is, word `0xffff` geskryf om te voorkom dat die teenkant die nulveld as "kontrolesom nie geaktiveer nie" interpreteer.

### Aanvagsaggregasie

`GroTable::coalesce` kombineer segmente van dieselfde stroom lineêr binne 'n batch volgens die ses-tupel (insluitend `NetId`), behou die oorspronklike volgorde van oorblywende pakkette, en gee die aantal gesamentlike pakkette terug.

Slegs TCP ACK-segmente met data word gekombineer; handdruk, ketenbreuk en segmente met ander vlagte word uitgesluit. UDP word standaard nie gekombineer nie; `coalesce_with(batch, true)` aktiveer dit, vir stuurpae wat UDP-segmentering-ontlaag onderhandel het.

Aggregasie respekteer die IPv6 16-bits laailegte- en poolblokkap: by oorskryding eindig die huidige aggregasie en die volgende segmente vorm 'n nuwe aggregasiekop. Elke gewysigde aggregasie se oordraglaak-kontrolesom word slegs een keer by die einde van die batch herbereken; ongewysigde pakkette behou hul oorspronklike kontrolesom.

`UDP_GSO_SEG_MAX` is die segmenteringskap wat die kern in 'n enkele UDP GSO-superpakket aanvaar (ou kerne is 64); stuurkant-aggregasie moet dit nie oorskry nie.

### Stuursegmentering

`gso_split` verdeel 'n TCP/UDP-superpakket volgens `PktMeta::gso_size` en voeg dit by die uitvoerbatch; die laaste segment ontvang die oorblywende byte. Elke segment erf die bronnepakket se `net_id` en `flow_hash` en skoon die GSO-deskriptor. `gso_split_with` laat die kop- en stelspase per segment spesifiseer, sodat 'n spysif sy eie geometrieversoek kan nakom.

`GSO_SEG_MAX` beperk die aantal segmente wat in een uitbreiding gegenereer word, om te voorkom dat 'n baie klein `gso_size` 'n pakket tot duisende toewysings laat ontploo. 'n Superpakket met nul laai genereer steeds 'n gewone pakket. TCP-segmente verhoog die reeksnommer en behou slegs `FIN`/`PSH` in die laaste segment; die eerste segment behou `CWR`.

By segmenteringsfaling bestaan die reeds by die uitvoerbatch gevoegde voorlopende segmente steeds; die aanroeper moet die batch terugrol of verwerp en mag nie 'n halfvoltooide produk op die draad plaas nie.

`wire_ready` herskryf die hele batch na 'n vorm wat sonder ontlaagtoestelle direk gestuur kan word: superpakkette word in hul oorspronklike volgorde deur segmente vervang en uitstaande kontrolesomme word op plekke voltooi. Pakkette wat nie herskryf kan word nie, word uit die batch verwyder eerder as om die hele ronde te laat misluk, aangesien elke oorblywende pakket soos dit is op die draad geplaas kan word. As die batch geen ontlaagpakkette bevat nie, word slegs een deskriptortoets gedoen, sonder dat data geraak word.

### Toetshulpmiddels

Die `test-util`-eienaarskap verskaf korrekte kontrolesom-`udp6`, `udp6_flow` en `tcp6`-pakketsamstelprogramme, sowel as `echo_swap` wat adressse en porte uitwissel en die kontrolesom herbereken, gedeel deur toetse, voorbeelde en benchmark-suite.

## Gebruik

Die onderstaande stroom ooreenstem met `examples/pkt_pool.rs`: 'n pakket uit die pool toewys, 'n IPv6/UDP-laai skryf, die kop ontleed, en die kontrolesom aanvul.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("Nie 'n IPv6-paket nie")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Die kontrolesomveld was oorspronklik nul; fill_l4_csum vul dit op plekke aan.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Kontrolesomberekening het gefaal".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Koppelvlak

### `PktPool::alloc_one`

Kies die kleinste beskikbare grootteklas volgens `headroom + tailroom + cap` en wy 'n leë pakket toe. As al drie nul is, optelling oorskry, of geen klas inpas nie, word `NoSpace` teruggegee. Die grootteklas kan groter wees as die versoek; die oorskot word by die stelspasie gevoeg.

### `PktBuf::rx_buf_mut`

Gee 'n skryfbare venster terug vanaf `head - prefix` tot die blokeinde; byte bly in "moontlik ongeïnisialiseerde" toestand. Die agterkant plaas die kern-leespointer direk in hierdie venster sonder vooraf nulstellings.

### `PktBuf::commit_rx`

Nadat die aanvaar-aanroep terugkeer, word die werklik geskrewe `total` byte as laai toegedig en die beginpunt word `prefix` vorentoe verskuif. Dit is 'n `unsafe`-metode: wanneer `true` teruggegee word, moet die kern reeds die eerste `total` byte van die venster geïnisialiseer het.

### `PktBuf::put_payload`

Voeg 'n reeks byte by die stee van die laai, skryf direk in die teikensonde sonder vooraf nulstellings. As daar onvoldoende ruimte is, word `false` teruggegee en die pakket bly ongewysig.

### `PktBatch`

`new` wys 'n batch slofies vooraf toe; `with_capacity` pas die kapasiteit aan; `drain` en `drain_prefix` behou die onderliggende vektor en verwyder elemente; `retain` behou pakkette op plekke wat aan die voorwaarde voldoen. Die batch implementeer te gelyk `TunBatch`, dus kan `alloc_one` direk uit die betrokke pool toewys.

### `Ipv6View::parse`

Ontleed die vasgebonde IPv6-kop en kontroleer die gedeclareerde laailegte. Die teruggegee aansig leen die pakket se voorvoesel; daaropvolgende lees/skryf-handelingen moet die leen so gou as moontlik beëindig.

### `Ipv6View::should_keep`

Bepaal of die pakket behou word op grond van die bestemmingsadres. Ekwiwalent aan die onafhanklike `should_keep(pkt, cfg)`; die laasgenoemde is net 'n kombinasie van ontleding en toets.

### `Ipv6View::flow_hash`

Gee die stroomhash terug, gebruik vir spysifkeuse en stroomaffiniteit-handhaaf. Uitbreidingskoppe veroorsaak nie 'n fout nie; die portelemment word bloot as onleesbaar behandel.

### `FlowKey`

Die stroomidentiteit wat deur GRO en mux gedeel word. `FlowKey::new(src, dst)` bou 'n sleutel met slegs die adresspaar uit twee `u128`-adresse; `addr_hash` gee die adresspaar-hash terug vir die mux-stroomkas om te bekets. Die velde is interne implementasie en val nie onder die openbare koppelvlak nie.

### `fill_l4_csum`

Vul die kontrolesom van TCP/UDP-pakkette met vasgebonde IPv6 aan. Slegs oordraglaakkoppe wat hierdie crate volledig kan ontleed, word aanvaar; ander protokole of verminkte pakkette gee `false` terug.

### `GroTable::coalesce`

Aggregeer op plekke en gee die aantal gekombineerde pakkette terug. `coalesce_with(batch, udp)` beheer of UDP gekombineer word; stuurpae wat nie UDP-segmentering-ontlaag onderhandel het nie, moet `false` oordra.

### `gso_split` / `gso_split_with`

Verdeel die superpakket volgens die deskriptor en voeg by die uitvoerbatch. Die verstek gebruik 128/32 byte spasies; gebruik `gso_split_with` wanneer 'n spysif 'n ander geometrie verseker.

### `GSO_SEG_MAX`

Die segmenteringskap per `gso_split`-uitbreiding, vasgestel op 2048.

### `wire_ready`

Herskryf alle pakkette in die batch met GSO of uitstaande kontrolesomme na gewone pakkette wat direk op die draad geplaas kan word. Sonder ontlaagpakkette is die oormat slegs een deskriptortoets per pakket.

### Kontrolesom-op hulpfunksies

- `inet_csum(data, initial)`: akkumuleer 'n reeks byte in die aanroeper se 64-bits beginwaarde volgens RFC 1071.
- `csum_fold(acc)`: vou die 64-bits akkumulator in 'n 16-bits een se-komplement som op.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: die deelsom van die IPv6-pseudokop.
- `compute_partial_csum(...)`: gee die kontrolesom-saad terug wat 'n ontlaaide toestel direk kan voortstel.

### Protokolkonstantes

`IPV6_HDR_LEN` is 40; `PROTO_TCP`, `PROTO_UDP` en `PROTO_ICMPV6` is onderskeidelik 6, 17 en 58, vir pakketsamstelling en ontledingstoetses.

### Geometrie- en filtrophulpsfunksies

- `block_byte(headroom, tailroom, mtu)`: gee die poolblok-byteaantal terug waarin die geometrie val; `None` as dit nie inpas nie.
- `block_cap(headroom, tailroom, mtu)`: gee die laaikapasiteit van die poolblok terug na die aftrekking van kop- en stelspase; `None` as dit nie inpas nie.
- `cfg_fits_block(headroom, tailroom, mtu)`: bepaal of die pakketaanvangsgeometrie in die grootse poolblok inpas, met die vasgebonde IPv6-kop reeds in berekening.
- `max_block_byte()`: die poolblokkap.
- `should_keep(pkt, cfg)`: ontleed en bepaal of 'n pakket behou moet word; `FilterCfg::strict()` verwerp lyn-lokaal en multicast-bestemmingsadresse.

### Toetsepakketsamstelprogramme

Die `test-util`-eienaarskap exporteer `udp6`, `udp6_flow`, `tcp6` en `echo_swap`. Hulle genereer pakkette met korrekte kontrolesomme, herbruikbaar in toetse, voorbeelde en benchmark-suite, en verskyn nie in vrystellingsbou nie.

## Afhangighede

- [itun_trait](https://crates.io/crates/itun_trait): die kontrak vir pakkette en batches, `PktMeta` en `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): bladsy-gelykte blokpooie en grootteklassing.
- [ihash](https://crates.io/crates/ihash): stroomhash.

## Prestasie-evaluasie-fynnes

${ ./bench/detail.md }
