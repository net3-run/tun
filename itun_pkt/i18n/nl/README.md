# itun_pkt

Pakketpool, headerontleding, ruisfiltering, controlsommen en GRO/GSO-engine voor een zuiver IPv6-virtuele netwerkadapter.

Het platformbackend gebruikt dit voor het afsturen en ontvangen van pakketten, en de virtuele netwerklaag gebruikt het voor insluiting en segmentatie; beide kanten delen dezelfde buffergeometrie, zodat op de hotpath geen payloads hoeven te worden verplaatst of nulgevuld.

Een single-core geheugenpool op basis van [hio_buf](https://crates.io/crates/hio_buf), met toewijzing per page-uitgelijnde grootteklasse.

## Prestatietests

${ ./bench.md }

## Kernfuncties

### Buffers zonder nulvulling

`PktPool` reduceert `hio_buf::BufPool` tot de vier grootteklassen die pakketten vereisen; één `alloc_one` volstaat voor de toewijzing.

`PktBuf` registreert het payload-startpunt, de lengte en het geïnitiaaliseerde interval `init_lo..init_hi`. Nieuwe blokken worden niet nulgevuld; pas wanneer de API oninitiaaliseerde bytes als `&[u8]` moet blootstellen, worden de betrokken grenzen aangevuld. Hierdoor genereert de ontvangstpad geen enkele nulvulactiviteit.

Header- en tailreservering zijn beide pointersafstanden: bewerkingen van `push_head` / `pull_head` en `push_tail` / `pull_tail` verplaatsen het payload niet; `spare_head_mut` en `spare_tail_mut` schrijven rechtstreeks in het reserveringsgebied vóór de commit.

Standaard: 128 byte headroom, 32 byte tailroom, en per batch 64 vooraf gereserveerde slots. `block_byte` geeft de poolblokgrootte voor de opgegeven geometrie, `block_cap` geeft de payloadcapaciteit van datzelfde blok na aftrek van header- en tailreservering, `cfg_fits_block` bepaalt of de ontvangstgeometrie in het grootste poolblok past (incl. vaste IPv6-header), en `max_block_byte` geeft de bovenlimiet van het poolblok.

### Ontleding en filtering

`Ipv6View::parse` voert één grenscheck uit op de vaste IPv6-header en snijdt het view af op de in de header gedeclareerde payloadlengte; wanneer de versie niet 6 is of de gedeclareerde lengte buiten de buffer valt, wordt `None` geretourneerd.

`flow_hash` hash alleen velden die niet per pakket veranderen: flow label, bron-/bestemmingsadres, volgende header, en de TCP/UDP/SCTP-poorten die direct na de vaste header volgen. Payloadlengte, traffic class en hop count maken er niet deel van uit, zodat pakketten van verschillende groottes uit dezelfde stroom in dezelfde wachtrij terechtkomen.

Het lezen van poorten vereist dat de transportlaag-header direct na de vaste header volgt; bij een extension header retourneren `src_port` en `dst_port` `None`, er wordt geen header-walk uitgevoerd.

`should_keep` filtert uitsluitend op basis van het bestemmingsadres, omdat dit bepaalt of het pakket naar de lokale host gaat. `FilterCfg::strict` verwijdert zowel `fe80::/10` als `ff00::/8`; niet-IPv6-pakketten worden altijd verworpen.

### Stroomidentiteit

`FlowKey` is de stroomidentiteit die door zowel GRO als mux wordt gedeeld. `FlowKey::new(src, dst)` bouwt met twee `u128`-adressen een key die alleen het adrespaar bevat; `addr_hash` retourneert de hash van het adrespaar, die de mux-stroomcache gebruikt om groepen te selecteren. De velden behoren tot de interne implementatie en maken geen deel uit van het openbare interface.

### Controlsommen

De controlsomimplementatie somt volgens RFC 1071 in de native endianness 32-bits woorden over 8 parallelle `u64`-accumulatierijen op en vouwt het resultaat terug naar 16 bits, om lange afhankelijkheidsketens te vermijden en automatische vectorisatie te vergemakkelijken.

- `inet_csum` accumuleert een reeks bytes in de door de aanroeper geleverde beginwaarde.
- `ipv6_pseudo_sum` accumuleert de IPv6-pseudo-header; `compute_partial_csum` retourneert een partiële som die door een offload-apparaat rechtstreeks kan worden doorgerekend.
- `fill_l4_csum` accepteert TCP/UDP-pakketten met een vaste IPv6-header, nulvult het controlsomveld op de locatie en schrijft de volledige waarde; bij een afgekapt header, tegenstrijdige lengtevelden of een niet-ondersteund protocol wordt `false` geretourneerd en blijft het pakket ongewijzigd.
- Wanneer het resultaat 0 is, wordt `0xffff` geschreven, om te voorkomen dat de tegenpartij een nulveld interpreteert als "controlsom niet ingeschakeld".

### Ontvangstaggregatie

`GroTable::coalesce` consolideert lineair binnen één batch segmenten van dezelfde stroom op basis van de zes-tuple (incl. `NetId`), behoudt de oorspronkelijke volgorde van overgebleven pakketten en retourneert het aantal geconsolideerde segmenten.

Alleen TCP-ACK-segmenten met data worden geconsolideerd; handshake-, chain-break- en segmenten met andere vlaggen doen niet mee. UDP wordt standaard niet geconsolideerd; `coalesce_with(batch, true)` schakelt dit in, voor zendpaden die UDP-segmentatie-offload hebben onderhandeld.

Aggregatie respecteert de IPv6 16-bits payloadlengtebovenlimiet en de poolblokbovenlimiet: bij overschrijding eindigt de huidige aggregatie en worden latere segmenten kop van een nieuwe aggregatie. Voor elk gewijzigd aggregaat wordt de transportsom pas aan het einde van de batch één keer herberekend; ongewijzigde pakketten behouden hun oorspronkelijke controlsom.

`UDP_GSO_SEG_MAX` is de bovenlimiet voor segmenten die de kernel in één UDP-GSO-supernet accepteert (64 in oudere kernels); de zendaan de aggregatie mag dit niet overschrijden.

### Zendsegmentatie

`gso_split` verdeelt een TCP/UDP-supernet op basis van `PktMeta::gso_size` en voegt de segmenten toe aan de uitvoerbatch; het laatste segment krijgt de resterende bytes. Elk segment erft het `net_id` en `flow_hash` van het bronpakket en de GSO-descriptor wordt gewist. `gso_split_with` laat toe de header- en tailreservering per segment op te geven, zodat een wachtrij haar eigen geometrie kan naleven.

`GSO_SEG_MAX` beperkt het aantal segmenten dat in één expansie wordt gegenereerd, om te voorkomen dat een zeer kleine `gso_size` één pakket explodeert tot tienduizenden toewijzingen. Een supernet met nul payload produceert nog steeds één normaal pakket. TCP-segmenten incrementeren het sequentienummer en behouden `FIN`/`PSH` alleen op het laatste segment; het eerste segment behoudt `CWR`.

Bij een segmentatiefout bestaan de al toegevoegde leidende segmenten nog steeds in de uitvoerbatch; de aanroeper moet de batch terugschrijven of verwerpen — een halfvoltooid pakket mag niet naar de draad.

`wire_ready` herschrijft de volledige batch naar een vorm die direct zondbaar is zonder offload-apparaat: supernet wordt in de oorspronkelijke volgorde vervangen door segmenten, en pendende controlsommen worden op de locatie voltooid. Pakketten die niet herschreven kunnen worden, worden uit de batch verwijderd in plaats van de volledige ronde te laten falen, want elk overgebleven pakket moet ongewijzigd naar de draad kunnen. Wanneer de batch geen offload-pakketten bevat, wordt slechts één descriptorcheck per pakket uitgevoerd, zonder de data aan te raken.

### Testhulpmiddelen

De `test-util`-feature biedt packetbouwers `udp6`, `udp6_flow` en `tcp6` met correcte controlsommen, plus `echo_swap` die adressen en poorten ruilt en de controlsom herberekent, gedeeld door tests, voorbeelden en de benchmark-suite.

## Gebruik

De onderstaande flow komt overeen met `examples/pkt_pool.rs`: een pakket uit de pool toewijzen, een IPv6/UDP-payload schrijven, de header ontleden en de controlsom aanvullen.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("geen IPv6-pakket")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Het controlsomveld is oorspronkelijk nul; fill_l4_csum vult het op de locatie aan.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Berekening controlsom mislukt".into());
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

Selecteert de kleinste beschikbare grootteklasse op basis van `headroom + tailroom + cap` en wijst een leeg pakket toe. Wanneer alle drie nul zijn, de optelling overloopt, of geen klasse ruim genoeg is, wordt `NoSpace` geretourneerd. De grootteklasse kan groter zijn dan gevraagd; het overschot wordt opgenomen in de tailreservering.

### `PktBuf::rx_buf_mut`

Retourneert een schrijbaar venster van `head - prefix` tot het einde van het blok; de bytes blijven in "mogelijk oninitiaaliseerde" toestand. Het backend plaatst de kernel-leespointer rechtstreeks in dit venster, zonder vooraf te nulvullen.

### `PktBuf::commit_rx`

Nadat de ontvangst-aanroep is teruggekomen, worden de daadwerkelijk geschreven `total` bytes gecommit als payload en wordt het startpunt met `prefix` naar voren geschoven. Dit is een `unsafe`-methode: wanneer `true` wordt geretourneerd, moet de kernel de eerste `total` bytes van dit venster reeds hebben geïnitiaaliseerd.

### `PktBuf::put_payload`

Voegt een reeks bytes toe aan het einde van het payload en schrijft rechtstreeks in het doelgebied zonder vooraf te nulvullen. Bij onvoldoende ruimte wordt `false` geretourneerd en blijft het pakket ongewijzigd.

### `PktBatch`

`new` reserveert vooraf een batch van slots; `with_capacity` past de capaciteit aan. `drain` en `drain_prefix` behouden de onderliggende vector en legen de elementen; `retain` behoudt in-place de pakketten die aan de voorwaarde voldoen. De batch implementeert tevens `TunBatch`, zodat `alloc_one` rechtstreeks uit de bijbehorende pool kan toewijzen.

### `Ipv6View::parse`

Ontleedt de vaste IPv6-header en valideert de gedeclareerde payloadlengte. Het geretourneerde view leunt op de prefix van het pakket; lees- en schrijfoperaties moeten de uitlening zo snel mogelijk beëindigen.

### `Ipv6View::should_keep`

Bepaalt op basis van het bestemmingsadres of het pakket wordt behouden. Equivalent aan de losse `should_keep(pkt, cfg)`; deze is slechts de combinatie van ontleding en oordeel.

### `Ipv6View::flow_hash`

Retourneert de stroomhash, gebruikt voor wachtrijselectie en het handhaven van stroomaffiniteit. Extension headers geven geen fout; de poortdelen worden slechts als onleesbaar behandeld.

### `FlowKey`

De stroomidentiteit die door zowel GRO als mux wordt gedeeld. `FlowKey::new(src, dst)` bouwt met twee `u128`-adressen een key die alleen het adrespaar bevat; `addr_hash` retourneert de hash van het adrespaar, gebruikt door de mux-stroomcache voor bucketing. De velden zijn interne implementatie en behoren niet tot het openbare interface.

### `fill_l4_csum`

Vult de controlsom aan voor TCP/UDP-pakketten met een vaste IPv6-header. Alleen transportlaag-headers die door dit crate volledig gedecodeerd kunnen worden, worden geaccepteerd; andere protocollen of malformed pakketten retourneren `false`.

### `GroTable::coalesce`

Consolideert in-place en retourneert het aantal geconsolideerde segmenten. `coalesce_with(batch, udp)` stuurt of UDP wordt geconsolideerd; zendpaden zonder onderhandelde UDP-segmentatie-offload moeten `false` doorgeven.

### `gso_split` / `gso_split_with`

Verdeelt supernet op basis van de descriptor en voegt toe aan de uitvoerbatch. Standaard 128/32 byte reservering; gebruik `gso_split_with` wanneer de wachtrij andere geometrie belooft.

### `GSO_SEG_MAX`

De bovenlimiet voor segmenten in één `gso_split`-expansie, vastgesteld op 2048.

### `wire_ready`

Herschrijft alle pakketten in de batch met GSO of een pendende controlsom naar een direct zondbare vorm. Zonder offload-pakketten is de overhead slechts één descriptorcheck per pakket.

### Hulpfuncties voor controlsommen

- `inet_csum(data, initial)`: accumuleert een reeks bytes volgens RFC 1071 in de 64-bits beginwaarde van de aanroeper.
- `csum_fold(acc)`: vouwt de 64-bits accumulator op tot een 16-bits ones' complement-som.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: de partiële som van de IPv6-pseudo-header.
- `compute_partial_csum(...)`: retourneert een controlsomseed die door een offload-apparaat direct kan worden doorgerekend.

### Protocolconstanten

`IPV6_HDR_LEN` is 40; `PROTO_TCP`, `PROTO_UDP` en `PROTO_ICMPV6` zijn respectievelijk 6, 17 en 58, gebruikt voor packetopbouw en ontledingsbeslissingen.

### Hulpfuncties voor geometrie en filtering

- `block_byte(headroom, tailroom, mtu)`: retourneert het aantal bytes van het poolblok waar deze geometrie in valt; `None` wanneer het er niet in past.
- `block_cap(headroom, tailroom, mtu)`: retourneert de payloadcapaciteit van het poolblok na aftrek van header- en tailreservering; `None` wanneer het er niet in past.
- `cfg_fits_block(headroom, tailroom, mtu)`: bepaalt of de ontvangstgeometrie in het grootste poolblok past, de vaste IPv6-header is al meegerekend.
- `max_block_byte()`: de bovenlimiet van het poolblok.
- `should_keep(pkt, cfg)`: leest en bepaalt of een pakket moet worden behouden; `FilterCfg::strict()` verwijdert link-lokaal en multicast-bestemmingen.

### Test-packetbouwers

De `test-util`-feature exporteert `udp6`, `udp6_flow`, `tcp6` en `echo_swap`. Ze genereren pakketten met correcte controlsommen, herbruikbaar in tests, voorbeelden en de benchmark-suite; ze komen niet in de release-build.

## Afhankelijkheden

- [itun_trait](https://crates.io/crates/itun_trait): de contracten voor pakketten en batches, `PktMeta` en `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): page-uitgelijnde blokpool en grootteklassen.
- [ihash](https://crates.io/crates/ihash): stroomhash.

## Prestatietestdetails

${ ./bench/detail.md }
