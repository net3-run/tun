# itun_mux

Lubab mitmel sõltumatul virtuaalvõrgul jagada sama TUN-seadet.

Juhtimistasand tõestab esmalt, et võrkude aadressid ja marsruudieesliited ei kattu, ning surub seejärel iga muudatuse minimaalseks deltaks; andmetasand suunab liikluse sihtaadressi pikima eesliite vastavuse järgi ning kinnitab piiratud voogude vahemälu abil valideeritud vood vastavasse võrku.

Mõeldud olukordadeks, kus samal hostil töötab mitu overlay-võrku, kuid kogu liiklus peaks jagama üht virtuaalset võrgukaarti ja üht tuumaga seotud vastuvõtu-/saatmistsüklit.

## Jõudluse hindamine

${ ./bench.md }

## Põhivõimekused

### Vastastikku välistavad deklaratsioonid

`MuxClaim` kirjeldab kohalikke aadresse, marsruute ja MTU-d, mida üks võrk soovib hõivata. Mõlema poole loendeid käsitletakse hulgana: enne võrdlemist sorteeritakse ja dubleeritud eemaldatakse; kutsuja antud järjekord ei mõjuta deltat.

Sama deklaratsiooni piires jäetakse sama aadressi kohta alles ainult kõige laiem eesliide ja sama sihteesliite kohta ainult madalaim metric; see on kooskõlas kirjetega, mille kernel lõpuks alles jätab.

`ClaimTable::upsert` teeb esmalt kõik valideerimised ja seejärel esitab muudatuse korraga:

- Aadress peab olema deklareeritav; link-local-, multicast-, loopback- ja määramata aadressi korral tagastatakse `NotSupported`.
- Marsruudi eelistatud allikas peab kuuluma selle võrgu aadresside hulka, vastasel juhul tagastatakse `Conflict`. Kernel vabastab marsruudi eelistatud allika, kui aadress kaob; kui teine võrk selle aadressi eemaldab, jääb see deklaratsioon seadme olekust püsivalt ette ning ükski hilisem delta ei suuda seda parandada.
- Uus deklaratsioon ei tohi kattuda ülejäänud võrkude aadresside ega marsruudieesliidetega, vastasel juhul tagastatakse `Conflict`; tagasilükatud deklaratsioon ei rakendu osaliselt.

Aadressi eesliite muutmine kirjutab ümber ka sellega kinnitatud marsruudid, et eelistatud allikas taastuks pärast aadressi tagasipanekut; kui aadress eemaldatakse jäädavalt, tühjendavad selle võrgu poolt sellega kinnitatud marsruudid eelistatud allika.

### Minimaalne delta ja tõrgete parandamine

`MuxDelta` sisaldab ainult tegelikult muutunud kirjeid: aadresside lisamine/eemaldamine, marsruutide lisamine/eemaldamine, uus minimaalne MTU või märge „viimane MTU-d deklareerinud võrk on lahkunud“.

`ClaimTable::sync_ctl` taasesitab delta sünkroonsele seadme handle'ile; kolmas parameeter on MTU seadme avamise hetkel: seda kasutatakse taastamiseks, kui viimane MTU-d deklareerinud võrk lahkub.

- Enne taasesitamist kontrollitakse, et delta vastab endiselt praegusele tabelile, sealhulgas jagatud MTU-le. Kui selle aja jooksul on uus deklaratsioon juba delta tekitanud, tagastatakse vana delta puhul `Superseded` ega lükata seadet tagasi vanasse olekusse.
- Aadressid ja marsruudid rakendatakse enne, MTU saadetakse viimasena; kui seade mõne MTU tagasi lükkab, ei jää sama delta aadressid ja marsruudid selle tõttu kinni.
- Kustutamine toimub enne lisamist, nii et aadress ei esine lühiajaliselt kaks korda; seadmega juba sobivad kirjed jäetakse vahele, mistõttu sama delta kordamine on idempotentne.
- Aadressi kustutamine tühjendab sellega kinnitatud marsruutide eelistatud allika, seega loetakse marsruutide hetktõmmis pärast aadresside etappi, et järgnev lisamine saaks selle rea ümber kirjutada.

