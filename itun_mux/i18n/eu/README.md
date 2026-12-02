# itun_mux

Mendu sare birtual independenteek TUN gailu berdinak partekatzeko aukera ematen du.

Kontrol-geruzak lehenengo sare bakoitzaren helbideen eta bideaturketa-aurrezulien ez-gurutzaketa frogatzen du, eta ondoren aldaketa bakoitza handapen minimal gisa komprimatzen du; datu-geruzak helburu-helbidearen aurrezuli luenez bideratzen du, eta muga-fluxu-cache bat erabiliz fluxu egiaztatuek sare dagokori atxikitzea bermatzen du.

Eszenario hau hostu berean sare gainjartze batzuk abiarazteko eta trafikoa osoa sare birtual bakarrarekin eta nukleu-berdinekin lotutako bidali-eta-etorri-ziklo bat partekatzea nahi duten kasuetarako da.

## Errendimendu-ebaluazioa

${ ./bench.md }

## Gaitasun nagusiak

### Deklarazio esklusiboak

`MuxClaim`-k sare batek harrapatu nahi dituen helbide lokalak, bideaturketak eta MTU deskribatzen ditu. Bi aldeetako zerrendak multzo gisa tratatzen dira: ordenatu, desduplicatu eta konparatu; deitzaileak emandako ordenak ez du eraginik handapenean.

Deklarazio berberean, helbide berbera erabiltzean aurrezuli zabalena bakarrik mantentzen da, eta helburu-aurrezuli berberean metrika txikiena bakarrik; horrek kernelak azkenean mantentzen dituen sarreraekin bat dator.

`ClaimTable::upsert`-k lehen baliozkapen guztiak egiten ditu, eta gero bat-aldian bidaltzen du:

- Helbidea deklaragarria izan behar du; kate-erlokala, anitzeko, bultzata eta zehaztugabe helbideek `NotSupported` ituliko dute.
- Bideaturketaren iturri lehenetsia sare honen helbidea izan behar da, bestela `Conflict` ituliko du. Kernelak helbidea desagertzen denean bideaturketaren iturri lehenetsia askatuko du; sare beste batek helbide hori kendu ezkero, deklarazio honek gailuari betiko aurre egongo zaio, eta ez dago handapen jarraitu batek konpon dezakeena.
- Deklarazio berriak ezin ditu sare gaineroen helbideak eta bideaturketa-aurrezuliak gurutzatu, bestela `Conflict` ituliko du; errefusaturiko deklarazioak ez du erdiez ezartzea lortuko.

Helbidearen aurrezulia aldatzean, helbide hori atxikitako bideaturketak ere berridatziko dira, iturri lehenetsia helbidea berriro ezarri ondoren leheneratzeko; helbidea betirako kentzen denean, sare hori atxikitako bideaturketen iturri lehenetsia garbituko da.

### Handapen minimala eta huts egitearen konponketa

`MuxDelta`-k benetan aldatutako sarrerak besterik ez ditu eraman: helbideak gehitu/ezabatu, bideaturketak gehitu/ezabatu, MTU minimal berria, edo "azken MTU deklarazioa egin duen sareak joan da" markatzailea.

`ClaimTable::sync_ctl`-k handapena gailu-sin krons sinkronikoan berrabiarazten du; hirugarren parametroa gailua irekitzean zegoen MTU da: azken MTU deklarazioa egin duen sareak joaten denean, horrek leheneratzen du.

- Berrabiaraztea baino lehen, handapena taula unekoarekin oraindik bat datorrela egiaztatzen da, MTU partekatua barne. Tartean deklarazio berri batek handapen berri bat sortu badu, handapen zaharrak `Superseded` ituliko du, eta ez du gailua egoera zaharrean atzera bultzatuko.
- Helbideak eta bideaturketak lehen ezartzen dira, eta MTU azkena bidaltzen da; gailuak MTU bat errefusatzen badu, ez ditu handapen bereko helbideak eta bideaturketak ere geldiarazten.
- Ezabatzea gehitzea baino lehen dator, helbideak ez dira une txiki batean bitan agertuko; gailuak jada egokitu dituen sarrerak saltzatzen dira, beraz handapen berdinaren berrabiaraztea idempotentea da.
- Helbide bat ezabatzean, bideaturketaren iturri lehenetsia garbitzen da; beraz, bideaturketa-snapshot-a helbide-fasen ondoren irakurtzen da, ondoko gehitzeak lerro hori berridatzeko.

