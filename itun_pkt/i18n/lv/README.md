# itun_pkt

Pakšu pools, galvju parsēšana, trokšņu filtrēšana, kontroles summas un GRO/GSO dzinējs, paredzēts tīri IPv6 virtuālām adapteru kartēm.

Platformas aizmugurējie gali izmanto to ienākošo un izejošo pakšu pārnesei, virtuālās tīkli — enkapsulēšanai un segmentācijai; abas puses dalās vienādā buferu ģeometrijā, lai karajā maršrutā nebūtu jāpārvieto vai jānotīra slodze.

Vienkodola atmiņas pools, balstīts uz [hio_buf](https://crates.io/crates/hio_buf), ar pie blokiem izlīdzināta līmeņa sadalījumu.

## Veiktspējas novērtējums

${ ./bench.md }

## Pamatfunkcionalitāte

### Buferi bez notīrīšanas

`PktPool` sašaurina `hio_buf::BufPool` līdz četriem izmēra līmeņiem, kas nepieciešami paksām, un vienu `alloc_one` izsaukumu pilnveido piešķiršanu.

`PktBuf` fiksē slodzes sākumu, garumu un inicializēto apgabalu `init_lo..init_hi`. Jauni bloki netiek notīrīti; atbilstošas robežas tiek aizpildītas tikai tad, ja API ir jāatklāj neinizializēti bajti kā `&[u8]`, tāpēc ienākošo pakšu maršruts pilnībā izvairās no notīrīšanas plūsmas.

Sākotnējās un beigu rezerves ir rādītāja nobīdes: `push_head` / `pull_head` un `push_tail` / `pull_tail` redakcijas nepārvieto slodzi, bet `spare_head_mut` un `spare_tail_mut` tieši raksta rezervētajās zonās pirms apstiprināšanas.

Noklusējuma sākotnējā rezerve ir 128 baiti, beigu rezerve — 32 baiti, viena partija iepriekš piesaka 64 slotus. `block_byte` atgriež poola bloka izmēru dotajai ģeometrijai, `block_cap` atgriež tā paša bloka slodzes jaudu pēc sākotnējās un beigu rezerves atņemšanas, `cfg_fits_block` pārbauda, vai ienākošo pakšu ģeometrija iekļaujas lielākajā poola blokā (ieskaitot fiksētā garuma IPv6 galvi), `max_block_byte` norāda poola bloka augšējo robežu.

### Parsēšana un filtrēšana

`Ipv6View::parse` veic vienu robežu pārbaudi fiksētā garuma IPv6 galvei un atgriež skatu atbilstoši galvē deklarētajam slodzes garumam; atgriež `None`, ja versija nav 6 vai deklarētais garums pārsniedz buferi.

`flow_hash` hašē tikai laukus, kas nemainās atsevišķai paksai: plūsmas etiķeti, avota/mērķa adreses, nākamo galvi, kā arī TCP/UDP/SCTP portus tieši aiz fiksētās galves. Slodzes garums, datu plūsmas klase un hopu skaits netiek iekļauti, tāpēc vienā plūsmā atšķirīga izmēra pakses nokrīt vienā kārtā.

Portu lasīšana prasa, lai pārraides slāņa galve atrodas tieši aiz fiksētās galves; ar paplašinātajām galvēm `src_port` un `dst_port` atgriež `None`, bez galvu izsekošanas.

`should_keep` filtrē tikai pēc mērķa adreses, jo mērķa adrese nosaka, vai paksa ir adresēta šai mašīnai. `FilterCfg::strict` izmet gan `fe80::/10`, gan `ff00::/8`; ne-IPv6 pakses vienmēr tiek izmestas.

### Plūsmas identitāte

`FlowKey` ir plūsmas identitāte, ko lieto gan GRO, gan mux. `FlowKey::new(src, dst)` no divām `u128` adresēm izveido atslēgu, kas satur tikai adreses pāri; `addr_hash` atgriež adreses pāra hašu, ko mux plūsmas kešatmiņa izmanto grupu izvēlei. Lauki pieder iekšējai implementācijai un nav daļa no publiskā interfeisa.

### Kontroles summas

Kontroles summas implementācija saskaņā ar RFC 1071 saskaita 32 bitu vārdus ar natīvo bajtu kārtību 8 paralēlos `u64` kumulācijas kanālos, tad saliek 16 bitos, izvairoties no ilgām atkarību ķēdēm un atvieglojot automātisko vektorizāciju.

- `inet_csum` kumulē bajtu diapazonu izsaucēja dotajā sākotnējā summā.
- `ipv6_pseudo_sum` kumulē IPv6 pseidogalvi; `compute_partial_csum` atgriež daļsummu, ko offload ierīce var turpināt tieši.
- `fill_l4_csum` pieņem TCP/UDP pakses ar fiksētā garuma IPv6, tiešajā vietā notīra kontroles summas lauku un ieraksta pilnīgo vērtību; atgriež `false` un nemaina paksu, ja galve ir nepilnīga, garuma lauki ir savstarpēji pretrunīgi vai protokols netiek atbalstīts.
- Ja aprēķina rezultāts ir 0, tiek ierakstīts `0xffff`, lai otrā puse nesaprastu nulles lauku kā „kontroles summa nav aktivizēta".

### Ienākošo pakšu agregēšana

`GroTable::coalesce` vienas partijas ietvaros lineāri apvieno tās pašas plūsmas segmentus pēc sešu kopas (ieskaitot `NetId`), saglabājot izdzīvojušo pakšu sākotnējo kārtu un atgriežot apvienoto segmentu skaitu.

Apvieno tikai TCP ACK segmentus ar datiem; saskaņošanas fāze, ķēdes pārrāvumi un segmenti ar citiem karognēsieniem netiek iekļauti. UDP noklusēti neapvieno; aktivizē ar `coalesce_with(batch, true)`, kas paredzēts sūtīšanas maršrutiem ar saskaņotu UDP segmentācijas offload.

Agregēšana ievēro IPv6 16 bitu slodzes garuma robežu un poola bloka robežu: pārsniedzot robežu, pašreizējā agregācija beidzas un nākamie segmenti kļūst par jaunas agregācijas sākumu. Katra mainītā agregācija pārrēķina pārraides slāņa kontroles summu tikai reizi partijas beigās; nemainītās pakses saglabā sākotnējo kontroles summu.

`UDP_GSO_SEG_MAX` ir kodola pieņemtais segmentu skaita ierobežojums vienā UDP GSO superpakā (vecajos kodoljos 64); sūtīšanas puses agregācijai nedrīkst to pārsniegt.

### Sūtīšanas segmentācija

`gso_split` sadala TCP/UDP superpaksu saskaņā ar `PktMeta::gso_size` un pievieno izejas partijai; pēdējais segments saņem atlikušos baitus. Kats segments manto avota pakses `net_id` un `flow_hash` un notīra GSO deskriptoru. `gso_split_with` ļauj norādīt katra segmenta sākotnējo un beigu rezervi, lai kārta varētu izpildīt savu ģeometrijas apņemšanos.

`GSO_SEG_MAX` ierobežo vienas izvēršanas segmentu skaitu, lai ļoti maza `gso_size` neizplatītu vienu pakšu par desmitiem tūkstošu piešķiršanu. Nulles slodzes superpaksa joprojām rada vienu parasto paksu. TCP segmentācija palielina secības numurus, `FIN`/`PSH` saglabā tikai pēdējā segmentā, bet pirmajā — `CWR`.

Segmentācijas kļūdas gadījumā jau pievienotie priekšējie segmenti paliek izejas partijā; izsaucējam ir jāatceļ vai jāizmet tā partija — pusbeidzta rezultāta nedrīkst nosūtīt uz vadi.

`wire_ready` pārveido visu partiju formā, ko var tieši nosūtīt bez offload ierīces: superpakses tajā pašā kārtā tiek aizstātas ar segmentiem, gaidāmās kontroles summas tiek pabeigtas tiešajā vietā. Nespējamas pārrakstīšanas pakses tiek izņemtas no partijas, nevis nēsana visu apstrādi, jo katrai atlikušai paksai ir jābūt gatvai nosūtīšanai tā kā ir. Ja partijā nav offload pakšu, tiek veikta tikai viena deskriptora pārbaude, dati netiek skarti.

### Testa rīki

`test-util` funkcija piedāvā `udp6`, `udp6_flow`, `tcp6` pakšu būvētavas ar pareizām kontroles summām, kā arī `echo_swap`, kas apmaina adreses un portus un pārrēķina kontroles summas; koplietojams testiem, piemēriem un bāzes līnijas komplektiem.

## Lietošana

Zemākā plūsmas kārta atbilst `examples/pkt_pool.rs`: piešķirt paksu no poola, ierakstīt IPv6/UDP slodzi, parsēt galvi un pabeigt kontroles summu.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("nav IPv6 paksa")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Kontroles summas lauks sākotnēji ir nulle; fill_l4_csum to pabeidz tiešajā vietā.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("kontroles summas aprēķina kļūda".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interfeiss

### `PktPool::alloc_one`

Izvēlas mazāko pieejamo izmēra līmeni atbilstoši `headroom + tailroom + cap` un piešķir tukšu paksu. Atgriež `NoSpace`, ja visi trīs ir nulle, saskaitā ir pārpilde vai nevienam līmenim nav pietiekami vietas. Izmēra līmenis var pārsniegt pieprasījumu; lieko apvieno ar beigu rezervi.

### `PktBuf::rx_buf_mut`

Atgriež rakstāmu logu no `head - prefix` līdz bloka beigām; bajti paliek „visticamāk neinizializēta" stāvoklī. Aizmugurējais gals kodola lasīšanas rādītāju tieši ievieto šajā logā, iepriekš neatbrīvojot.

### `PktBuf::commit_rx`

Pēc ienākošās pakses izsaukuma atgriešanas faktiski ierakstītie `total` bajti tiek apstiprināti kā slodze, un sākumpunkts tiek nobīdīts par `prefix`. Tas ir `unsafe` metodis: atgriežot `true`, kodolam ir jābūt jau inicializējušiem šī loga pirmajiem `total` bajtiem.

### `PktBuf::put_payload`

Pievieno bajtu diapazonu slodzes beigai, tieši rakstot mērķa apgabalā bez iepriekšējas notīrīšanas. Ja vietas nav pietiekami, atgriež `false`; paksa paliek nomainīta.

### `PktBatch`

`new` iepriekš piešķir slotu partiju, `with_capacity` pielāgo jaudu; `drain` un `drain_prefix` saglabā pamatvektoru un iztīra elementus; `retain` vietā saglabā atbilstošās pakses. Partija vienlaikus implementē `TunBatch`, tāpēc `alloc_one` var tieši piešķirt no savas piederīgās poola.

### `Ipv6View::parse`

Parsē fiksētā garuma IPv6 galvi un pārbauda deklarēto slodzes garumu. Atgrieztais skats izmanto pakses prefiksu; nākamajām lasīšanas/rakstīšanas darbībām ir jābeidz aizņēmums pēc iespējas drīzāk.

### `Ipv6View::should_keep`

Nosaka, vai saglabāt, pēc mērķa adreses. Ekвівalents neatkarīgajam `should_keep(pkt, cfg)`, kas ir tikai parsēšanas un lēmuma kombinācija.

### `Ipv6View::flow_hash`

Atgriež plūsmas hašu, kas izmantojams kārta izvēlei un plūsmas blīvuma uzturēšanai. Paplašinātās galves nerada kļūdas; portu daļa vienkārši tiek uzskatīta par nelasāmu.

### `FlowKey`

Plūsmas identitāte, ko lieto gan GRO, gan mux. `FlowKey::new(src, dst)` no divām `u128` adresēm izveido atslēgu ar tikai adreses pāri; `addr_hash` atgriež adreses pāra hašu, ko mux plūsmas kešatmiņa izmanto bāku sadalei. Lauki pieder iekšējai implementācijai un nav publiskā interfeisa daļa.

### `fill_l4_csum`

Pabeidz kontroles summu TCP/UDP paksām ar fiksētā garuma IPv6. Pieņem tikai tos pārraides slāņa galvjus, kurus šis crate pilnībā spēj nokodēt; citi protokoli vai deformētas pakses atgriež `false`.

### `GroTable::coalesce`

Agregē tiešajā vietā un atgriež apvienoto skaitu. `coalesce_with(batch, udp)` nosaka, vai apvienot UDP; sūtīšanas maršrutiem bez saskaņota UDP segmentācijas offload jāievadīt `false`.

### `gso_split` / `gso_split_with`

Sadala superpakses pēc deskriptora un pievieno izejas partijai. Noklusēti izmanto 128/32 baitu rezerves; ja kārta apņemas citu ģeometriju, izmanto `gso_split_with`.

### `GSO_SEG_MAX`

Segmentu skaita robeža vienai `gso_split` izvēršanai, fiksēta pie 2048.

### `wire_ready`

Pārveido partijā visas pakses ar GSO vai gaidāmu kontroles summu pabeigšanu par parastām, uz vadi gatavām paksēm. Ja offload pakšu nav, izmaksas ir tikai viena deskriptora pārbaude katrai paksai.

### Kontroles summu palīgfunctijas

- `inet_csum(data, initial)`: saskaņā ar RFC 1071 kumulē bajtu diapazonu izsaucēja 64 bitu sākotnējā summā.
- `csum_fold(acc)`: saliek 64 bitu kumulātoru 16 bitu viena komplementa summā.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: IPv6 pseidogalves daļsumma.
- `compute_partial_csum(...)`: atgriež kontroles summas sēklu, ko offload ierīce var turpināt tieši.

### Protokola konstantes

`IPV6_HDR_LEN` ir 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` attiecīgi ir 6, 17, 58, izmantojami pakšu būvēšanā un parsēšanas lēmumos.

### Ģeometrijas un filtrēšanas palīgfunctijas

- `block_byte(headroom, tailroom, mtu)`: atgriež poola bloka baitu skaitu šai ģeometrijai; ja neatbilst, atgriež `None`.
- `block_cap(headroom, tailroom, mtu)`: atgriež šā poola bloka slodzes jaudu pēc sākotnējās un beigu rezerves atņemšanas; ja neatbilst, atgriež `None`.
- `cfg_fits_block(headroom, tailroom, mtu)`: pārbauda, vai ienākošo pakšu ģeometrija iekļaujas lielākajā poola blokā; fiksētā garuma IPv6 galve jau ieskaitīta.
- `max_block_byte()`: poola bloka augšējā robeža.
- `should_keep(pkt, cfg)`: parsē un nosaka, vai paksa ir jāglabā; `FilterCfg::strict()` izmet saites līmeņa un grupas mērķa adreses.

### Testu pakšu būvētavas

`test-util` funkcija eksportē `udp6`, `udp6_flow`, `tcp6` un `echo_swap`. Tās ģenerē pakses ar pareizām kontroles summām, koplietojamas testiem, piemēriem un bāzes līnijas komplektiem; neietekļojas izlaidēšanas uzbūvē.

## Atkarības

- [itun_trait](https://crates.io/crates/itun_trait): pakšu un partiju līgums, `PktMeta` un `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): pie blokiem izlīdzināta poola un izmēru līmeņu sadalījums.
- [ihash](https://crates.io/crates/ihash): plūsmas haše.

## Veiktspējas novērtējuma detaļas

${ ./bench/detail.md }
