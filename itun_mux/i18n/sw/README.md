# itun_mux

Inaruhisha mtandao maalum tofauti kutumia kipengele kitakile cha TUN.

Upe wa kudhibiti huthibitisha kwanza kwamba anuani na prefix za usafirishaji za mtandao kila moja haziungilani, kisha kupakisha kila mabadiliko kuwa delta dogo zaidi; upe wa data hutumia ulinganisho wa prefix ndefu zaidi kulinganisha anuani ya lengo kwa kugawanya msafira, na kutumia hifadhi ya mtiririko yenye mipaka kufunga mtiririko ulioundwa kwenye mtandao unalofaa.

Hutumika katika hali ambapo mtandao wa wingu mwingi hufanyiwa kazi kwenye mwenyekiti mmoja, huku msafira wote ukiendeshwa na kadi ya mtandao maalum moja na mzunguko mmoja wa kuketi na kutuma uliohimiziwa kwenye kiini.

## Uthibitisho wa Utendaji

${ ./bench.md }

## Uwezo Mkuu

### Taarifa ya Kufuata

`MuxClaim` inaeleza anuani ndogo za ndani, prefix za usafirishaji na MTU ambazo mtandao unahitaji kuchukua. Orodha zote za pande mbili zinashughulikiwa kama seti: zinapangiwa, kurudia kurudifuta kisha kulinganishwa; mpangilio uliotolewa na mchamishi hauathiri delta.

Ndani ya taarifa moja, anuani ile ile hufungwa kwenye prefix pana zaidi tu, na prefix ya lengo ile ile hufungwa kwenye metric ndogo zaidi; hii inalingana na kielelezo mwisho kinachobaki kwenye kiini.

`ClaimTable::upsert` hufanya utambuzi wote kwanza, kisha hupakia kwa mara moja:

- Anuani lazima iwe inayoweza kutaarifiwa; anuani za kiungo cha ndani, usambazaji, mzunguko na isiyobainishwa hujirudisha `NotSupported`.
- Chanzo cha kwanza cha usafirishaji lazima kiwe anuani ya mtandao huu, ingawa hivu kugeuzesha `Conflict`. Kiini hutoa chanzo cha kwanza cha usafirishaji wakati anuani inapotea; mtandao mwingine ukiondoa anuani hiyo utafanya taarifa hii iwe mbele ya kipengele milele, na hakuna delta likilizo litakalirekebisha.
- Taarifa mpya na anuani, prefix za usafirishaji za mtandao wengine lazima zisiungilane, ingawa hivu kugeuzesha `Conflict`; taarifa iliyokataliwa haitumiki kwa nusu.

Kubadilisha prefix ya anuani hukosha pamoja na usafirishaji uliowakata, kirekebishwe chanzo cha kwanza kirejele kama anuani inapowekwa tena; ikiwa anuani huondolewa milele, usafirishaji wa mtandao huo uliowakata anuani hiyo hufuta chanzo chake cha kwanza.

### Delta Ndogo na Urekebishaji wa Kosea

`MuxDelta` huhamisha kielelezo chote kilichobadilika kwa kweli: kuongeza au kukata anuani, kuongeza au kukata usafirishaji, MTU ndogo mpya, au alama ya kwamba "mtandao wa mwisho uliotoa taarifa ya MTU umetoa nje".

`ClaimTable::sync_ctl` hurejesha delta kwenye mshikamano wa kipengele sanuru; thamani ya tatu ni MTU ya wakati kipengele kilivuliwa: inatumika kurejesha wakati mtandao wa mwisho uliotoa taarifa ya MTU unatoa nje.

- Kabla ya kurejesha, delta huthibitishwa kulingana na jedwali la sasa, ikiwa MTU ya pamoja. Ikiwa taarifa mpya imetokana na delta mpya, delta ya zamani hurudisha `Superseded`, hakitulii kipengele kurudi hali ya zamani.
- Anuani na usafirishaji hutekelezwa kwanza, MTU hutumwa mwisho; ikiwa kipengele kinakataa MTU fulani, anuani na usafirishaji za delta hiyote hazijatiki.
- Ukatizaji huzaa kabla ya ongezeko, anuani haitaonekana mara mbili kwa muda; kielelezo kipengele kilichokubalika kinatikiwa, hivyo kurejesha delta ile ile halibadili matokeo.
- Kukata anuani hufuta chanzo cha kwanza cha usafirishaji uliowakata, hivu picha ya usafirishaji hufunuliwa baada ya awamu ya anuani, hivyo ongezeko lilolofuata likweza kuandika upya mstari huo.

