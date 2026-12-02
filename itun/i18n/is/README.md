# itun

Fasaðabók fyrir IPv6 sýndar netfyrirbúning yfir fleiri kerfi, byggt á [hio](https://atomgit.com/net3/hio).

Hylur kjarnaskilræðismismunum í Linux, macOS og Windows frá viðskiptakóða; veitir sendifer/móttökufestur við kjarna, einn-kjarna pakkaauðlind, rafréna stjórn á vistunum og leiðum, og getu til að bera mörg sýndarnet í einum sýndar netfyrirbúningi.

Við þróun net-, göng- og sendiþýðinga þarf aðeins að ráðast eftir þessari crate, án þess að velja kjarna bakenda beint.

## Frammistöumæling

${ ./bench.md }

## Einingauppbygging

- [itun_trait](https://crates.io/crates/itun_trait): Stjórn á IPv6 tækjum, rafrénnar vistunar- og leiðabreytingar, ósamstillt samningar `TunQueue` og `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): Núllhreinsað einn-kjarna `PktPool` (sjálfgefin 128-byggja höfuðvæðir og 32-byggja álfærð), IPv6 skurður og sía, RFC 1071 útskýringssumma og GRO/GSO hreinslunarbú.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` einn-kjarna birgðir, `IFF_VNET_HDR` TCP/UDP GSO/GRO hleðsluflutningur, `AF_NETLINK` stjórn og `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` í samvinnu við `recvmsg_x` / `sendmsg_x` í mörgum pökkum og BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun deilt minnispoka-gaumur sem tengist IOCP biðpökkum, IP Helper stilling `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): Aðraðlað tvíátta sýndar netfyrirbúning án sérstakra réttinda.
- [itun_mux](https://crates.io/crates/itun_mux): Forseta endurtekningartöfla, lágmarks stjórnaukningar og einn-kjarna straumsafnastöfla (sjálfgefin með `mux` eiginleika).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Yfir fleiri kerfi réttinda-hækkanir og kerfisþjónusta, hýtuppfærsla á rúmfræðilegum og keyrslufílum og ósamstillt endurheimt eldri útgáfa (virkt með `hot` eiginleika).

Kjarna bakendur eru valdir með compile-time öfum `PlatCtl`, `PlatQueue`, `open_plat`; engin `dyn` dreifing á pakka- né stjórnleiðum.

## Samband við hio

Rafréni, tengingar og merkingarhagnýting eru nú sameinuð í [hio](https://atomgit.com/net3/hio); pakkaauðlindsameining í [hio_buf](https://crates.io/crates/hio_buf).

Þessi crate virkjar `chan` og `signal` eiginleika hio:

- `CtlHandle` notar låsla MPMC tengingu `hio::chan` og einu-tíma svara-einingu til að senda stjórnboð frá hvaða kjarna sem er á tækjarkjarna.
- `stop::ctrl_c` notar einu-tíma stopp-vörpun `hio::signal` og delar sama gáða við ferlarmerkingarbakenda.

Kjarna bakendur virkja `watch` eiginleika og nota `hio::watch::wait_raw_fd` til að bíða eftir TUN lýsirorði, stjórnþriggja eða Wintun atburði, án þess að spuna.

Viðskiptakóði ráðast aðeins eftir `itun`, án þess að velja eða stilla kjarna bakenda hio beint.

## Keyrsluaðferðir

`run_pinned` tekur til þess `&TunCfg` og lokaútfærslu sem „býr sýndarnet eftir vísunum"; `serve_local` tekir opna birgð, stjórnborð, pakkaauðlind og einn sýndarnet.

### `serve_local`

Núverandi þráður einmanngir einna birgð; sending og móttaka ganga skiptum á sama ferli, hentugt fyrir einn-kjarna framleiðslu, prófanir eða þar sem kallaði stjórna þráðum sjálfur.

Stjórn tengingin keyrir samhverf á sama kjarna, þannig að stjórnboð frá staðbundnum eða yfir-kjarna skilum vaki stjórnkjarnann án þess að reiða sig á tímabundna spuna.

### `run_pinned`

Keyrt fest við kjarna eftir `queue_cnt`. Sýndarnet í hverjum kjarna er búið með lokaútfærslu eftir vísunum; lokaútfærslan er kölluð tvisvar: áður en tækið er opið er `Vnet::spec` vistað til að hafna of stórum stærðfræðideilingum, síðan er virkur atburður búið á kjarnanum. Framkvömla getur ekki tekið einræðislegar auðlindir, þar rannleitni atburður er ógnaður strax.

Samband birgðafjölda við fjölda kjarna:

- Þegar bakendi skilar birgðafjölda sem samsvarar fjölda kjarna, fær hver kjarni eigin birgð og eyðir tækjunum beint.
- Þegar bakendi sýnir aðeina birgð (`utun`, Wintun), heldur kjarni 0 tækjunum og dreifar pökkum á aðra kjarna með straum-hasíu.
- Birgðafjöldi sem er hvorki kjarnafjöldi né 1 (0, eða fleiri en ein en ekki kjarnafjöldi) er litið sem að bakendi styður ekki; villuskilaboð ber strax, án þess að skera eftirstandandi birgðir á mörga kjarna.

Dreifingu lykill er einu-átta fimm-liða hasía; tveir beinir sömu tengingar lendir á ólíkum kjörnum, þannig að straumsafnastöfla þarf að skilgreina beinir að skilgreindum.

Þegar dreifingu tengingin er full er pakkur höfnað eins og í netfyrirbúningi, án þess að halda stjórnkjarna. Upp-svarar hleðslu mæli um `64 - 64/(kjarnafjöldi+1)` til að geyma pláss fyrir eigin út-sendingu kjarnans.

Beint-tengd, dreifingu eigandi og vinnukjarnar út-sendingur hreyfa saman við móttöku/niðursendingu: `poll_tun_tx` sem er lengi `Pending` getur samt móttekið pakkann og svarað stopp; það verður að vera hægt að hæfa. Eftir `Ok(0)`, bíð eftir næstu móttöku, svar- eða niðursendingu atburði áður en aftur er spunað.

### Stærðfræðideiling sýni

Stærðfræðideiling móttökubókar er ráðin af `TunCfg`; `Vnet::spec` getur aðeins beðið um minna. Þegar höfuðvæðir, álfærð eða MTU eru yfir stillt gildi, hafnar `run_pinned` sýndarnetinu áður en tækið er opið og gefur ekki til minni blokk en lofað.

`serve_local` fær ekki `TunCfg`; þessi samanburður er ábyrgð kallaðans.

### Stopp og villur

Þegar einn kjarni klárr (villa eða stopp) er stopp send um aðra kjarna; beint-tengd og dreifingu hegðun er söm.

Eftir að allir eru klárir er villa frá lágmarks vísun villukjarna skilin, ekki fyrsta í tíma; `Closed` er aðeins fríþjónusta, ef raunvillur eru til er raunvillan skilin.

`run_pinned` hefur sjálft engin stopp-parameter; stopp-heimild klárr aldrei, þannig að það getur aðeins endað með villu. Til hreins stopps er notað `run_pinned_with_stop`; eftir enda fara allir kjarnar í venjulega `on_detach` og skila `Ok(())`.

## Vinsamlegt stopp

`run_pinned_with_stop` tekur stopp-verksmiðju. Verksmiðjan er kölluð einu sinni fyrir hvern kjarna, en þegar **hver** future klárr sendir runner stopp-átburð á aðra kjarna; geymsla `Notify::notify_one` nægir að þekja „ekki enn pollað" gátt, en `notify_waiters` tapar atburðum án bíðenda.

`itun::stop::ctrl_c` klárr við fyrsta Ctrl+C, á Unix svara einnig `SIGTERM`. Það verður að vera pollað í fyrsta skipti innan hio rafréni; bakendi sem getur ekki virkt merkingar lætur future biða endalaus, heldur tækið í gangi í stað þess að skilja slappvillulega stopp.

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
  // Verksmiðja kölluð einu sinni fyrir hvern kjarna; hver future klárr stóppar alla kjarna.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Stjórnborðið er aðeins á kjarna sem heldur stjórnhandföri. Þessi kjarni framflytur boð þar til aðra kjarna `on_detach` klárr; bíð eftir port-locunni er 5 sekúndna hámark, þannig að allir kjarnar geta hreinsað vistunir og leiðir í detach. En skilað kalli fer eftir hvort kjarna future klárr; ef netið sjálfur skilar aldrei er ekki haft til þess að hæfa.

`serve_local` tekur líka `stop` future. Fullstæð staðbundin sýndar stopp dæmi í `examples/ctrl_c.rs`.

Þegar nauðsynlegt er að spuna í málringi án þess að bíða eftir future, notar [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) `CtrlC` gáð:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Virkjar Ctrl+C og Unix SIGTERM innan hio rafréni.
  if !sig.watch_shutdown() {
    // Núverandi þráður er ekki innan hio rafréni; merkingar óvirkjar.
    return;
  }
  loop {
    // Málar einn ramma; ein atóma lesing hver ramma, engin future búin.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` og `hio_ctrl_c` deila sömu merkingarbakenda. Svo lengi sem `watch` / `watch_shutdown` er ekki kallað, heldur gáð sjálft ekki kerfismerkingarhöndlun og skapar ekki heildarráðverkun.

## Rafréna stjórn

Hver innangangur gefur hagnanlegan `CtlHandle` til sýndarnets. Niðurströmmunar geta bætt við eða eytt sýndum IPv6 vistunum og leiðum meðan tækið er í gangi, eða stillt MTU.

Handfarið skilar boð og bíð eftir stjórnkjarna beitingu: allur ferill án lása, boðið sjálft er fært ekki kopíu, birgðir eru aðeins útbýddar við stækkun.

- Handfarið sem búið fyrir lokið keyrslu skilar `Closed` strax.
- Handfarið sem búið áður en runner heldur stjórnþjónustu bíður eftir næstu keyrslu, því það er þá sem stjórnkjarni er til og framflytur boð.
- Stjórnþjónusta lokar núverandi kynslóð og opnar tóma nýja kynslóð við enda keyrslu, þannig að seint skilaboð í keppni fá `Closed` í stað endalausrar bíðandi.

## Notkunarsýni

### Sérsniðin sýndarnet og rafréna stjórn

Gera `Vnet` til að framflyta IPv6 pakkana frá kjarna og með `CtlSink` bæta við eða eyða vistunum, leiðum eða stilla MTU í rafrénu:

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
    // Skrá upphafs sýndar IPv6 vistun við tengingu.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Bæta við pakkamerki í álfærð á staðnum, án þess að flytja áhugaverðar gögn.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Við fyrsta pakkann bæta vistunum, leiðum og stilla MTU einu sinni; eftirfylgjandi hópar endurtaka ekki kerfisboð.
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

Fullstæð keyrslufær dæmi í `examples/echo_mock.rs`.

### Staðbundin keyrsla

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

`MockTunPair` er í `itun::mock`, ekki endurútskrifuð í crate rót; `CtlServer`, `serve_local`, `run_pinned_with_stop` eru beint innritaðir frá `itun` rót.

### Mörg sýndarnet deila einni netfyrirbúningi

Sjálfgefin `mux` eining notar `ClaimTable` til að staðfesta forseta endurtekningar og skila lágmarks stjórnaukningum, dreifar straum-safnaðum á viðeigandi sýndarnet með `MuxRouter`:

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
  // Þriðji talsliðinn er MTU tækisins sjálfs; síðasta net sem tilkynnti MTU notar það til endurheimta.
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

Fullstæð dæmi í `examples/mux_demo.rs`.

## Skilríki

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

Keyrir einna birgð og eitt sýndarnet á núverandi kjarna. Staðfestir fyrst að `Vnet::spec` rými í pakka-blokk, tengir síðan sýndarnet, keyrir sending/móttöku skiptum, og framkvæmir `on_detach` eftir stopp eða villu. Villu í ferlinu er skilt fyrst, annars er fráhleðslu-villa skilin.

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

Keyrir fest við kjarna eftir `queue_cnt`, einn sýndarnet í hverjum kjarna. `Placement` velur CPU, sjálfgefið í forgangi raunræknirafkunnir. Án stopp-heimildar skilist aðeins við tækjavillu eða lokið dreifingu vinnukjarna.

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

Sama og `run_pinned` en hver kjarni fær stopp future; þegar einn klárr er stopp send um og klárr með `Ok(())`. Kjarnafjöldi, hnitfræði og stærðfræðideiling eru skoðuð áður en tækið er opið.

### `CtlServer::new`

Vafar opna samstillta tækjastjórn handfari. Hver tækjarkjarni ættir að hafa aðeina þjónustuatburð.

### `CtlServer::handle`

Býr `CtlHandle` sem vísa á núverandi stjórnkynslóð. Eftir keyrslu skila boðum frá handförið `Closed`; boð sem skilin áður en keyrsla bíð eftir næstu keyrslu.

### `CtlServer::ctl`

Lánar samstillt tækjahandfari sem þjónustan heldur, hægt að nota til stillingar áður en keyrslu eða lest eftir.

### `CtlHandle`

Gera `CtlSink`, `'static + Send + Sync + Clone`. `submit` sendir `CtlCmd` í lása-loka birgð og klárr eftir stjórnkjarna beitingu; vistun-, leið- og MTU flýtiaðgerðir eru veittar af `CtlSink`.

### `stop::ctrl_c`

Bíð eftir fyrsta Ctrl+C, á Unix einnig `SIGTERM`. Notað sem verksmiðja í `run_pinned_with_stop` eða stopp future í `serve_local`. Án tiltækjar merkingarbakenda biðir endalaus.

### `open_plat`

Opnar tæki í markkjarna og skilar `(PlatCtl, Vec<PlatQueue>)`. Linux hleður upp tengingu; macOS opnar birgðir fyrst og bínur stjórnborðið af nafninu; Windows opnar eða býr Wintun stillingu og seðla.

### `PlatCtl` / `PlatQueue`

Compile-time valið tækjastjórn handfari og birgða tegund: Linux er `LinuxTunCtl` / `LinuxTunQueue`, macOS er `MacTunCtl` / `MacTunQueue`, Windows er `WinTunCtl` / `WinTunQueue`. Hver þeirra gerir `TunCtl` og `TunQueue<Batch = PktBatch>`.

### `Error`

Fasaðalag villur: `Tun(TunError)` framflytur samningsvilla, `Io(std::io::Error)` framflytur rafréni- eða tækjakerfisvilla.

### `Result`

`Result<T>` er nafn-öfugildi `std::result::Result<T, Error>`; `serve_local`, `run_pinned` og `run_pinned_with_stop` nota það.

## Valfrálar eiginleikar

- `mux` (sjálfgefið): Endurútskir `itun_mux` sem `itun::mux`, ber mörg sýndarnet í einni netfyrirbúningi.
- `mock`: Endurútskir `itun_mock` sem `itun::mock`, veitir sýndar netfyrirbúning án sérstakra réttinda. `MockTunPair` er aðeins innritað hingað frá.
- `hot`: Endurútskir `elev` án breytinga; endurútskir `hotup` sem `itun::hot` og `hotup::abi` sem `itun::abi`, notað til réttinda-hækkunar, kerfisþjónustunnar, hýtuppfærslu á rúmfræðilegum og keyrslufílum.
- `full`: Virkjar `mux`, `hot` og `mock` samtímis.

## Frammistöumæling í smáatriðum

${ ./bench/detail.md }