Urrats orok huts eginez gero, taula konponketa-egoeran markatuko da. Hurrengo deklarazio-aldaketak karrera sarrera guztiak berritxeriko ditu, eta huts egindako handapenaren ezabatze desegina osatuko du; bestela, kendutako sarearen helbide edo bideaturketak betirako geratuko lirateke gailuan.

`ClaimTable::submit`-k asinkro `CtlSink` bidez bidaltzen du, freskutasun-balioketa eta hutsaren kontabilitate bera errepikatuz. `MuxDelta::submit` taula erabilgarri ez dagoenean bidalketa leun baten sarrera da: ezin du gailu-snapshot-a konparatu ez handapena oraindik unekoa den egiaztatu, eta `ClaimTable` lortu ezin den lekuetan bakarrik erabiltzeko da.

### Zerradurarik gabeko banaketa

`MuxRouter`-k aurrezuli-luzeari menperatu hash-tontziak sortzen ditu, aurrezuli luzenetik laburrena bilatzen du; fluxu bateko iturri-helbidea helburu-aurrezuliaren barruan ez badago, oraindik ere datzar den sareari aurrezuli izan behar dio.

Etorri-eta-bidali bideek ez dute zerradarik hartzen, ez dute aldagaia atomikoa ukitzen, ez dute paketa-bakarreko pilota-esleiturarik egiten, ez eta tarteko biltegiratze-txanda bideratzen ere:

- `dispatch_rx`-k helburu-helbidearen arabera sare aukeratzen du, iturri-helbidearen menpekotasuna egiaztatzen du, `PktMeta::net_id` idazten du, eta ondoren jatorrizko ordenan callback-ari eraman dio.
- `collect_tx`-k helburu-helbidea bidali-sarearen barruan dagoela bakarrik egiaztatzen du. Sare birtualak gailu-sin kronsa duen prozesu bereko kodea dira; iturri-helbidearen enganua ez da maila honetan defendatu ahalko den muga. Helburua bakarrik egiaztatzeak sareek kate-erlokal iturri-helbideak modu legal erabiltzea ere baimentzen du.

`FlowCache`-k `itun_pkt::FlowKey`-ren helbide-pareak giltza gisa erabiltzen ditu, `addr_hash`-ez taldeak aukeratzen, 4-bideako konbentzio-taldetasuna erabiltzen, `FLOW_CACHE_LIMIT` (4096 sarrera) muga finkoarekin; sarrerak `FLOW_TTL_SEC` (180 segunduko) erabilpen gabe gailuazten dira. `itun_pkt`-k definitutako motak, `itun_mux`-k ez du izan berberena matrika. Taula osoko garbiketa belaunaldi-zenbakidearen bidez denbora konstantean burutzen da, pilota ukitu gabe.

Aurrezuli zerrendak aldatu ez badira bero-piztutakoa (adibidez, MTU sozka egokitzeko), fluxu-cachea gordetzen da; aurrezuli aldaketa ororen cachea garbitzen du, cacheko sareek jada atxikitako helburu-helbideak izan ditzakelako.

### Fachada

`Mux`-k `ClaimTable` eta `MuxRouter` berdinak mantentzen ditu. Deklarazio aldaketa baten bidez kontrol-taula, bideaturketa-aurrezuliak eta handapena berdinak eguneratzen dira, taula bakarrik eguneratu eta bideaturketak ahaztu ezin daitekeela bermatzeko, trafikoak jada kendutako sarea bideratzen jarraitu ez dezan.

Bi objektuak ere modu independentean erabilgarriak izaten jarraitzen dute: nukleu desberdinetatik kontrol-geruza eta datu-geruza abiarazi behar direnean, `ClaimTable` eta `MuxRouter` zuzenean konbinatzea nahikoa da.

## Erabilera

