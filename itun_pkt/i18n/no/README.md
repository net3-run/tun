# itun_pkt

Pakkepool, hodeparsing, støyfiltrering, kontrollsum og GRO/GSO-motor for ren IPv6 virtuelt nettverkskort.

Plattformens bakende bruker den til inngående og utgående pakker; virtuelt nettverkslag bruker den til innkapsling og segmentering. Begge sidene deler samme buffergeometri og unngår at lasten flyttes eller nullstilles i den varme stien.

Enkeltkjernet minnepool basert på [hio_buf](https://crates.io/crates/hio_buf), som allokere i sidejusterte blokkstørrelser.

## Ytelsesprøving

${ ./bench.md }

## Kjernefunksjoner

### Nullstillingsfrie buffere

`PktPool` innsnevrer `hio_buf::BufPool` til de fire størrelsesnivåene som pakker krever; én `alloc_one` fullfører allokeringen.

`PktBuf` registrerer laststart, lengde og initialisert intervall `init_lo..init_hi`. Nye blokker nullstilles ikke; kun når API-et må eksponere uinitialiserte byte som `&[u8]` utfylles de tilsvarende grensene, slik at mottaksstien i det hele tatt ikke genererer nullstillingsforbruk.

Hode- og halereservering er begge pekerforløyinger: redigeringer i `push_head` / `pull_head` og `push_tail` / `pull_tail` flytter ikke lasten; `spare_head_mut` og `spare_tail_mut` skriver direkte til reservasjonsområdet før innsending.

Standard hodereservering er 128 byte, halereservering 32 byte, og fortiltatt 64 plasser per batch. `block_byte` returnerer poolblokkstørrelsen den gitte geometrien lander i; `block_cap` returnerer lastkapasiteten for samme blokk etter fratrekk av hode- og halereservering; `cfg_fits_block` avgjør om mottaksgeometrien rommer i største poolblokk (inkl. fastlengde-IPv6-hode); `max_block_byte` gir øvre gren for poolblokk.

### Parsing og filtrering

`Ipv6View::parse` utfører én grenseinspeksjon av fastlengde-IPv6-hodet og beskårer synet etter lastlengden deklarert i hodet; returnerer `None` dersom versjonen ikke er 6 eller deklarert lengde overskrider bufferen.

`flow_hash` hasher kun felter som ikke varierer per pakke: strømmerke, kilde-/måladresse, neste hode, samt TCP/UDP/SCTP-portene rett etter fastlengdehodet. Lastlengde, trafikkklasse og hoppelengde medtas ikke, slik at pakker av ulike størrelser i samme strøm havner i samme kø.

Lesing av porter krever at transportlagets hode følger umiddelbart etter fastlengdehodet; ved utvidede hoder returnerer `src_port` og `dst_port` `None` uten å gå gjennom hodene.

`should_keep` filtrerer kun på måladresse, siden måladressen avgjør om pakken skal til vertsmaskinen. `FilterCfg::strict` forkaster både `fe80::/10` og `ff00::/8`; ikke-IPv6-pakker forkastes alltid.

### Strømidentitet

`FlowKey` er strømidentiteten delt mellom GRO og mux. `FlowKey::new(src, dst)` bygger en nøkkel med kun adresset (to `u128`-adresser); `addr_hash` returnerer hashen til adresseparet, som mux-strømburet bruker for å velge gruppering. Feltene tilhører intern implementasjon og inngår ikke i det offentlige grensesnittet.

### Kontrollsum

Kontrollsummen er implementert etter RFC 1071: 32-biters ord i nativ endi summert på åtte paralelle `u64`-akkumulatorer, deretter foldet til 16 bit. Dette unngår lange avhengighetskjeder og letter automatisk vektorisering.

- `inet_csum` summerer en bytegruppe inn i det initiale summeverdi som kalleren gir.
- `ipv6_pseudo_sum` summerer IPv6-pseudohodet; `compute_partial_csum` returnerer en delsum som avlastningsenheten kan fortsette beregningen med direkte.
- `fill_l4_csum` aksepterer TCP/UDP-pakker med fastlengde-IPv6, nullstiller kontrollsumfeltet på plass og skriver inn den fullstendige verdien. Returnerer `false` uten endringer ved avkortet hode, selvmotsigende lengdefelt eller uppisert protokoll.
- Hvis beregningen gir 0, skrives `0xffff` for å unngå at motsiden tolker nullfeltet som «kontrollsum ikke aktivert».

### Mottaksaggregering

`GroTable::coalesce` slår sammen segmenter fra samme strøm lineært innenfor en batch basert på seksplet (inkl. `NetId`), bevarer den opprinnelige rekkefølgen for levende pakker, og returnerer antallet som ble slått sammen.

Kun TCP-ACK-segmenter med data slås sammen; håndtrykk, koblingsbrudd og segmenter med andre flagg medtas ikke. UDP slås ikke sammen som standard; `coalesce_with(batch, true)` aktiverer det, til for sendestier med forhandlet UDP-segmentavlastning.

Aggregeringen respekterer IPv6s 16-biters lastlengdegrense og poolblokkens øvre gren: ved overskridelse avsluttes den gjeldende aggregeringen, og påfølgende segmenter blir et nytt aggregeringssjef. Hver endret aggregering beregner transportlagets kontrollsum én gang ved batcheslutt; uendrede pakker beholder sin opprinnelige kontrollsum.

`UDP_GSO_SEG_MAX` er kjernens maks antall segmenter den aksepter i én UDP-GSO-superpakke (64 i eldre kjerner); sendingssidens aggregering skal ikke overskride denne.

### Sendesegmentering

`gso_split` deler en TCP/UDP-superpakke i henhold til `PktMeta::gso_size` og legger segmentene til i utfordingsbatchen; det siste segmentet tar de gjenværende byte. Hvert segment arver `net_id` og `flow_hash` fra kildepakken og renser GSO-deskriptoren. `gso_split_with` tillater å spesifisere hode- og halereservering per segment, slik at køen kan innfri sin egen geometriavtale.

`GSO_SEG_MAX` begrenser antall segmenter per utvidning for å unngå at en svært liten `gso_size` forblir én pakke til tusenvis av allokeringer. En superpakke med null last genererer fortsatt én vanlig pakke. TCP-segmentering øker sekvensnummeret; kun det siste segmentet beholder `FIN`/`PSH`, og første segmentet beholder `CWR`.

Ved segmenteringssvikt finnes allerede tilføyde ledende segmenter i utfordingsbatchen; kalleren må rulle tilbake eller forkaste batchen og kan ikke sette halvferdige pakker i drift.

`wire_ready` skriver om hele batchen til en form som kan sendes direkte uten avlastningsenhet: superpakker erstattes av segmenter i opprinnelig rekkefølge, og ventende kontrollsummer fullføres på plass. Pakker som ikke kan skrives om fjernes fra batchen i stedet for at hele runden feiler, siden hver gjenværende pakke må kunne settes i drift uendret. Når batchen ikke inneholder avlastningspakker, utføres kun én deskriptorinspeksjon uten at data berøres.

### Testverktøy

`test-util`-egenskapen gir kontrollsumkorrekte pakkebygger for `udp6`, `udp6_flow` og `tcp6`, samt `echo_swap` som bytter om adresser og porter og recalculatorer kontrollsummen. Tilgjengelig for test, eksempler og referansekiter.

## Bruk

Nedenforværende flyt er konsistent med `examples/pkt_pool.rs`: allokere én pakke fra poolen, skrive IPv6/UDP-last, parsere hodet, deretter fullføre kontrollsummen.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("Ikke en IPv6-pakke")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Kontrollsumfeltet var opprinnelig null; fill_l4_csum fullfører det på plass.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Kontrollsumregning feilet".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Grensesnitt

### `PktPool::alloc_one`

Velger minste tilgjengelige størrelsesnivå etter `headroom + tailroom + cap` og allokere en tom pakke. Returnerer `NoSpace` dersom alle tre er null, addisjon overflyter, eller ingen størrelsesnivå rommer det. Størrelsesnivå kan være større enn forespørselen; overskuddet legges til halereserveringen.

### `PktBuf::rx_buf_mut`

Returnerer en skrivbar vindu fra `head - prefix` til blokkens slutt; byte beholdes i tilstanden «muligvis uinitialisert». Bakenden plasserer kjernens letepenger direkte i dette vinduet uten forutgående nullstilling.

### `PktBuf::commit_rx`

Når mottaksoppgjøret returnerer, commit de faktisk skrevne `total` byte som last, og flytter startpunktet frem `prefix`. Dette er en `unsafe`-metode: ved return av `true` må kjernen ha initialisert de første `total` byte i vinduet.

### `PktBuf::put_payload`

Legg til en bytegruppe bakenden av lasten; skriver direkte til målområdet uten forutgående nullstilling. Returnerer `false` ved utilstrekkelig plass, og pakken forblir uendret.

### `PktBatch`

`new` fortiltater en batch med plasser; `with_capacity` tilpasser kapasiteten; `drain` og `drain_prefix` bevarer den underliggende vektoren og tømmer elementene; `retain` holder på plass pakker som oppfyller betingelsene. Batchen implementerer samtidig `TunBatch`, slik at `alloc_one` kan allokere direkte fra tilhørende pool.

### `Ipv6View::parse`

Parser fastlengde-IPv6-hodet og bekrefter den deklarerte lastlengden. Det returnerte synet låner prefikset til pakken; påfølgende lesing/skriving bør avslutte lånet så tidlig som mulig.

### `Ipv6View::should_keep`

Avgjør om pakken skal beholdes basert på måladresse. Ekvivalent med den fristående `should_keep(pkt, cfg)`, som kun er kombinasjonen av parsing og vurdering.

### `Ipv6View::flow_hash`

Returnerer strøm-hashen, brukt for køvalg og strømaffinitet. Utvidede hoder gir ikke feil; portdelen behandles bare som ulesbar.

### `FlowKey`

Strømidentitet delt mellom GRO og mux. `FlowKey::new(src, dst)` bygger en nøkkel med kun adresset (to `u128`-adresser); `addr_hash` returnerer hashen til adresseparet, brukt av mux-strømburet for gruppering. Feltene er intern implementasjon, ikke del av det offentlige grensesnittet.

### `fill_l4_csum`

Fullfører kontrollsum for TCP/UDP-pakker med fastlengde-IPv6. Aksepterer kun transportlagshoder denne crate kan dekoder fullstendig; andre protokoller eller deformerte pakker returnerer `false`.

### `GroTable::coalesce`

Aggregerer på plass og returnerer sammenslåingsantallet. `coalesce_with(batch, udp)` styrer om UDP skal slås sammen; sendestier uten forhandlet UDP-segmentavlastning bør sende `false`.

### `gso_split` / `gso_split_with`

Deler superpakke etter deskriptor og legger segmentene til i utfordingsbatchen. Standard er 128/32 byte reservering; bruk `gso_split_with` når køen forplikter seg til annen geometri.

### `GSO_SEG_MAX`

Maks antall segmenter per utvidning av én `gso_split`, fastsatt til 2048.

### `wire_ready`

Skriver om alle pakker i batchen med GSO eller ventende kontrollsum til vanlige pakker som kan settes i drift direkte. Uten avlastningspakker er kostnaden kun én deskriptorinspeksjon per pakke.

### Kontrollsumhjelpsfunksjoner

- `inet_csum(data, initial)`: summerer en bytegruppe inn i kallerens 64-biters initiale sum i henhold til RFC 1071.
- `csum_fold(acc)`: folder en 64-biters akkumulator til en 16-biters komplementsum.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: delsum for IPv6-pseudohodet.
- `compute_partial_csum(...)`: returnerer en kontrollsumfrø som avlastningsenheten kan fortsette beregningen med.

### Protokollkonstanter

`IPV6_HDR_LEN` er 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` er henholdsvis 6, 17, 58, brukt for pakkebygging og parsingavgjørelser.

### Geometri- og filterhjelpsfunksjoner

- `block_byte(headroom, tailroom, mtu)`: returnerer antall byte i poolblokk denne geometrien lander i; `None` dersom den ikke rommes.
- `block_cap(headroom, tailroom, mtu)`: returnerer lastkapasiteten for denne poolblokken etter fratrekk av hode- og halereservering; `None` dersom den ikke rommes.
- `cfg_fits_block(headroom, tailroom, mtu)`: avgjør om mottaksgeometrien rommer i største poolblokk, med fastlengde-IPv6-hodet medregnet.
- `max_block_byte()`: øvre gren for poolblokk.
- `should_keep(pkt, cfg)`: parser og avgjør om en pakke skal beholdes; `FilterCfg::strict()` forkaster link-lokale og multikast-måladresse.

### Testpakkebygger

`test-util`-egenskapen eksporterer `udp6`, `udp6_flow`, `tcp6` og `echo_swap`. De genererer kontrollsumkorrekte pakker for gjenbruk i tester, eksempler og referansekiter; de inngår ikke i utgavebygget.

## Avhengigheter

- [itun_trait](https://crates.io/crates/itun_trait): avtale for pakker og batcher, `PktMeta` og `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): sidejustert blokkpool og størrelsesnivå.
- [ihash](https://crates.io/crates/ihash): strøm-hash.

## Detaljert ytelsesprøving

${ ./bench/detail.md }
