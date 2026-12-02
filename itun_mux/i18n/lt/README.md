# itun_mux

Leisti keliems nepriklausomiems virtualiems tinklams bendrinti tą patį TUN įrenginį.

Valdymo plokštė pirmiausia patvirtina, kad kiekvieno tinklo adresų ir maršrutų prefiksai nepersidengia, tada kiekvieną pakeitimą suspaudžia į minimalų delta; duomenų plokštė nukreipia srautą pagal tikslinio adreso ilgiausio prefikso atitikimą, o ribota srautų talpykla sušiekina patikrintus srautus atitinkamame tinkle.

Tinka scenarijams, kai tame pačiame hoste veikia keli uždangos tinklai, o visas srautas dalijasi viena virtualia tinklo plokšte ir CPU prisiūtais siuntimo/gavimo ciklais.

## Našumo vertinimas

${ ./bench.md }

## Esminės funkcijos

### Ekskliuzyvios deklaracijos

`MuxClaim` aprašo lokalinius adresus, maršrutus ir MTU, kuriuos tinklas nori užimti. Abi sąrašų pusės aptariamos kaip aibės: pirmiausia rikiuojamos, dedupuojamos, tada lyginamos; kreipiantysis nurodyta tvarka delta neįtakoja.

Tame pačioje deklaracijoje to paties adreso išlaikomas tik plačiausias prefiksas, o to paties tikslinio prefikso – tik mažiausias metras; tai atitinka užrašus, kuriuos galiausiai išlaiko branduolys.

`ClaimTable::upsert` pirmiausia atlieka visus patikrinimus, tada vienu metu įvykdo įvedimą:

- Adresai privalo būti deklaruojami; tinklo vietiniai, grupiniai, grįžtamojojo ir nenurodyti adresai grąžina `NotSupported`.
- Maršruto pageidaujamas šaltinis privalo priklausyti šio tinklo adresui, kitaip grąžinamas `Conflict`. Kai adresas dingsta, branduolys nuima maršruto pageidaujamą šaltinį; jei kitas tinklas šį adresą pašalina, ši deklaracija visam laikui nukrypsta nuo įrenginio, o nė vienas vėlesnis delta to neištaisys.
- Nauja deklaracija negali persidengti su kitų tinklų adresais ar maršrutų prefiksais, kitaip grąžinamas `Conflict`; atmesta deklaracija nėra dalinai pritaikyta.

Adreso prefikso keitimas iš naujo parašo su juo sušiekintus maršrutus, atstatant pageidaujamą šaltinį po adreso reinstaliavimo; kai adresas yra nušalintas visam laikui, to tinklo sušiekinti maršrutai ištrina pageidaujamą šaltinį.

### Minimalus delta ir klaidų taisymas

`MuxDelta` neša tik tikrai pasikeitusius įrašus: adresų pridėjimas/šalinimas, maršrutų pridėjimas/šalinimas, naujas minimalus MTU arba žymuo „paskutinis tinklas, deklaravęs MTU, paliko".

`ClaimTable::sync_ctl` atkartoja delta sinchroniniame įrenginio ženkle; trečiasis parametras yra MTU, užfiksuotas atidarant įrenginį: jis naudojamas atkurti, kai paskutinis tinklas, deklaravęs MTU, palieka.

- Prieš atkartojimą pirmiausia patikrinama, ar delta vis dar atitinka esamą lentelę, įskaitant bendrą MTU. Jei per tą laiką nauja deklaracija jau sukūrė delta, senas delta grąžina `Superseded` ir neįstoja įrenginį atgal į seną būseną.
- Adresai ir maršrutai pritaikomi pirmiausia, MTU – pabaigoje; jei įrenginys atmeta tam tikrą MTU, tai neužkerta to paties delta adresų ir maršrutų pakeitimams.
- Šalinimas eina prieš pridėjimą, todėl adresas negali laikinai pasirodyti du kartus; įrenginyje jau atitinkančius įrašus praleidžiama, todėl to paties delta atkartojimas yra idempotentinis.
- Adreso šalinimas ištrina sušiekintų maršrutų pageidaujamą šaltinį, todėl maršrutų nuotrauka skaitoma po adresų fazės, kad vėlesni pridėjimai galėtų iš naujo parašyti tą įrašą.