Hurrengo prozesua `examples/claim_router.rs`-rekin bat dator: aurrezuli gurutzatu gabeko biak deklaratu, deklarazio gatazkatsuak errefusatuta egiaztatu, eta ondoren paketeak helburu-aurrezuliaren arabera sare dagokori eraman.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// IPv6/UDP paketa eraikitzen du; banaketak helbideak soilik irakurten ditu, transferentzia-geruzako egiaztapen-sumak egiaztatu gabe.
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
    "net_a +{} helbideak +{} bideaturketak; net_b +{} helbideak +{} bideaturketak; indarreko MTU={:?},"
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Helbide edo bideaturketa batek sare bakarra izan behar du, aurrezuli gurutzatuak ezartu aurretik errefusatzen dira.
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
    println!("bideaturketa {net:?}-era, karga {} byte", pkt.payload().len());
  });
  Ok(())
}
```

Handapena gailuari eramateko, sin krons sinkronikoa erabiltzen da:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Hirugarren parametroa gailua irekitzean zegoen MTU da; azken MTU deklarazioa egin duen sareak joaten denean, horrek leheneratzen du.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interfazea

### `ClaimTable::upsert`

Sare baten deklarazio osorra ordezkatu eta handapen minimala itzuli. Balioketa huts eginez gero, ez da taulak ez gailuak aldatuko.

### `ClaimTable::add_addr` / `del_addr`

Deklarazio unean helbide bat gehi edo kendu eta handapena itzuli. Helbidea jada deklarazioan badago edo ez badago, handapen hutsa ituliko da, sistemaren deialdirik gabe.

### `ClaimTable::add_route` / `del_route`

Deklarazio unean bideaturketa bat gehi edo kendu eta handapena itzuli. Bideaturketak sarearen helbidearen arabera normalizatu aurretik konparaketan parte hartzen du.

### `ClaimTable::remove`

Sare bat kendu, askatutako helbide eta bideaturketa guztiak itzuliz.

### `ClaimTable::claim` / `effective_mtu`

Sare baten deklarazio uneko irakurri, eta sare muntatu guztien deklarazioen MTU minimala.

### `ClaimTable::sync_ctl`

Handapena `TunCtl`-an berrabiarazi. Lehenengo freskutasuna egiaztatu, huts eginez gero konponketa-egoera erregistratu; MTU azken bidalketa.

### `ClaimTable::submit`

Handapena `CtlSink` bidez asinkro bidali, baliozketa eta hutsaren kontabilitatea `sync_ctl`-ekin berdinak.

### `MuxDelta::is_empty`

Handapenak gailu-ekintzarik ez duen egiaztatu.

### `MuxDelta::submit`

`ClaimTable` gabe zuzenean handapena bidali: lehen ezabatu, gero gehitu, azkenik MTU. Freskutasuna egiaztatu ezin da; errepika bidalketak gailu-ekintzen idempotentzian oinarritzen dira konbergentzarako.

### `MuxRouter::upsert`

Sare baten menpeko helburu-aurrezuliak instalatu edo ordezkatu. Aurrezuli zerrendak normalizatu ondoren konparatzen dira; zerrendak aldatu ezkero tontziak berreraikitzen eta fluxu-cachea garbitzen dira.

### `MuxRouter::remove`

Sarea kendu eta atxikitako fluxuak garbitu.

### `MuxRouter::dispatch_rx`

Helburu-helbidearen aurrezuli luenez egokitu, iturri-helbidearen menpekotasuna egiaztatu, `net_id` idatzi eta ondoren callback-ari eraman. Ez egokitzen diren edo iturria sare hori ez den paketeak baztertu egiten dira.

### `MuxRouter::collect_tx`

`net`-aren barruan dagoen helburu-helbideak dituen paketeak txartelaren irteera-biltegiratzean batura, `net_id` idazten da; gainerako paketeak baztertu.

### `MuxRouter::flow_len`

Uneko atxikitako fluxu kopurua itzuli, cachearen astintzea aztertzeko.

### `FlowCache::get` / `insert`

Cache-ko bilaketa eta idazketa interfaze publikoak, giltza-motak `itun_pkt`-tik datoz:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Helbide-pareak dituen giltza soilik; gainerako eremuak itun_pkt-ren barne-aurrezuliak dira.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get`-k ez du laster-marka berritu, `insert`-ek taldea betean dagoenean agortu den edo zaharrena den sarrera ordezkatzen du.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert`-k deklarazio-taula eta bideaturketa-aurrezuliak berdinak eguneratzen ditu; errefusatu ezkero, bi aldeak toke gabe izaten dira.

## Mendutasunak

- [itun_trait](https://crates.io/crates/itun_trait): helbideak, bideaturketak, `TunCtl`, `CtlSink` eta `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6 irakurketa, pakete-biltegiratzea eta fluxu-cache giltza `FlowKey`.
- [ihash](https://crates.io/crates/ihash): aurrezuli-taulen eta fluxu-cache-aren hash.
- [coarsetime](https://crates.io/crates/coarsetime): fluxu-cache-aren graine handiko erlojua.

## Errendimendu-ebaluazio xehemena

${ ./bench/detail.md }
