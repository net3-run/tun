# itun_pkt

Pakkepool, header-parsing, støjfiltrering, checksum og GRO/GSO-motor for rene IPv6-virtuelle netkort.

Platformbagenden bruger det til at håndtere indgående og udgående pakker, mens det virtuelle netværk bruger det til at implementere indkapsling og segmentering; begge sider deler den samme buffergometri og undgår at flytte eller nulstille belastningen på den kritiske sti.

Singlecore-hukomspool baseret på [hio_buf](https://crates.io/crates/hio_buf), allokering i trin efter sidejusterede blokke.

## Ydelsestest

${ ./bench.md }

## Kerneevner

### Buffere uden nulstilling

`PktPool` indsnævrer `hio_buf::BufPool` til de fire størrelsesklasser, som pakker kræver; en enkelt `alloc_one` afslutter allocationen.

`PktBuf` registrerer startpunkt, længde og initialiseret interval `init_lo..init_hi` for belastningen; nye blokke nulstilles ikke – kun når API'et skal udsende ubehandlede byte som `&[u8]`, udfyldes de tilsvarende grænser, så indkommende pakkesti helt undgår nulstillingsstrøm.

Både head- og tail-reservering er pegeroffseter; redigeringer med `push_head` / `pull_head`, `push_tail` / `pull_tail` flytter ikke belastningen, mens `spare_head_mut` og `spare_tail_mut` skriver direkte til reserven før commit.

Standard head-reservering er 128 byte, tail-reservering er 32 byte, og en batch forudallokerer 64 slot; `block_byte` returnerer størrelsen på den poolblok, den angivne geometri falder ind under, `block_cap` returnerer belastningskapaciteten for samme blok efter fratrækning af head- og tail-reservering, `cfg_fits_block` afgør om indkommende geometri kan rummes i den største poolblok (inkl. IPv6 fastlængdeheader), og `max_block_byte` angiver poolblokkens øvre grænse.

### Parsing og filtrering

`Ipv6View::parse` udfører en grænkekontrol på den fastlængde IPv6-header og beskærer visningen efter den i headeren erklærede belastningslængde; returnerer `None`, hvis versionen ikke er 6 eller den erklærede længde overskrider bufferen.

`flow_hash` hasher kun felter, der ikke ændrer sig pr. pakke: flow-mærke, kilde/destination-adresse, næste header samt TCP/UDP/SCTP-portene straks efter den fastlængde header; belastningslængde, traffic class og hop count deltager ikke, så pakker af forskellige størrelser i samme flow lander i samme kø.

Læsning af port kræver, at transportlagsheader straks følger den fastlængde header; med udvidede headers returnerer `src_port` og `dst_port` `None` uden at udføre header-walk.

`should_keep` filtrerer kun efter destination-adresse, da den afgør, om pakken er bestemt for den lokale maskine; `FilterCfg::strict` forkaster både `fe80::/10` og `ff00::/8`, og ikke-IPv6-pakker forkastes altid.

### Flow-identitet

`FlowKey` er den fælles flow-identitet for GRO og mux; `FlowKey::new(src, dst)` bygger en nøgle, der kun indeholder adresseparet, ud fra to `u128`-adresser, `addr_hash` returnerer hash'en af adresseparet, som mux' flow-cache bruger til gruppevalg; felterne tilhører den interne implementering og indgår ikke i det offentlige interface.

### Checksum

Checksum-implementeringen summerer ifølge RFC 1071 32-bit ord i native byte-ordning over 8 parallele `u64`-akkumulationskanaler og folder derefter til 16 bit, hvilket undgår lange afhængighedskæder og letter automatisk vektorisering.

- `inet_csum` akkumulerer et byte-område ind i den initiale sum, som kalderen leverer.
- `ipv6_pseudo_sum` akkumulerer IPv6-pseudohedder; `compute_partial_csum` returnerer en partialsum, som offload-enheden kan fortsætte udregningen på.
- `fill_l4_csum` modtager TCP/UDP-pakker med fastlængde IPv6, nulstiller checksum-feltet in place og skriver den fulde værdi; returnerer `false` uden at ændre pakken, hvis headeren er beskåret, længdefelterne er modstridende eller protokollen ikke understøttes.
- Hvis beregningen giver 0, skrives `0xffff` for at undgå, at modtagerparten fortolker et nullfelt som "checksum ikke aktiveret".

### Modtagssamling

`GroTable::coalesce` samler lineært segmenter i samme flow baseret på seks-tuplen (inkl. `NetId`) inden for en batch, bevarer den oprindelige rækkefølge for de overlevende pakker og returnerer antallet af samledes segmenter.

Kun TCP ACK-segmenter med data samles; handshake, connection tear-down og segmenter med andre flags deltager ikke; UDP samles som standard ikke – `coalesce_with(batch, true)` aktiverer det til afsendelsessti, hvor UDP-segmentoffload er forhandlet.

Samling overholder IPv6's 16-bit belastningslængdegrænse og poolblokkens grænse: ved overskridelse afsluttes den aktuelle samling, og efterfølgende segmenter bliver nye samlingshoveder; hver ændret samling får transportlags-checksummen genberegnet én gang ved batch-slut, mens uændrede pakker beholder deres oprindelige checksum.

`UDP_GSO_SEG_MAX` er kernenes maksimumantal segmenter i en enkelt UDP GSO-superpakke (ældre kerner har 64); afsendelsessamling må ikke overskride denne grænse.

### Afsendelsessegmentering

`gso_split` deler en TCP/UDP-superpakke op efter `PktMeta::gso_size` og tilføjer segmenterne til output-batchen; det sidste segment får de resterende byte; hvert segment arver `net_id` og `flow_hash` fra kildepakken og får sin GSO-descriptor ryddet; `gso_split_with` tillader angivelse af head- og tail-reservering pr. segment, så køen kan opfylde sin egen geometritilsagnet.

`GSO_SEG_MAX` begrænser antallet af segmenter pr. expansion og undgår, at en meget lille `gso_size` forvandler en pakke til tusindvis af allocationer; en superpakke med nul belastning genererer stadig én almindelig pakke; TCP-segmentering inkrementerer sekvensnummer og bevarer kun `FIN`/`PSH` i det sidste segment, mens det første bevarer `CWR`.

Ved segmenteringsfejl eksisterer de forudgående segmenter, der allerede er tilføjet til output-batchen; kalderen skal rulle tilbage eller forkaste batchen og må ikke sende halvfærdige data online.

`wire_ready` omskriver hele batchen til en form, som kan sendes direkte uden offload-enhed: superpakker erstattes af segmenter i oprindelig rækkefølge, og manglende checksummer udregnes in place; pakker, der ikke kan omskrives, fjernes fra batchen i stedet for at hele runden fejler, da alle resterende pakker skal kunne sendes ubehandlede; hvis batchen ikke indeholder offload-pakker, udføres kun én descriptor-kontrol, og data røres ikke.

### Testværktøjer

`test-util`-featuret tilbyder pakkebyggere med korrekt checksum (`udp6`, `udp6_flow`, `tcp6`) samt `echo_swap`, der bytter adresse og port og genberegner checksummen – til deling mellem tests, eksempler og benchmarksuiter.

## Brug

Fløden nedenfor er i overensstemmelse med `examples/pkt_pool.rs`: alloker en pakke fra poolen, skriv IPv6/UDP-belastning, parse headeren og udfyld checksummen.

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

  // Checksum-feltet var oprindeligt nul; fill_l4_csum udfylder det in place.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Checksum-beregning fejlede".into());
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

Vælger den mindste tilgængelige størrelsesklasse efter `headroom + tailroom + cap` og allokerer en tom pakke; returnerer `NoSpace`, hvis alle tre er nul, additionen overflow'er eller ingen klasse kan rumme det; størrelsesklassen kan være større end anmodningen, og overskuddet indgår i tail-reserveringen.

### `PktBuf::rx_buf_mut`

Returnerer et skrivbart vindue fra `head - prefix` til blok-slut, hvor byte beholdes i "muligvis ikke-initialiseret" tilstand; bagenden placerer kernelens læsepeger direkte i dette vindue uden forudgående nulstilling.

### `PktBuf::commit_rx`

Efter modtagelseskaldet commit'er de faktisk skrevne `total` byte som belastning, og startpunktet forskydes med `prefix`; dette er en `unsafe`-metode: når den returnerer `true`, skal kernelen have initialiseret de første `total` byte i vinduet.

### `PktBuf::put_payload`

Tilføjer et byte-område til belastningens ende og skriver direkte til måleområde uden forudgående nulstilling; ved manglende plads returneres `false`, og pakken uændres.

### `PktBatch`

`new` forudallokerer en batch med slot, `with_capacity` tilpasser kapaciteten; `drain` og `drain_prefix` bevarer den underliggende vektor og tømmer elementerne; `retain` bevarer in place de pakker, der opfylder betingelsen; batchen implementerer også `TunBatch`, så `alloc_one` kan allokere direkte fra den tilhørende pool.

### `Ipv6View::parse`

Parser den fastlængde IPv6-header og validerer den erklærede belastningslængde; det returnerede vistuandlerer pakken prefix, og efterfølgende læs/skriv bør afslutte udlån hurtigt.

### `Ipv6View::should_keep`

Afgør baseret på destination-adresse, om pakken skal beholdes; ækvivalent til den frie `should_keep(pkt, cfg)`, som blot er parsing plus afgørelse kombineret.

### `Ipv6View::flow_hash`

Returnerer flow-hash'en, der bruges til kø-udvalg og vedligeholdelse af flow-afhængighed; udvidede headers giver ikke fejl, portdelen behandles blot som ulæsbar.

### `FlowKey`

Den fælles flow-identitet for GRO og mux; `FlowKey::new(src, dst)` bygger en nøgle med kun adresseparet ud fra to `u128`-adresser, `addr_hash` returnerer hash'en af adresseparet, som mux' flow-cache bruger til bucketing; felterne er intern implementering og hører ikke til det offentlige interface.

### `fill_l4_csum`

Udfylder checksum for TCP/UDP-pakker med fastlængde IPv6; accepterer kun transportlagsheaders, som denne crate kan fuldstændig dekodicere; andre protokoller eller defekte pakker returnerer `false`.

### `GroTable::coalesce`

Samler in place og returnerer antallet af samlingsoperationer; `coalesce_with(batch, udp)` styrer, om UDP samles; afsendelsessti uden forhandlet UDP-segmentoffload skal bestille `false`.

### `gso_split` / `gso_split_with`

Deler superpakke op efter descriptor og tilføjer segmenter til output-batch; standard er 128/32 byte reservering; hvis køen tilsiger en anden geometri, bruges `gso_split_with`.

### `GSO_SEG_MAX`

Maksimum antal segmenter pr. `gso_split`-expansion, fastsat til 2048.

### `wire_ready`

Omskriver alle pakker i batchen med GSO eller manglende checksum til almindelige pakker, der kan sendes direkte; uden offload-pakker er omkostningen kun én descriptor-kontrol pr. pakke.

### Checksum-hjælpefunktioner

- `inet_csum(data, initial)`: Akkumulerer et byte-område ifølge RFC 1071 ind i kalderens 64-bit initiale sum.
- `csum_fold(acc)`: Folder en 64-bit akkumulator til en 16-bit ones'-complement-sum.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: Partialsum for IPv6-pseudohedder.
- `compute_partial_csum(...)`: Returnerer en checksum-seed, som offload-enheden kan direkte fortsætte udregningen af.

### Protokolkonstanter

`IPV6_HDR_LEN` er 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` er henholdsvis 6, 17, 58 og bruges til pakkebyggeri og parsing.

### Geometri- og filtreringshjælpefunktioner

- `block_byte(headroom, tailroom, mtu)`: Returnerer antallet af byte i den poolblok, geometrien falder ind under; returnerer `None`, hvis den ikke kan rummes.
- `block_cap(headroom, tailroom, mtu)`: Returnerer belastningskapaciteten for poolblokken efter fratrækning af head- og tail-reservering; returnerer `None`, hvis den ikke kan rummes.
- `cfg_fits_block(headroom, tailroom, mtu)`: Afgør, om modtagelsesgeometrien kan rummes i den største poolblok, med IPv6 fastlængdeheader indregnet.
- `max_block_byte()`: Poolblokkens øvre grænse.
- `should_keep(pkt, cfg)`: Parser og afgør, om en pakke skal beholdes; `FilterCfg::strict()` forkaster link-lokale og multicast destinationsadresser.

### Testpakkebyggere

`test-util`-featuret eksporterer `udp6`, `udp6_flow`, `tcp6` og `echo_swap`; de genererer pakker med korrekt checksum og kan genbruges i tests, eksempler og benchmarksuiter, men indgår ikke i release-builds.

## Afhængigheder

- [itun_trait](https://crates.io/crates/itun_trait): Kontrakt for pakker og batches, `PktMeta` og `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): Sidejusteret blokpool og størrelsesklasser.
- [ihash](https://crates.io/crates/ihash): Flow-hash.

## Ydelsestest – detaljer

${ ./bench/detail.md }
