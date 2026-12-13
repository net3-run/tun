# itun

Křížplatformní facádová knihovna pro virtuální IPv6 síťovou kartu založená na [hio](https://atomgit.com/net3/hio).

Skrývá před aplikačním kódem rozdíly v jádrových rozhraních mezi Linuxem, macOS a Windows; poskytuje TX/RX smyčky vázané na CPU jádro, balíčkovou pool pro jedno jádro, řízení adres a tras v době běhu i schopnost, aby jedna virtuální síťová karta nesla více virtuálních sítí.

Pro pokrytí síťových, tunelových i transportních protokolů stačí záviset pouze na tomto crate, není třeba přímo vybírat platformní backend.

## Vyhodnocení výkonu

${ ./bench.md }

## Struktura modulů

- [itun_trait](https://crates.io/crates/itun_trait): řízení IPv6 zařízení, dynamické změny adres/tras, asynchronní smlouvy `TunQueue` a `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): nulou inicializovaný jednojádrový `PktPool` (výchozí rezervace 128 B hlavičky a 32 B patičky), analýza a filtrování IPv6, kontrolní součet dle RFC 1071 a GRO/GSO engine.
- [itun_linux](https://crates.io/crates/itun_linux): nezávislé fronty pro každé jádro podle `IFF_MULTI_QUEUE`, offload TCP/UDP GSO/GRO podle `IFF_VNET_HDR`, řízení přes `AF_NETLINK` a `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` v kombinaci s `recvmsg_x` / `sendmsg_x` pro hromadnou vektorovou komunikaci a BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): sdílená paměťová kružnice Wintun napojená na IOCP pro čekání na balíčky, konfigurace IP Helper s `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): deterministická obousměrná simulační síťová karta bez zvýšených práv.
- [itun_mux](https://crates.io/crates/itun_mux): tabulka pro ověření překryvu prefixů, minimální řídicí inkrementy a jednojádrový stream-cache demultiplexor (původně aktivováno s funkcí `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): křížplatformní eskalace práv a systémové služby, dohled nad horkým upgradem dynamických knihoven a spustitelných souborů i asynchronní úklid starších verzí (aktivováno s funkcí `hot`).

Platformní backend je vybírán aliasy v době kompilace `PlatCtl`, `PlatQueue`, `open_plat`; ani datová ani řídicí cesta neobsahují `dyn` dispatch.

## Vztah k hio

Provozní prostředí, kanály i zpracování signálů byly unifikovány do [hio](https://atomgit.com/net3/hio), alokace balíčků do [hio_buf](https://crates.io/crates/hio_buf).

Tento crate aktivuje v hio funkce `chan` a `signal`:

- `CtlHandle` využívá bezzámkovou MPMC kanál z `hio::chan` a jednorázovou jednotku odpovědi, aby odesílal řídicí příkazy z libovolného jádra na jádro zařízení.
- `stop::ctrl_c` používá jednorázovou observaci zastavení z `hio::signal` a sdílí s procesním signálovým backendem stejný latch.

Každý platformní backend aktivuje funkci `watch` a používá `hio::watch::wait_raw_fd` ke čekání na připravenost TUN deskriptoru, řídicího socketu nebo události Wintun, bez zbytečného pollingování.

Aplikační kód závisí pouze na `itun`, není třeba přímo vybírat či konfigurovat platformní drivery hio.

## Způsob spuštění

`run_pinned` přijímá `&TunCfg` a closure „vytvoření virtuální sítě dle indexu"; `serve_local` přijímá již otevřenou frontu, řídicí rovinu, balíčkovou pool a jednu virtuální síť.

### `serve_local`

Každé vlákno má vyhrazenou frontu, odesílání a příjem se v rámci jednoho kola střídají. Vhodné pro přenos na jednom jádře, testování nebo scénáře, kdy vlákna spravuje samotný volající.

Řídicí kanál je konkurentně ovládán na stejném jádru, takže řídicí příkazy podané lokálně nebo z jiného jádra probudí jádro řízení, bez nutnosti periodického pollingování.

### `run_pinned`

Spuštění vázané na jádra dle `queue_cnt`. Virtuální síť pro každé jádro je vytvářena closure podle indexu; closure je volána dvakrát: před otevřením zařízení se čte pouze `Vnet::spec` za účelem zamítnutí geometrie, která se nevejde, poté se na daném jádru vytvoří skutečná pracovní instance. Konstruktor nesmí obsadovat exkluzivní zdroje, protože probe instance je okamžitě zahozena.

Vztah mezi počtem front a počtem jader:

- Pokud počet front vrácených backendem odpovídá počtu jader, každé jádro má vyhrazenou frontu a přímo ovládá zařízení.
- Pokud backend poskytuje pouze jednu frontu (`utun`, Wintun), jádro 0 drží zařízení a podle hashe toku rozděluje pakety mezi ostatní jádra.
- Pokud počet front není roven počtu jader ani 1 (0, nebo více než jedna, ale nesrovnalý s počtem jader), backend to považuje za nesignalovanou situaci a vrátí chybu, místo aby zbývající fronty násilně rozdělil mezi jádra.

Klíč pro fan-out routing je jednosměrný hash pětice; obě směry stejného spojení dopadnou na různá jádra, proto musí být stav každého toku oddělený podle směru.

Když je kanál fan-out cesty plný, balíčky se zahazují jako při přepětí síťové karty, bez blokování řídicího jádra. Odpovědi směřující nahoru spotřebují na batch maximálně asi `64 - 64/(počet_jader+1)`, čímž zůstává prostor pro vlastní výstup daného jádra.

Výstupy přímého připojení, fan-out owner i pracovních jader se souběžně pollingují s příjemem/seskáním: i když `poll_tun_tx` dlouho vrací `Pending`, stále se přijímají balíčky a reaguje se na zastavení; musí být zrušitelný. Po návratu `Ok(0)` se polling obnoví až při dalším přijetí, odpovědi nebo seském události.

### Ověření geometrie

Geometrie buffery pro příjem určuje `TunCfg`; `Vnet::spec` může požadovat méně, nikoli více. Když rezervace hlavičky, rezervace patičky nebo MTU překračuje hodnoty konfigurace, `run_pinned` tuto síť zamítne ještě před otevřením zařízení a nepředá jí bloky úzké než slíbené.

`serve_local` nemá přístup k `TunCfg`, toto srovnání je odpovědností volající strany.

### Zastavení a chyby

Závěr kteréhokoli jádra (chyba nebo stop) šíří zastavení ostatním jádrům; chování je stejné pro přímé připojení i fan-out.

Po dokončení všech se vrací chyba jádra s nejnižším indexem, nikoli chronologicky první; `Closed` slouží pouze jako fallback, při existenci skutečné chyby se vrací ta.

`run_pinned` samo o sobě nepřebírá stop parametr, zdroj stop nikdy nedokončí, takže může skončit pouze chybou. Pro čisté zastavení použijte `run_pinned_with_stop`; po dokončení projdou všechna jádra normálním `on_detach` a vrátí `Ok(())`.

## Plynulé zastavení

`run_pinned_with_stop` přijímá továrnu na stop. Továrna je volána jednou pro každé jádro, ale jakmile **jakýkoli** future dokončí, runner šíří událost zastavení zbytkovým jádrům; uložená povolení z `Notify::notify_one` stačí pokrýt okno „ještě ne pollnut", zatímco `notify_waiters` při absenci čekajících událost ztrácí.

`itun::stop::ctrl_c` dokončí při prvním Ctrl+C, na Unixu zároveň reaguje na `SIGTERM`. Musí být poprvé pollnut uvnitř hio runtime, aby se signál ozbrojil; backend, který signál neumí ozbrojit, ponechá future trvale viset a tím ponechá zařízení v provozu, místo aby chybějící signálovou infrastrukturu proměnil v tiché zastavení.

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
  // Továrna je volána jednou pro každé jádro; dokončení kteréhokoli future zastaví všechna jádra.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Řídicí rovina existuje pouze na jádru držícím řídicí úchyt. Toto jádro pokračuje ve zpracování příkazů do dokončení `on_detach` ostatních jader; čekání na zavření portu má limit 5 s, takže každé jádro si může v detach uvolnit adresy a trasy. Avšak návrat volání závisí na dokončení future jednotlivých jader; síť, která sama nikdy nevrátí, nebude násilně zrušena.

`serve_local` rovněž přijímá `stop` future. Kompletní ukázka lokálního simulovaného zastavení viz `examples/ctrl_c.rs`.

Pokud je potřeba v renderovací smyčce pollout místo čekání na future, použijte `CtrlC` latch z [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Ozbrojení Ctrl+C a Unix SIGTERM uvnitř hio runtime.
  if !sig.watch_shutdown() {
    // Aktuální vlákno není uvnitř hio runtime, signál není ozbrojen.
    return;
  }
  loop {
    // Vykreslení jednoho snímku; každý snímek provede jen jednonásobné atomární čtení, nevytváří future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` a `hio_ctrl_c` sdílí stejný signálový backend. Dokud se nepyžuje `watch` / `watch_shutdown`, samotné držení latch neinštaluje procesní handler a neprodukuje žádné globální vedlejší efekty.

## Dynamické řízení

Každý vstupní bod předá virtuální síti klonovatelný `CtlHandle`. Sousední úlohy mohou během provozu zařízení přidávat či odebírat virtuální IPv6 adresy a trasy, nebo upravovat MTU.

Úchyt odesílá příkaz a čeká na aplikaci řídicím jádrem: celý průběh je bez zámku, příkaz se pohybuje (move) místo kopírování, fronta se alokuje pouze při rozšíření.

- Úchyt vytvořený pro již ukončený běh okamžitě vrátí `Closed`.
- Úchyt vytvořený v době, kdy žádný runner nedrží řídicí službu, bude čekat na příští běh, protože právě tehdy existuje řídicí jádro zpracovávající příkazy.
- Řídicí služba při ukončení běhu uzavře aktuální generaci a otevře novou prázdnou; později dorazilý commit v závodní podmínce tím získá `Closed`, nikoli věčné čekání na odpověď.

## Demo použití

### Vlastní virtuální síť a dynamické řízení

Implementace `Vnet` pro zpracování IPv6 datových paketů z jádra a prostřednictvím `CtlSink` přidávání/odebírání adres a tras či úpravu MTU v době běhu:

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
    // Při připojení zapsání počáteční virtuální IPv6 adresy.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Do rezervované patičky in-place přidání značení enkapsulace, bez přesunování dat zátěže.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Při prvním balíčku jednorázové přidání adres, tras a úprava MTU; následující batchy již neopakují systémová volání.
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

Kompletní spustitelný příklad viz `examples/echo_mock.rs`.

### Lokální spuštění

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

`MockTunPair` se nachází v `itun::mock`, není reexportováno na kořeni crate; `CtlServer`, `serve_local`, `run_pinned_with_stop` se importují přímo z kořene `itun`.

### Sdílení jedné síťové karty mezi více virtuálními sítěmi

Modulu `mux`, aktivovaný ve výchozím stavu, používá `ClaimTable` pro ověření překryvu prefixů a distribuci minimálních řídicích inkrementů; prostřednictvím `MuxRouter` rozděluje podle stream cache do příslušné virtuální sítě:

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
  // Třetí parametr je MTU samotného zařízení: když poslední síť deklarující MTU odejde, použije se k obnovení.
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

Kompletní příklad viz `examples/mux_demo.rs`.

## Rozhraní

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

Ovládá jednu frontu a jednu virtuální síť na aktuálním jádru. Nejprve ověří, že `Vnet::spec` zvládne bloky pool, poté připojí síť a střídavě přijímá a odesílá; při zastavení nebo chybě provede `on_detach`. Selhání smyčky se reportuje s prioritou, jinak se reportuje selhání odpojování.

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

Spuštění vázané na jádra dle `queue_cnt`, každé jádro s jednou virtuální sítí. `Placement` vybírá CPU, ve výchozím stavu dává přednost fyzickým výkonovým jádrům. Bez zdroje stop se vrátí pouze při chybě zařízení nebo při dokončení fan-out pracovního jádra.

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

Stejné jako `run_pinned`, ale každé jádro dostane jeden stop future; dokončení kteréhokoli šíří zastavení a běh skončí `Ok(())`. Počet jader, topologie i geometrie se kontrolují před otevřením zařízení.

### `CtlServer::new`

Obal pro již otevřený synchronní řídicí úchyt zařízení. Každé jádro zařízení má mít pouze jednu instanci služby.

### `CtlServer::handle`

Vytvoří `CtlHandle` ukazující na aktuální řídicí generaci. Po ukončení běhu odeslání příkazu tímto úchyt vrátí `Closed`; úchyt vytvořený před spuštěním běhu bude čekat na příští běh.

### `CtlServer::ctl`

Zapůjčuje synchronní úchyt zařízení držený službou; lze ho použít pro konfiguraci před spuštěním nebo čtení po spuštění.

### `CtlHandle`

Implementuje `CtlSink`, `'static + Send + Sync + Clone`. `submit` vloží `CtlCmd` do bezzámkové fronty a dokončí po aplikaci na řídicím jádru; rychlé metody pro adresy, trasy a MTU poskytuje `CtlSink`.

### `stop::ctrl_c`

Čeká na první Ctrl+C, na Unixu zároveň na `SIGTERM`. Používá se jako továrna pro `run_pinned_with_stop` nebo stop future pro `serve_local`. Při absenci dostupného signálového backendu zůstane viset navždy.

### `open_plat`

Otevře zařízení dle cílové platformy a vrátí `(PlatCtl, Vec<PlatQueue>)`. Linux rozhraní zvedne; macOS nejdříve otevře frontu a pak podle jejího jména vybuduje řídicí rovinu; Windows otevře nebo vytvoří Wintun adaptér a session.

### `PlatCtl` / `PlatQueue`

Typy řídicího úchytu a fronty platformy vybrané v době kompilace: pro Linux `LinuxTunCtl` / `LinuxTunQueue`, pro macOS `MacTunCtl` / `MacTunQueue`, pro Windows `WinTunCtl` / `WinTunQueue`. Oba implementují v případě `TunCtl` a `TunQueue<Batch = PktBatch>` respectively.

### `Error`

Chyby facádové vrstvy: `Tun(TunError)` předává selhání smlouvy, `Io(std::io::Error)` předává OS selhání runtime nebo zařízení.

### `Result`

`Result<T>` je alias pro `std::result::Result<T, Error>`, používají ho `serve_local`, `run_pinned` i `run_pinned_with_stop`.

## Volitelné funkce

- `mux` (výchozí): reexportuje `itun_mux` jako `itun::mux`, jedna síťová karta nese více virtuálních sítí.
- `mock`: reexportuje `itun_mock` jako `itun::mock`, poskytuje testovací zařízení bez zvýšených práv. `MockTunPair` lze importovat pouze odtud.
- `hot`: reexportuje `elev` beze změny; `hotup` reexportuje jako `itun::hot`, `hotup::abi` reexportuje jako `itun::abi`, slouží k eskalaci práv, systémovým službám a horkému upgradu dynamických knihoven a spustitelných souborů.
- `full`: zároveň aktivuje `mux`, `hot` a `mock`.

## Podrobnosti vyhodnocení výkonu

${ ./bench/detail.md }