Bet kurios žingsnio klaida lentelę žyma kaip reikalingą taisymą. Kito deklaracijos pakeitimas iš naujo praneša apie visus esamus įrašus ir baigia nepakeltus nepavykusio delta šalinimus; kitaip pašalinto tinklo adresai ar maršrutai amžinai liktų įrenginyje.

`ClaimTable::submit` pateikia per asinchroninį `CtlSink`, iš naujo naudodamas tą patį šviežumo patikrinimą ir klaidų buhalteriją. `MuxDelta::submit` yra nuoga pateikimo kelia be lentelės: negali palyginti įrenginio nuotraukos ar patikrinti, ar delta vis dar aktualus, tinka tik ten, kur `ClaimTable` nepasiekiamas.

### Be užrakto srauto nukreipimas

`MuxRouter` pagal prefikso ilgį sudaro hašo dėžes, užklausdamas nuo ilgiausio prefikso iki trumpiausio; jei srauto šaltinio adresas nėra tikslinio prefikso ribose, jis taip pat privalo priklausyti atitinkamam tinklui.

Nei siuntimo, nei gavimo kelias neužrakto, neliečia atominių kintamųjų, nealokuoja kukos kiekvienam paketui ir neeina per tarpinę kaupymo partiją:

- `dispatch_rx` pagal tikslinį adresą parinksta tinklą, patikrina šaltinio adreso priklausymą, užrašo `PktMeta::net_id`, o tada originalia tvarka perduoda atšaukimui.
- `collect_tx` tikrina tik, ar tikslinis adresas priklauso siunčiančiam tinklui. Virtualūs tinklai yra to paties proceso kodas, turintis įrenginio ženkliuką; šaltinio adreso piktavališkas keitimas nėra riba, kurią šis sluoksnis gali saugoti; tikrinant tik tikslą tinklas gali teisėtai naudoti tinklo vietinius šaltinio adresus.

`FlowCache` raktą naudoja `itun_pkt::FlowKey` adresų porą, grupę renka per `addr_hash`, taiko 4 kelių grupinį asociatyvumą, fiksuotą ribą `FLOW_CACHE_LIMIT` (4096 įrašai); įrašai per `FLOW_TTL_SEC` (180 s) inaktyvumo pasenka. Tipą apibrėžia `itun_pkt`; `itun_mux` nebeeksporto to paties vardo tipo. Visos lentelės išvalymas atliekamas per kartos skaičių konstanta laiku, neliečiant kukos.

Karšto atnaujinimo metu, kai prefiksų sąrašas nepasikeitė (pvz., koreguojamas tik MTU), srautų talpykla išlaikoma; bet kokas prefiksų pakeitimas talpyklą išvalo, nes talpyklos tinklas gali nebevaldyti tikslinio adreso, kuris jį sušiekina.

### Fasadas

`Mux` vienu metu laiko `ClaimTable` ir `MuxRouter`. Vienas deklaracijos pakeitimas vienu metu atnaujina valdymo lentelę, maršrutų prefiksus ir delta, išvengiant atvejo, kai atnaujinama tik lentelė, o maršrutai pamirštami, ir srautas vis tiek nukreipiamas į pašalintą tinklą.

Abi objektai taip pat lieka nepriklausomai naudojami: kai valdymo ir duomenų plokštes reikia vairuoti iš skirtingų branduolių, tiesiog sudėk `ClaimTable` ir `MuxRouter`.

## Naudojimas

