# itun_mux

Leyf mörgum sjálfstæðum virtúlu netum að endurnýta sama TUN-tæki.

Stjórnunarsviðið sýnir fyrst fram á að töfugildi og leiðforustur allra netanna séu gagnvægar, þrýstir svo hverri breytingu niður í minnstu brot; gögnasviðið leiðir niður eftir lengstu áfanga forystu og notar takmarkaðan straumhvörf til að festa staðreidda strauma í viðeigandi neti.

Hentar þar sem mörg yfirneðanet keyra á sama gastól en allur umferð deilir einu virtúlu netgervli og kjarnabundnu móttaka og sendingarhvolfi.

## Afllýsing

${ ./bench.md }

## Grunnvæni

### Gagnvægar kröfur

`MuxClaim` lýsir töfugildum, leiðum og MTU sem net vill taka við. Listar beggja meira eru meðhöndlaðir sem safn: raðað, afturkröfuhreinsaður og borin saman; röð sem boðafærir veitir hefur ekki áhrif á brotið.

Í sömu kröfu er aðeins breiðsta forysta fyrir hvert töfugildi varðveitt og aðeins lægsta metric fyrir hverja áfangafórstu; þetta er í samræmi við færslurnar sem kjarninn í lokunum varðveitir.

`ClaimTable::upsert` fer fram allar skoðanir fyrst og skrifar svo allt í einu:

- Töfugildi verða að vera yfirlýsanleg; tengistærð, hópsending, endaending og óskilgreint töfugildi skila `NotSupported`.
- Kjarnafræðslan í leið verður að tilheyra töfugildum netsins sjálfs, annars er slitið með `Conflict`. Kjarninn losar kjarnafræðslu leiðar þegar töfugildið hverfur; ef annað net eyðir þessu töfugildi verður krafa þessi varanlega frambær við tækið og engin síðari brot getur lagað það.
- Ný krafa má ekki skerðast við töfugildi eða leiðforustur annarra netanna, annars er slitið með `Conflict`; afvísuð krafa er ekki hálf lögð á.

Breyting á forystu töfugilds endurrasar leiðirnar sem festu við það, svo kjarnafræðslan endurheimtist eftir að töfugildið er endursett; þegar töfugildi er varanlega fjarlægt, losar leiðir netsins sem festu við það kjarnafræðslu sína.

### Minnstu brot og villuhindrun

`MuxDelta` ber aðeins færslur sem raunverulega breyttust: viðbót eða eið af töfugildum, viðbót eða eið af leiðum, nýju lágmarks-MTU eða merki um að „síðasta netið sem krafðist MTU hafi farið".

`ClaimTable::sync_ctl` endurhljóðar brotið á samstillt tækisvörun; þriðji liðurinn er MTU við tækisopn, notað til að endurheimta þegar síðasta netið sem krafðist MTU fer.

- Fyrir endurhleðslu er staðreitt að brotið samsvarið samninga töluborðið, þar með deilt MTU. Ef ný krafa hefur myndað brot á meðan, skilar gamla brotið `Superseded` og eyðir ekki tækinu aftur til gamals ástands.
- Töfugildi og leiðir eru fyrst lagð á, MTU síðast; ef tækið neitar ákveðnu MTU, hindrar það ekki töfugildin og leiðirnar í sama broti.
- Eið er á undan viðbót, svo töfugildi birtist ekki til tveggja stunda; færslur sem tækið þekkir nú þegar eru úr, sem gerir endurhleðslu sama brots idempótta.
- Eið af töfugildi losar kjarnafræðslu festiu leiða, svo leiðasnið er tekið eftir töfugilda stiginu og viðbóðir í kjölfarið geta endurrasað færsluna.

Annar stimpur villu merkist töluborðið sem að laga. Næsta breyting kröfu endurtilkynnar allra núverandi færslur og klára óklárað eið frá villu broti; annars verða töfugildi eða leiðir fjarlægrs nets varanlega á tækinu.

`ClaimTable::submit` sendir brotið með ósamstilltu `CtlSink` og endurnýtir sömu nýskilgreiningar- og villugagnatölun. `MuxDelta::submit` er núl skyn án töluborðs: það getur ekki samanborið tækisniði né staðreitt að brotið sé enn í gildi, er aðeins hentugt þar sem `ClaimTable` er ekki aðgengileg.

### Leiðbeining án lasso

`MuxRouter` byggir hásbústa eftir forystulengd, leitar frá lengstu forystu niður í stystu; ef upprunatöfugildi straums er ekki innan áfanga forystu, verður það að tilheyra samræmda netinu líka.

Hvorkir móttaka né sendingarleiðar taka lasso, snerta atóma breytur, gera pakka staðið hvolf eða fara í gegnum milligögnahópa:

- `dispatch_rx` velur net eftir áfangatöfugildi, skoðar upprunatöfugildi ábyrgð, skrifar `PktMeta::net_id` og kemur svo í upphafsröð til endurbókar.
- `collect_tx` skoðar aðeins að áfangatöfugildi tilheyri sendandi neti. Virtúlu net eru sámu ferlis kóði sem halda tækisvörun; upprunatöfugildi svik er takmarkun þessa staðar ekki getur gvarið; að skoða aðeins áfangatöfugildi leyfir líka netum að nota tengistærð upprunatöfugildi lögleg.

`FlowCache` notar töfugildapör `itun_pkt::FlowKey` sem lykil, velur hóp með `addr_hash`, notar 4-veg hópband, fast hámark `FLOW_CACHE_LIMIT` (4096 færslur), færslur renna út eftir `FLOW_TTL_SEC` (180 sekúndur) án notkunar. Gerðin skilgreinist af `itun_pkt`; `itun_mux` útletur ekki lengur sömu gerð. Heildarhvörf eyðsla með kynmerki í föstu tíma án þess að snerta hvolfið.