Hatua yoyote itakapokosa hufunga jedwali iliwairekebishe. Mabadiliko ya kwanza ya baadaye ya taarifa yatarudisha kielelezo chote cha sasa, na kukamilisha ukatizaji uliokwisha kufanya katika delta iliyoshindwa; ingawa hivu anuani au usafirishaji wa mtandao uliokuwa hatakiweka zitabaki kwenye kipengele milele.

`ClaimTable::submit` hutekelezwa kupitia `CtlSink` isiyo na hatua, hutumia utambuzi wa taza na hisabati ya kushindwa sawa na ya awali. `MuxDelta::submit` ni mlango wa kutuma usio na jedwali linalotumika: haiwezi kulinganisha picha ya kipengele au kuthibitisha delta bado ni ya sasa, hutumika kwa maeneo ambapo `ClaimTable` haipatikani.

### Ugawaji usio na Vifunguo

`MuxRouter` hunda maboksi ya heshi kwa urefu wa prefix, hutafuta kutoka prefix ndefu zaidi hadi fupi zaidi; ikiwa anuani ya chanzo ya mtiririko mmoja haipo ndani ya prefix ya lengo, lazima iwe ya mtandao uliopingwa.

Njia zote za kupokea na kutuma hazichukui vifunguo, hazigusii vigezo vya atomiki, hazitekeleli kugawa kwa kiti kila kwenye heap, na hazipitii kundi la kujenga katikati:

- `dispatch_rx` huchagua mtandao kwa anuani ya lengo, huthibitisha mwenyeji wa anuani ya chanzo, huiandika `PktMeta::net_id`, kisha hupeleka kwa mpangilio wa awali kwenye marejeesho.
- `collect_tx` huthibitisha tu kwamba anuani ya lengo ni ya mtandao unaotuma. Mtandao maalum ni msimbo wa mchakato mmoja unaoshikilia mshikamano wa kipengele; mchakano wa anuani ya chanzo si mpaka unaolindwa kwa tabaka hili; ukichunguza lengo tu unaruhisha mtandao kutumia anuani za kiungo cha ndani kwa uhalali.

`FlowCache` hutumia jozi ya anuani ya `itun_pkt::FlowKey` kama kiingizo, hutumia `addr_hash` kuchagua kikundi, hutumia muundo wa vifungo vya ndege 4, uwiano wa chini `FLOW_CACHE_LIMIT` (kielelezo 4096), kielelezo hupotea baada ya `FLOW_TTL_SEC` (sekunde 180) kutumika. Aina huamriwa na `itun_pkt`, `itun_mux` haina tena kuwasilisha aina yenye jina lile lile. Kufuta jedwali lote kinafanyika kwa muda thabiti kupitia nambari ya uzali, hagitii heap.

Mabadiliko ya kasi ambapo orodha ya prefix hayabadiliki (kama mfano, kubainisha MTU tu) huhifadhi hifadhi ya mtiririko; mabadiliko yoyote ya prefix hufuta hifadhi, kwa sababu mtandao katika hifadhi unasawa sasa usiwe na anuani ya lengo inayomwaka.

### Ufunguo wa Nje

`Mux` hushikilia `ClaimTable` na `MuxRouter` pamoja. Mabadiliko ya taarifa ya mara moja yanapasa jedwali la kudhibiti, prefix za usafirishaji na delta, kugeuza kutoka kupasa jedwali pekee wasikoge usafirishaji, na kusababisha msafira kuendelea kuingizwa kwenye mtandao uliokuwa hatakiweka.

Vitu viwili hivyo vinabaki kuweza kutumika tofauti: ili kudhibiti upe wa kudhibiti na upe wa data kutoka viini tofauti, unajenga tu `ClaimTable` na `MuxRouter` tu.

## Matumizi

