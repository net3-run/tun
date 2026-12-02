# itun_mux

Gjør at flere uavhengige virtuelle nettverk kan dele samme TUN-enhet.

Kontrollplanet beviser først at nettverkenes adresse- og ruteprefiks ikke overlapper, og komprimerer deretter hver endring til minste mulig delta; dataplanet fordeler trafikk basert på lengste prefiksmatch for måladresse og bruker en begrenset strømmemellemlagring for å låse fast verifiserte retninger til det tilsvarende nettverket.

Klar for scenarier der flere overlay-nettverk kjører på samme vert, samtidig som all trafikk deler én virtuel nettverkskontroller og ett kjernebundne forsendelses- og mottaksloop.

## Ytelsesvurdering

${ ./bench.md }

## Kjernefunksjoner

### Eksklusive erklæringer

`MuxClaim` beskriver de lokale adresser, ruter og MTU et nettverk skal reservere. Listene på begge sider behandles som mengder: sortert, duplisater fjernet, og først deretter sammenlignet – rekkefølgen kalleren oppgir påvirker ikke deltaet.

Inne i en erklæring beholder samme adresse kun det videste prefikset, og samme målprefiks kun laveste metrik; dette samsvarer med elementene kjernen til slutt beholder.

`ClaimTable::upsert` utfører først alle valideringer og commiter deretter i ett steg:

- Adressen må være erklærbar; lenke-lokale, multicast, loopback og uspesifiserte adresser returnerer `NotSupported`.
- Rutenes foretrukne kilde må tilhøre nettverkets adresser, ellers returneres `Conflict`. Kjernen fjerner foretrukket kilde fra ruten når adressen forsvinner; hvis et annet nettverk fjerner den adressen, vil denne erklæringen permanent avvike fra enheten, og ingen etterfølgende delta kan reparere det.
- Den nye erklæringen må ikke overlappe adressene eller ruteprefiksene til de øvrige nettverkene, ellers returneres `Conflict`; en avvist erklæring blir ikke delvis implementert.

Når en adresse skifter prefiks, omskrives ruten som er forankret til den sammen med adressen, slik at foretrukket kilde gjenopprettes når adressen settes igjen; når adressen fjernes permanent, ryddes foretrukket kilde fra ruten som nettverket har forankret.

### Minste delta og feilretting

`MuxDelta` bærer kun elementer som faktisk endret seg: legging til/fjerning av adresser, legging til/fjerning av ruter, ny minste MTU, eller et merke for «det siste nettverket som erklærte MTU har forlatt».

`ClaimTable::sync_ctl` replayerer deltaet på det synkrone enhetshåndtaket; den tredje parameteren er MTU-en enheten ble åpnet med: den brukes til å gjenopprette når det siste nettverket som erklærte MTU forlater.

- Før replayering valideres at deltaet fortsatt samsvarer med gjeldende tabell, inkludert delt MTU. Dersom en ny erklæring i mellomtiden har produsert et delta, returnerer det gamle deltaet `Superseded` og vil ikke skyve enheten tilbake til en eldre tilstand.
- Adresser og ruter implementeres først, MTU sendes sist; dersom enheten avviser en MTU, stanses ikke adressene og ruten i samme delta.
- Sletting foranlegges for tillegg, slik at en adresse ikke midlertidig dukker opp to ganger; elementer enheten allerede samsvarer med hoppes over, dermed er replayering av samme delta idempotent.
- Sletting av en adresse rydder foretrukket kilde fra forankrede ruter, derfor leses rutesnapshottet etter adressefasen, slik at følgende tillegg kan omskrive raden.

Feil i ethvert steg merker tabellen som behøvende retting. Neste erklæringsendring vil gjenta alle gjeldende elementer og fullføre slettingene det mislykkede deltaet ikke gjennomførte; ellers vil adresser eller ruter fra fjernede nettverk bli liggende permanent på enheten.

`ClaimTable::submit` sender via asynkron `CtlSink` og gjenbruker samme friskhetsvalidering og feilregistrering. `MuxDelta::submit` er et rått inngangspunkt for sending uten tilgjengelig tabell: den kan ikke sammenligne enhetssnapshot eller verifisere om deltaet fortsatt er gjeldende, og er kun egnet der `ClaimTable` ikke er tilgjengelig.

### Låsfri fordeling

`MuxRouter` bygger hashtubber etter prefikslengde og spør fra lengste til korteste prefiks; dersom en streams kildeadresse ikke ligger innenfor målprefikset, må den også tilhøre det matchede nettverket.

Veiene for sending og mottak tar ingen låser, berører ingen atomvariabler, utfører ingen pakkevise haugallokering og går ikke gjennom mellagrede partier:

- `dispatch_rx` velger nettverk ut fra måladressen, validerer kildeadressens tilhørighet, skriver inn `PktMeta::net_id` og overlever deretter i opprinnelig rekkefølge til tilbakekallingen.
- `collect_tx` validerer kun at måladressen tilhører sendenettet. Virtuelle nettverk er kode i samme prosess som holder enhetshåndtaket; kildeadressefalsk er ikke en gren denne lag kan verne; å kun sjekke mål tillater også nettverket å lovlig bruke lenke-lokale kildeadresser.

