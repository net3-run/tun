# itun

[hio](https://atomgit.com/net3/hio) alapú, platformfüggetlen IPv6 virtuális hálózati adapter facadelyükönyvtár.

Elrejtve a Linux, macOS és Windows kernel interfész különbségeit az üzleti kódtól, biztosít processzorhoz rögzített küldés/fogadás ciklust, processzoronkénti csomagmedencét, futásidőbeli cím- és útválasztási vezérlést, valamint egy virtuális hálózati adapter több virtuális hálózat kiszolgálásának képességét.

A hálózati, alagút- és átviteli protokollok megvalósítása e crate-re támaszkodik, platformháttérrendszert nem kell közvetlenül választani.

## Teljesítménytesztelés

${ ./bench.md }

## Moduláris felépítés

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 eszköz-vezérlés, dinamikus cím/útválasztás-változtatás, `TunQueue` és `Vnet` aszinkron szerződések.
- [itun_pkt](https://crates.io/crates/itun_pkt): nullára inicializált processzoronkénti `PktPool` (alapértelmezett 128 bájtos fejléc- és 32 bájtos farokfoglalás), IPv6 kitérés-szűrés, RFC 1071 ellenőrzőösszeg és GRO/GSO motor.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` processzoronkénti független sorok, `IFF_VNET_HDR` TCP/UDP GSO/GRO offload, `AF_NETLINK` vezérlés és `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` `recvmsg_x` / `sendmsg_x` tömeges vektoros küldés/fogadás és BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun közösmemória-gyűrű IOCP várományos csomagokhoz, IP Helper `DadTransmits = 0` beállítása.
- [itun_mock](https://crates.io/crates/itun_mock): jogosítván nem rendelkező determinisztikus kétirányú szimulált hálózati adapter.
- [itun_mux](https://crates.io/crates/itun_mux): prefixus-átlaposodás-ellenőrző tábla, minimális vezérlési inkrementum és processzoronkénti áram-csillapító szűrő (alapértelmezettként a `mux` funkcióval engedélyezve).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): platformfüggetlen jognövelés és rendszerszolgáltatások, dinamikus könyvtárak és futtatható fájlok élő frissítésének felügyelete, valamint régi verziók aszinkron felszabadítása (a `hot` funkcióval engedélyezve).

A platformháttérrendszert fordítási időbeli aliasok választják ki: `PlatCtl`, `PlatQueue`, `open_plat`; a csomagútvonalban és a vezérlési útvonalban nincs `dyn` dispatch.

## Kapcsolat a hio-val

A futásidő, csatornák és jelek kezelése egyesítve lett a [hio](https://atomgit.com/net3/hio)-ban, a csomagblokk-allocáció a [hio_buf](https://crates.io/crates/hio_buf)-ban.

E crate a hio `chan` és `signal` funkcióit nyitja meg:

- A `CtlHandle` a `hio::chan` zárszavas MPMC csatornáit és egyszeri válasz egységeit használja, hogy vezérlési utasításokat juttasson bármelyik processzorról az eszköz processzorára.
- A `stop::ctrl_c` a `hio::signal` egyszeri leállási megfigyelését használja, ugyanabban a csapában osztozik a folyamatjel-háttérrel.

A platformháttérrendszerek mindegyike megnyitja a `watch` funkciót, és a `hio::watch::wait_raw_fd`-del várja a TUN leíró, vezérlő socket vagy Wintun esemény készét, üres pörgéses pollolás nélkül.

Az üzleti kód csak az `itun`-ra támaszkodik, a hio platformvezérlőjét nem kell közvetlenül választani vagy konfigurálni.

## Futtatási módok

A `run_pinned` egy `&TunCfg`-et és egy „sorszám alapján virtuális hálózatot létrehozó" zárat fogad el; a `serve_local` nyitott sorokat, vezérlő felületet, csomagmedencét és egy virtuális hálózatot fogad el.

### `serve_local`

A jelenlegi szál egy sornak a kizárólagos birtokosa, a küldés és fogadás ugyanabban a körben váltakozik; alkalmas processzoronkénti átvitelre, tesztelésre, vagy ahhoz, hogy a hívó saját maga kezeli a szálakat.

A vezérlő csatorna ugyanazon processzoron párhuzamosan működik, így a helyi vagy processzorközötti leadott vezérlési utasítások felébresztik a vezérlő processzort, időzített pollolás nélkül.

### `run_pinned`

A `queue_cnt` szerint processzorhoz rögzítve fut. Minden processzor virtuális hálózatát a zár sorszám alapján hozza létre; a zár kétszer lesz meghívva: az eszköz megnyitása előtt csak a `Vnet::spec`-et olvassa el, hogy elutasítsa a nem elférő geometriát, majd ezen a processzoron létrehozza a valóban működő példányt. A konstruktor nem foglalhat kizárólagos erőforrásokat, mert a felderítő példányt azonnal eldobják.

A sorok számának a processzorok számához való viszonya:

- Ha a háttérrendszer által visszatérített sorok száma megegyezik a processzorok számával, minden processzor egy sornak a kizárólagos birtokosa, közvetlenül hajtja az eszközt.
- Ha a háttérrendszer csak egy sort ad ki (`utun`, Wintun), a 0-s processzor birtokolja az eszközt, és áram-alapú hash-előrelépéssel szétoszlatja a csomagokat a többi processzorra.
- Ha a sorok száma nem megegyezik a processzorok számával, és nem is 1 (0, vagy több mint egy, de nem egyenlő a processzorok számával), a háttérrendszer nem támogatja; közvetlen hibajelzés történik, ahelyett hogy a maradék sorokat erőszakosan szétosztanák processzorok között.

A szétosztás útválasztási kulcsa egyirányú ötös hash, ugyanannak a kapcsolatnak a két iránya különböző processzorokra kerül, ezért az áramonkénti állapotot irányonként kell szétválasztani.

Amikor a szétosztó csatorna telítődik, hálózati adapter szintű csomagveszteségként kezeli, nem blokkolja a vezérlő processzort. A felfelé irányuló válaszok adatonként maximum körülbelül `64 - 64/(processzorok száma+1)` helyet foglalnak, hogy hely maradjon a jelen processzor saját kimenetére.

A közvetlen csatolás, a szétosztó owner és a munkafolyamat processzor kimenetei mind párhuzamosan pollolnak a fogadással/leszállással: ha a `poll_tun_tx` hosszú ideig `Pending`, továbbra is fogad csomagokat és reagál a leállásra; lemondhatónak kell lennie. Miután `Ok(0)`-t ad vissza, a következő fogadás, válasz vagy lefelé irányuló eseményig nem pollol újra.

### Geometriai ellenőrzés

A fogadó pufferek geometriáját a `TunCfg` határozza meg, a `Vnet::spec` csak kevesebbet kaphat. Ha a fejléc-foglalás, farok-foglalás vagy MTU meghaladja a konfigurált értéket, a `run_pinned` az eszköz megnyitása előtt elutasítja a hálózatot, nem ad át neki szűkebb blokkot, mint amit garantál.

A `serve_local` nem kap `TunCfg`-t, ezt az összehasonlítást a hívó viszi.

### Leállítás és hibák

Bármely processzor befejezése (hibával vagy stop-pal) leállítást közvetít a többi processzornak; a közvetlen és szétosztó viselkedés megegyezik.

Minden befejeződés után a legalacsonyabb sorszámú hibás processzor hibáját adja vissza, nem a legkorábbi időbeli hibát; a `Closed` csak fedezeti érték, ha valódi hiba van, azt adja vissza.

A `run_pinned` maga nem tartalmaz leállítási paramétert, a stop forrás soha nem fejeződik be, így csak hibával érhet véget. Tiszta leállításhoz a `run_pinned_with_stop`-ot kell használni; befejezéskor minden processzor a normál `on_detach`-en megy keresztül és `Ok(())`-t ad vissza.

## Védett leállítás

A `run_pinned_with_stop` egy leállítási gyárat fogad el. A gyár processzoronként egyszer hívódik meg, de ha **bárely** future befejeződik, a futtató leállítási eseményt közvetít a többi processzornak; a `Notify::notify_one` tárolt engedélye elegendő a „még nem pollolt" ablak lefedéséhez, míg a `notify_waiters` hiányzó vároló esetén elveszíti az eseményt.

Az `itun::stop::ctrl_c` az első Ctrl+C-nél fejeződik be, Unix-en a `SIGTERM`-re is reagál. A hio futásidőben az első polloláskor kell felszerelnie; a jeleket nem felszerelni képes háttérrendszer örökre függeszti meg a future-t, ezzel fenntartva az eszköz működését, ahelyett hogy a hiányzó jelrendszer csendes leállítássá váljon.

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // A gyár processzoronként egyszer hívódik; bárely future befejezése leállítja az összes processzort.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

A vezérlő felület csak azon a processzoron létezik, amely a vezérlő fogantyút tartja. Ez a processzor folyamatosan dolgoz fel parancsokat, amíg a többi processzor `on_detach`-je nem fejeződik be; a port bezárására várakozásnak 5 másodperces felső korlátja van, így minden processzor tudja tisztázni a címeket és útvonalakat a detach-ben. Viszont a hívás visszatérése továbbra is attól függ, hogy a processzorok future-jei befejeződnek-e; ha a hálózat soha nem tér vissza, nem kényszerítik le.

A `serve_local` szintén elfogad `stop` future-t. A teljes helyi szimulációs leállítási példa: `examples/ctrl_c.rs`.

Ha a renderelési ciklusban pollolni kell anélkül, hogy future-ra várna, a [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) `CtrlC` csapáját kell használni:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // A hio futásidőben felszereli a Ctrl+C-et és a Unix SIGTERM-et.
  if !sig.watch_shutdown() {
    // A jelenlegi szál nem a hio futásidőben, a jel nincs felszerelve.
    return;
  }
  loop {
    // Egy keret renderelése; keretenként egyetlen atomi olvasás, nem hoz létre future-t.
    if sig.hit() {
      break;
    }
  }
}
```

Az `itun::stop::ctrl_c` és a `hio_ctrl_c` ugyanabban a jelháttérben osztozik. Amíg nem hívják meg a `watch` / `watch_shutdown`-t, a csapának a tartása önmagában nem telepít folyamatkezelőt, és nem okoz globális mellékhatást.

## Dinamikus vezérlés

Minden belépési pont egy klonálható `CtlHandle`-t ad át a virtuális hálózatnak. Lejjebb lévő feladatok az eszköz futása alatt hozzáadhatják/törölhetik a virtuális IPv6 címeket és útvonalakat, vagy módosíthatják az MTU-t.

A fogantyú egy utasítást lead és várja a vezérlő processzor feldolgozását: végig zárszavas, az utasítást áthelyezzük nem másoljuk, a sor csak növekvésnél foglalt.

- A lezárult futáshoz létrehozott fogantyú azonnal `Closed`-et ad vissza.
- Amikor még nincs futtató, aki vezérlő szolgáltatást tart, a fogantyú a következő futásra vár, mert az a pillanat, amikor a vezérlő processzor létezik és feldolgozza az utasításokat.
- A vezérlő szolgáltatás a futás végén lezárja a jelenlegi generációt és megnyit egy üres új generációt, így egy versenyt viselő késői leadás is `Closed`-et kap, nem örökre megválaszolatlan marad.

## Használati demó

### Egyedi virtuális hálózat és dinamikus vezérlés

A `Vnet` megvalósítása a kernelből érkező IPv6 csomagok feldolgozására, és a `CtlSink` segítségével futásidőbeli cím/útvonal hozzáadás/törlés vagy MTU módosítás:

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // Függesztéskor írd be a kezdeti virtuális IPv6 címet.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // A fenntartott farokba helyben fűzd hozzá a becsomagolás jelölését, a teher adatainak áthelyezése nélkül.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Az első csomagnál egyszerre add hozzá a címet és útvonalat, állítsd be az MTU-t; a további adathelyek ne ismételjék a rendszerhívást.
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

A teljes futtatható példa: `examples/echo_mock.rs`.

### Helyi futtatás

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

A `MockTunPair` az `itun::mock` alatt található, nem a crate gyökén keresztül exportálva; a `CtlServer`, `serve_local`, `run_pinned_with_stop` közvetlenül az `itun` gyökből importálható.

### Több virtuális hálózat egy hálózati adapteren, szétosztással

Az alapértelmezettként engedélyezett `mux` modul a `ClaimTable`-t használja a prefixus-átlaposodás ellenőrzésére és a minimális vezérlési inkrementum leadására, a `MuxRouter`-on keresztül áram-csillapításos elosztást végzi a megfelelő virtuális hálózatokra:

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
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

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // A harmadik paraméter az eszköz saját MTU-ja: amikor az utolsó, MTU-t deklaráló hálózat kilép, ezzel állítja vissza.
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

Teljes példa: `examples/mux_demo.rs`.

## Interfészek

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

A jelenlegi processzoron vezérel egy sort és egy virtuális hálózatot. Először ellenőrzi, hogy a `Vnet::spec`-et elbírnák a medencablokkok, majd felteszi a hálózatot, váltakozó küldés/fogadás, leállás vagy hiba után végrehajtja az `on_detach`-t. A ciklushibát prioritással jelzi, egyébként a töltéstávolítás hibáját.

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

A `queue_cnt` szerint processzorhoz rögzítve fut, processzoronként egy virtuális hálózat. A `Placement` választ CPU-t, alapértelmezettként előfoglalva a fizikai teljesítményprocesszorokat. Leállítási forrás nélkül csak eszközhibánál vagy szétosztó munkafolyamat processzor befejezéskor tér vissza.

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

Ugyanaz, mint a `run_pinned`, de processzoronként egy leállítási future-ot kap; bárely befejeződése leállítást közvetít, és `Ok(())`-val ér véget. A processzorok száma, topológia és geometria az eszköz megnyitása előtt ellenőrizve lesz.

### `CtlServer::new`

Egy megnyitott szinkron eszközvezérlő fogantyút csomagol. Minden eszköz processzoron csak egy szolgáltatási példánynak kell lennie.

### `CtlServer::handle`

Létrehoz egy a jelenlegi vezérlési generációra mutató `CtlHandle`-t. A futás befejezése után a fogantyú leadása `Closed`-et ad vissza; a futás előtt létrehozott fogantyú a következő futásra vár.

### `CtlServer::ctl`

A szolgáltatás által tartott szinkron eszköz-fogantyút kölcsönöz; futás előtti konfigurálásra vagy futás utáni újraolvasásra használható.

### `CtlHandle`

Megvalósítja a `CtlSink`-et, `'static + Send + Sync + Clone`. A `submit` egy `CtlCmd`-et beküld a zárszavas sorba, és a vezérlő processzor feldolgozása után fejeződik be; a címek, útvonalak és MTU gyorsmetódusait a `CtlSink` biztosítja.

### `stop::ctrl_c`

Vár az első Ctrl+C-re, Unix-en egyidejűleg a `SIGTERM`-re is. A `run_pinned_with_stop` gyáraként vagy a `serve_local` stop future-aként használható. Ha nincs elérhető jelháttér, örökre függesztve marad.

### `open_plat`

A célplatform szerint megnyitja az eszközt és `(PlatCtl, Vec<PlatQueue>)`-t ad vissza. A Linux felhúzza az interfészt; a macOS először megnyitja a sorokat, majd azok nevével létrehozza a vezérlő felületet; a Windows megnyit vagy létrehoz Wintun adaptort és munkamenetet.

### `PlatCtl` / `PlatQueue`

Fordítási időben kiválasztott platformvezérlő fogantyú és sor típusok: Linux esetén `LinuxTunCtl` / `LinuxTunQueue`, macOS esetén `MacTunCtl` / `MacTunQueue`, Windows esetén `WinTunCtl` / `WinTunQueue`. Mindegyiknek külön-külön megvalósítja a `TunCtl`-t és a `TunQueue<Batch = PktBatch>`-t.

### `Error`

Facade-szintű hiba: `Tun(TunError)` a szerződés-sikerületlen átadást, `Io(std::io::Error)` a futásidő vagy eszköz operációs rendszer hibáját jelenti.

### `Result`

A `Result<T>` a `std::result::Result<T, Error>` aliasként szolgál; a `serve_local`, `run_pinned` és a `run_pinned_with_stop` használja.

## Opcionális funkciók

- `mux` (alapértelmezett): áthelyezi az `itun_mux`-t `itun::mux`-ként, egy hálózati adapterrel több virtuális hálózat kiszolgálására.
- `mock`: áthelyezi az `itun_mock`-ot `itun::mock`-ként, jogosítván nem rendelkező tesztelhezó eszközt biztosít. A `MockTunPair` csak innen importálható.
- `hot`: változatlanul áthelyezi az `elev`-et; a `hotup`-ot `itun::hot`-ként, a `hotup::abi`-t `itun::abi`-ként exportálja, jognöveléshez, rendszerszolgáltatásokhoz, dinamikus könyvtárakhoz és futtatható fájlok élő frissítéséhez.
- `full`: egyszerre engedélyezi a `mux`, `hot` és `mock` funkciókat.

## Teljesítménytesztelés részletei

${ ./bench/detail.md }
