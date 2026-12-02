# itun_pkt

Paketpool, huvudtolkning, brusfiltrering, kontrollsummor samt GRO/GSO-motor avsedda för virtuella nätverkskort med ren IPv6.

Plattformbackenden använder den för att hantera mottagning och sändning av paket, medan virtuella nätverk använder den för att realisera kapsling och segmentering; båda sidorna delar samma buffertgeometri och undviker därmed att flytta eller nollställa lasten i den kritiska vägen.

En kärnningsbaserad minnespool baserad på [hio_buf](https://crates.io/crates/hio_buf) med tilldelning i sidjusterade blockstorlekar.

## Prestandauteckning

${ ./bench.md }

## Kärnfunktioner

### Buffertar utan nollställning

`PktPool` begränsar `hio_buf::BufPool` till de fyra storleksklasser som paket kräver; en enda `alloc_one` slutför tilldelningen.

`PktBuf` sparas laststart, längd och initialiseringsintervallet `init_lo..init_hi`. Nya block nollställs inte; endast när en API behöver exponera oinitialiserade bytes som `&[u8]` kompletteras motsvarande gränser, vilket innebär att mottagningsvägen för paket helt undviker nollställningstrafik.

Huvud- och svansreserv är båda pekaroffseter; redigeringar genom `push_head` / `pull_head` respektive `push_tail` / `pull_tail` flyttar inte lasten, medan `spare_head_mut` och `spare_tail_mut` skriver direkt i reservområdet innan återskick.

Standardreserv är 128 byte i huvudet och 32 byte i svansen, med en förhandsanlagd batch på 64 platser. `block_byte` returnerar storleken på det poolblock som en given geometri faller i, `block_cap` returnerar lastkapaciteten för samma block efter avdrag för huvud- och svansreserv, `cfg_fits_block` avgör om mottagningsgeometrin ryms i det största poolblocket (inklusive IPv6:s fastlängds huvud) och `max_block_byte` anger poolblockets övre gräns.

### Tolkning och filtrering

`Ipv6View::parse` utför en gränskollning av det fastlängds IPv6-huvudet och avskär vyn enligt den i huvudet deklarerade lastlängden; returnerar `None` om versionen inte är 6 eller om den deklarerade längden överstiger bufferten.

`flow_hash` hashar endast fält som inte varierar per enskilt paket: flödesmärkning, käll- respektive måladress, nästa huvud, samt TCP/UDP/SCTP-portar direkt efter det fastlängds huvudet. Lastlängd, trafikklass och hopräknare ingår inte, så paket av olika storlekar inom samma flöde hamnar i samma kö.

Portläsning förutsätter att transportlags-huvudet direkt följer det fastlängds huvudet; vid utökade huvuden returnerar `src_port` respektive `dst_port` `None` utan att utföra huvudskanning.

`should_keep` filtrerar enbart på måladress eftersom det är måladressen som avgör om paketet riktar sig till denna maskin. `FilterCfg::strict` kasserar både `fe80::/10` och `ff00::/8`; icke-IPv6-paket kasseras alltid.

### Flödesidentitet

`FlowKey` är den flödesidentitet som delas mellan GRO och mux. `FlowKey::new(src, dst)` bygger en nyckel som enbart innehåller adressparen från två `u128`-adresser; `addr_hash` returnerar haschen för adressparen, vilket mux-flödeskachen använder för att välja grupp. Fälten är internt implementationsspecifika och ingår inte i det publika gränssnittet.

### Kontrollsummor

Kontrollsumme-implementationen följer RFC 1071 och summerar 32-bitarsord med native-endianordning på åtta parallella `u64`-ackumuleringskanaler, varefter resultatet fälls ihop till 16 bitar; detta undviker långa beroendekedjor och underlättar automatisk vektorisering.

- `inet_csum` ackumulerar ett byteintervall till den initialsumma som anroparen anger.
- `ipv6_pseudo_sum` ackumulerar IPv6:s pseudohuvud; `compute_partial_csum` returnerar den partielsumma som en offloadenhet kan fortsätta beräkna direkt.
- `fill_l4_csum` accepterar TCP/UDP-paket med fastlängds IPv6, nollställer kontrollsumfefältet in-place och skriver det fullständiga värdet; returnerar `false` utan att ändra paketet om huvudet är avskuret, om längdfältet är inkoherent eller om protokollet inte stöds.
- Vid ett beräkningsresultat av 0 skrivs `0xffff` för att motparten inte ska tolka ett nollfält som "ickeaktiverad kontrollsumma".

### Mottagningsaggregering

`GroTable::coalesce` slår ihop segment i samma flöde linjärt inom en batch baserat på sexpletet (inklusive `NetId`), bevarar den ursprungliga ordningen för överlevande paket och returnerar antalet som slagits ihop.

Endast TCP-ACK-segment med data slås ihop; segment för handshake, disconnect samt segment med andra flaggor ingår inte. UDP slås inte ihop som standard; det aktiveras endast via `coalesce_with(batch, true)`, avsett för sändningsvägen där UDP-segmenteringsoffload har förhandlats.

Aggregeringen respekterar IPv6:s 16-bitars lastlängdsgräns och poolblockets övre gräns: vid överskridande avslutas aktuell aggregation och efterföljande segment blir ett nytt aggregeringshuvud. Varje modifierad aggregation beräknar transportlagskontrollsumma en enda gång vid batchslut; omodifierade paket behåller sin ursprungliga kontrollsumma.

`UDP_GSO_SEG_MAX` är kärnans gräns för antal segment i en enskild UDP GSO-superpacket (äldre kärnor använder 64); sändningssidans aggregation bör inte överstiga denna gräns.

### Sändningssegmentering

`gso_split` delar upp ett TCP/UDP-superpacket enligt `PktMeta::gso_size` och lägger till segmenten i utmatningsbatchen; sista segmentet får de återstående byte. Varje segment ärvs `net_id` och `flow_hash` från källpaketet och GSO-deskriptorn tas bort. `gso_split_with` gör det möjligt att ange huvud- och svansreserv per segment, så att kön kan uppfylla sin egen geometriförbindelse.

`GSO_SEG_MAX` begränsar antalet segment vid en utveckling för att undvika att en mycket liten `gso_size` expanderas ett paket till hundratusentals tilldelningar. Ett superpacket med noll last genererar fortfarande ett vanligt paket. TCP-segment ökar sekvensnumret och bevarar `FIN`/`PSH` endast i sista segmentet; första segmentet bevarar `CWR`.

Vid segmenteringsmisslyckande finns redan tillagda ledsegment kvar i utmatningsbatchen; anroparen måste rulla tillbaka eller kassera batchen och får inte sända en halvfärdig.

`wire_ready` skriver om hela batchen till form som kan sändas direkt utan offloadenhet: superpaket ersätts i originalordning med segment och väntande kontrollsummer slutförs in-place. Paket som inte kan skrivas om tas bort från batchen istället för att hela cykeln misslyckas, eftersom varje återstående paket måste kunna sändas som det är. Om batchen inte innehåller offloadpaket utförs enbart en deskriptorkoll utan att datan berörs.

### Testverktyg

`test-util`-egenskapen tillhandahåller kontrollsummekorrekta `udp6`, `udp6_flow` och `tcp6`-paketskapare samt `echo_swap` som byter adresser och portar och omberäknar kontrollsumman, avsedda att delas mellan tester, exempel och prestandasuites.

## Användning

Nedan följer samma flöde som i `examples/pkt_pool.rs`: tilldelar ett paket ur poolen, skriver IPv6/UDP-last, tolkar huvudet och kompletterar sedan kontrollsumman.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("Ej IPv6-paket")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Kontrollsumfefältet är ursprungligen noll; fill_l4_csum kompletterar in-place.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Misslyckad kontrollsumma".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Gränssnitt

### `PktPool::alloc_one`

Väljer minsta tillgängliga storleksklass baserat på `headroom + tailroom + cap` och tilldelar ett tomt paket. Om alla tre är noll, om additionen överskrider eller om ingen klass kan rymma det, returneras `NoSpace`. Storleksklassen kan vara större än begärningen; överskottet läggs in i svansreserven.

### `PktBuf::rx_buf_mut`

Returnerar en skrivbar fönster från `head - prefix` till blockets änd, där byte är i ett "eventuellt oinitialiserat" tillstånd. Backend placera kärnans läspokare direkt i fönstret utan att först nollställa.

### `PktBuf::commit_rx`

Efter mottagningsanropet återskickas de faktiskt skrivna `total` byte som last och startpositionen flyttas fram med `prefix`. Detta är en `unsafe`-metod: när `true` returneras måste kärnan ha initialiserat de första `total` byte i fönstret.

### `PktBuf::put_payload`

Lägger till ett byteintervall i lastens svans genom att direkt skriva till målet utan att först nollställa. Returnerar `false` utan att ändra paketet om det inte finns tillräckligt med utrymme.

### `PktBatch`

`new` förhandsanlagrar en batch med platser, `with_capacity` anger anpassad kapacitet; `drain` respektive `drain_prefix` bevarar den underliggande vektorn och töjer elementen; `retain` behåller in-place de paket som uppfyller villkoret. Batch implementerar också `TunBatch`, vilket innebär att `alloc_one` kan tilldelas direkt från tillhörande pool.

### `Ipv6View::parse`

Tolkar det fastlängds IPv6-huvudet och verifierar den deklarerade lastlängden. Det returnerade vyn lånar paketets prefix; efterföljande läsning/skrivning bör avsluta lånet så snart som möjligt.

### `Ipv6View::should_keep`

Avgör om ett paket ska behållas baserat på måladressen. Ekvivalent med det fristående `should_keep(pkt, cfg)`, vilket enbart är en kombination av tolkning och bedömning.

### `Ipv6View::flow_hash`

Returnerar flödeshaschen, avsedd för köval och flödesaffinitet. Utökade huvuden ger inget fel; portdelen behandlas enbart som oläsbar.

### `FlowKey`

Flödesidentitet som delas mellan GRO och mux. `FlowKey::new(src, dst)` bygger en nyckel som enbart innehåller adressparen från två `u128`-adresser; `addr_hash` returnerar haschen för adressparen, vilket mux-flödeskachen använder för bucketning. Fälten är internt implementationsspecifika och hör inte till det publika gränssnittet.

### `fill_l4_csum`

Kompletterar kontrollsumma för TCP/UDP-paket med fastlängds IPv6. Accepterar enbart transportlags-huvuden som det aktuella crate:et kan dekodera fullständigt; andra protokoll eller felformade paket returnerar `false`.

### `GroTable::coalesce`

Slår ihop in-place och returnerar antalet som slagits ihop. `coalesce_with(batch, udp)` styr om UDP ska slås ihop; sändningsvägen där UDP-segmenteringsoffload inte förhandlats bör skicka `false`.

### `gso_split` / `gso_split_with`

Delar upp superpacket enligt deskriptorn och lägger till i utmatningsbatchen. Standardreserv är 128/32 byte; vid andra geometriförbindelser från kön, använd `gso_split_with`.

### `GSO_SEG_MAX`

Övre gräns för segment vid en enskild `gso_split`-utveckling, fastställd till 2048.

### `wire_ready`

Skriver om alla paket i batchen med GSO eller väntande kontrollsumma till vanliga paket redo att sändas. Utan offloadpaket är kostnaden enbart en deskriptorkoll per paket.

### Kontrollsumme-hjälpfunktioner

- `inet_csum(data, initial)`: ackumulerar ett byteintervall enligt RFC 1071 till anroparens 64-bitars initialsumma.
- `csum_fold(acc)`: fäller ihop en 64-bitars ackumulator till 16-bitars komplement summa.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: partielsumma för IPv6:s pseudohuvud.
- `compute_partial_csum(...)`: returnerar kontrollsummesemod som en offloadenhet kan fortsätta beräkna.

### Protokollkonstanter

`IPV6_HDR_LEN` är 40; `PROTO_TCP`, `PROTO_UDP` och `PROTO_ICMPV6` är 6, 17 respektive 58, avsedda för paketskapning och tolkningsbedömningar.

### Geometri- och filtreringshjälpare

- `block_byte(headroom, tailroom, mtu)`: returnerar antalet byte i det poolblock som geometrin faller i; `None` om den inte ryms.
- `block_cap(headroom, tailroom, mtu)`: returnerar lastkapaciteten för poolblocket efter avdrag för huvud- och svansreserv; `None` om den inte ryms.
- `cfg_fits_block(headroom, tailroom, mtu)`: avgör om mottagningsgeometrin ryms i det största poolblocket, med IPv6:s fastlängds huvud medräknat.
- `max_block_byte()`: poolblockets övre gräns.
- `should_keep(pkt, cfg)`: tolkar och avgör om ett paket bör behållas; `FilterCfg::strict()` kasserar länkslokala och multicast-måladdresser.

### Testpaketskapare

`test-util`-egenskapen exporterar `udp6`, `udp6_flow`, `tcp6` och `echo_swap`. De genererar paket med korrekta kontrollsummer, avsedda att återanvändas i tester, exempel och prestandasuites, och ingår inte i releases byggnader.

## Beroenden

- [itun_trait](https://crates.io/crates/itun_trait): kontrakt för paket och batch, `PktMeta` och `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): sidjusterad blockpool och storleksklasser.
- [ihash](https://crates.io/crates/ihash): flödeshash.

## Prestandauteckning – detaljer

${ ./bench/detail.md }
