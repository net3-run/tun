# itun_mux

Laat verskeie onafhanklike virtuele netwerke dieselfde TUN-toestel hergebruik.

Die beheervlak bewys eers dat die adresse en rotervoerstels van elke netwerk mekaar nie oorkruis nie, en verdig dan elke verandering tot 'n minimale inkrement; die datavlak verdeel stroom volgens langste-voerstel-ooreenkoms op bestemmingsadres en gebruik 'n begrensde stroomkas om geverifieerde strome aan die ooreenkommende netwerk vas te lê.

Geskik vir senario's waar verskeie oordaknetwerke op dieselfde gasheer geloop word en alle verkeer 'n virtuele netwerkkaart en 'n kerngebonde ontving/ontstuur-lus moet deel.

## Prestasietoetse

${ ./bench.md }

## Kernvermoëns

### Eksklussiewe eise

`MuxClaim` beskryf die plaaslike adresse, routes en MTU wat 'n netwerk in beslag wil neem. Beide lyste word as versameling hanteer: sorteer, ontdupliseer en dan vergelyk; die volgorde wat die roeper gee, beïnvloed nie die inkrement nie.

Binne dieselfde eis word slegs die breedste voerstel vir dieselfde adres behou, en slegs die laagste metric vir dieselfde bestemmingsvoerstel; dit stem ooreen met die item wat die kern uiteindelik behou.

`ClaimTable::upsert` voer eers alle kontroles uit en dien dan in een keer in:

- Adresse moet verklaarbaar wees; skakel-lokaal, multicastering, lus en ongespesifiseerde adresse gee `NotSupported` terug.
- Die primêre bron van 'n route moet tot die adresse van hierdie netwerk behoort, anders word `Conflict` teruggegee. Die kern ontbind die primêre bron van 'n route wanneer 'n adres verdwyn; as 'n ander netwerk daardie adres verwyder, sal hierdie eis permanent voor die toestel wees, en geen latere inkrement kan dit herstel nie.
- 'n Nuwe eis mag nie met die adresse of rotervoerstels van die ander netwerke ooreenstem nie; anders word `Conflict` teruggegee. 'n Geweierde eis val nie half toe nie.

Wanneer 'n adres se voerstel verander word, word die routes wat dit vaslê saam herskryf sodat die primêre bron herstel nadat die adres teruggeplaas is; wanneer 'n adres permanent verwyder word, skoon die netwerk se vasgelêde routes die primêre bron op.

### Minimale inkremente en mislukkingsherstel

`MuxDelta` dra slegs werklik veranderde items: adresse of routes bygevoeg of verwyder, nuwe minima MTU, of 'n teken dat "die laaste netwerk wat MTU verklaar het, verlaat het".

`ClaimTable::sync_ctl` speel die inkrement af op die sinkrone toestelhandvatsel; die derde parameter is die MTU toe die toestel oopgemaak is: word gebruik om te herstel wanneer die laaste MTU-verklarende netwerk verlaat.

- Vóór die afspeling word die inkrement geëvalueer om te verseker dat dit steeds met die huidige tabel ooreenstem, insluitend gedeelde MTU. As 'n nuwe eis in die tussentyd 'n inkrement gegenereer het, gee die ou inkrement `Superseded` terug en stoot die toestel nie terug na 'n ou toestand nie.
- Adresse en routes word eers toegewend, MTU laas afgelewer; as die toestel 'n MTU weier, word die adresse en routes van dieselfde inkrement nie saam geblokkeer nie.
- Verwyderings gaan vóór byvoegings, 'n adres verskyn nie tydelik twee keer nie; items waarop die toestel reeds ooreenstem, word oorgeslaan, dus is herafspeling van dieselfde inkrement idempotent.
- Adresverwydering skoon die primêre bron van vasgelêde routes, dus word die route-snapshot ná die adresfase gelees, sodat die oopvolgende byvoegings daardie ry kan herskryf.

