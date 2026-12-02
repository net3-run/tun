# itun

[hio](https://atomgit.com/net3/hio) põhinev platvormiülene IPv6 virtuaalse võrgukaardi faadibibliotek.

Varjab ärikoodi eest Linuxi, macOSi ja Windowsi tuumaintliace erinevused, pakkudes tuumale kinnitatud saatmis-vastuvõtsüklit, ühetuumalist pakettipääli, käitusaegseid aadressi- ja marsruudijuhtimist ning ühe virtuaalse võrgukaardi kaudu mitme virtuaalse võrgu toetamist.

Võrgu-, tunneli- ja ülekanneprotokolli rakendus peab toetuma ainult sellele crate'ile, ilma et oleks vaja platvormitaustandit otse valida.

## Jõudlusmõõtmised

${ ./bench.md }

## Moodulite struktuur

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 seadme juhtimine, dünaamilised aadressi- ja marsruudimuudatused, `TunQueue` ja `Vnet` asünkroonsed lepingud.
- [itun_pkt](https://crates.io/crates/itun_pkt): nullistatud ühetuumaline `PktPool` (vaikimisi 128 baiti peaesitusruum ja 32 baiti lõpuesitusruum), IPv6 lahutusfiltrid, RFC 1071 kontrollsumma ja GRO/GSO mootor.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` iga tuuma sõltumatu järjekord, `IFF_VNET_HDR` TCP/UDP GSO/GRO offload, `AF_NETLINK` juhtimine ja `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` koos `recvmsg_x` / `sendmsg_x` partii veektoriseeritud saatmise ja vastuvõtu ning BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun jagatud mäluringi kaudu IOCP ootuspakette tarnimine, IP Helperi konfiguratsioon `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): privileegideta deterministlik kaksiksünnuline simuleeritud võrgukaart.
- [itun_mux](https://crates.io/crates/itun_mux): prefikside kattekuuse kontrolltabel, minimaalsed juhtimisdeltaud ja ühetuumaline voolumälu jagaja (vaikimisi lubatud `mux` omadusega).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): platvormiülenev õiguste laiendamine ja süsteteenused, dünaamiliste raamatukogude ja käivitatavate failide sooja uuendamise järelevalve ning vanade versioonide asünkroonne taastus (lubatud `hot` omadusega).

Platvormitaustand valitakse kompileerimisaegsete sünonüümide `PlatCtl`, `PlatQueue` ja `open_plat` abil; nii paketi- kui juhtimisteel puudub `dyn` edastus.

## Seos hio-ga

Ajuraken, kanalid ja signaalitöötlus on ühendatud [hio](https://atomgit.com/net3/hio)-ga, pakettide plokkide jagamine on ühendatud [hio_buf](https://crates.io/crates/hio_buf)-ga.

See crate avab hio `chan` ja `signal` omadused:

- `CtlHandle` kasutab `hio::chan` lukuta MPMC kanalit ja ühekordseid vastuse ühikuid, et edastada juhtimiskorraldusi suvaliselt tuumalt seadetuumale.
- `stop::ctrl_c` kasutab `hio::signal` ühekordset peatamisseiret, jagades sama lukke protsessisignaalitaustandiga.

Iga platvormitaustand avab oma `watch` omaduse, kasutades `hio::watch::wait_raw_fd` TUN-deskriptori, juhtimissoketi või Wintun sündmuse valmiduse ootamiseks, ilma tühjapolega pollemiseta.

Ärikood toetub ainult `itun`-ile, ilma et oleks vaja hio platvormisaajut otse valida või seadistada.

## Käivitamisviis

`run_pinned` võtab vastu `&TunCfg` ja lambda funktsiooni, mis loob virtuaalse võrgu indeksi järgi; `serve_local` võtab vastu juba avatud järjekorra, juhtimiskülje, pakettipääli ja ühe virtuaalse võrgu.

### `serve_local`

Praegune lõng omab ainulaudselt ühte järjekorda, saatmine ja vastuvõtmine toimuvad vahelduva korraga samas voorus; sobib ühetuumaliseks edastamiseks, testimiseks või olukorraks, kus kõneleja haldab lõngu ise.

Juhtimiskanalit käitatakse samal tuumal konkureerivselt, mistõttu suudavad nii kohalikud kui tuumadevahelised esitatud juhtimisorderid ärata juhtimistuuma, ilma ajasünkroonistatud pollemisest sõltumata.

### `run_pinned`

Käivitamine toimub `queue_cnt` järgi tuumadele kinnitatuna. Iga tuuma virtuaalne võrgu luuakse lambda funktsioonis indeksi järgi; lambda funktsiooni kutsetakse kaks korda: enne seadme avamist loeb see ainult `Vnet::spec`, et keelda liiga suur geomeetria, seejärel loob tuumal tegelikult töötava instantsi. Konstruktor ei tohi kasutada eraldiseisvaid ressursse, sest proovinstants heidetakse kohe välja.

Järjekordade arvu ja tuumade arvu vastavus:

- Kui taustand tagastatud järjekordade arv on võrdne tuumade arvuga, omab iga tuum ainulaudselt ühte järjekorda ja juhib seadet otse.
- Kui taustand avab ainult ühe järjekorra (`utun`, Wintun), hoiab 0. tuum seadet ja jagab paketeid ülejäänud tuumadele voogude ritsuloogikontrollsumma põhjal.
- Kui järjekordade arv ei ole tuumade arv ega 1 (0 või rohkem kui üks, kuid mitte tuumade arv), peetakse seda taustandita toetuks ja heidetakse viga, mitte ei jagata ülejäänud järjekordi mitmele tuumale.

Jagamise marsruudivõti on ühesuunaline viis-tuple'i ritsuloogikontrollsumma, mistõttu sama ühenduse kaks suunda satuvad erinevatele tuumadele, seega tuleb iga voo olek jagada suunda järgi.

Kui jagamisliini kanal on täis, käitlatakse seda võrgukaardi pakete langusena, ilma juhtimistuuma blokeerimata. Ülespoole suunatud vastused kasutavad partit maksimaalselt umbes `64 - 64/(tuumade arv+1)`, jättes ruumi käesoleva tuuma enda väljaporti.

Otsese ühenduse, jagamise omaniku ja töötuumade väljapordid pollitakse konkureerivselt koos pakettide vastuvõtmise ja allapoole suunamisega: kui `poll_tun_tx` on pikka aega `Pending`-is, on ikka võimalik pakette vastu võtta ja peatamisele reageerida; see peab olema tühistatav. Pärast `Ok(0)` tagastamist tuleb oodata järgmist vastuvõttu, vastust või allapoole sündmust, et uuesti pollida.

### Geomeetria kontroll

Vastuvõtupuhvri geomeetria määrab `TunCfg`, `Vnet::spec` võib nõuda ainult vähem. Kui peaesitusruum, lõpuesitusruum või MTU ületab seadistamisväärtust, keeldub `run_pinned` see võrgu enne seadme avamist, mitte ei anda sellele lubatust kitsamat plokki.

`serve_local` ei saa `TunCfg`-d, see võrdlus on kõneleja vastutus.

### Peatamine ja vead

Mis tahes tuuma lõpp (vea või stop sündmus) levitab peatamise ülejäänud tuumadele; otsese ühenduse ja jagamise käitumine on identne.

Kõikide lõppemisel tagastatakse väikseima indeksi ga nuhtunud tuuma viga, mitte ajaliselt esimesena lõppenu viga; `Closed` teenib ainult varulise varuna, kui on olemas tegelik viga, tagastatakse tegelik viga.

`run_pinned` ise ei sisalda peatamisparameetrit, stop allikas ei lõpe kunagi, seega saab lõppeda ainult veaga. Puhta peatamise vajadusel kasutage `run_pinned_with_stop`; lõpus iga tuum läbib tavapärase `on_detach` ja tagastab `Ok(())`.

## Sile peatamine

`run_pinned_with_stop` võtab vastu peatamise fabriki. Fabrik kutsub igat tuuma ühe korra, kuid kui **ükski** future lõpeb, levitab runner peatamise sündmuse ülejäänud tuumadele; `Notify::notify_one` hoiustatud luba katavad "pole veel pollitud" akna, kuid `notify_waiters` kaotab sündmuse, kui ootajaid pole.

`itun::stop::ctrl_c` lõpeb esimese Ctrl+C-l, Unixil reageerib samaaegselt ka `SIGTERM`-ile. Selleks peab olema relvastatud esimesel pollil hio ajurakenduses; taustand, mis ei suuda signaali relvastada, hoiab future'd alaliselt ootamas, säilitades seadme töös, mitte ei muuda puuduvat signaalivahendit vaikseks peatamiseks.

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
  // Fabrik kutsub igat tuuma ühe korra; üksikigi future lõpp peatab kõik tuumad.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Juhtimiskülg eksisteerib ainult juhtimiskäepidet hoidval tuumal. See tuum töötleb käsklusi seni, kuni ülejäänud tuumade `on_detach` lõpeb; porta suletule ootamisel on 5 sekundi piir, seega saavad kõik tuumad detach'is aadresse ja marsruute puhastada. Kuid kõne tagasipöördumine sõltub ikkagi sellest, kas iga tuuma future lõpeb; kui võrk ise ei kunagi tagasi ei anna, ei tühistata seda sunniviisiliselt.

`serve_local` samuti võtab vastu `stop` future. Täielik kohaliku simulatsiooni peatamise näide on `examples/ctrl_c.rs`-is.

Kui on vaja renderdamisringis pollida ilma future ootamata, kasutage [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) `CtrlC` lukke:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Relvastage hio ajurakenduses Ctrl+C ja Unix SIGTERM.
  if !sig.watch_shutdown() {
    // Praegune lõng ei ole hio ajurakenduses, signaal pole relvastatud.
    return;
  }
  loop {
    // Renderdage ühe kaadri; iga kaader teeb ainult ühe aatomluge, ei loo future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` ja `hio_ctrl_c` jagavad sama signaalitaustandit. Kuni `watch` / `watch_shutdown` ei kutsuta, ei paigalda lukke hoidmine protsessi käsitlejat ega teki globaalseid kõrvalmõjusid.

## Dünaamiline juhtimine

Iga sisseseede annab kloonitava `CtlHandle` virtuaalsele võrgule. Alluvad ülesanded saavad seadme töös lisada või eemaldada virtuaalseid IPv6 aadresse ja marsruute või muuta MTU-d.

Käepide esitab ühe korra ja ootab juhtimistuuma rakendamist: kogu protsess on lukuta, kiri ise liigutatakse, mitte kopeeritakse, järjekord jagatakse ainult laiendamisel.

- Lõppenud käitumiseks loodud käepide tagastab kohe `Closed`.
- Käepide, mis loodi enne, kui runner haldaks juhtimisteenus, ootab järgmist käitumist, sest see on hetk, mil juhtimistuum eksisteerib ja korrasid töötleb.
- Juhtimisteenus suletab käitumise lõpus praeguse põlvkonna ja avab tühja uue põlvkonna, mistõttu saavad võidus viivitusega esitatud sõnumid `Closed`-i, mitte ei jääda vastamata igavõiks.

## Kasutusnäide

### Kohandatud virtuaalne võrgu ja dünaamiline juhtimine

Implementeerige `Vnet`, et töödelda tuumalt tulevaid IPv6 paketeid, ning kasutage `CtlSink`-i aegade, marsruutide lisamiseks või eemaldamiseks või MTU muutmiseks käitusaegsel:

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
    // Kirjutage ühendamisel algne virtuaalne IPv6 aadress.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Lisage esitusruumi lõppu kohapeal kapseldusmärki, ilma koormusandmeid liigutamata.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Esimesel pakkil lisage korraga aadress, marsroot ja muuda MTU; hilisemad partiid ei korda süsteemikõnesid.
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

Täielik käivitatav näide on `examples/echo_mock.rs`-is.

### Kohalik käimine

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

`MockTunPair` asub `itun::mock`-is ega ole crate juures uuesti eksportitud; `CtlServer`, `serve_local` ja `run_pinned_with_stop` imporditakse otse `itun` juurest.

### Mitme virtuaalse võrgu jagamine ühe võrgukaardi vahel

Vaikimisi lubatud `mux` moodul kasutab `ClaimTable` prefikside kattekuuse kontrollimiseks ja minimaalsete juhtimisdeltaud edastamiseks ning `MuxRouter` jagab voolumälu põhjal vastavale virtuaalsele võrgule:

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
  // Kolmas parameeter on seadme enda MTU: viimane MTU määranud võrgu taastab selle lahkudes.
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

Täielik näide on `examples/mux_demo.rs`-is.

## Liidesed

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

Juhib käesoleval tuumal ühte järjekorda ja ühte virtuaalset võrgu. Kõigepealt kontrollib, et `Vnet::spec` mahuks pääli plokki, seejärel liidab võrgu, vaheldub saatmisega ja vastuvõtmisega, peatamisel või veal käivitab `on_detach`-i. Tsükli viga esitatakse eelprioriteediga, muidu esitatakse eraldamise viga.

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

Käivitamine toimub `queue_cnt` järgi tuumadele kinnitatuna, iga tuumal üks virtuaalne võrgu. `Placement` valib CPU, vaikimisi eelistab füüsilisi jõudlustuuma. Ilma peatamise allikata saab tagasi anda ainult seadme vea või jagamistöötuuma lõppemisel.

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

Sarnane `run_pinned`-ga, kuid iga tuum saab ühe peatamise future; üksikigi lõpp levitab peatamise ja lõpetab `Ok(())`-ga. Tuumade arv, topoloogia ja geomeetria kontrollitakse enne seadme avamist.

### `CtlServer::new`

Käitab ühe juba avatud sünkroonse seadme juhtimiskäepidet. Igal seadetuumal peaks olema ainult üks teenuse instants.

### `CtlServer::handle`

Loob `CtlHandle`-i, mis viitab praegusele juhtimispõlvkonnale. Pärast käitumise lõppu tagastab käepide esitatud korral `Closed`; käitumise alguseks loodud käepide ootab järgmist käitumist.

### `CtlServer::ctl`

Laenab teenuse poolt hoiatava sünkroonse seadme käepidet, mida saab kasutada käitumise eelsel seadistamisel või käitumise järgsel ümberlugemisel.

### `CtlHandle`

Implementeerib `CtlSink`, `'static + Send + Sync + Clone`. `submit` saadab `CtlCmd` lukuta järjekorda ja lõpeb pärast juhtimistuuma rakendamist; aadressi, marsruudi ja MTU lühimeetodid pakub `CtlSink`.

### `stop::ctrl_c`

Ootab esimest Ctrl+C-d, Unixil samaaegselt ka `SIGTERM`-i. Kasutatakse `run_pinned_with_stop` fabrika või `serve_local` stop futureina. Kui signaalitaustandit pole saadaval, jääb alaliselt ootamas.

### `open_plat`

Avab seadme sihtplatvormi järgi ja tagastab `(PlatCtl, Vec<PlatQueue>)`. Linux tõstab liidese üles; macOS avab esmalt järjekorra ja seejäral loob kontrollkülg seadme nime järgi; Windows avab või loob Wintun adapteri ja sessiooni.

### `PlatCtl` / `PlatQueue`

Kompileerimisel valitud platvormi juhtimiskäepide ja järjekorra tüübid: Linux `LinuxTunCtl` / `LinuxTunQueue`, macOS `MacTunCtl` / `MacTunQueue`, Windows `WinTunCtl` / `WinTunQueue`. Need implementeerivad vastavalt `TunCtl` ja `TunQueue<Batch = PktBatch>`.

### `Error`

Faadikihi vead: `Tun(TunError)` edastab lepingu rikke, `Io(std::io::Error)` edastab ajurakenduse või seadme operatsioonisüsteemi vea.

### `Result`

`Result<T>` on `std::result::Result<T, Error>` sünonüüm, mida kasutavad `serve_local`, `run_pinned` ja `run_pinned_with_stop`.

## Valikulised omadused

- `mux` (vaikimisi): eksportib uuesti `itun_mux` kui `itun::mux`, et ühe võrgukaardiga toetada mitut virtuaalset võrgu.
- `mock`: eksportib uuesti `itun_mock` kui `itun::mock`, pakub privileegideta testiseadet. `MockTunPair` saab importida ainult sealt.
- `hot`: eksportib `elev` originaalselt; eksportib `hotup` kui `itun::hot` ja `hotup::abi` kui `itun::abi`, õiguste laiendamiseks, süsteteenusteks, dünaamiliste raamatukogude ja käivitatavate failide sooja uuendamiseks.
- `full`: lubab samaaegselt `mux`, `hot` ja `mock`.

## Jõudlusmõõtmiste üksikasjad

${ ./bench/detail.md }
