# itun_mux

Lad flere uafhængige virtuelle netværk genbruge den samme TUN-enhed.

Kontrolplanen beviser først, at netværkenes adresser og rutepræfikser ikke overlapper, og komprimerer derefter hver ændring til et minimalt inkrement; dataplanen fordeler trafikken efter længste præfiks-match på destinationsadressen og fastholder verificerede flows til det tilsvarende netværk med et afgrænset flow-cache.

Velegnet til scenarier, hvor man kører flere overlay-netværk på samme host og ønsker, at al trafik deler ét virtuelt netkort og ét sæt CPU-bundne modtage-/sendeløkker.

## Ydelsesmåling

${ ./bench.md }

## Kernefunktioner

### Eksklusive erklæringer

`MuxClaim` beskriver de lokale adresser, ruter og MTU, som et netværk vil optage. Listerne på begge sider behandles som mængder: de sorteres og dubletter fjernes, før de sammenlignes; den rækkefølge, som kalderen angiver, påvirker ikke inkrementet.

Inden for samme erklæring bevares kun det bredeste præfiks for samme adresse, og kun den laveste metric for samme destinationspræfiks; det svarer til de poster, som kernen endeligt beholder.

`ClaimTable::upsert` udfører først alle valideringer og committer derefter på én gang:

- Adresser skal kunne erklæres; link-local, multicast, loopback og uspecificerede adresser returnerer `NotSupported`.
- Rutens foretrukne kilde skal tilhøre dette netværks adresser; ellers returneres `Conflict`. Kernen løsner rutens foretrukne kilde, når adressen forsvinder; hvis et andet netværk fjerner adressen, vil denne erklæring permanent være forud for enheden, og intet efterfølgende inkrement kan rette det.
- Den nye erklæring må ikke overlappe med de øvrige netværks adresser eller rutepræfikser; ellers returneres `Conflict`. En afvist erklæring bliver ikke delvist anvendt.

Når en adresse skifter præfiks, omskrives den sammen med de ruter, der fastholder den, så den foretrukne kilde gendannes, når adressen sættes tilbage; når en adresse fjernes permanent, rydder netværkets ruter, der fastholder den, den foretrukne kilde.

### Minimalt inkrement og fejlreparation

`MuxDelta` medtager kun poster, der faktisk ændres: tilføjelse/fjernelse af adresser, tilføjelse/fjernelse af ruter, en ny minimums-MTU eller et flag for, at “det sidste netværk, der erklærede MTU, er forsvundet”.

`ClaimTable::sync_ctl` afspiller inkrementet på et synkront enhedshåndtag; den tredje parameter er MTU'en fra da enheden blev åbnet: den bruges til at genskabe den, når det sidste netværk, der erklærede MTU, forsvinder.

- Før afspilning valideres det, at inkrementet stadig svarer til den aktuelle tabel, inklusive den delte MTU. Hvis der i mellemtiden er opstået et nyt inkrement fra en erklæring, returnerer det gamle inkrement `Superseded` og skubber ikke enheden tilbage til en gammel tilstand.
- Adresser og ruter anvendes først, MTU sendes sidst; hvis enheden afviser en MTU, blokerer det ikke adresserne og ruterne i samme inkrement.
- Sletning sker før tilføjelse, så en adresse ikke kortvarigt optræder to gange; poster, som enheden allerede matcher, springes over, så afspilning af samme inkrement er idempotent.
- Sletning af en adresse rydder den foretrukne kilde for ruter, der fastholder den, så rutens snapshot læses efter adressefasen, og efterfølgende tilføjelser kan omskrive den pågældende linje.

Hvis et vilkårligt trin fejler, markeres tabellen som værende i behov for reparation. Næste ændring af en erklæring rapporterer alle aktuelle poster igen og fuldfører de sletninger, som det fejlede inkrement ikke fik gennemført; ellers vil adresser eller ruter fra et fjernet netværk blive permanent på enheden.

`ClaimTable::submit` indsender via en asynkron `CtlSink` og genbruger den samme friskhedskontrol og fejlregnskab. `MuxDelta::submit` er en rå indsendelsesindgang uden en tabel: den kan ikke sammenligne enhedens snapshot eller kontrollere, om inkrementet stadig er aktuelt, og er kun beregnet til steder, hvor `ClaimTable` ikke er tilgængelig.

### Låsefri fordeling

`MuxRouter` opbygger hashbuckets efter præfikslængde og forespørger fra længste til korteste præfiks; hvis kilden for samme flow ikke ligger inden for destinationspræfikset, skal den også tilhøre det matchede netværk.

Både modtage- og sendestien tager ingen låse, rører ikke atomare variable, laver ingen heap-allokering pr. pakke og går ikke gennem en mellemliggende staging-batch:

- `dispatch_rx` vælger netværk efter destinationsadresse, validerer kildeadressens tilhørsforhold, skriver `PktMeta::net_id` og giver derefter pakkerne videre til callbacket i oprindelig rækkefølge.
- `collect_tx` kontrollerer kun, at destinationsadressen tilhører det sendende netværk. Virtuelle netværk er kode i samme proces, som holder enhedshåndtaget; spoofing af kildeadresser er ikke en grænse, som dette lag kan håndhæve; at kontrollere kun destinationen tillader også netværk lovligt at bruge link-local kildeadresser.

`FlowCache` bruger adresseparret fra `itun_pkt::FlowKey` som nøgle, vælger sæt med `addr_hash`, anvender 4-vejs sætassociativitet og en fast øvre grænse `FLOW_CACHE_LIMIT` (4096 poster); poster udløber efter `FLOW_TTL_SEC` (180 sekunder) uden brug. Typen er defineret af `itun_pkt`, og `itun_mux` eksporterer ikke længere en type med samme navn. Tømning af hele tabellen sker i konstant tid via et generationsnummer uden at røre heapen.