Apačioje esanti eiga atitinka `examples/claim_router.rs`: deklaravus du nesidengiančius prefiksus, patikrinama, kad konfliktuojanti deklaracija atmesta, o paketai pagal tikslinio prefikso perduodami atitinkamam tinklui.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Sukuria IPv6/UDP paketą; nukreipimui naudojami tik adresai, transporto slaugos tikrinamųjų summų nepatikrinama.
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
    "net_a +{} adresai +{} maršrutai; net_b +{} adresai +{} maršrutai; galiojantis MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Adresas ar maršrutas gali priklausyti tik vienam tinklui; persidengiančios deklaracijos atmestos prieš jas pritaikant.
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
    println!("Maršrutuota į {net:?}, apkrova {} baitų", pkt.payload().len());
  });
  Ok(())
}
```

Delta pritaikant įrenginiui, naudokite sinchroninį ženkliuką:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Trečiasis parametras yra MTU, užfiksuotas atidarant įrenginį; jis naudojamas atkurti, kai paskutinis tinklas, deklaravęs MTU, palieka.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Sąsaja

### `ClaimTable::upsert`

Pakeičia tinklo pilną deklaraciją ir grąžina minimalų delta. Patikrinimo nepavykus, nei lentelė, nei įrenginys nesikeičia.

### `ClaimTable::add_addr` / `del_addr`

Esamoje deklaracijoje prideda arba šalina adresą ir grąžina delta. Jei adresas jau deklaracijoje arba nebeegzistuoja, grąžinamas tuščias delta be sisteminio kreipimo.

### `ClaimTable::add_route` / `del_route`

Esamoje deklaracijoje prideda arba šalina maršrutą ir grąžina delta. Maršrutai pirmiausia normalizuojami pagal tinklo adresą, tada dalyvauja palyginime.

### `ClaimTable::remove`

Šalina tinklą, grąžindamas visus jį paleistus adresus ir maršrutus.

### `ClaimTable::claim` / `effective_mtu`

Grąžina tinklo dabartinę deklaraciją ir visų prijungtų tinklų deklaracijų minimalų MTU.

### `ClaimTable::sync_ctl`

Atkartoja delta `TunCtl`. Pirmiausia patikrina šviežumą; nepavykus, užrašo laukimo taisymo būseną; MTU perduodamas pabaigoje.

### `ClaimTable::submit`

Asinchroniškai pateikia delta per `CtlSink`; patikrinimas ir klaidų buhalterija tie patys kaip `sync_ctl`.

### `MuxDelta::is_empty`

Patikrina, ar delta neturi jokių įrenginio operacijų.

### `MuxDelta::submit`

Pateikia delta tiesiogiai be `ClaimTable`: pirmiausia šalinimas, tada pridėjimas, pabaigoje MTU. Šviežumo patikrinti negalima; kartotinis pateikimas konverguoja tik remdamasis įrenginio operacijų idempotentiškumu.

### `MuxRouter::upsert`

Įsisteigia arba pakeičia tinklui priklausančius tikslinius prefiksus. Prefiksų sąrašas palyginamas po normalizavimo; tik sąrašo pakeitimas sukelia dėžių perkūrimą ir srautų talpyklos išvalymą.

### `MuxRouter::remove`

Šalina tinklą ir išvalo sušiekintus srautus.

### `MuxRouter::dispatch_rx`

Ilgiausio prefikso atitikimas pagal tikslinį adresą, patikrina šaltinio adreso priklausymą, užrašo `net_id`, o tada perduoda atšaukimui. Paketai, kurie neatitinka arba kurių šaltinis nepriklauso tinklui, yra atmestami.

### `MuxRouter::collect_tx`

Paketus, kurių tikslinis adresas priklauso `net`, sujungia į tinklo plokštes išėjimo partiją ir užrašo `net_id`; likusius paketus atmeta.

### `MuxRouter::flow_len`

Grąžina dabartinį sušiekintų srautų skaičių, skirtą talpyklos nestabilumui stebėti.

### `FlowCache::get` / `insert`

Vieša talpyklos paieškos ir rašymo sąsaja, rakto tipas iš `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Raktas, kuriame tik adresų pora; kiti laukai yra `itun_pkt` vidaus įgyvendinimas.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` neatnaujina laiko žymos; `insert` grupei užpildžius perrašo pasenusį ar seniausią įrašą.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` vienu metu atnaujina deklaracijų lentelę ir maršrutų prefiksus; atmetus, nė viena pusė nesikeičia.

## Priklausomybės

- [itun_trait](https://crates.io/crates/itun_trait): adresai, maršrutai, `TunCtl`, `CtlSink` ir `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6 skaidinimas, paketų partijos ir srautų talpyklos raktas `FlowKey`.
- [ihash](https://crates.io/crates/ihash): prefiksų lentelės ir srautų talpyklos hašas.
- [coarsetime](https://crates.io/crates/coarsetime): srautų talpyklos stambios grūdelės laikrodis.

## Našumo vertinimo detalos

${ ./bench/detail.md }
