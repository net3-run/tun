# itun_mux

La fle uavhengige virtuelle nettverk gjennemme brukar same TUN-enhet.

Kontrollplanet viser først at adressene og rutingsprefiksa til dei ulike nettverka ikkje overlapar, og klemmer deretter kvar endring ned til eit minimalt inkrement; dataplanet fordelar trafikk med lengste prefiksmotivasjon etter måladresse, og løyser godkjende retningar til det samsvarande nettverket via ein avgrensa strømbuff.

Passar for scenario der fleire overlegg-nettverk køyrast på same vert, og all trafikk skal delast over eitt virtuelt nettverkskort og ein kjernebundin send-/mottaksloop.

## Prestasjonstest

${ ./bench.md }

## Kjerneevnar

### Eksklusive krav

`MuxClaim` skildrar dei lokale adressane, rutingsa og MTU-verdiane eit nettverk skal opptake. Begge listene handterast som mengder: sortering og fjerning av duplikatar før samanlikning; rekkjefølgja kallar gjev, påverkar ikkje inkrementet.

I same krav vert berre det breiaste prefikset for same adresse og den lågaste metrikk for same målprefiks behalde, i samsvar med dei oppføringa kjernen til slutt beheld.

`ClaimTable::upsert` utfører alle valideringar først, før det sendar inn på eitt:

- Adressa må vere erklærbar; lenke-lokale, gruppebrev, loopback- og uspesifiserte adressar gjev `NotSupported`.
- Rutinga sin primærkjelde må tilhøyre nettverkets eigne adressar, elles gjev det `Conflict`. Kjernen løysar opp rutinga sin primærkjelde når adressa forsvinn; dersom eit anna nettverk fjernar denne adressa, vil kravet vere permanent forut for einetten, og inga seinare inkrement kan rette det opp.
- Nye krav skal ikkje overlapa med adressane eller rutingsprefiksa til øvrigi nettverk, elles gjev det `Conflict`; avviste krav landar ikkje halvgjennom.

Når ein adresse skiftar prefiks, vert rutingsa som er spikka til han omskriven saman med han, slik at primærkjelda gjenopprestast når adressa er installert att; når adressa vert permanent fjerna, vert primærkjelda rydda frå rutingsa i det nettverket som spikka ho.

### Minste inkrement og feilrett

`MuxDelta` ber ikkje berre oppføringar som faktisk endra seg: til- og fjerning av adressar, til- og fjerning av rutings, ny minimums-MTU, eller ein merke om at «det siste nettverket som kravde MTU har forlate».

`ClaimTable::sync_ctl` spelar inkrementet av mot den synkrone einnehjalt; den tredje parameteren er MTU-en da einetten vart opna: når det siste nettverket som kravde MTU forlet, vert han brukt til gjenoppreising.

- Før speling av vert det validera at inkrementet framleis samsvarer med den gjeldande tabellen, inkludert delt MTU. Dersom nye krav har danna inkrement i mellomtida, gjev det gamle inkrementet `Superseded`, og einetten vert ikkje drøynd tilbake i gammal tilstand.
- Adressar og rutings landar først, MTU sendast ut til slutt; dersom einetten avvísar ein MTU, vert ikkje adressane og rutingsa i same inkrement halde oppe.
- Fjerning gjer før tilføying, slik at adressar ikkje visst for eit kort øyeblikk to gonger; oppføringar einetten allereie matchar, vert hoppa over, derfor er det å spele same inkrement idempotent.
- Fjerning av adresse ryddar primærkjelda frå spikka rutings, derfor vert rute-snapshoten lesen etter adressefasen, slik at seinare tilføyingar kan omkrive røyen.

Dersom eit steg feilar, vert tabellen merka som trengje retting. Neste endring av kravet vil omrapportere alle gjeldande oppføringar og fullføre fjerne som det feila inkrementet ikkje kom fullført med; elles vil adressar eller rutings frå avfjerna nettverk vere på einetten permanent.

`ClaimTable::submit` sendar inn via asynkron `CtlSink` og gjer bruk av same friskheitsvalidering og feilmelding. `MuxDelta::submit` er ein naken innsending-portal utan tabell: han kan ikkje samanlikne einnesnapshot eller validera om inkrementet framleis er gjeldande; berre for stader der ein ikkje får tak i `ClaimTable`.

### Låsfri fordeling

`MuxRouter` byggjer hasj-kassar etter prefikslengd og spør frå lengste til kortaste prefiks; dersom kjeldeadressa i ein strøyming ikkje ligg innanfor målprefikset, må ho òg tilhøyre det oppfatta nettverket.

Ei- og mottaksvegar tar ingen lås, rører ikkje atomære variabelar, gjer ikkje per-pakke høgdeallokering, og går ikkje gjennom mellomleggjande innsamlingsbatjar:

- `dispatch_rx` vel nettverk etter måladresse, validerer kjeldeadresse-tilhøyring, skriv inn i `PktMeta::net_id` og gjev vidare til tilbakemeldinga i original rekkjefølgje.
- `collect_tx` validerer berre at måladressa tilhøyrer senderettverket. Virtuelt nettverk er same-prosess-kode som held einnehjalt; kjeldeadresse-forskap er ikkje ein grense dette laget kan verne; berre å sjekke mål tillèt nettverket å legitimt bruke lenke-lokale kjeldeadressar.

