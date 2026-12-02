# itun

Krsspplatformas IPv6 virtuālās tīkla saskarnes fasādes bibliotēka, balstīta uz [hio](https://atomgit.com/net3/hio).

Paslēpj Linux, macOS un Windows kernela interfeisu atšķirības no biznesa koda, piedāvājot kodolam pievienotu sūšanas un saņemšanas ciklu, viena kodola pakas rezervs, darbības laikā adresu un maršruta kontroli, kā arī vienas virtuālās saskarnes iespēju pārnest vairākus virtuālos tīklus.

Lai segtu tīkla, tunelu un pārsūtu protokolu ieviesumus, pietiek ar atkarību tikai no šī crate, nav nepieciešams tieši izvēlēties platformas aizmuguri.

## Veiktspējas vērtējums

${ ./bench.md }

## Moduļu struktūra

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 ierīces kontrole, dinamiskas adreses/maršruta izmaiņas, `TunQueue` un `Vnet` asinhronais līgums.
- [itun_pkt](https://crates.io/crates/itun_pkt): nulles notīrīta viena kodola `PktPool` (pa noklusējumu 128 bajtu galviņas rezerve un 32 bajtu astes rezerve), IPv6 izkārtošanas filtrs, RFC 1071 pārbaudes summa un GRO/GSO dzinējs.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` katram kodolam neatkarīgs rindkopums, `IFF_VNET_HDR` TCP/UDP GSO/GRO atbrīvojums, `AF_NETLINK` kontrole un `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` kopā ar `recvmsg_x` / `sendmsg_x` vektorizētu partiju sūšanu un saņemšanu un BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun kopīgās atmiņas gredzans, savācts ar IOCP pakas gaidīšanu, IP Helper iestatījums `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): Privileģiju nepracīgs deterministisks divvirzienu simulācijas tīkla saskarne.
- [itun_mux](https://crates.io/crates/itun_mux): Prefiksu pārklāšanās validācijas tabula, minimāls kontroles inkrements un viena kodola straumu keša sadales modulis (pa noklusējumu iespējots kopā ar `mux` īpašību).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Krsspplatformas pilnvaru paplašināšana un sistēmas pakalpojumi, dinamisko bibliotēku un izpildāmo failu karās atjaunošanas uzraudzība un veco versiju asinhrona atgūšana (iespējots kopā ar `hot` īpašību).

Platformas aizmuguri izvēlas kompilācijas laika pseidonimi `PlatCtl`, `PlatQueue`, `open_plat`, pakas ceļos un kontroles ceļos nav `dyn` pārsūtīšanas.

## Sakarība ar hio

Darbības laiks, kanāli un signālu apstrāde ir apvienoti [hio](https://atomgit.com/net3/hio), pakas bloku sadale apvienota [hio_buf](https://crates.io/crates/hio_buf).

Šis crate atver hio `chan` un `signal` īpašības:

- `CtlHandle` izmanto `hio::chan` bezslēdzeņu MPMC kanālu un vienreizēju atbildes vienību, lai no jebkura kodola sūtu kontroles komandas uz ierīces kodolu.
- `stop::ctrl_c` izmanto `hio::signal` vienreizējo apturēšanas novērošanu, kopā ar procesa signālu aizmuguri koplieto to pašu slēdzi.

Katra platformas aizmugure atver `watch` īpašību, izmantojot `hio::watch::wait_raw_fd`, lai gaidītu TUN deskriptora, kontroles ligzdas vai Wintun notikuma gatavību, bez tukšgaitas rāpīšanas.

Biznesa kods ir atkarīgs tikai no `itun`, nav jāizvēlas vai jākonfigurē hio platformas vadītāji tieši.

## Izpildes veidi

`run_pinned` pieņem `&TunCfg` un slēgtu funkciju "virtuālā tīkla izveide pēc indeksa"; `serve_local` pieņem jau atveretu rindkopumu, kontroles plānu, pakas rezervs un virtuālu tīklu.

### `serve_local`

Pašreizējais pavediens ekskluzīvi tur vienu rindkopumu, sūšana un saņemšana krītojas vienā ciklā, piemērots viena kodola pārsūtināšanai, testēšanai vai situācijām, kur pavedņus pats pārvalda izsaukums.

Kontroles kanāls ir konkurenti uztverts vienā kodolā, tāpēc gan lokālas, gan starpkodolu iesniegtās kontroles komandas var pamozt kontroles kodolu, neļaujoties laika rāpīšanai.

### `run_pinned`

Darbojas pēc `queue_cnt` kodolu piesaites. Katra kodola virtuālais tīkls tiek izveidots ar slēgtu funkciju pēc indeksa; slēgto funkciju sauc divreiz: pirms ierīces atvēršanas tiek lasīta tikai `Vnet::spec`, lai noraidītu neatbilstošu ģeometriju, tad uz minētā kodola tiek izveidots faktiski darbojošs instances. Konstruktors nedrīkst rezervēt ekskluzīvus resursus, jo izpētes instances tiek uzreiz izmests.

Rindkopumu skaita un kodolu skaita atbilstība:

- Ja aizmugure atgriež rindkopumu skaitu, kas ir vienāds ar kodolu skaitu, katra kodola ekskluzīvi tur vienu rindkopumu un tieši vadī ierīci.
- Ja aizmugure atklāj tikai vienu rindkopumu (`utun`, Wintun), 0. kodols tur ierīci un pēc straumes haša izkliedē pakas uz pārējiem kodoliem.
- Ja rindkopumu skaits nav neviens ar kodolu skaitu, ne 1 (0, vai vairāk par vienu, bet nav vienāds ar kodolu skaitu), to uzskata par aizmugures neatbalstītu, tieši kļūda, nevis atlikušos rindkopumus sagrauj uz vairākiem kodoliem.

Izkliedes maršruta atslēga ir vienvirziena piecvienības hašs, tāpēc vienas savienojuma abi virzieni nonāk dažādos kodolos, un katras straumes stāvoklis ir jāsadala pēc virziena.

Izkliedes kanāla pārpildīšanas gadījumā pakas tiek izmests tāpat kā tīkla saskarnē, neaizturot kontroles kodolu. Augšplūsmas atbilžu katra partija aizņem ne vairāk kā aptuveni `64 - 64/(kodu skaits+1)`, atstājot vietu paša kodola izejai.

Tiešās savienojumu, izkliedes īpašnieka un darba kodolu izejas ir konkurenti rāpītas kopā ar pakas saņemšanu/applūsmu: ja `poll_tun_tx` ilgstoši atrodas `Pending` stāvoklī, pakas joprojām tiek saņemtas un atbildētas uz apturēšanu; tam jābūt atceļamam. Pēc `Ok(0)` atgriešanas jāgaida nākamais pakas saņemšanas, atbildes vai aplūsmas notikums, lai atkārtoti rāpītu.

### Ģeometrijas validācija

Saņemšanas bufera ģeometriju nosaka `TunCfg`; `Vnet::spec` var pieprasīt tikai mazāk. Ja galviņas rezerve, astes rezerve vai MTU pārsniedz konfigurācijas vērtības, `run_pinned` noraida šo tīklu pirms ierīces atvēršanas, neatdotot tam bloku, kas ir šaurāks par solījoto.

`serve_local` nesaņem `TunCfg`, šo salīdzinājumu veic izsaukums.

### Apturēšana un kļūdas

Jau viena kodola beigās (kļūda vai apturēšana) apturēšana tiek izplatīta pārējiem kodoliem, tiešās savienojumu un izkliedes uzvediena ir vienāda.

Visu beigās tiek atgriezta kļūda ar mazāko indeksi neizdozušajā kodolā, nevis agrāk notikušā; `Closed` tiek izmantots tikai kā pēdējais resorss, ja pastāv īsta kļūda, tiek atgriezta īstā kļūda.

`run_pinned` pats neietver apturēšanas parametru, apturēšanas avots nekad nebeidzas, tāpēc var beigties tikai ar kļūdu. Lai nodrošinātu tīru apturēšanu, izmanto `run_pinned_with_stop`; beigās katra kodols izpilda parasto `on_detach` un atgriež `Ok(())`.

## Eleganta apturēšana

`run_pinned_with_stop` pieņem apturēšanas fabriku. Fabriku sauc vienu reizi katram kodolam, bet tiklīdz **jebkurš** future pabeidzas, izpildītājs izplatī stop notikumu pārējiem kodoliem; `Notify::notify_one` glabājamā atļauja ir pietiekama, lai segtu "vēl nav pollēts" logu, bet `notify_waiters` bez gaidītājiem zaudē notikumu.

`itun::stop::ctrl_c` pabeidzas pie pirmā Ctrl+C, Unix vidē vienlaikus reaģē uz `SIGTERM`. Tam ir jānotiek hio darbības laikā pirmajā poll, lai to aktivizētu; aizmugure, kas nespēj aktivizēt signālu, atstāj future pastāvīgi suspendētā stāvoklī, tādējādi ierīce turpina strādāt, nevis trūkstošo signālu infrastruktūru pārvērš klusā apturēšanā.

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
  // Fabriku sauc vienu reizi katram kodolam; jebkura future pabeigšana aptur visus kodolus.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Kontroles plāns pastāv tikai kodolā, kas tur kontroles roku. Šis kodols apstrādā komandas, kamēr pārējo kodolu `on_detach` nav pabeigts; ligzdas aizvēruma gaidīšanai ir 5 sekunžu limit, tāpēc katra kodola var tīrīt adreses un maršrutus atvienošanā. Bet izsaukuma atgriešanos nosaka, vai katra kodola future ir pabeigts; ja tīklam pats nekad neatgriežas, tas netiek piespiedu anulēts.

`serve_local` līdzīgi pieņem `stop` future. Pilns lokālas simulācijas apturēšanas piemērs ir `examples/ctrl_c.rs`.

Ja renderēšanas ciklā ir nepieciešams rāpīt, nevis gaidīt future, izmanto [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) `CtrlC` slēdzi:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Hio darbības laikā aktivizē Ctrl+C un Unix SIGTERM.
  if !sig.watch_shutdown() {
    // Pašreizējais pavediens nav hio darbības laikā, signāls nav aktivizēts.
    return;
  }
  loop {
    // Atvaizdā vienu kadru; katrā kadra tikai viena atomārā lasīšana, neizveido future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` un `hio_ctrl_c` koplieto to pašu signālu aizmuguri. Kamēr nav izsaukts `watch` / `watch_shutdown`, slēdzes turēšana pati par sevi neinstalē procesa apstrādātāju un nerada globālas blakusparādības.

## Dinamiska kontrole

Katrs ieejas punkts dod virtuālajam tīklam klonējamo `CtlHandle`. Lejasplūsmas uzdevumi var pievienot un dzēst virtuālās IPv6 adreses un maršrutus, kā arī pielāgot MTU, kamēr ierīce darbojas.

Roka iesniedz komandu un gaida, kamēr kontroles kodols to piemēro: visa processa laikā bez slēdzēm, pati komanda tiek pārvietota, nevis kopēta, rindkopums tiek piešķirts tikai paplašināšanas laikā.

- Rokas, izveidots jau beigtam darbam, nekavējoties atgriež `Closed`.
- Rokas, izveidots, kamēr nav izpildītāja, kas tur kontroles pakalpojumu, gaida nākamo darbu, jo tikai tad eksistē kontroles kodols, kas apstrādā komandas.
- Kontroles pakalpojumā darba beigās aizver pašreizējo paaudzi un atver tukšu jaunu paaudzi, tāpēc sacīņā vēlāki iesniegumi saņems `Closed`, nevis bezgalīgu neuzklausīšanos.

## Lietošanas demonstrācija

### Pašizveidots virtuāls tīkls un dinamiska kontrole

Implementē `Vnet`, lai apstrādātu no kernela saņemtos IPv6 datus, un izmanto `CtlSink`, lai darbības laikā pievienotu un dzēstu adreses, maršrutus vai pielāgotu MTU:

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
    // Piekāres laikā raksta sākotnējās virtuālās IPv6 adreses.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Rezervētajā astē uz vietas pievieno iesaiņošanas atzīmi, nav jāpārvieto slodzes dati.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Pirmajā pakā vienreiz pievieno adreses, maršrutus un pielāgo MTU, tālākās partijas vairs neatkārto sistēmas izsaukumus.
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

Pilns izpildāms piemērs ir `examples/echo_mock.rs`.

### Lokāla izpilde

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

`MockTunPair` atrodas `itun::mock`, neizplatīts no crate saknes; `CtlServer`, `serve_local`, `run_pinned_with_stop` tiek tieši importēti no `itun` saknes.

### Vairāku virtuālo tīklu kopīgošana uz vienas NIC sadales

Pa noklusējumu ieslēgtais `mux` modulis izmanto `ClaimTable`, lai validētu prefiksu pārklāšanos un izsniegtu minimālus kontroles inkrementus, un `MuxRouter`, lai pēc straumu keša sadalītu uz attiecīgajiem virtuālajiem tīkliem:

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
  // Trešais parametrs ir paša ierīces MTU: pēdējā deklarētā MTU tīkla atvienošanas laikā to atjauno.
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

Pilns piemērs ir `examples/mux_demo.rs`.

## Interfeiss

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

Pašreizējais kodols vada vienu rindkopumu un vienu virtuālu tīklu. Vispirms validē, vai `Vnet::spec` var tikt pārnests ar rezervs blokiem, tad pievieno tīklu, krītojas sūšanu un saņemšanu, beigās vai kļūdā izpilda `on_detach`. Cikla kļūdu ziņo prioritāri, citādi ziņo par atvienošanas kļūdu.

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

Darbojas pēc `queue_cnt` kodolu piesaites, katram kodolam viena virtuāla tīkla. `Placement` izvēlas CPU, pa noklusējumu dod priekšroku fiziskajiem veiktspējas kodoliem. Bez apturēšanas avota var atgriezties tikai ierīces kļūdā vai izkliedes darba kodola beigās.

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

Līdzīgs `run_pinned`, bet katram kodolam dod vienu apturēšanas future; jebkura pabeigšana izplatī apturēšanu un beidzas ar `Ok(())`. Kodolu skaits, topoloģija un ģeometrija tiek pārbaudīti pirms ierīces atvēršanas.

### `CtlServer::new`

Aizlieto vienu jau atverētu sinhrono ierīces kontroles roku. Katram ierīces kodolam jābūt tikai vienam pakalpojuma instances.

### `CtlServer::handle`

Izveido `CtlHandle`, kas norāda uz pašreizējo kontroles paaudzi. Darba beigās no šīs rokas iesniegtās komandas atgriež `Closed`; pirms darba sākuma izveidots rokas gaida nākamo darbu.

### `CtlServer::ctl`

Aizliežot pakalpojuma turētā sinhrona ierīces roku, var izmantot pirms darba konfigurācijai vai pēcdarba lasīšanai.

### `CtlHandle`

Implementē `CtlSink`, `'static + Send + Sync + Clone`. `submit` iesniedz `CtlCmd` bezslēdzeņu rindā un pabeidzas, kad kontroles kodols to piemēro; adresu, maršrutu un MTU ātrās metodes nodrošina `CtlSink`.

### `stop::ctrl_c`

Gaida pirmo Ctrl+C, Unix vidē vienlaikus gaida `SIGTERM`. Izmanto kā `run_pinned_with_stop` fabriku vai `serve_local` apturēšanas future. Ja nav pieejama signāla aizmugure, pastāvīgi suspendējas.

### `open_plat`

Atver ierīci pēc mērķa platformas un atgriež `(PlatCtl, Vec<PlatQueue>)`. Linux pacel interfeisu; macOS vispirms atver rindkopumu, tad izveido kontroles plānu pēc tā vārda; Windows atver vai izveido Wintun adapteri un sesiju.

### `PlatCtl` / `PlatQueue`

Kompilācijas laikā noteiktā platformas kontroles rokas un rindkopuma tipi: Linux ir `LinuxTunCtl` / `LinuxTunQueue`, macOS ir `MacTunCtl` / `MacTunQueue`, Windows ir `WinTunCtl` / `WinTunQueue`. Abi attiecīgi implementē `TunCtl` un `TunQueue<Batch = PktBatch>`.

### `Error`

Fasādes slāņa kļūdas: `Tun(TunError)` pārsūta līguma kļūdu, `Io(std::io::Error)` pārsūta darbības laika vai ierīces operētājsistēmas kļūdu.

### `Result`

`Result<T>` ir `std::result::Result<T, Error>` pseidonīms, ko izmanto `serve_local`, `run_pinned` un `run_pinned_with_stop`.

## Neobligās īpašības

- `mux` (pa noklusējumu): izplatī `itun_mux` kā `itun::mux`, lai ar vienu NIC pārnestu vairākus virtuālos tīklus.
- `mock`: izplatī `itun_mock` kā `itun::mock`, nodrošojot privileģiju nepracīgu testu ierīci. `MockTunPair` var importēt tikai no šejienes.
- `hot`: oriģināli izplatī `elev`; `hotup` izplatī kā `itun::hot`, un `hotup::abi` izplatī kā `itun::abi`, pilnvaru paplašināšanai, sistēmas pakalpojumiem, dinamisko bibliotēku un izpildāmo failu karajai atjaunošanai.
- `full`: vienlaikus ieslēdz `mux`, `hot` un `mock`.

## Veiktspējas vērtējuma detalizācija

${ ./bench/detail.md }