Mis tahes sammu ebaõnnestumine märgib tabeli parandamist vajavaks. Järgmine deklaratsioonimuudatus esitab uuesti kõik praegused kirjed ja lõpetab nurjunud deltas tegemata jäänud kustutamised; muidu jääksid eemaldatud võrgu aadressid või marsruudid seadmesse jäädavalt alles.

`ClaimTable::submit` esitab asünkroonse `CtlSink` kaudu, kasutades sama värskuskontrolli ja tõrgete arvestust. `MuxDelta::submit` on paljas esitamise sisendpunkt, kus tabelit pole saadaval: see ei saa võrrelda seadme hetktõmmist ega kontrollida, kas delta on endiselt praegune, ja sobib ainult kohtadesse, kus `ClaimTable` pole kättesaadav.

### Lukuvaba suunamine

`MuxRouter` loob eesliite pikkuse järgi räsikorvid ja pärib pikimast eesliitest lühemate poole; kui sama voo lähteaadress ei asu sihteesliite sees, peab see lisaks kuuluma vastavasse võrku.

Nii vastuvõtu- kui ka saatmisteekond ei võta lukke, ei puutu aatommuutujaid, ei tee iga paketi jaoks hüvemälu eraldamist ega läbi vahepealset ajutist paketipartii:

- `dispatch_rx` valib võrgu sihtaadressi järgi, kontrollib lähteaadressi kuuluvust, kirjutab `PktMeta::net_id` välja ja annab seejärel paketid algses järjekorras tagasikutsele.
- `collect_tx` kontrollib ainult, et sihtaadress kuulub saatvale võrgule. Virtuaalvõrk on sama protsessi kood, mis hoiab seadme handle'it, ning lähteaadressi võltsimine ei ole piir, mida see kiht suudaks hoida; ainult sihtaadressi kontrollimine lubab võrgul seaduslikult kasutada link-local lähteaadressi.

`FlowCache` kasutab võtmena `itun_pkt::FlowKey` aadressipaari, valib komplekti `addr_hash` abil, on 4-suunaline komplektassotsiatiivne ning ülempiir on fikseeritud `FLOW_CACHE_LIMIT` (4096 kirjet); kirjed aeguvad pärast `FLOW_TTL_SEC` (180 sekundit) kasutamata olekut. Tüübi määrab `itun_pkt`, `itun_mux` ei ekspordi enam samanimelist tüüpi. Kogu tabeli tühjendamine toimub generatsiooninumbri abil konstantse ajaga ega puutu hüvemälu.

Kuumuuendus, mille puhul eesliitete loend ei muutu (näiteks ainult MTU reguleerimine), säilitab voogude vahemälu; iga eesliitemuudatus tühjendab vahemälu, sest vahemälus olev võrk ei pruugi enam omada sihtaadressi, mis selle sinna kinnitas.

### Fassaad

`Mux` hoiab korraga nii `ClaimTable`-i kui ka `MuxRouter`-it. Üks deklaratsioonimuudatus uuendab korraga juhtimistabelit, marsruudieesliiteid ja deltat, vältides olukorda, kus tabelit uuendatakse, kuid marsruudid unustatakse, mistõttu liiklus suunataks edasi juba eemaldatud võrku.

Mõlemad objektid jäävad ka eraldi kasutatavaks: kui juhtimis- ja andmetasandit on vaja käitada erinevatelt tuumadelt, piisab `ClaimTable`-i ja `MuxRouter`-i otsesest kombineerimisest.

## Kasutamine