Enige mislukking op enige stap merk die tabel as te herstel. Die volgende eismutasing herstuur alle huidige items en maak die onvoltooide verwyderings van die mislukte inkrement goed; anders sal die adresse of routes van 'n ontkoppelde netwerk permanent op die toestel bly.

`ClaimTable::submit` dien via 'n asinkrone `CtlSink` in en hergebruik dieselfde versheidstoetsing en mislukkingboekhouding. `MuxDelta::submit` is 'n kaal in-dieningspunt sonder tabel: dit kan nie 'n toestel-snapshot vergelyk of toets of die inkrement steeds aktueel is nie, en word slegs gebruik waar `ClaimTable` nie beskikbaar is nie.

### Sluitvry stroomverdeling

`MuxRouter` bou harsbuitekens volgens voerstellengte en query van langste na kortste voerstel; die bronadres van 'n stroom moet, indien dit nie binne die bestemmingsvoerstel val nie, steeds tot die ooreenkomende netwerk behoort.

Ontvangst- en stuurpads neem geen sleutels, raak geen atomiese veranderlikes aan, doen geen per-pakket stoeltoewysing nie, en gaan nie deur 'n tussentydse voorloophoepie nie:

- `dispatch_rx` kies die netwerk volgens bestemmingsadres, toets die bronadres se toekoms, skryf `PktMeta::net_id`, en lewer dan in oorspronklike volgorde aan die terugroepfunksie op.
- `collect_tx` toets slegs of die bestemmingsadres tot die verstuurde netwerk behoort. Virtuele netwerke is kode in dieselfde proses wat die toestelhandvatsel hou; bronadres-bedrog is nie 'n grens wat hierdie laag kan waag nie; slegs die bestemming toets, stel netwerke ook toelaat om skakel-lokaal bronadresse wettig te gebruik.

`FlowCache` gebruik die adrespaar van `itun_pkt::FlowKey` as sleutel, kies groepe met `addr_hash`, gebruik 4-weg-geassosieerde groepering, vaste limiet `FLOW_CACHE_LIMIT` (4096 items); items verloof ná `FLOW_TTL_SEC` (180 sekondes) onaktiwiteit. Die tipes word deur `itun_pkt` gedefinieer; `itun_mux` eksporteer nie langer 'n tipe met dieselfde naam nie. Die hele tabel word in konstante tyd via 'n generasienommer geleeg, sonder om die stapel aan te raak.

'n Hot-opdatering waar die voerstellys nie verander het nie (byvoorbeeld slegs MTU verstel) behou die stroomkas; enige voerstelverandering maak die kas leeg, aangesien die netwerk in die kas reeds nie meer die bestemmingsadres het waarmee dit vasgelê is nie.

### Facade

`Mux` hou `ClaimTable` en `MuxRouter` gelyktydig. 'n Eiseverandering werklik die beheertabel, rotervoerstels en inkrement gelyktydig op, om te voorkom dat slegs die tabel opgewerk word terwyl routes vergeet word, wat verkeer sou laat voortgaan na 'n ontkoppelde netwerk.

Die twee voorwerpe bly ook onafhanklik gebruikbaar: wanneer beheer- en datavlakke van verskillende kerry gedryf moet word, kombineer `ClaimTable` en `MuxRouter` direk.

## Gebruik

Die volgende vloeiepas is konsekwent met `examples/claim_router.rs`: verklaar twee nie-oorvleegende voorstels, toets dat konfliktende eise geweier word, en lewer dan pakke volgens bestemmingsvoorstel aan die ooreenkommende netwerk.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

