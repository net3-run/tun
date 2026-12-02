# itun_mux

Eblas, ke pluraj sendependaj virtualaj retoj reuzu la saman TUN-aperaton.

La kontrola plano unue pruvu, ke adresoj kaj itinaŭsufikoj de la retoj ne superkovas unu la alian, tiam kompresi ĉiun ŝanĝon al minimuma kromaĵo; la datuma plano disdividu laŭ plejlonga antaŭsufiko de la celadreso kaj per finita flu-kachejo fisku verigitajn fluojn al la korespondanta reto.

Tiu taŭgas por situoj, en kiuj pluraj superkovaj retoj ekzplas sur la sama gastuĝo kaj ĉiuj fluoj dividas unu virtualan retpafon kaj unu nuklusbinditan sendirvoĉon.

## Prestaĵa taksado

${ ./bench.md }

## Nuklejaj kapabloj

### Ekskluzivaj deklaroj

`MuxClaim` priskribas lokajn adresojn, itinojn kaj MTU-n, kiujn reto okupos. Ambaŭlistoj traktatas kiel aroj: ordinigo kaj deduplikado antaŭ komparo; la ordo, kiun la vokanto donis, ne influas la kromaĵon.

En sama deklaro, por sama adreso oni konservas nur plej larĝan antaŭsufikon; por sama celtaŭsufiko nur plej malaltan metron. Tio kongruas kun la eroj, kiujn la kerno finfine konservas.

`ClaimTable::upsert` unue faras ĉiujn kontrolon, tiam sendas en unu paŝo:

- Adresoj devas esti deklareblaj; ligitaj, grupsendaj, cirklaj kaj nespecitaj adresoj donas `NotSupported`.
- La preferata fonto de itino devu aparteni al adreso de la propra reto, alie `Conflict` estos donita. La kerno malfermos la preferatan fonton de la itino ĉe malapero de la adreso; forigo de tiu adreso de alia reto daŭre antaŭlos la deklaron rilate al la aperato, kaj neniu sekvanta kromaĵo riparus ĝin.
- Nova deklaro ne superkovu adresojn aŭ itinaŭsufikojn de aliaj retoj, alie `Conflict` estos donita; rifita deklaro ne duonfiksos.

Antaŭsufika ŝanĝo de adreso redonigus la itinon, kiu ĝin fiksas, por ke la preferata fonto refiksu post reimplantado de la adreso; kiam la adreso daŭre foriĝos, la itinon de tiu reto, kiu ĝin fiksas, malpurigus sian preferatan fonton.

### Minimuma kromaĵo kaj fiaskoriparo

`MuxDelta` portas nur vere ŝanĝitajn erojn: aldonigo/forigo de adresoj kaj itinoj, nova minimuma MTU, aŭ marko ke "la lasta reto, kiu deklaris MTU, forlasis".

`ClaimTable::sync_ctl` replas kromaĵon al la sinka aperatmanĝo; la tria parametro estas la MTU ĉe aperat-malfermo, uzata por restaŭro kiam la lasta MTU-deklaro forlasas.

- Antaŭ la replado kontrolu, ke la kromaĵo ankoraŭ kongruas al la nuna tabelo, inkluzive de la dividata MTU. Se dumtempe nova deklaro jam generis kromaĵon, la malnova kromaĵo donos `Superseded` kaj ne repuŝos la aperaton al la malnova stato.
- Adresoj kaj itinoj unue fiksos; MTU laste sendos. Se aperato rifuzas iun MTU-n, la adresoj kaj itinoj de la sama kromaĵo ne blokiĝos.
- Forigo antaŭ aldonigo; adreso ne aperos dufoje momentale. Eroj jam kongruaj al la aperato pasigos, do ripetado de la sama kromaĵo estas idempotenta.
- Forigo de adreso malpurigas la preferatan fonton de la itinon, kiu ĝin fiksas; do la itin-snapŝoto legos post la adresfazo, por ke la sekvanta aldonigo povu redonigi tiun eron.