Ved hot-opdatering uden ændrede præfikslister (f.eks. kun justering af MTU) bevares flow-cachen; enhver præfiksændring tømmer cachen, fordi et netværk i cachen muligvis ikke længere ejer den destinationsadresse, der fastholder det.

### Facade

`Mux` holder både `ClaimTable` og `MuxRouter`. Én ændring af en erklæring opdaterer kontroltabellen, rutepræfikserne og inkrementet samtidigt og undgår, at man kun opdaterer tabellen og glemmer ruterne, så trafik fortsat sendes til et fjernet netværk.

De to objekter kan også fortsat bruges uafhængigt: når kontrolplan og dataplan skal drives fra forskellige kerner, kan man blot kombinere `ClaimTable` og `MuxRouter` direkte.

## Brug

Følgende forløb svarer til `examples/claim_router.rs`: erklær to ikke-overlappende præfikser, verificér at en overlappende erklæring afvises, og send derefter pakker til det tilsvarende netværk efter destinationspræfiks.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Konstruerer en IPv6/UDP-pak; fordelingen læser kun adresser og validerer ikke transportlagets kontrolsum.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} adresser +{} ruter; net_b +{} adresser +{} ruter; effektiv MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // En adresse eller rute kan kun tilhøre ét netværk; overlappende erklæringer afvises, før de anvendes.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("rutet til {net:?}, nyttelast {} bytes", pkt.payload().len());
  });
  Ok(())
}
```

Når inkrementet skal anvendes på enheden, bruges et synkront håndtag:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Den tredje parameter er MTU'en fra da enheden blev åbnet; den bruges til at genskabe den, når den sidste MTU-erklæring forsvinder.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Grænseflade

### `ClaimTable::upsert`

Erstatter en komplet erklæring for et netværk og returnerer det minimale inkrement. Hvis valideringen fejler, ændres hverken tabellen eller enheden.

### `ClaimTable::add_addr` / `del_addr`

Tilføjer eller fjerner en adresse i en eksisterende erklæring og returnerer inkrementet. Hvis adressen allerede findes i erklæringen eller ikke findes, returneres et tomt inkrement uden systemkald.

### `ClaimTable::add_route` / `del_route`

Tilføjer eller fjerner en rute i en eksisterende erklæring og returnerer inkrementet. Ruten normaliseres først efter netværksadresse og indgår derefter i sammenligningen.

### `ClaimTable::remove`

Fjerner et netværk og returnerer alle adresser og ruter, som det frigør.

### `ClaimTable::claim` / `effective_mtu`

Læser det aktuelle erklæring for et netværk samt den mindste MTU blandt alle tilknyttede netværkserklæringer.

### `ClaimTable::sync_ctl`

Afspiller inkrementet på `TunCtl`. Først kontrolleres friskheden; ved fejl registreres en tilstand, der kræver reparation; MTU sendes sidst.

### `ClaimTable::submit`

Indsender inkrementet asynkront via `CtlSink`; validering og fejlregnskab er det samme som i `sync_ctl`.

### `MuxDelta::is_empty`

Afgør, om inkrementet ikke indeholder nogen enhedsoperationer.

### `MuxDelta::submit`

Indsender inkrementet direkte, når der ikke findes en `ClaimTable`: først sletning, derefter tilføjelse og til sidst MTU. Friskheden kan ikke kontrolleres; gentagne indsendelser konvergerer kun ved hjælp af enhedsoperationernes idempotens.

### `MuxRouter::upsert`

Installerer eller erstatter de destinationspræfikser, som et netværk ejer. Præfikslisterne normaliseres og sammenlignes; kun når listen ændres, genopbygges buckets, og flow-cachen tømmes.

### `MuxRouter::remove`

Fjerner netværket og tømmer de fastholdte flows.

### `MuxRouter::dispatch_rx`

Matcher efter længste præfiks for destinationsadressen, validerer kildeadressens tilhørsforhold, skriver `net_id` og giver derefter pakken videre til callbacket. Pakker, der ikke matcher, eller hvis kilde ikke tilhører netværket, kasseres.

### `MuxRouter::collect_tx`

Fletter pakker, hvis destinationsadresse tilhører `net`, ind i netkortets outputbatch og skriver `net_id`; øvrige pakker kasseres.

### `MuxRouter::flow_len`

Returnerer antallet af aktuelt fastholdte flows, beregnet til at observere cache-fluktuationer.

### `FlowCache::get` / `insert`

Offentlige cacheopslags- og skrivegrænseflader med nøgletypen fra `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Nøgle med kun adressepar; de øvrige felter er itun_pkts interne implementering.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` opdaterer ikke tidsstemplet; `insert` overskriver en udløbet eller den ældste post, når sættet er fuldt.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` opdaterer både erklæringstabellen og rutepræfikserne; hvis den afvises, ændres ingen af delene.

## Afhængigheder

- [itun_trait](https://crates.io/crates/itun_trait): adresser, ruter, `TunCtl`, `CtlSink` og `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6-parsing, pakkebatches og flow-cache-nøglen `FlowKey`.
- [ihash](https://crates.io/crates/ihash): præfikstabel og hashning af flow-cache.
- [coarsetime](https://crates.io/crates/coarsetime): grovkornet ur til flow-cachen.

## Ydelsesmåling i detaljer

${ ./bench/detail.md }