//// Konstrueer 'n IPv6/UDP-pakket; stroomverdeling lees slegs adresse en toets nie oordraglaag-kontrolesomme nie.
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
    "net_a +{} adresse +{} routes; net_b +{} adresse +{} routes; effektiewe MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // 'n adres of route kan slegs tot een netwerk behoort; oorkruisende eise word vóór toewending geweier.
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
    println!("Roet na {net:?}, belasting {} bytes", pkt.payload().len());
  });
  Ok(())
}
```

Wanneer 'n inkrement na die toestel toegepas word, gebruik 'n sinkrone handvatsel:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Die derde parameter is die MTU toe die toestel oopgemaak is; word gebruik om te herstel wanneer die laaste MTU-eis verlaat.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Koppelvlak

### `ClaimTable::upsert`

Vervang die volledige eis van 'n netwerk en gee die minimale inkrement terug. By kontrole-mislukking bly tabel en toestel ongewysig.

### `ClaimTable::add_addr` / `del_addr`

Voeg 'n adres by of verwyder dit uit 'n bestaande eis en gee die inkrement terug. As die adres reeds in die eis is of nie meer bestaan nie, word 'n leë inkrement teruggegee, sonder stelselaanroepe.

### `ClaimTable::add_route` / `del_route`

Voeg 'n route by of verwyder dit uit 'n bestaande eis en gee die inkrement terug. Routes word eers geminimaliseer volgens netwerkadresse voordat hulle in die vergelyking ingesluit word.

### `ClaimTable::remove`

Ontkoppel 'n netwerk en gee al sy vrygestelde adresse en routes terug.

### `ClaimTable::claim` / `effective_mtu`

Lees die huidige eis van 'n netwerk, asook die minima MTU van alle aangehekte netwerke se eise.

### `ClaimTable::sync_ctl`

Speel die inkrement af op `TunCtl`. Toets eers versheid; registreer 'n te-herstel-toestand by mislukking; MTU word laas afgelewer.

### `ClaimTable::submit`

Dien die inkrement asinkron via `CtlSink` in; kontroles en mislukkingboekhouding is dieselfde soos `sync_ctl`.

### `MuxDelta::is_empty`

Bepaal of die inkrement geen toesteloperasies bevat nie.

### `MuxDelta::submit`

Dien die inkrement direk in sonder `ClaimTable`: eers verwyder, dan byvoeg, laas MTU. Versheid kan nie getoets word nie; herhaalde in-diening konvergeer slegs op die idempotentheid van toesteloperasies.

### `MuxRouter::upsert`

Installeer of vervang die bestemmingsvoerstels wat deur 'n netwerk besit word. Vorestelliste word geminimaliseer en dan vergelyk; slegs 'n lysverandering herbou die harsbuitekens en maak die stroomkas leeg.

### `MuxRouter::remove`

Ontkoppel die netwerk en maak vasgelêde strome leeg.

### `MuxRouter::dispatch_rx`

Langste-voerstel-ooreenkoms op bestemmingsadres, toets bronadres se toekoms, skryf `net_id` en lewer aan die terugroepfunksie. Pakke wat nie ooreenstem nie of waarvan die bron nie tot die netwerk behoort nie, word weggegooi.

### `MuxRouter::collect_tx`

Pakke waarvan die bestemmingsadres tot `net` behoort, word by die netwerkkaart se uitgaande klip gemeng, `net_id` word geskryf; ander pakke word weggegooi.

### `MuxRouter::flow_len`

Gee die huidige aantal vasgelêde strome terug, gebruik om kas-oeskud waar te neem.

### `FlowCache::get` / `insert`

Oopbare kas-opsoek- en skryfkoppelvlak; sleuteltype kom van `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Sleutel bevat slegs 'n adrespaar; ander velds is interne implementasie van itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` verfris nie die stempel nie; `insert` overskryf 'n verouderde item of die oudste item wanneer 'n groep vol is.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` werklik die eistabel en rotervoerstels gelyktydig op; by weiering beweeg geen van die twee helftes nie.

## Afhanklikhede

- [itun_trait](https://crates.io/crates/itun_trait): adresse, routes, `TunCtl`, `CtlSink` en `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6-ontleding, pakketklippe en stroomkas-sleutel `FlowKey`.
- [ihash](https://crates.io/crates/ihash): voersteltabel en stroomkas-hars.
- [coarsetime](https://crates.io/crates/coarsetime): grof-koersklok vir die stroomkas.

## Prestasietoetsbesonderhede

${ ./bench/detail.md }
