# itun

Krosplatová façádová knižnica pre IPv6 virtuálnu sieťovú kartu založená na [hio](https://atomgit.com/net3/hio).

Skryje pred obchodným kódom rozdiely v jadierkach Linux, macOS a Windows; poskytuje viazaný cyklus odosielania a prijímania na jadro, jednojadrový pool paketov, ovládanie adries a trás v dobe behu, ako aj schopnosť jednej virtuálnej sieťovej karty hostiť viacero virtuálnych sietí.

Implementácia sietí, tunelov a transportných protokolov vyžaduje iba závislosť na tomto crate, bez nutnosti priameho výberu platforémneho backendu.

## Vydaje výkonnosti

${ ./bench.md }

## Štruktúra modulov

- [itun_trait](https://crates.io/crates/itun_trait): ovládanie IPv6 zariadenia, dynamické zmeny adries/trás, asynchrónna zmluva `TunQueue` a `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): jednojadrový `PktPool` s nulovým vynulovaním (predvolane 128 B hlavičková a 32 B chvostová rezervácia), rozbor a filtrovanie IPv6, kontrolný súčet RFC 1071 a motor GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): nezávislé fronty na jadro cez `IFF_MULTI_QUEUE`, offload GSO/GRO pre TCP/UDP cez `IFF_VNET_HDR`, ovládanie `AF_NETLINK` a `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` v kombinácii s `recvmsg_x` / `sendmsg_x` pre hromadné vektorované odosielanie a prijímanie a BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): zdieľaný pamäťový krúžok Wintun napojený na IOCP čakanie na pakety, konfigurácia `DadTransmits = 0` cez IP Helper.
- [itun_mock](https://crates.io/crates/itun_mock): deterministická obojsmerná simulačná sieťová karta bez zvýšených oprávnení.
- [itun_mux](https://crates.io/crates/itun_mux): tabuľka overovania prekrytia predexov, minimálne kontrolné inkrementy a jednojadrový router s cache tokov (predvolane povolený cez feature `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): krosplatové elevation oprávnení a systémové služby, dohľad nad hot upgrade dynamických knižníc a executables a asynchrónna rekuperácia starších verzií (povolené cez feature `hot`).

Platforémny backend sa vyberá cez kompilačné aliasy `PlatCtl`, `PlatQueue`, `open_plat`; cesty paketov aj kontrolné cesty neobsahujú `dyn` dispatch.

## Vzťah s hio

Runtime, kanály a spracovanie signálov sú unifikované v [hio](https://atomgit.com/net3/hio), alokácia blokov paketov je unifikovaná v [hio_buf](https://crates.io/crates/hio_buf).

Tento crate povoľuje feature `chan` a `signal` v hio:

- `CtlHandle` používa bezúchytový MPMC kanál a jednotku jednorazovej odpovede z `hio::chan`, čím odosiela kontrolné príkazy z ľubovoľného jadra na jadro zariadenia.
- `stop::ctrl_c` používa jednorazové sledovanie zastavenia z `hio::signal`, zdieľajúc rovný latching mechanizmus s backendom procesových signálov.

Každý platforémny backend povoľuje feature `watch` a používa `hio::watch::wait_raw_fd` na čakanie, kým TUN deskriptor, kontrolný socket alebo udalosti Wintun budú pripravené, bez idle pollingu.

Obchodný kód závisí iba od `itun`, bez nutnosti priameho výberu alebo konfigurácie platforémnych driverov hio.

## Spôb vykonávania

`run_pinned` prijíma `&TunCfg` a uzáver „vytvorí virtuálnu sieť podľa indexu"; `serve_local` prijíma už otvorenú frontu, kontrolnú rovinu, pool paketov a jednu virtuálnu sieť.

### `serve_local`

Aktuálne vlákno má exkluzívnu frontu; odosielanie a prijímanie striedavo prebiehajú v rovnakom kole, čo vyhovuje pre jednojadrové smerovanie, testovanie alebo scenáre, kde volajúci samostatne riadi vlákna.

Kontrolný kanál sa konkurentne poháňa na rovnakom jadre, takže kontrolné príkazy odovzdané lokálne aj cross-core prebudia kontrolné jadro bez závislosti od časovaného pollingu.

### `run_pinned`

Spúšťa sa viazané na jadrá podľa `queue_cnt`. Virtuálna sieť každého jadra sa vytvára uzáverom podľa indexu; uzáver sa volá dvakrát: pred otvorením zariadenia sa iba prečíta `Vnet::spec` na zamietnutie geometrie, ktorá sa nezmestí, následne sa na danom jadre vytvorí reálne fungujúca inštancia. Konštruktor nesmie obsadzovať exkluzívne zdroje, pretože skúmačská inštancia sa okamžite zahodí.

Vzťah počtu front a počtu jadier:

- Keď počet front vrátených backendom rovná počtu jadier, každé jadro má exkluzívnu frontu a priamo poháňa zariadenie.
- Keď backend exponuje iba jednu frontu (`utun`, Wintun), jadro 0 drží zariadenie a rozdáva pakety na ostatné jadrá podľa hashu toku.
- Ak počet front nie je rovný počtu jadier ani 1 (0, alebo viac ako jedna, ale nie rovný počtu jadier), považuje sa za nenašoftnuté backendom a vráti sa priamo chyba, namiesto nútenej distribúcie zvyšných front na viac jadier.

Kľúč smerovania fanoutu je jednosmerný hash päťtupla; dva smery rovnakej komunikácie dopadnú na rôzne jadrá, preto sa stav každého toku musí viesť oddelene podľa smeru.

Keď sa kanál fanoutu zaplní, spracuje sa ako straty paketov na sieťovej karte, bez blokovania kontrolného jadra. Odpoveď smerom nahor na každú šaržu zaberá maximálne približne `64 - 64/(počet jadier+1)`, čím sa ponechá priestor pre vlastný výstup daného jadra.

Výstupy priameho pripojenia, fanout ownera a pracovných jadier sa konkurentne opytujú spolu s prijímaním paketov / zostupným smerom: keď `poll_tun_tx` dlhodobo vracia `Pending`, stále sa dokáže prijímať a reagovať na zastavenie; musí byť zrušiteľné. Po návrate `Ok(0)` sa znova opytuje až pri ďalšom prijatí, odpovedi alebo zostupnej udalosti.

### Overovanie geometrie

Geometria buffera prijímania sa určuje podľa `TunCfg`; `Vnet::spec` môže vyžadovať len menej. Ak hlavičková rezervácia, chvostová rezervácia alebo MTU presiahnu konfigurované hodnoty, `run_pinned` tú sieť zamietne ešte pred otvorením zariadenia, nepreloží jej blok úzkejší než sľúbený.

`serve_local` nemá prístup k `TunCfg`; toto porovnanie je na starosti volajúceho.

### Zastavenie a chyby

Ukončenie akéhokoľvek jadra (chyba alebo stop) šíri zastavenie na ostatné jadrá; správanie je rovnaké pri priamo pripojenom aj fanout režime.

Po ukončení všetkých jadier sa vráti chyba jadra s najmenším indexom, nie toho, ktoré zlyhalo časovo najskôr; `Closed` slúži len ako záložný prípad, ak existuje skutočná chyba, vráti sa tá.

`run_pinned` samotný neobsahuje parametr zastavenia; zdroj stopu sa nikdy nedokončí, preto môže skončiť len chybou. Pre čistý shutdown použite `run_pinned_with_stop`; po skončení prejdú jednotlivé jadrá štandardným `on_detach` a vráti sa `Ok(())`.

## Graceful shutdown

`run_pinned_with_stop` prijíma továreň zastavenia. Továreň sa volá raz na jadro, ale ako **jakýkoľvek** future dokončí, runner bude šíti udalosť stopu na ostatné jadrá; uložená povolenia `Notify::notify_one` postačia na pokrytie okna „ešte sa nepolllo", zatiaľ čo `notify_waiters` pri absencii čakajúcich stratí udalosť.

`itun::stop::ctrl_c` dokončí pri prvom Ctrl+C; na Unixe zároveň reaguje na `SIGTERM`. Musí sa armovať pri prvom pollu v hio runtime; backend, ktorý nedokáže armovať signál, ponechá future permanentne zaháky, čím udrží zariadenie v chode, namiesto toho, aby chýbajúcu signálnu infraštruktúru transformoval na tiché zastavenie.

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
  // Továreň sa volá raz na jadro; dokončenie akéhokoľvek future zastaví všetky jadrá.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Kontrolná rovina existuje iba na jadre držacom kontrolného handle. Toto jadro bude spracovávať príkazy do ukončenia `on_detach` ostatných jadier; čakanie na uzatvorenie portu má limit 5 s, takže každé jadro si v detachu môže upraviť adresy a trasy. Návrat volania však stále závisí od toho, či futures jednotlivých jadier skončia – ak sieť sama nikdy nevráti, nebude násilne zrušená.

`serve_local` rovnako prijíma `stop` future. Úplný príklad lokálnej simulovanej štart-stop nájdete v `examples/ctrl_c.rs`.

Ak je potrebné pollovať v vykresľovacom cykle bez čakania na future, použite `CtrlC` latching z [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Armuje Ctrl+C a Unix SIGTERM v hio runtime.
  if !sig.watch_shutdown() {
    // Aktuálne vlákno nie je v hio runtime; signál nie je armovaný.
    return;
  }
  loop {
    // Vykreslí jeden snímok; každý snímok vykoná iba jedno atómové čítanie, nevytvára future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` a `hio_ctrl_c` zdieľajú rovný backend signálov. Pokiaľ sa nevolá `watch` / `watch_shutdown`, držanie latchingu samo o sebe process handler neinštaluje a nevytvorí globálne vedľajšie účinky.

## Dynamické ovládanie

Každý vstupný bod odovzdá klonovateľný `CtlHandle` virtuálnej sieti. Dolnorydové úlohy môžu počas chodu zariadenia pridávať a odstraňovať virtuálne IPv6 adresy a trasy alebo upravovať MTU.

Handle odovzdá jeden príkaz a čaká na jeho aplikáciu na kontrolnom jadre: celý priebeh je bezúchytový, príkaz sa presúva namiesto kopírovania, fronty sa alokujú len pri rozšírení.

- Handle vytvorený pre už ukončené vykonanie okamžite vráti `Closed`.
- Handle vytvorený vtedy, keď runner ešte neudržiava kontrolnú službu, čaká na ďalšie vykonanie, pretože až vtedy existuje kontrolné jadro a spracováva príkazy.
- Kontrolná služba pri ukončení vykonania uzavrie aktuálnu generáciu a otvorí prázdnu novú generáciu, takže oneskorené odosielanie v závodnej situácii dostane `Closed`, namiesto toho, aby čakalo navždy.

## Ukážka použitia

### Vlastná virtuálna sieť a dynamické ovládanie

Implementácia `Vnet` spracúva IPv6 pakety z jadra a cez `CtlSink` v dobe behu pridáva/odstraňuje adresy, trasy alebo upravuje MTU:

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
    // Pri pripojení zapíše počiatočné virtuálne IPv6 adresy.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Do rezervovaného chvosta lokálne doplní značku enkapsulácie, bez presúvania dát payloadu.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Pri prvom pakete raz pridá adresy, trasy a upraví MTU; ďalšie šarže neopakujú systémové volania.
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

Úplný spustiteľý príklad nájdete v `examples/echo_mock.rs`.

### Lokálne vykonanie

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

`MockTunPair` sa nachádza v `itun::mock`, nie je re-exportovaná z koreňa crate; `CtlServer`, `serve_local`, `run_pinned_with_stop` sa importujú priamo z koreňa `itun`.

### Rozdelenie viacerých virtuálnych sietí cez jednu sieťovú kartu

Predvolane povolený modul `mux` používa `ClaimTable` na overovanie prekrytia predexov a zasielanie minimálnych kontrolných inkrementov, a cez `MuxRouter` distribuuje podľa cache tokov na príslušnú virtuálnu sieť:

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
  // Tretí parameter je samotné MTU zariadenia: pri odchode poslednej siete, ktorá deklarovala MTU, slúži na obnovenie.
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

Úplný príklad nájdete v `examples/mux_demo.rs`.

## Rozhranie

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

Na aktuálnom jadre poháňa jednu frontu a jednu virtuálnu sieť. Najprv overí, či `Vnet::spec` zvládne blok poolu, potom pripojí sieť, striedavo odosiela a prijíma, a po zastavení alebo chybe spustí `on_detach`. Chybu cyklu sa hlási prednostne, inak sa hlási chyba odpojenia.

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

Vykoná sa viazané na jadrá podľa `queue_cnt`, jedna virtuálna sieť na jadro. `Placement` vyberá CPU, predvolane s preferenciou fyzikálnych výkonových jadier. Bez zdroja zastavenia sa vráti len pri chybe zariadenia alebo ukončení fanout pracovného jadra.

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

Rovnaké ako `run_pinned`, ale každé jadro získa jeden stop future; dokončenie ľubovoľného šíri zastavenie a skončí `Ok(())`. Počet jadier, topológia a geometria sa overia pred otvorením zariadenia.

### `CtlServer::new`

Obalí už otvorený synchrónny kontrolný handle zariadenia. Na každé jadro zariadenia by mala existovať len jedna inštancia služby.

### `CtlServer::handle`

Vytvorí `CtlHandle` smerujúci na aktuálnu generáciu ovládania. Po ukončení vykonania odosielanie príkazov cez tento handle vráti `Closed`; handle vytvorený pred začatím vykonania čaká na ďalšie vykonanie.

### `CtlServer::ctl`

Vyberie synchrónny handle zariadenia, ktorý drží služba; slúži na konfiguráciu pred vykonaním alebo na prečítanie po vykonaní.

### `CtlHandle`

Implementuje `CtlSink`, `'static + Send + Sync + Clone`. `submit` vloží `CtlCmd` do bezúchytovej fronty a dokončí po aplikácii na kontrolnom jadre; rýchle metódy pre adresy, trasy a MTU poskytuje `CtlSink`.

### `stop::ctrl_c`

Čaká na prvý Ctrl+C, na Unixe zároveň na `SIGTERM`. Používa sa ako továreň pre `run_pinned_with_stop` alebo stop future pre `serve_local`. Ak nie je k dispozícii signálny backend, zostane permanentne zavesený.

### `open_plat`

Otvorí zariadenie podľa cieľovej platformy a vráti `(PlatCtl, Vec<PlatQueue>)`. Linux rozbehne rozhranie; macOS najprv otvorí fronty a potom z ich názvu vytvorí kontrolnú rovinu; Windows otvorí alebo vytvorí Wintun adaptér a reláciu.

### `PlatCtl` / `PlatQueue`

Kompilačne vybrané typy platforémnych kontrolných handle a front: Linux – `LinuxTunCtl` / `LinuxTunQueue`, macOS – `MacTunCtl` / `MacTunQueue`, Windows – `WinTunCtl` / `WinTunQueue`. Obe kategórie implementujú príslušne `TunCtl` a `TunQueue<Batch = PktBatch>`.

### `Error`

Chyby na úrovni fačády: `Tun(TunError)` prenos zlyhania zmluvy, `Io(std::io::Error)` prenos chyby OS runtime alebo zariadenia.

### `Result`

`Result<T>` je alias pre `std::result::Result<T, Error>`, používa ho `serve_local`, `run_pinned` a `run_pinned_with_stop`.

## Voliteľné funkcie

- `mux` (predvolaný): re-export `itun_mux` ako `itun::mux`, umožňuje jednej sieťovej karte hostiť viacero virtuálnych sietí.
- `mock`: re-export `itun_mock` ako `itun::mock`, poskytuje testovacie zariadenie bez zvýšených oprávnení. `MockTunPair` je importovateľné len odtiaľto.
- `hot`: re-export `elev` bez úprav; re-export `hotup` ako `itun::hot` a `hotup::abi` ako `itun::abi`, slúži na elevation oprávnení, systémové služby a hot upgrade dynamických knižníc a executables.
- `full`: zároveň povoľuje `mux`, `hot` a `mock`.

## Detaily výkonnostného testovania

${ ./bench/detail.md }
