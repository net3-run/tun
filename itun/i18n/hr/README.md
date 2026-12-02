# itun

Krozplatformska fasađna knjižnica za IPv6 virtualne mrežne sučelja na temelju [hio](https://atomgit.com/net3/hio).

Štiti aplikacijski kod od razlika u sučeljima jezgre između Linuxa, macOS-a i Windowsa; pruža I/O petlje vezane na jezgre, jednokernelne pools paketa, runtime kontrolu adresa i ruta te mogućnost da jedna virtualna mrežna kartica domaćinom više virtualnih mreža.

Za implementacije mrežnih, tunelskih i transportnih protokola dovoljno je ovisiti o ovoj crate; nije potrebno izravno odabrati platformski backend.

## Izvješće o performansama

${ ./bench.md }

## Struktura modula

- [itun_trait](https://crates.io/crates/itun_trait): kontrola IPv6 uređaja, dinamičke promjene adresa/ruta i asinkronske ugovore za `TunQueue` i `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): jednokernelni `PktPool` s poništenjem na nulu (zadano 128 B zaglavlja i 32 B repa), IPv6 parsiranje/filtriranje, RFC 1071 kontrolni zbroj i GRO/GSO engine.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` nezavisne redovi po jezgri, `IFF_VNET_HDR` TCP/UDP GSO/GRO offload, `AF_NETLINK` kontrola i `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` uz `recvmsg_x` / `sendmsg_x` grupni vektorizirani I/O te BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun prsten dijeljenog spomengoja za IOCP čekanje paketa, IP Helper s konfiguriranim `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): nepovlašteni deterministički dvosmjerni mock mrežni sučelj.
- [itun_mux](https://crates.io/crates/itun_mux): tablica provjere preklapanja prefiksa, minimalni kontrolni inkrementi i jednokernelni preusmjitelj s keširanjem tokova (zadano s `mux` značajkom).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): krozplatformsko povišanje privilegija i sustavne usluge, nadzor hot-upgradea dinamičkih knjižnica i izvršnih datoteka te asinkrono oslobađanje starijih verzija (s `hot` značajkom).

Platformski backend bira se kompilacijskim aliasima `PlatCtl`, `PlatQueue` i `open_plat`; ni paketni ni kontrolni put ne koriste `dyn` dispatch.

## Odnos prema hio

Runtime, kanali i obrada signala ujednačeni su u [hio](https://atomgit.com/net3/hio); dodjela paketnih blokova ujednačena u [hio_buf](https://crates.io/crates/hio_buf).

Ova crate uključuje značajke `chan` i `signal` iz hio:

- `CtlHandle` koristi bezzaključnu MPMC kanal i jednokratnu odgovornoću iz `hio::chan` za dostavu kontrolnih zapovjedi s bilo koje jezgre na uređajsku jezgru.
- `stop::ctrl_c` koristi jednokratni zaustavni promatrač iz `hio::signal`, dijeleći isti latch s procesnim signalnim backendom.

Svaki platformski backend uključuje značajku `watch` i koristi `hio::watch::wait_raw_fd` za čekanje spremnosti TUN deskriptora, kontrolnih soketa ili Wintun događaja, bez praznog poliranja.

Aplikacijski kod ovisi samo o `itun` i ne mora izravno odabirati niti konfigurirati hio platformske drivere.

## Način pokretanja

`run_pinned` prima `&TunCfg` i zatvoren kod koji stvara virtualnu mrežu po indeksu; `serve_local` prima već otvoren red, kontrolni plan, pool paketa i virtualnu mrežu.

### `serve_local`

Trenutna nit ekskluzivno posjeduje jedan red; primanje i slanje smjenjuju se u istoj rundi, prikladno za jednokernelno forwardanje, testiranje ili scenarije u kojima pozivatelj sam upravlja nitima.

Kontrolni kanal konkurentno se pogoni na istoj jezgri, pa kontrolne zapovjedi poslane lokalno ili između jezgri mogu probuditi kontrolnu jezgru bez oslonca na vremensko poliranje.

### `run_pinned`

Pokreće se vezano na jezgre prema `queue_cnt`. Virtualna mreža svake jezgre stvara se zatvorenim kodom po indeksu; zatvoreni kod poziva se dvaput: prije otvaranja uređaja čita samo `Vnet::spec` kako bi odbio geometriju koja ne stane, zatim na toj jezgri stvara stvarnu pokretnu instancu. Konstrukt ne smije zauzimati ekskluzivne resurse jer se probna instanca odmah odbače.

Odnos broja redova i broja jezgri:

- Kad backend vrati broj redova jednak broju jezgri, svaka jezgra ekskluzivno posjeduje po jedan red i izravno pokreće uređaj.
- Kad backend izlaže samo jedan red (`utun`, Wintun), jezgra 0 drži uređaj i prema hashu toka rasipa pakete na preostale jezgre.
- Broj redova koji nije ni broj jezgri ni 1 (0, ili više od jednog ali nije jednak broju jezgri) smatra se nepodržanim od strane backenda i vraća grešku, umjesto da se preostali redovi prisilno dijele na više jezgri.

Ključ usmjeravanja rasipa je jednosmjerni hash petke; dva smjera iste veze dospijevaju na različite jezgre, pa se stanje po toku mora odvojiti po smjeru.

Kad je kanal rasipa prepun, paketi se odbacuju kao odbacaji kartice, bez blokiranja kontrolne jezgre. Gornji odgovori po partiji zauzimaju najviše ~`64 - 64/(broj_jezgra+1)`, ostavljajući prostor za izlaz same jezgre.

Izlazi za izravnu vezu, owner rasipa i radnih jezgri poliraju se konkurentno s primanjem/silaskom: čak i kad `poll_tun_tx` dugo ostaje `Pending`, paketi se i dalje primaju i reagira se na zaustavljanje; mora biti otkačiv. Nakon povratka `Ok(0)` ponovno poliranje čeka sljedeće primanje, odgovor ili silazni događaj.

### Provjera geometrije

Geometrija primnih buffera određuje `TunCfg`; `Vnet::spec` može zahtijevati samo manje. Kada zaglavlje, rep ili MTU premaši konfigurirane vrijednosti, `run_pinned` odbija mrežu prije otvaranja uređaja i ne preda joj blok uži od obećanog.

`serve_local` nema pristup `TunCfg`, pa je ta usporedba odgovornost pozivatelja.

### Zaustavljanje i greške

Kad bilo koja jezgra završi (greška ili stop), zaustavljanje se emitira na sve ostale jezgre; ponašanje je istozilano i za izravnu vezu i za rasip.

Nakon završetka svih jezgri vraća se greška jezgre s najmanjim indeksom koja je pogrešila, a ne vremenski prve; `Closed` služi samo kao rezerva, a ako postoji stvarna greška, vraća se ona.

`run_pinned` sam po sebi ne nosi zaustavni parameter; stop izvor se nikada ne završi, pa može završiti samo greškom. Za čisto zaustavljanje koristi se `run_pinned_with_stop`; po završetku svaka jezgra ide kroz normalni `on_detach` i vraća `Ok(())`.

## Uredno zaustavljanje

`run_pinned_with_stop` prima zaustavnu tvornicu. Tvornica se pozove jednom po jezgri, ali čim **bilo koji** future završi, runner emitira zaustavni događaj na ostale jezgre; pohranjena dozvola `Notify::notify_one` dovoljna je za pokriće prozora "još nije pollan", dok `notify_waiters` gubi događaj kad nema čekača.

`itun::stop::ctrl_c` se završi pri prvom Ctrl+C i na Unixu istovremeno reagira na `SIGTERM`. Morat se prvo pollati unutar hio runtimesa da bi se naoružao; backend koji ne može naoružati signale ostaviti će future trajno u vješanju, čime se uređaj drži u radu umjesto da nedostajuću signalnu infrastrukturu pretvori u tiho zaustavljanje.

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
  // Tvornica se pozove jednom po jezgri; kad bilo koji future završi, zaustavljaju se sve jezgre.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Kontrolni plan postoji samo na jezgri koja drži kontrolnu ručku. Ta jezgra obrađuje zapovjedi dok `on_detach` ostalih jezgri ne završi; čekanje zatvaranja porta ima gornju granicu od 5 s, pa svaka jezgra može u detachu očistiti adrese i rute. No povrat poziva i dalje ovisi o tome završe li futurei svih jezgri; ako se sama mreža nikada ne vrati, neće se prisilno poništiti.

`serve_local` isto prihvaća `stop` future. Puni primjer lokalnog mock zaustavljanja vidi u `examples/ctrl_c.rs`.

Kada treba polirati u render petlji bez čekanja futurea, koristi se `CtrlC` latch iz [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Naoružaj Ctrl+C i Unix SIGTERM unutar hio runtimesa.
  if !sig.watch_shutdown() {
    // Trenutna nit nije unutar hio runtimesa; signal nije naoružan.
    return;
  }
  loop {
    // Islikaj jednu okvire; po okviru samo jedna atomska čitanja, ne stvara se future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` i `hio_ctrl_c` dijele isti signalni backend. Dok se ne pozove `watch` / `watch_shutdown`, samo držanje latcha ne instalira procesni handler i ne stvara globalne nuspojave.

## Dinamička kontrola

Svaka ulazna točka predaje klonabilan `CtlHandle` virtualnoj mreži. Nadolazeće zadaće mogu tijekom rada uređaja dodavati/oduzimati virtualne IPv6 adrese i rute ili prilagoditi MTU.

Ručka pošalje zapovjed i čeka da je kontrolna jezgra primijeni: bez zaključanja kroz cijeli put, zapovjed se premješta umjesto da se kopira, red se dodjeljuje samo prilikom širenja.

- Ručka stvorena za već završeni pokret odmah vraća `Closed`.
- Ručka stvorena prije nego što neki runner posjeduje kontrolnu službu čekati će sljedeći pokret, jer tek tada kontrolna jezgra postoji i obrađuje zapovjedi.
- Kontrolna služba pri kraju pokretanja zatvara trenutačnu generaciju i otvara praznu novu, pa i kasne poslane u uskočju dobivaju `Closed` umjesto da nikad ne dobiju odgovor.

## Demo korištenja

### Prilagodljiva virtualna mreža i dinamička kontrola

Implementira se `Vnet` za obradu IPv6 paketa iz jezgre i koristi se `CtlSink` za dodavanje/uklanjanje adresa, ruta ili prilagodbu MTU u runtimeu:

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
    // Pri spajanju upiši početnu virtualnu IPv6 adresu.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // U rezerviranom repu na licu mjesta dodaj enkapsulacijsku oznaku, bez pomicanja podataka opterećenja.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Pri prvom paketu odjednom dodaj adrese, rute i prilagodi MTU; sljedeće partije ne ponavljaju sustavske pozive.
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

Puni pokretan primjer vidi u `examples/echo_mock.rs`.

### Lokalno pokretanje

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

`MockTunPair` nalazi se u `itun::mock` i nije reizvezen na korijenu crate; `CtlServer`, `serve_local` i `run_pinned_with_stop` uvoze se izravno s korijena `itun`.

### Smjeranje više virtualnih mreža preko jedne mrežne kartice

Zadano uključeni `mux` modul koristi `ClaimTable` za provjeru preklapanja prefiksa i slanje minimalnih kontrolnih diferi te `MuxRouter` za distribuciju prema keširanim tokovima na odgovarajuću virtualnu mrežu:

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
  // Treći parameter je MTU samog uređaja: koristi se za vraćanje kad zadnja mreža koja je deklarirala MTU napusti.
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

Puni primjer vidi u `examples/mux_demo.rs`.

## Sučelje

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

Pokreći jedan red i jednu virtualnu mrežu na trenutačnoj jezgri. Prvo se provjeri da `Vnet::spec` može podnijeti blok poola, zatim se mreža spoji, primanje i slanje smjenjuju, a nakon stopa ili greške izvrši se `on_detach`. Greške petlje se prijavljuju prioritetno, inače se prijavljuje greška odvajanja.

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

Pokreće se vezano na jezgre po `queue_cnt`, jedna virtualna mreža po jezgri. `Placement` bira CPU, zadano prioritetno fizičke performantne jezgre. Bez izvora zaustavljanja vraća se samo pri grešci uređaja ili završetku radne jezgre rasipa.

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

Isto kao `run_pinned`, ali svaka jezgra dobiva zaustavni future; kad bilo koji završi, emitira se stop i završava s `Ok(())`. Broj jezgri, topologija i geometrija provjeravaju se prije otvaranja uređaja.

### `CtlServer::new`

Omotač oko već otvorenog sinhronog kontrolnog ručka uređaja. Svaka uređajska jezgra smije imati samo jednu instancu službe.

### `CtlServer::handle`

Stvara `CtlHandle` koji pokazuje na trenutačnu kontrolnu generaciju. Nakon završetka pokretanja, ručka vraća `Closed` pri slanju zapovjedi; ručka stvorena prije početka pokretanja čeka sljedeći pokret.

### `CtlServer::ctl`

Posuđuje sinhroni uređajski ručak koji drži služba; koristan za konfiguraciju prije pokretanja ili čitanje nakon pokretanja.

### `CtlHandle`

Implementira `CtlSink`, `'static + Send + Sync + Clone`. `submit` stavlja `CtlCmd` u bezzaključni red i dovršava nakon što ga kontrolna jezgra primijeni; brze metode za adrese, rute i MTU osigurava `CtlSink`.

### `stop::ctrl_c`

Čeka prvi Ctrl+C i na Unixu istovremeno `SIGTERM`. Koristi se kao tvornica za `run_pinned_with_stop` ili stop future za `serve_local`. Ako nema dostupnog signalnog backenda, trajno visi.

### `open_plat`

Otvara uređaj za ciljanu platformu i vraća `(PlatCtl, Vec<PlatQueue>)`. Linux podiže sučelje; macOS prvo otvara red pa iz njegovog imena gradí kontrolni plan; Windows otvara ili stvara Wintun adapter i sesiju.

### `PlatCtl` / `PlatQueue`

Kompilacijski odabrani platformski kontrolni ručak i tip redova: Linux – `LinuxTunCtl` / `LinuxTunQueue`, macOS – `MacTunCtl` / `MacTunQueue`, Windows – `WinTunCtl` / `WinTunQueue`. Odnosno implementiraju `TunCtl` i `TunQueue<Batch = PktBatch>`.

### `Error`

Greške fasađnog sloja: `Tun(TunError)` proslijeđuje neuspjeh ugovora, `Io(std::io::Error)` proslijeđuje OS greške runtimesa ili uređaja.

### `Result`

`Result<T>` je alias za `std::result::Result<T, Error>`; koriste ga `serve_local`, `run_pinned` i `run_pinned_with_stop`.

## Opcionalne značajke

- `mux` (zadano): reizvozi `itun_mux` kao `itun::mux`, omogućujući jednoj mrežnoj kartici da domaćinom više virtualnih mreža.
- `mock`: reizvozi `itun_mock` kao `itun::mock`, pruža nepovlašteno testno uređaj. `MockTunPair` uvozi se samo odatle.
- `hot`: reizvozi `elev` bez promjene; reizvozi `hotup` kao `itun::hot` i `hotup::abi` kao `itun::abi`, za povišanje privilegija, sustavne usluge i hot-upgrade dinamičkih knjižnica i izvršnih datoteka.
- `full`: istovremeno uključuje `mux`, `hot` i `mock`.

## Detalji izvješća o performansama

${ ./bench/detail.md }