Järgnev voog vastab näitele `examples/claim_router.rs`: deklareeritakse kaks mittekattuvat eesliidet, kontrollitakse, et vastuoluline deklaratsioon lükatakse tagasi, ning seejärel antakse paketid sihteesliite järgi vastavale võrgule.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Koostab IPv6/UDP-paketi; suunamine loeb ainult aadresse ega kontrolli transpordikihi kontrollsummat.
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
    "net_a +{} aadressi +{} marsruuti; net_b +{} aadressi +{} marsruuti; kehtiv MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Üks aadress või marsruut saab kuuluda ainult ühele võrgule; kattuvad deklaratsioonid lükatakse tagasi enne rakendamist.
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
    println!("Suunatud võrku {net:?}, kasulik koormus {} baiti", pkt.payload().len());
  });
  Ok(())
}
```

Delta seadmele rakendamiseks kasutage sünkroonset handle'it:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Kolmas parameeter on MTU seadme avamise hetkel; seda kasutatakse taastamiseks, kui viimane MTU-deklaratsioon lahkub.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Liides

### `ClaimTable::upsert`

Asendab ühe võrgu täieliku deklaratsiooni ja tagastab minimaalse delta. Valideerimise nurjumisel ei muutu ei tabel ega seade.

### `ClaimTable::add_addr` / `del_addr`

Lisab olemasolevale deklaratsioonile ühe aadressi või eemaldab sealt ühe aadressi ning tagastab delta. Kui aadress on deklaratsioonis juba olemas või seda enam pole, tagastatakse tühi delta ega tehta süsteemikõnet.

### `ClaimTable::add_route` / `del_route`

Lisab olemasolevale deklaratsioonile ühe marsruudi või eemaldab sealt ühe marsruudi ning tagastab delta. Marsruut normaliseeritakse esmalt võrguaadressi järgi ja alles seejärel võrreldakse.

### `ClaimTable::remove`

Eemaldab võrgu ja tagastab kõik aadressid ja marsruudid, mille see vabastas.

### `ClaimTable::claim` / `effective_mtu`

Loeb ühe võrgu praeguse deklaratsiooni ja kõigi lisatud võrkude deklaratsioonide minimaalse MTU.

### `ClaimTable::sync_ctl`

Taasesitab delta `TunCtl`-ile. Esmalt kontrollitakse värskust; nurjumisel märgitakse parandamist vajav olek; MTU saadetakse viimasena.

### `ClaimTable::submit`

Esitab delta asünkroonselt `CtlSink` kaudu; valideerimine ja tõrgete arvestus on samad nagu `sync_ctl` puhul.

### `MuxDelta::is_empty`

Määrab, kas delta ei sisalda ühtegi seadmeoperatsiooni.

### `MuxDelta::submit`

Esitab delta otse ilma `ClaimTable`-ita: esmalt kustutamine, seejärel lisamine ja lõpuks MTU. Värskust ei saa kontrollida; korduv esitamine saavutab lõpliku oleku ainult seadmeoperatsioonide idempotentsuse toel.

### `MuxRouter::upsert`

Paigaldab või asendab ühele võrgule kuuluva sihteesliite. Eesliitete loendeid võrreldakse pärast normaliseerimist; korve ehitatakse uuesti ja voogude vahemälu tühjendatakse ainult loendi muutumisel.

### `MuxRouter::remove`

Eemaldab võrgu ja tühjendab kinnitatud vood.

### `MuxRouter::dispatch_rx`

Teeb sihtaadressi järgi pikima eesliite vastavuse, kontrollib lähteaadressi kuuluvust, kirjutab `net_id` välja ja annab seejärel tagasikutsele. Paketid, mis ei vasta või mille lähteaadress ei kuulu sellesse võrku, visatakse kõrvale.

### `MuxRouter::collect_tx`

Liidab paketid, mille sihtaadress kuulub võrku `net`, võrgukaardi väljundpartiisse ja kirjutab `net_id` välja; ülejäänud paketid visatakse kõrvale.

### `MuxRouter::flow_len`

Tagastab praegu kinnitatud voogude arvu, et jälgida vahemälu kõikumist.

### `FlowCache::get` / `insert`

Avalikud vahemälu pärimis- ja kirjutamisliidesed; võtmetüüp pärineb `itun_pkt`-st:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Võti sisaldab ainult aadressipaari; ülejäänud väljad on itun_pkt sisemine teostus.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` ei värskenda ajatemplit; `insert` kirjutab komplekti täitumisel üle aegunud või vanima kirje.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` uuendab korraga deklaratsioonitabelit ja marsruudieesliiteid; tagasilükkamise korral ei muutu kumbki pool.

## Sõltuvused

- [itun_trait](https://crates.io/crates/itun_trait): aadressid, marsruudid, `TunCtl`, `CtlSink` ja `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6 parsimine, paketipartiid ja voogude vahemälu võti `FlowKey`.
- [ihash](https://crates.io/crates/ihash): eesliitete tabeli ja voogude vahemälu räsimine.
- [coarsetime](https://crates.io/crates/coarsetime): voogude vahemälu jämedateraline kell.

## Jõudluse hindamise üksikasjad

${ ./bench/detail.md }