Fiasko en iu paŝo markos la tabelon kiel atendanta riparon. La sekva deklaro-ŝanĝo resendos ĉiujn nunajn erojn kaj aldonos la nefinitajn forigojn de la fiaskinta kromaĵo; alie adresoj aŭ itinoj de forigita reto daŭre restos sur la aperato.

`ClaimTable::submit` sendas per asinkrona `CtlSink`, reuzante la saman freŝecontrolon kaj fiaskonotaron. `MuxDelta::submit` estas nura senda enirejo sen disponebla tabelo: ĝi ne povas kompari aperat-snapŝoton aŭ kontroli, ĉu la kromaĵo ankoraŭ estas nuna; taŭga nur tie, kie `ClaimTable` ne estas atingebla.

### Senluka disdivido

`MuxRouter` konstruas haŝ-kegojn laŭ antaŭsufika longo, demandas de plejlonga al plejmallonga antaŭsufiko; se la fonta adreso de la sama fluo ne estas ene de la celtaŭsufiko, ĝi devas aparteni al la kongruinta reto.

Nek sendirvoja, nek riceviva vojo prenas luksojn, ne tuŝas atoman variablon, ne faras paŝojn de stakaj alokaĵoj, nek tra pasas mezinteran provizoran grupon:

- `dispatch_rx` elektas reton laŭ la celadreso, kontrolas la apartenon de la fonta adreso, skribas en `PktMeta::net_id`, kaj tiam pasigas al la rekurso laŭ la origina ordo.
- `collect_tx` kontrolas nur, ke la celadreso apartenas al la sendanta reto. Virtuala reto estas kodo en la sama procezo, kiu tenas la aperatmanĝon; fonta adreskaŝo ne estas limo, kiun ĉi tiu nivelo povas defendi; kontrolado nur de celadreso ankaŭ permesas legalan uzon de ligitaj fontaj adresoj.

`FlowCache` uzas adresoparon de `itun_pkt::FlowKey` kiel ŝlosilon, elektas grupon per `addr_hash`, aplikas 4-vojan grupokongruan strukturon kun fiksita limo `FLOW_CACHE_LIMIT` (4096 eroj); eroj pereksas post `FLOW_TTL_SEC` (180 sekundoj) neuzado. La tipo estas difinita de `itun_pkt`; `itun_mux` ne plu eksportas samnoman tipon. Entabla purigo kompletigas en konstanta tempo per generacionumero, ne tuŝante la stakon.

Varma ĝisdatigo sen antaŭsufika ŝanĝo (ekz., nur MTU-regulado) konservas la flu-kachejon; iu ajn antaŭsufika ŝanĝo purigos la kachejon, ĉar reto en la kachejo eble jam ne posedas la celadreson, kiu ĝin fiksas.

### Fasadaro

`Mux` samtempe tenas `ClaimTable`-n kaj `MuxRouter`-n. Unu deklaro-ŝanĝo samtempe ĝisdatigas la kontroltabelon, la itinajn antaŭsufikojn kaj la kromaĵon, evitante ĝisdatigon nur de la tabelo sen la itinoj, kio kaŭzus, ke fluoj daŭre sendiĝu al forigita reto.

Ambaŭ objektoj restas uzeblaj sendepende: se necesas stari la kontrolplanon kaj datumplanon de malsamaj nukloj, sufiĉas kombini `ClaimTable`-n kaj `MuxRouter`-n.

## Uzo