`FlowCache` bruker adresseparet i `itun_pkt::FlowKey` som nøkkel, velger gruppe via `addr_hash`, bruker 4-veis sette-assosiativitet med fast øvre grense `FLOW_CACHE_LIMIT` (4096 poster); poster utløper etter `FLOW_TTL_SEC` (180 sekunder) uten bruk. Typen defineres i `itun_pkt`; `itun_mux` eksporterer ikke lenger en type med samme navn. Fullstendig utnulling av tabellen utføres ved hjelp av generasjonsnummer på konstant tid, uten å berøre haugen.

Hott oppdatering der prefikslisten ikke har endret seg (f.eks. kun justering av MTU) beholder strømmemellemlagringen; enhver prefiks-endring tømmere mellemlagringen, siden et nettverk i mellemlagringen muligens ikke lenger eier den måladressen som forankret det.

### Fasade

`Mux` holder både `ClaimTable` og `MuxRouter`. En erklæringsendring oppdaterer samtidig kontrolltabellen, ruteprefiksene og deltaet, slik at man unngår å kun oppdatere tabellen og glemme ruten, noe som ville føre til at trafikk fortsatt sendes til fjernede nettverk.

Begge objektene kan også brukes uavhengig av hverandre: dersom kontrollplanet og dataplanet skal styres fra hver sine kjerner, kombinerer man direkte `ClaimTable` og `MuxRouter`.

## Bruk

Prosessen nedenfor følger `examples/claim_router.rs`: erklær to ikke-overlappende prefiks, valider at konflikterklæring avvises, og lever deretter pakker til det tilhørende nettverket basert på målprefiks.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Bygger en IPv6/UDP-pakke; fordelingen leser kun adresser, validerer ikke transportlags sjekksum.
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
    "net_a +{} adresser +{} ruter; net_b +{} adresser +{} ruter; gjeldende MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // En adresse eller rute kan kun tilhøre ett nettverk; overlappende erklæringer avvises før de implementeres.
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
    println!("Ruter til {net:?}, last {} byte", pkt.payload().len());
  });
  Ok(())
}
```

Når deltaet skal implementeres på enheten, brukes det synkrone håndtaket:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Den tredje parameteren er MTU-en enheten ble åpnet med; den brukes til gjenoppretting når den siste MTU-erklæringen forlater.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Grensesnitt

### `ClaimTable::upsert`

Bytter ut en fullstendig erklæring for et nettverk og returnerer minste mulig delta. Ved valideringsfeil endres verken tabell eller enhet.

### `ClaimTable::add_addr` / `del_addr`

Tilføyer eller fjerner en adresse i en eksisterende erklæring og returnerer deltaet. Hvis adressen allerede er i erklæringen eller ikke lenger finnes, returneres et tomt delta uten systemkall.

### `ClaimTable::add_route` / `del_route`

Tilføyer eller fjerner en rute i en eksisterende erklæring og returnerer deltaet. Ruten normaliseres først etter nettverksadresser før den inngår i sammenligning.

### `ClaimTable::remove`

Fjerner et nettverk og returnerer alle adresser og ruter det frigir.

### `ClaimTable::claim` / `effective_mtu`

Leser gjeldende erklæring for et nettverk og minste MTU blant alle mountede nettverks erklæringer.

### `ClaimTable::sync_ctl`

Replayerer deltaet på `TunCtl`. Sjekker først friskhet; ved feil registreres tilstand som behøvende retting; MTU sendes sist.

### `ClaimTable::submit`

Sender deltaet asynkront via `CtlSink`; validering og feilregistrering er som i `sync_ctl`.

### `MuxDelta::is_empty`

Avgjør om deltaet ikke inneholder noen enhetsoperasjoner.

### `MuxDelta::submit`

Sender deltaet direkte uten `ClaimTable`: sletting først, deretter tillegg, til slutt MTU. Friskhet kan ikke valideres; gjentatt sending konvergerer kun via idempotens av enhetsoperasjonene.

### `MuxRouter::upsert`

Installerer eller bytter ut målprefiksene et nettverk eier. Prefikslisten normaliseres før sammenligning; kun når listen endres bygges hashtubbene på nytt og strømmemellemlagringen tømmes.

### `MuxRouter::remove`

Fjerner nettverket og rydder forankrede strømmer.

### `MuxRouter::dispatch_rx`

Matcherer lengste prefiks for måladressen, validerer kildeadressens tilhørighet, skriver `net_id` og overlever til tilbakekalling. Pakker som ikke matcher eller har kilde som ikke tilhører nettverket forkastes.

### `MuxRouter::collect_tx`

Samler pakker med måladresse i `net` inn i nettverkskortets utgangsparti og skriver `net_id`; øvrige pakker forkastes.

### `MuxRouter::flow_len`

Returnerer antallet for øyeblikket forankrede strømmer, brukt til å observere mellemlagringsturnover.

### `FlowCache::get` / `insert`

Offentlige grensesnitt for mellemlagringssøk og skriving; nøkkeltypen kommer fra `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Nøkkel som kun inneholder adresseparet; øvrige felter er intern implementasjon i itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` fornyer ikke tidsstempel; `insert` overskriver utløpt eller eldste element når gruppen er full.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` oppdaterer samtidig erklaringstabellen og ruteprefiksene; ved avvising endres verken av delene.

## Avhengigheter

- [itun_trait](https://crates.io/crates/itun_trait): adresser, ruter, `TunCtl`, `CtlSink` og `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6-parsning, pakkepartier og strømmemellemlagringsnøkkel `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash for prefikstabell og strømmemellemlagring.
- [coarsetime](https://crates.io/crates/coarsetime): grovkornete klokke for strømmemellemlagringen.

## Ytelsesvurderingsdetaljer

${ ./bench/detail.md }