Mpangilio hapa chini ni sawa na `examples/claim_router.rs`: kuamua prefix mbili zisizoiungilana, kuthibitisha taarifa ya makusanyiko kukataliwa, kisha kupasua kiti kwa prefix ya lengo kwenye mtandao unalofaa.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Kujenga kiti cha IPv6/UDP; ugawaji huhitaji anuani tu, haithibitishi jumla ya usahihi wa tabaka la usafirishaji.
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
    "net_a +{} anuani +{} usafirishaji; net_b +{} anuani +{} usafirishaji; MTU inayotumika={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Anuani au usafirishaji mmoja unaweza kuwa wa mtandao mmoja tu; taarifa zinazoiungilana zinakataliwa kabla ya kutumika.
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
    println!("Usafirishaji kwa {net:?}, mzigo wa baiti {}", pkt.payload().len());
  });
  Ok(())
}
```

Wakati wa kuleta delta kwenye kipengele, tumia mshikamano sanuru:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Thamani ya tatu ni MTU ya wakati kipengele kilivuliwa; inatumika kurejesha wakati taarifa ya mwisho ya MTU inatoa nje.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Vifunguo

### `ClaimTable::upsert`

Kubadilisha taarifa kamili ya mtandao na kugeuzesha delta dogo zaidi. Ikiwa utambuzi umezwa, jedwali na kipengele hubaki bila mabadiliko.

### `ClaimTable::add_addr` / `del_addr`

Kuongeza au kukata anuani kwenye taarifa iliopo na kugeuzesha delta. Ikiwa anuani tayari iko taarifani au haipo tena, delta tupu hurudishwa, hakuna wito wa mfumo.

### `ClaimTable::add_route` / `del_route`

Kuongeza au kukata taratibu ya usafirishaji kwenye taarifa iliopo na kugeuzesha delta. Usafirishaji hunaundwa kwa anuani ya mtandao kwanza, kisha hutumiwa kwenye ulinganisho.

### `ClaimTable::remove`

Kuta mtandao, kugeuzesha anuani zote na usafirishaji ambao ameweka huru.

### `ClaimTable::claim` / `effective_mtu`

Kusoma taarifa ya sasa ya mtandao fulani, na MTU ndogo zaidi ya mtandao wote uliopangwa.

### `ClaimTable::sync_ctl`

Kurejesha delta kwenye `TunCtl`. Kwanza kutambua taza, kukiukiza hali ya kutarajiwa ukikosea; MTU hutumwa mwisho.

### `ClaimTable::submit`

Kutuma delta kupitia `CtlSink` isiyo na hatua; utambuzi na hisabati ya kushindwa ni sawa na `sync_ctl`.

### `MuxDelta::is_empty`

Kutambua delta isiyozima vitendo vyote vya kipengele.

### `MuxDelta::submit`

Kutuma delta moja kwa moja bila `ClaimTable`: kwanza kukata, kisha kuongeza, mwisho MTU. Haiwezi kutambua taza; kutuma mara nyingi linategemea sifa ya kufanana na matokeo ya vitendo vya kipengele.

### `MuxRouter::upsert`

Kupanga au kubadilisha prefix za lengo zinazomilikiwa na mtandao. Orodha ya prefix hunaundwa na kulinganishwa; tu badiliko la orodha linabaki kugeuza na kufuta hifadhi ya mtiririko.

### `MuxRouter::remove`

Kuta mtandao na kufuta mtiririko wote uliowakata.

### `MuxRouter::dispatch_rx`

Kulinganisha kwa prefix ndefu zaidi ya anuani ya lengo, kuthibitisha mwenyeji wa anuani ya chanzo, kuandika `net_id` na kutoa kwa marejeesho. Kiti kisicho na kulinganishwa au chanzo kikiwa si cha mtandao huo kinaachwa.

### `MuxRouter::collect_tx`

Kupanda kiti la anuani ya lengo iliyoko kwenye `net` kwenye kundi la matokeo ya kadi ya mtandao, kuandika `net_id`; kiti kingine kinachwa.

### `MuxRouter::flow_len`

Kugeuzesha idadi ya mtiririko uliowakata sasa, kwa ajili ya kufuatilia mzunguko wa hifadhi.

### `FlowCache::get` / `insert`

Vifunguo vya nje vya kutafuta na kuandika hifadhi, aina ya kiingizo inatoka `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Kiingizo chenye jozi ya anuani tu; vifaa vingine ni utendaji wa ndani wa itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` haipatie sifa tambari ya muda, `insert` inajaza sehemu inayonataa au inayokaribia baada ya kikundi kumala.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` hupasua jedwali la taarifa na prefix za usafirishaji pamoja; ikiwa inakataliwa, nusu zote mbili haziingilani.

## Vitegemetevu

- [itun_trait](https://crates.io/crates/itun_trait): anuani, usafirishaji, `TunCtl`, `CtlSink` na `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): uchanganuzi wa IPv6, kundi la kiti na kiingizo cha hifadhi ya mtiririko `FlowKey`.
- [ihash](https://crates.io/crates/ihash): heshi ya jedwali la prefix na hifadhi ya mtiririko.
- [coarsetime](https://crates.io/crates/coarsetime): saa ya ukingo mkubwa wa hifadhi ya mtiririko.

## Takwimu za Uthibitisho wa Utendaji

${ ./bench/detail.md }
