# itun_pkt

Pakų poolas, antraščių analizavimas, triukšmo filtravimas, tikrinamieji kodai ir GRO/GSO varikliai, skirti tikram IPv6 virtualiems tinklo adapteriams.

Platformos galiniai moduliai jais perduoda gaunamus ir siunčiamus paketus, virtualiojo tinklo sluoksnis jais įgyvendina enkapsuliavimą ir segmentavimą; abiem pusėms bendra ta pati buferių geometrija, todėl karštajame kelyje nebereikia perkelti ar nulinuošti apkrovos.

[hio_buf](https://crates.io/crates/hio_buf) pagrindu sukurtas vieniego branduolio atminties poolas, paskirstomas pagal puslapio išlygintus blokus, suskirstytus į dydžio kategorijas.

## Atlikimo vertinimas

${ ./bench.md }

## Pagrindinės galimybės

### Nulinio išvalymo buferiai

`PktPool` siaurina `hio_buf::BufPool` iki keturių dydžio kategorijų, kurių reikia paketams; vienu `alloc_one` paskambinimu atliekama visa paskirstymo operacija.

`PktBuf` fiksuoja apkrovos pradžios tašką, ilgį ir inicializuotą intervalą `init_lo..init_hi`. Naujiems blokams nulinuošimas neatliekamas – tik tuomet, kai API privalo atskleisti neginituotus baitynių kaip `&[u8]`, atitinkami ribiniai reikalavimai užpilami, todėl gaunančių paketų kelias gali visiškai išvengti nulinio priskirimo srauto.

Antraščių ir uodegų rezervai yra rodiklių poslinkiai: `push_head` / `pull_head` bei `push_tail` / `pull_tail` redagavimas apkrovą nejudina, o `spare_head_mut` ir `spare_tail_mut` prieš paskelbimą tiesiogiai rašo rezervuotoje srityje.

Numatytasis antraščių rezervas – 128 baityniai, uodegos rezervas – 32 baityniai, vienoje partijoje iš anksto paskirstomi 64 laikmenos vietos. `block_byte` grąžina duotos geometrijos atitinkamo poolo bloko dydį, `block_cap` grąžina to paties bloko apkrovos talpą, atėmus antraščių ir uodegų rezervus, `cfg_fits_block` patikrina, ar gaunančių paketų geometrija telpa į didžiausią poolo bloką (įskaitant fiksuoto ilgio IPv6 antraštę), o `max_block_byte` nurodo poolo bloko ribą.

### Analizavimas ir filtravimas

`Ipv6View::parse` atlieka vienkartinį ribų patikrinimą fiksuoto ilgio IPv6 antraštei ir pagal antraštėje deklaruotą apkrovos ilgį išgauna vaizdą; jei versija nėra 6 arba deklaruotas ilgis viršija buferį, grąžoma `None`.

`flow_hash` hash'uoja tik tuos laukus, kurie nesikeičia su atskiru paketu: srauto žymę, šaltinio/paskirto adresus, kitą antraštę, bei tiesiogiai po fiksuotos antrašties einančius TCP/UDP/SCTP portus. Apkrovos ilgis, srauto klasė ir šuolių skaičius nedalyvauja, todėl to paties srauto skirtingo dydžio paketai patenka į tą pačią eilę.

Portų skaitymas reikalauja, kad transporto sluoksnio antraštė sektų tiesiogiai po fiksuotos antrašties; esant išplėstoms antraštėms `src_port` ir `dst_port` grąžina `None`, antraščių žygiavimo nevykdoma.

`should_keep` filtruoja tik pagal paskirto adresą, nes paskirties adresas lemia, ar paketas skirtas šiam įrenginiui. `FilterCfg::strict` vienu metu meta `fe80::/10` ir `ff00::/8`; ne-IPv6 paketai visada meta.

### Srauto tapatybė

`FlowKey` yra GRO ir mux bendra srauto tapatybė. `FlowKey::new(src, dst)` sukuria raktą iš dviejų `u128` adresų, turintį tik adresų porą, `addr_hash` grąžina adresų poros hash'ą, kurį mux srauto šviežias naudoja grupių atrankai. Laukai priklauso vidiniam įgyvendinimui ir nepatenka į viešąją sąsają.

### Tikrinamieji kodai

Tikrinamojo kodo įgyvendinimas pagal RFC 1071, natūralios raidės 32-bit žodžiais ant 8 lygiagrečių `u64` kaupimo kanalų, tada sulenkimas į 16-bitus – taip išvengiama ilgos priklausomybės grandinės ir palengvinamas automatinis vektorizavimas.

- `inet_csum` kaupia baitynių seka į kviestuvo duotą pradinę sumą.
- `ipv6_pseudo_sum` kaupia IPv6 pseudo-antraštę; `compute_partial_csum` grąžina dalinę sumą, kurią išsklaidymo įrenginys gali tiesiogiai tęsti.
- `fill_l4_csum` priima fiksuoto ilgio IPv6 TCP/UDP paketus, vietoje nulinuoša tikrinamojo kodo lauką ir įrašo pilną reikšmę; jei antraštė apkarpyta, ilgio laukai prieštarauja arba protokolas nepalaikomas, grąžoma `false` ir paketas nekeičiamas.
- Apskaičiavus, jei rezultatas 0, rašomas `0xffff`, kad kita pusė neinterpretuotų nulio lauko kaip „tikrinamasis kodas neįgalintas“.

### Priėmimo agregavimas

`GroTable::coalesce` vienoje partijoje linijiniu būdu sujungia to paties srauto segmentus pagal šešialančį (įskaitant `NetId`), išsaugo išlikusių paketų originalią tvarką ir grąžina susagrupuotų skaičių.

Agreguojami tik su duomenimis TCP ACK segmentai; rankos susikabinimas, išplėtimas ir segmentai su kitais vėliavėlėmis nedalyvauja. UDP pagal numatymą nesagrupuojamas – `coalesce_with(batch, true)` jį įgalina, skirta UDP segmentų išsklaidymo susitarimą turinčiam siuntimo keliui.

Agregavimas laikosi IPv6 16-bit apkrovos ilgio ir poolo bloko ribų: jas viršijus, dabartinis agregavimas baigiasi, o vėlesni segmentai tampa naujo agregavimo pradžia. Kiekvienas pakeistas agregatas transporto sluoksnio tikrinamąjį kodą perskaičiuoja tik kartą, partijai baigiantis, nepakeisti paketai išlaiko originalųjį tikrinamąjį kodą.

`UDP_GSO_SEG_MAX` yra branduolio priimamų segmentų skaičius viename UDP GSO super-pakete (senesniuose branduoliuose – 64); siuntimo pusės agregavimas šios ribos neturėtų viršyti.

### Siuntimo segmentavimas

`gso_split` skaido vieno TCP/UDP super-paketo pagal `PktMeta::gso_size` fragmentus ir prideda prie išvesties partijos; paskutinis fragmentas gauna likusius baitynių; kiekvienas fragmentas paveldi originalaus paketo `net_id` ir `flow_hash` bei šalina GSO aprašiklį. `gso_split_with` leidžia nurodyti kiekvieno fragmento antraščių ir uodegų rezervus, kad eilė galėtų išpildyti savo geometrijos pažadus.

`GSO_SEG_MAX` riboja fragmentų skaičių viename išskleidime, kad labai mažas `gso_size` nevirstų dešimtimis tūkstančių paskirstymų. Nulinės apkrovos super-paketas vis tiek sukuria vieną įprastą paketą. TCP fragmentavimas didina sekos numerius, o `FIN`/`PSH` išlaikomi tik paskutiniame fragmente; pirmajame fragmente išlaikomas `CWR`.

Fragmentavimui nepavykus, jau prie išvesties partijos pridėti pirminiai segmentai vis dar egzistuoja; kviestuo privalo atšaukti arba mesti šią partiją – negali išleisti nepabaigto gaminio.

`wire_ready` perrašo visą partiją į formą, kurią išsklaidymo įrenginys gali tiesiogiai siųsti: super-paketai pagal originalią tvarką pakeičiami fragmentais, laukiantys tikrinamieji kodai vietoje pabaigiami. Negalimus perrašyti paketus iš partijos pašalinti, o ne leisti visam ratui nepavykti, nes kiekvienas likęs paketas privalo būti tinkamas išsiuntimui. Partijoje nebūnant išsklaidymo paketų, atliekamas tik vienas aprašiklio patikrinimas, duomenys neliečiami.

### Testavimo įrankiai

`test-util` savybė suteikia tikrinamojo kodo teisingus `udp6`, `udp6_flow`, `tcp6` paketų konstruktorių, bei adresų ir portų mainymą su tikrinamojo kodo perskaičiavimu `echo_swap`, skirtus testams, pavyzdžiams ir bazinių našumo testų komplektams bendram naudojimui.

## Naudojimas

Apatinis eigos aprašymas atitinka `examples/pkt_pool.rs`: iš poolo paskirstomas vienas paketas, užrašoma IPv6/UDP apkrova, antraštė analizavama ir galiausiai tikrinamasis kodas papildomas.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("Tai nėra IPv6 paketas")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Tikrinamojo kodo laukai iš pradžių yra nuliai, fill_l4_csum juos vietoje papildys.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Tikrinamojo kodo apskaičiavimas nepavyko".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Sąsaja

### `PktPool::alloc_one`

Pagal `headroom + tailroom + cap` pasirenkama mažiausia tinkama dydžio kategorija ir paskirstomas tuščias paketas. Visiems trims esant nuliui, sudėties perkrovai arba nebūnant atitinkančios kategorijos, grąžinama `NoSpace`. Kategorija gali būti didesnė nei prašoma – likutis pridedamas prie uodegos rezervo.

### `PktBuf::rx_buf_mut`

Grąžomas rašomas langas nuo `head - prefix` iki bloko pabaigos, baityniai lieka „galbūt neginituoti" būsena. Galinis modulis branduolio rodiklį tiesiogiai deda į šį langą, prieš tai nulinuošimo neatlieka.

### `PktBuf::commit_rx`

Gautam paskambinimui grįzus, tikrai užrašytus `total` baitynių paskelbk apkrovai ir pradžią perslink `prefix` žingsniu. Tai `unsafe` metodas: grįžus `true`, branduolys privalo jau buvo inicializavęs šio lango pirmuosius `total` baitynių.

### `PktBuf::put_payload`

Baitynių seka priedo prie apkrovos uodegos, tiesiogiai rašoma tikslinėje srityje, prieš tai nulinuošimo neatliekamas. Nepakankamai vietos grąžina `false`, paketas lieka nepakitęs.

### `PktBatch`

`new` iš anksto paskirsto partiją laikmenų, `with_capacity` leidžia pritaikyti talpą; `drain` ir `drain_prefix` išsaugo pagrindinį vektorių ir išvalo elementus; `retain` vietoje išlaiko tik atitinkančius paketus. Partija taip pat įgyvendina `TunBatch`, todėl `alloc_one` gali tiesiogiai paskirstyti iš priklausančio poolo.

### `Ipv6View::parse`

Analizuoja fiksuoto ilgio IPv6 antraštę ir patikrina deklaruotą apkrovos ilgį. Grąžomas vaizdas skolinasi paketo prefiksą; vėlesni pakeitimai turėtų kuo greičiau pabaigti paskolą.

### `Ipv6View::should_keep`

Pagal paskirto adresą sprendžiama, ar išlaikyti. Lygiavertė nepriklausomam `should_keep(pkt, cfg)`, kuris tiesiog yra analizavimo ir sprendimo derinys.

### `Ipv6View::flow_hash`

Grąžina srauto hash'ą, naudojamą eilės atrankai ir srauto prilipimui išlaikyti. Išplėstos antraščių nekels klaidos – tik portų dalis bus laikoma neskaityma.

### `FlowKey`

GRO ir mux bendra srauto tapatybė. `FlowKey::new(src, dst)` sukuria raktą iš dviejų `u128` adresų, `addr_hash` grąžina adresų poros hash'ą, kurį mux srauto šviežias naudoja dėžių atrankai. Laukai priklauso vidiniam įgyvendinimui ir nepatenka į viešąją sąsają.

### `fill_l4_csum`

Fiksuoto ilgio IPv6 TCP/UDP paketams papildyti tikrinamąjį kodą. Priima tik transporto sluoksnio antraštes, kurias šis crate gali pilnai dekoduoti; kiti protokolai arba deformuoti paketai grąžina `false`.

### `GroTable::coalesce`

Vietoje agreguoja ir grąžina susagrupuotų skaičių. `coalesce_with(batch, udp)` kontroliuoja, ar agreguoti UDP; siuntimo keliam be UDP segmentų išsklaidymo susitarimo turėtų perduoti `false`.

### `gso_split` / `gso_split_with`

Pagal aprašiklį skaido super-paketo ir prideda prie išvesties partijos. Pagal numatymą naudojami 128/32 baitynių rezervai; jei eilė pažadėjo kitokią geometriją, naudoti `gso_split_with`.

### `GSO_SEG_MAX`

Vieno `gso_split` išskleidimo fragmentų skaičiaus riba, fiksuota 2048.

### `wire_ready`

Visus GSO ar laukiančius tikrinamojo kodo paketus partijoje perrašo į tiesiogiai išsiunčiamus įprastus paketus. Nebūnant išsklaidymo paketų, kaštai – tik vienas aprašiklio patikrinimas per paketą.

### Tikrinamųjų kodų pagalbinės funkcijos

- `inet_csum(data, initial)`: baitynių seka pagal RFC 1071 kaupiama į kviestuvo 64-bit pradinę sumą.
- `csum_fold(acc)`: 64-bit kaupiklis sulenkiamas į 16-bit pirmojo komplemento sumą.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: IPv6 pseudo-antrašties dalinė suma.
- `compute_partial_csum(...)`: grąžina tikrinamojo kodo sėklą, kurią išsklaidymo įrenginys gali tiesiogiai tęsti.

### Protokolo konstantos

`IPV6_HDR_LEN` yra 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` yra atitinkamai 6, 17, 58 – naudojami paketų konstravimui ir analizavimo sprendimams.

### Geometrijos ir filtravimo pagalbinės funkcijos

- `block_byte(headroom, tailroom, mtu)`: grąžina šios geometrijos atitinkamo poolo bloko baitynių skaičių, netelpant – `None`.
- `block_cap(headroom, tailroom, mtu)`: grąžina to poolo bloko apkrovos talpą, atėmus antraščių ir uodegų rezervus, netelpant – `None`.
- `cfg_fits_block(headroom, tailroom, mtu)`: patikrina, ar gaunančių paketų geometrija telpa į didžiausią poolo bloką, įskaičiuojant fiksuoto ilgio IPv6 antraštę.
- `max_block_byte()`: poolo bloko riba.
- `should_keep(pkt, cfg)`: analizuoja ir sprendžia, ar paketas turi būti išlaikytas; `FilterCfg::strict()` meta grandinės lokalinius ir multicast paskirto adresus.

### Testų paketų konstruktoriai

`test-util` savybė eksportuoja `udp6`, `udp6_flow`, `tcp6` ir `echo_swap`. Jie sukuria tikrinamojo kodo teisingus paketus, skirtus testams, pavyzdžiams ir bazinių našumo testų komplektams, į release build nepatenka.

## Priklausomybės

- [itun_trait](https://crates.io/crates/itun_trait): paketų ir partijų sutartis, `PktMeta` bei `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): puslapio išlygintų bloko poolas ir dydžio kategorijos.
- [ihash](https://crates.io/crates/ihash): srauto hash.

## Atlikimo vertinimo detalės

${ ./bench/detail.md }