Heitar uppfærslur án breytinga á forystulistum (t.d. aðeins stilla MTU) geyma straumhvörf; allur forystubreyting eyðir hvorfinu, því net í hvorfinu gætu ekki lengur eigið áfangatöfugildið sem festi það.

### Flúgu

`Mux` heldur bæði `ClaimTable` og `MuxRouter`. Ein breyting kröfu uppfærir stjórnunartöluborðið, leiðforustur og brot samtímanlegur, til að forðast að uppfæra aðeins töluborðið en gleyma leiðum og láta umferð halda á fjarlægt net.

Báðir hlutirnir verða einnig sjálfstæðir: þegar stjórnunarsvið og gögnasvið eru keyrt frá mismunandi kjörnum, settu bara `ClaimTable` og `MuxRouter` saman beint.

## Notkun

Flæðið hér að neðan samsvarar `examples/claim_router.rs`: yfirlýsa tveimur gagnvægar forustum, staðreita að mótsagnir kröfur séu afvísuð, og gefa svo pakkum í viðeigandi net eftir áfanga forystu.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Byggt IPv6/UDP-pakka; leiðbeining les aðeins töfugildi, skoðar ekki gagnaflutningshliðar skammvillu.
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
    "net_a +{} töfugildi +{} leið; net_b +{} töfugildi +{} leið; virk MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Eitt töfugildi eða leið má aðeins tilheyra einu neti; mótsagnir kröfur eru afvísuð áður en þær verða virkar.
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
    println!("Leið til {net:?}, hleðsla {} bílstafir", pkt.payload().len());
  });
  Ok(())
}
```

Þegar brot er lagt á tækið, notið samstillt svörun:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Þriðji liðurinn er MTU við tækisopn; notað til að endurheimta þegar síðasta MTU krafa fer.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Skyn

### `ClaimTable::upsert`

Skiptir út fullri kröfu nets og skilar minnstu broti. Ef skoðun mistekst, breytist hvorki töluborð né tæki.

### `ClaimTable::add_addr` / `del_addr`

Bætt eða eyðir töfugildi á fyrirliggjandi kröfu og skilar broti. Ef töfugildi er þegar í kröfunni eða er óskilgreint, skilar tómu broti án kerfiskalls.

### `ClaimTable::add_route` / `del_route`

Bætt eða eyðir leið á fyrirliggjandi kröfu og skilar broti. Leiðir eru fyrst staðlaðar eftir neti töfugildum áður en borin saman.

### `ClaimTable::remove`

Fjarlægir net og skilar öllum töfugildum og leiðum sem það frekar.

### `ClaimTable::claim` / `effective_mtu`

Les núverandi kröfu netsins og lágmarks-MTU allra festu netanna.

### `ClaimTable::sync_ctl`

Endurhljóðar brot á `TunCtl`. Fyrst skoðar nýskilgreiningu; villumistekur stungur út staðið; MTU sendur síðast.

### `ClaimTable::submit`

Sendir brot ósamstillt með `CtlSink`, skoðun og villugagnatölun sömu og í `sync_ctl`.

### `MuxDelta::is_empty`

Ákvarðar hvort brotið inniheldir engin tækisatriði.

### `MuxDelta::submit`

Sendir brot beint án `ClaimTable`: eið fyrst, síðan viðbótir, loks MTU. Getur ekki staðreint nýskilgreiningu; endurtekín sendingar reiðir aðeins á idempótta tækisatriði til að ná samstöðu.

### `MuxRouter::upsert`

Setur upp eða skiptir út áfanga forustum sem net eigur. Forslunarlistar eru staðlaðir áður en borin saman; bústa er endurbyggður og straumhvörf eyddur aðeins þegar listi breytist.

### `MuxRouter::remove`

Fjarlægir net og eyðir festu straumum.

### `MuxRouter::dispatch_rx`

Samræmir eftir lengstu áfanga forystu, skoðar upprunatöfugildi ábyrgð, skrifar `net_id` og kemur svo í endarbók. Pakkar sem ekki samræmast eða upprunatöfugildi tilheyrir ekki netinu eru hendirir.

### `MuxRouter::collect_tx`

Samanburður pakkna með áfangatöfugildi tilheyri `net` í netgervlis útgangshópa, skrifar `net_id`; aðrir pakkur eru hendirir.

### `MuxRouter::flow_len`

Skilar núverandi fjölda festu strauma, notað til að fylgjast með hvörfshögg.

### `FlowCache::get` / `insert`

Opinskilgreint hvarfsleit og skriftaskyn, lykilgerð kemur frá `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Lykill með aðeins töfugildapör; aðrir liðir eru innri í itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` frískar ekki tímamerki; `insert` ofskrifar útrinna eða eldasta færslu þegar hópinn er fullur.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` uppfærir bæði kröfutöluborðið og leiðforustur; afvísuð breytist hvor hlutur.

## Fjárskuldir

- [itun_trait](https://crates.io/crates/itun_trait): Töfugildi, leiðir, `TunCtl`, `CtlSink` og `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6 greining, pakka hópar og straumhvörf lykill `FlowKey`.
- [ihash](https://crates.io/crates/ihash): Forslunartöluborð og straumhvörf hás.
- [coarsetime](https://crates.io/crates/coarsetime): Örverð tími straumhvorfs.

## Afllýsing – nánari upplýsingar

${ ./bench/detail.md }