La suba fluo kongruas kun `examples/claim_router.rs`: deklaru du ne superkovajn antaŭsufikojn, kontrolu ke konflikta deklaro rifuziĝas, kaj pasigu paktojn al la korespondanta reto laŭ celtaŭsufiko.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Konstrukto de IPv6/UDP pakto; la disdivido legas nur adresojn, ne kontrolas transportnivelajn kontrolsumojn.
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
    "net_a +{} adresoj +{} itinoj; net_b +{} adresoj +{} itinoj; vigla MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Unu adreso aŭ itino povas aparteni nur al unu reto; superkovaj deklaroj rifuziĝas antaŭ fiksado.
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
    println!("Itino al {net:?}, ŝarĝo {} bajtoj", pkt.payload().len());
  });
  Ok(())
}
```

Kiam fiksante la kromaĵon al la aperato, uzu sinkan manĝon:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // La tria parametro estas la MTU ĉe aperat-malfermo; la lasta MTU-deklaro, forlasante, uzas ĝin por restaŭro.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interfaco

### `ClaimTable::upsert`

Anstataŭu la tutan deklaron de reto kaj revenu minimuman kromaĵon. Ĉe fiasko de kontrolado, nek la tabelo nek la aperato ŝanĝiĝos.

### `ClaimTable::add_addr` / `del_addr`

Aldonu aŭ forigu adreson al la ekzistanta deklaro kaj revenu kromaĵon. Se la adreso jam estas en la deklaro aŭ ne plu ekzistas, revenu nulan kromaĵon, sen sistemvoko.

### `ClaimTable::add_route` / `del_route`

Aldonu aŭ forigu itinon al la ekzistanta deklaro kaj revenu kromaĵon. La itino unue normaligiĝas laŭ la retaj adresoj, antaŭ ol partopreni komparadon.

### `ClaimTable::remove`

Forigu reton kaj revenu ĉiujn adresojn kaj itinojn, kiujn ĝi liberigis.

### `ClaimTable::claim` / `effective_mtu`

Legu la nunan deklaron de reto kaj la minimuman MTU de ĉiuj konektitaj retoj.

### `ClaimTable::sync_ctl`

Replasu la kromaĵon al `TunCtl`. Unue kontrolu freŝecon; fiaskokaze registu ŝtaton atendan riparon. MTU laste sendos.

### `ClaimTable::submit`

Sendu la kromaĵon per `CtlSink` asinkrone; kontrolado kaj fiaskonotado kiel en `sync_ctl`.

### `MuxDelta::is_empty`

Determinu, ĉu la kromaĵo ne enhavas iujn ajn aperatajn operaciojn.

### `MuxDelta::submit`

Sen `ClaimTable`, rekte sendu la kromaĵon: unue forigo, tiam aldonigo, laste MTU. Freŝeco ne kontroligebla; ripetata sendado rulas nur je la idempotenco de la aperataj operacioj por konverĝo.

### `MuxRouter::upsert`

Instalu aŭ anstataŭu celajn antaŭsufikojn de reto. La antaŭsufika listo komparas post normaligo; nur listŝanĝo rekonstruas kegojn kaj purigas la flu-kachejon.

### `MuxRouter::remove`

Forigu reton kaj purigu la fiksitan fluojn.

### `MuxRouter::dispatch_rx`

Plejlonga antaŭsufika kongrulo laŭ celadresoj, kontrolado de fonta adreso-apartenado, skribo en `net_id` kaj pasigo al rekurso. Paktoj sen kongrulo aŭ kun fonto ne apartena al la reto foriĝos.

### `MuxRouter::collect_tx`

Kunfandu paktojn, kies celadreso apartenas al `net`, en la retpafa elira grupon, skribante `net_id`; la restajn forviĝos.

### `MuxRouter::flow_len`

Revunu la nunan nombron de fiksita fluojn, por observi kachejon osciladon.

### `FlowCache::get` / `insert`

Publikaj kachejaj interfasoj por enketado kaj skribo; la ŝlosila tipo venas de `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Ŝlosilo enhavanta nur adresoparon; la aliaj kampoj estas internaj implementoj de `itun_pkt`.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` ne refresigas la horomarkon; `insert` ĉe plena grupo kovras perintecon aŭ plej malnovan eron.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` samtempe ĝisdatigas la deklartabelon kaj la itinajn antaŭsufikojn; ĉe rifuzo ambaŭ partoj restas neŝanĝitaj.

## Dependeco

- [itun_trait](https://crates.io/crates/itun_trait): adresoj, itinoj, `TunCtl`, `CtlSink` kaj `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6-analizo, paktaj grupoj kaj flu-kacheja ŝlosilo `FlowKey`.
- [ihash](https://crates.io/crates/ihash): haŝoj por antaŭsufikaj tabeloj kaj flu-kachejoj.
- [coarsetime](https://crates.io/crates/coarsetime): krudeca horloĝo por la flu-kachejo.

## Prestaĵa taksada detalo

${ ./bench/detail.md }