`FlowCache` brukar adresseparet i `itun_pkt::FlowKey` som nøkkel, vel gruppe med `addr_hash` og brukar 4-vegset gruppe-assosiativ, med fast tak på `FLOW_CACHE_LIMIT` (4096 oppføringar); oppføringar gå ut etter `FLOW_TTL_SEC` (180 sekund) utan bruk. Typen er definert i `itun_pkt`; `itun_mux` eksporterer ikkje lenger typen med same namn. Heile tabellen tømast på konstant tid via generasjonsnummer, utan å røre høgda.

Hot-endring der prefikslista er uendra (til døber berre justerast av MTU) beheld strømbuffen; kvar endring i prefiks tømde buffen, fordi nettverket i buffen kanskje ikkje lenger eier måladdressa som spikkar ho.

### Fasade

`Mux` held både `ClaimTable` og `MuxRouter`. Ei endring av kravet oppdaterer kontrolltabell, rutingsprefiks og inkrement samstundes, for å unngå at berre tabellen vert oppdatert medan rutings vert gløymd, slik at trafikk framleis kastast til avfjerna nettverk.

Dei to objekta kan òg brukast uavhengig: dersom ein treng å drive kontrollplan og dataplan frå ulike kjernar, kombinerer ein berre `ClaimTable` og `MuxRouter` direkte.

## Bruk

Prosessen nedanfor samsvarar med `examples/claim_router.rs`: erklære to ikkje-overlapande prefiks, validera at stridande krav vert avvist, og deretter gje pakkar vidare til det samsvarande nettverket etter målprefiks.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Lag ein IPv6/UDP-pakke; fordeling les berre adressar og validerer ikkje transportsjekksum.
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
    "net_a +{} adressar +{} rutings; net_b +{} adressar +{} rutings; gjeldande MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Ein adresse eller ruting kan berre tilhøyre eitt nettverk; overlapande krav vert avvist før dei landar.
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
    println!("Ruttar til {net:?}, last {} byte", pkt.payload().len());
  });
  Ok(())
}
```

Når du skal legge inkrementet til einetten, bruk synkron hjalt:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Den tredje parameteren er MTU-en da einetten vart opna; han brukast til gjenoppreising når det siste MTU-kravet forlet.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Grensesnitt

### `ClaimTable::upsert`

Byt ut heile kravet for eit nettverk og gje attende minste inkrement. Ved valideringsfeil endrar verken tabell eller einett.

### `ClaimTable::add_addr` / `del_addr`

Legg til eller fjern ein adresse i eit eksisterande krav og gje attende inkrementet. Dersom adressa allereie er i kravet eller ikkje finst, gjev det tomt inkrement utan systemkall.

### `ClaimTable::add_route` / `del_route`

Legg til eller fjern ein ruting i eit eksisterande krav og gje attende inkrementet. Rutinga vert først normalisert etter nettverkets adresse før ho deltek i samanlikning.

### `ClaimTable::remove`

Fjern eit nettverk og gje attende alle adressane og rutingsa det frigjer.

### `ClaimTable::claim` / `effective_mtu`

Les gjeldande krav for eit nettverk, og minimums-MTU-en for alle montra nettverk.

### `ClaimTable::sync_ctl`

Spel inkrementet av mot `TunCtl`. Sjekkar først friskheit; ved feil vert rettingstilstanda registrert; MTU sendast ut til slutt.

### `ClaimTable::submit`

Send inkrementet asynkront via `CtlSink`; validering og feilmelding er same som for `sync_ctl`.

### `MuxDelta::is_empty`

Avgere om inkrementet ikkje inneheld noko einneoperasjon.

### `MuxDelta::submit`

Send inkrementet direkte utan `ClaimTable`: først fjern, så legg til, til slutt MTU. Kan ikkje validera friskheit; gjentekne innsendingar konvergerer berre ved einneoperasjonenes idempotens.

### `MuxRouter::upsert`

Installer eller byt ut målprefiksa eit nettverk eigar. Prefikslista vert normalisert før samanlikning; berre endring i lista byggjer om kassane og tømde strømbuffen.

### `MuxRouter::remove`

Fjern nettverk og tøm spikka strøymingar.

### `MuxRouter::dispatch_rx`

Lengste prefiksmotivasjon etter måladresse, validering av kjeldeadresse-tilhøyring, skriv inn `net_id` før gjevidar til tilbakemelding. Pakkar som ikkje samsvarer eller som har kjeldeadresse utanfor nettverket vert forkast.

### `MuxRouter::collect_tx`

Lag pakkar med måladresse i `net` saman i utbatsjen til nettverkskortet, skriv inn `net_id`; øvrigi pakkar forkastast.

### `MuxRouter::flow_len`

Gje att talet på gjeldande spikka strøymingar, for å observere buffer-flukta.

### `FlowCache::get` / `insert`

Opne strømbuff-søk og skriv-grensesnitt; nøkkeltypen kjem frå `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Nøkkelen inneheld berre adressepar; øvrigi felt er intern implementasjon i itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` fornyar ikkje tidsstempel; `insert` overskriv utgjiande eller eldste oppføring når gruppa er full.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` oppdaterer kravtabell og rutingsprefiks samstundes; ved avvising endrar verken halvdel.

## Avhengigheiter

- [itun_trait](https://crates.io/crates/itun_trait): adressar, rutings, `TunCtl`, `CtlSink` og `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6-parsing, pakkebatjar og strømbuff-nøkkelen `FlowKey`.
- [ihash](https://crates.io/crates/ihash): prefikstabell og strømbuff-hasj.
- [coarsetime](https://crates.io/crates/coarsetime): grovkorns klokke for strømbuffen.

## Prestasjonstest i detalj

${ ./bench/detail.md }
