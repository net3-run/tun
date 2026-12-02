# itun_pkt

Pakkepool, parsing av pakkehovud, støyfiltrering, sjekksummar og GRO/GSO-motor for virtuelle nettverkskort som berre bruker IPv6.

Plattformbackendane bruker det til å ta imot og sende pakkar, og det virtuelle nettverket bruker det til innkapsling og segmentering. Begge sidene deler same buffergeometri, slik at nyttelast ikkje blir flytta eller nullstilt i den varme stien.

Einkjerneminnepool basert på [hio_buf](https://crates.io/crates/hio_buf), som tildeler sidejusterte blokker i storleiksklassar.

## Ytelsesmålingar

${ ./bench.md }

## Kjernefunksjonar

### Bufar utan nullstilling

`PktPool` avgrensar `hio_buf::BufPool` til dei fire storleiksklassane pakkane treng, og éin `alloc_one` gjer heile tildelinga.

`PktBuf` held orden på starten og lengda til nyttelasta samt det initialiserte intervallet `init_lo..init_hi`. Nye blokker blir ikkje nullstilte. Berre når API-et må eksponere uinitialiserte byte som `&[u8]`, blir dei naudsynte grenseområda nullstilte, så mottaksstien kan vere heilt utan nullstillingstrafikk.

Reservat i hovud og hale er berre peikaroffset: Endringane til `push_head` / `pull_head` og `push_tail` / `pull_tail` flyttar ikkje nyttelasta, og `spare_head_mut` og `spare_tail_mut` skriv direkte i reservata før stadfesting.

Som standard er hovudreservatet 128 byte og halereservatet 32 byte, og ein batch førehandstildeler 64 plassar. `block_byte` returnerer storleiken på poolblokka som ei gjeven geometri havnar i, `block_cap` returnerer nyttelastkapasiteten i same blokk etter frådrag av hovud- og halereservat, `cfg_fits_block` avgjer om mottaksgeometrien får plass i den største poolblokka (inkludert det faste IPv6-hovudet), og `max_block_byte` gir den øvre poolblokkgrensa.

### Parsing og filtrering

`Ipv6View::parse` kontrollerer grensene til det faste IPv6-hovudet éin gong og klipper visninga til den nyttelastlengda som er oppgjeven i hovudet. Han returnerer `None` når versjonen ikkje er 6, eller når den oppgjevne lengda går ut over bufferen.

`flow_hash` hashar berre felt som ikkje endrar seg frå pakke til pakke: flytmerke, kjelde-/destinasjonsadresse, neste hovud og TCP/UDP/SCTP-portane like etter det faste hovudet. Nyttelastlengd, trafikklasse og hopptal er ikkje med, så pakkar av ulik storleik i same flyt havnar i same kø.

Portlesing krev at transportlagshovudet ligg like etter det faste hovudet. Med utvidingshovud returnerer `src_port` og `dst_port` `None`, og det blir ikkje gjort nokon vandring gjennom hovuda.

`should_keep` filtrerer berre på destinasjonsadresse, fordi ho avgjer om pakken er meint for denne maskina. `FilterCfg::strict` kasserer både `fe80::/10` og `ff00::/8`; pakkar som ikkje er IPv6, blir alltid kasserte.

### Flytidentitet

`FlowKey` er flytidentiteten som GRO og mux deler. `FlowKey::new(src, dst)` bygger ein nøkkel som berre inneheld adresseparet, ut frå to `u128`-adresser, og `addr_hash` returnerer hashen til adresseparet, som mux-flythurtigbufferet bruker til å velje gruppe. Felta er ein del av den interne implementasjonen og kjem ikkje inn i det offentlege grensesnittet.

### Sjekksum

Sjekksumimplementasjonen summarer etter RFC 1071 32-bits ord i plattformens byteorden på åtte parallelle `u64`-akkumuleringskanalar, og foldar deretter summen til 16 bit. Dette unngår lange avhengnadskjeder og gjer automatisk vektorisering enklare.

- `inet_csum` akkumulerer ein bytesekvens inn i startsummen som oppkallaren gir.
- `ipv6_pseudo_sum` akkumulerer IPv6-pseudohovudet; `compute_partial_csum` returnerer ein partsum som avlastingeininga direkte kan rekne vidare frå.
- `fill_l4_csum` godtek TCP/UDP-pakkar med fast IPv6-hovud, nuller sjekksumfeltet på staden og skriv inn den fullstendige verdien. Han returnerer `false` utan å endre pakken når hovudet er avkorta, lengdefelta motsei kvarandre, eller protokollen ikkje er støtta.
- Når resultatet er 0, blir `0xffff` skrive, slik at motparten ikkje tolkar eit nullfelt som “sjekksum ikkje aktivert”.

### Mottaksaggregering

`GroTable::coalesce` slår lineært saman segment i same flyt innan ein batch etter sekstupelen (inkludert `NetId`), bevarer den opphavlege rekkjefølgja til pakkane som står att, og returnerer talet på pakkar som blei fjerna ved sammenslåing.

Berre TCP ACK-segment med data blir slått saman; handtrykk, nedriving av tilkopling og segment med andre flagg deltek ikkje. UDP blir som standard ikkje slått saman. Det blir først aktivert med `coalesce_with(batch, true)`, til bruk i sendestiar som har forhandla fram UDP-segmenteringsavlasting.

Aggregeringa respekterer både IPv6-grensa for 16-bits nyttelastlengd og poolblokkgrensa: Når ei grense blir overskriden, avsluttast det gjeldande aggregatet, og seinare segment blir eit nytt aggregeringshovud. Kvart aggregat som er endra, får transportlagssjekksumen rekna ut på nytt berre éin gong på slutten av batchen; pakkar som ikkje er endra, beheld den opphavlege sjekksummen.

`UDP_GSO_SEG_MAX` er den øvre grensa for kor mange segment kjernen godtek i éin UDP GSO-superpakke (64 i eldre kjernar); aggregering på sendesida bør ikkje gå ut over ho.

### Segmentering ved sending

`gso_split` deler ein TCP/UDP-superpakke etter `PktMeta::gso_size` og legg segmenta til i utdatabatchen; det siste segmentet får dei attverande byta. Kvart segment arvar `net_id` og `flow_hash` frå kjeldepakken, og GSO-deskriptoren blir tømd. `gso_split_with` lèt deg oppgje hovud- og halereservat for kvart segment, slik at køen kan innfri dei geometriske løfta sine.

`GSO_SEG_MAX` avgrensar talet på segment i éi utviding, slik at ein ekstremt liten `gso_size` ikkje blåser éin pakke opp til titusenvis av tildelingar. Superpakkar utan nyttelast gir likevel éin vanleg pakke. TCP-segmentering aukar sekvensnummeret, og `FIN`/`PSH` blir berre behalde i siste segment; `CWR` blir behalde i første.

Ved segmenteringsfeil finst dei føregåande segmenta som alt er lagt til i utdatabatchen, framleis. Oppkallaren må rulle tilbake eller kassere batchen og kan ikkje setje halvferdige resultat på nettet.

`wire_ready` skriv om heile batchen til ei form som einingar utan avlasting kan sende direkte: Superpakkar blir i opphavleg rekkjefølgje erstatta av segment, og sjekksummar som manglar, blir ferdigstilte på staden. Pakkar som ikkje kan skrivast om, blir fjerna frå batchen i staden for at heile runden skal mislukkast, for alle gjenverande pakkar må kunne setjast på nettet slik dei er. Når batchen ikkje har avlastingspakkar, blir det berre gjort éi deskriptorkontroll, og dataa blir ikkje rørt.

### Testverktøy

`test-util`-featuren gir pakkebyggjarane `udp6`, `udp6_flow` og `tcp6` med korrekte sjekksummar, samt `echo_swap`, som byter adresser og portar og reknar ut sjekksummen på nytt. Dei er delte mellom testar, døme og benchmark-suiten.

## Bruk

Flyten under er den same som i `examples/pkt_pool.rs`: Tildel ein pakke frå poolen, skriv IPv6/UDP-nyttelast, pars hovuda, og fyll deretter ut sjekksummen.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("ikkje ein IPv6-pakke")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Sjekksumfeltet var opphavleg null, og fill_l4_csum fyller det ut på staden.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Sjekksumberekninga feila".into());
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

Vel den minste tilgjengelege storleiksklassen ut frå `headroom + tailroom + cap` og tildel ein tom pakke. Returnerer `NoSpace` når alle tre er null, addisjonen får overløp, eller ingen klasse har plass. Storleiksklassen kan vere større enn førespurnaden, og overskotet blir lagt til halereservatet.

### `PktBuf::rx_buf_mut`

Returnerer det skrivbare vindauget frå `head - prefix` til slutten av blokka, der byta framleis er “kanskje uinitialiserte”. Backenden plasserer lesepeikaren til kjernen direkte i dette vindauget utan å nullstille først.

### `PktBuf::commit_rx`

Når mottakskallet returnerer, blir dei `total` byta som faktisk er skrivne, stadfesta som nyttelast, og startpunktet blir flytta `prefix` framover. Dette er ein `unsafe`-metode: Når `true` blir returnert, må kjernen allereie ha initialisert dei første `total` byta i vindauget.

### `PktBuf::put_payload`

Legg ein bytesekvens til i enden av nyttelasta og skriv direkte til målområdet utan førehandsnullstilling. Returnerer `false` når det ikkje er plass, og pakken blir ikkje endra.

### `PktBatch`

`new` førehandstildeler ein batch med plassar, medan `with_capacity` gir tilpassa kapasitet; `drain` og `drain_prefix` beheld den underliggande vektoren og tømmer elementa; `retain` beheld på staden pakkane som oppfyller vilkåret. Batchen implementerer òg `TunBatch`, så `alloc_one` kan tildele direkte frå poolen han høyrer til.

### `Ipv6View::parse`

Parser det faste IPv6-hovudet og kontrollerer den oppgjevne nyttelastlengda. Den returnerte visninga lånar prefikset til pakken, og seinare lesing og skriving bør avslutte lånet så snart som råd.

### `Ipv6View::should_keep`

Avgjer om pakken skal behaldast ut frå destinasjonsadressa. Tilsvarar den frittståande `should_keep(pkt, cfg)`, som berre er ei kombinasjon av parsing og avgjerd.

### `Ipv6View::flow_hash`

Returnerer flythashen til køval og for å halde på flytaffiniteten. Utvidingshovud gir ikkje feil; portedelen blir berre handsama som uleseleg.

### `FlowKey`

Felles flytidentitet for GRO og mux. `FlowKey::new(src, dst)` bygger ein nøkkel som berre inneheld adresseparet, frå to `u128`-adresser, og `addr_hash` returnerer hashen til adresseparet, som mux-flythurtigbufferet bruker til å fordele i bøtter. Felta er intern implementasjon og ikkje del av det offentlege grensesnittet.

### `fill_l4_csum`

Fyller ut sjekksummen for TCP/UDP-pakkar med fast IPv6-hovud. Godtek berre transportlagshovud som denne craten kan dekode fullstendig; andre protokollar eller misforma pakkar returnerer `false`.

### `GroTable::coalesce`

Aggregerer på staden og returnerer talet på sammenslåingar. `coalesce_with(batch, udp)` styrer om UDP skal slåast saman; sendestiar som ikkje har forhandla fram UDP-segmenteringsavlasting, bør sende `false`.

### `gso_split` / `gso_split_with`

Deler superpakkar etter deskriptoren og legg segmenta til i utdatabatchen. Som standard er reservata 128/32 byte; bruk `gso_split_with` når køen har lova ein annan geometri.

### `GSO_SEG_MAX`

Øvre grense for talet på segment frå éi utviding med `gso_split`, fastsett til 2048.

### `wire_ready`

Skriv om alle pakkar i batchen med GSO eller sjekksummar som må fyllast ut, til vanlege pakkar som kan setjast direkte på nettet. Når det ikkje finst avlastingspakkar, er kostnaden berre éi deskriptorkontroll per pakke.

### Hjelpefunksjonar for sjekksummar

- `inet_csum(data, initial)`: Akkumulerer ein bytesekvens inn i den 64-bits startsummen til oppkallaren etter RFC 1071.
- `csum_fold(acc)`: Foldar 64-bits akkumulatoren til ein 16-bitars einarskomplementsum.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: Partsum for IPv6-pseudohovudet.
- `compute_partial_csum(...)`: Returnerer eit sjekksumfrø som avlastingeininga direkte kan rekne vidare frå.

### Protokollkonstantar

`IPV6_HDR_LEN` er 40; `PROTO_TCP`, `PROTO_UDP` og `PROTO_ICMPV6` er høvesvis 6, 17 og 58, til bruk ved pakkebygging og vurderingar under parsing.

### Hjelpefunksjonar for geometri og filtrering

- `block_byte(headroom, tailroom, mtu)`: Returnerer talet på byte i poolblokka som denne geometrien havnar i, eller `None` når det ikkje er plass.
- `block_cap(headroom, tailroom, mtu)`: Returnerer nyttelastkapasiteten i poolblokka etter frådrag av hovud- og halereservat, eller `None` når det ikkje er plass.
- `cfg_fits_block(headroom, tailroom, mtu)`: Avgjer om mottaksgeometrien får plass i den største poolblokka; det faste IPv6-hovudet er alt rekna med.
- `max_block_byte()`: Øvre grense for poolblokker.
- `should_keep(pkt, cfg)`: Parser og avgjer om ein pakke skal behaldast; `FilterCfg::strict()` kasserer lenkjelokale destinasjonsadresser og multikast-destinasjonsadresser.

### Pakkebyggjarar for testar

`test-util`-featuren eksporterer `udp6`, `udp6_flow`, `tcp6` og `echo_swap`. Dei lagar pakkar med korrekt sjekksum som testar, døme og benchmark-suiten kan bruke om att, og kjem ikkje med i release-bygg.

## Avhengnader

- [itun_trait](https://crates.io/crates/itun_trait): Kontrakten for pakkar og batchar, samt `PktMeta` og `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): Sidejustert blokkpool og storleiksklassar.
- [ihash](https://crates.io/crates/ihash): Flythashing.

## Detaljar om ytelsesmålingane

${ ./bench/detail.md }
