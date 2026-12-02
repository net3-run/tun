# itun

Klibu ya ngozi ya kadi ya mtandao baya wa IPv6 ya mifumo tofauti, ya msingi [hio](https://atomgit.com/net3/hio).

Inaficha tofauti za viungo vya kiini cha Linux, macOS na Windows kwa kodi ya biashara, ikitoa mzunguko wa kutuma na kupokea uliogongwa kwenye kiini, pundi ya vitufe ya kiini kimoja, udhibiti wa maeneo na njia wakati wa uendeshaji, pamoja na uwezo wa kadi ya mtandao baya moja kubeba mitandao baya nyingi.

Kuendesha utendaji wa protokoli za mtandao, milango na usafirishaji inahitaji kufuata crate hii pekee, bila kuhitaji kuchagua kifundo cha mfumo moja kwa moja.

## Kipimo cha Utendaji

${ ./bench.md }

## Muundo wa Moduli

- [itun_trait](https://crates.io/crates/itun_trait)：udhibiti wa kifaa cha IPv6, mabadiliko ya maeneo/njia ya utendaji wa wakati, mkataba wa kisasa wa `TunQueue` na `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt)：`PktPool` ya kiini kimoja yenye uanzishaji sifuri (kwa chaguo-msingi: unukuzi wa baite 128 mbele na baite 32 mwishoni), uchambuzi na kutoa kwa IPv6, checksum ya RFC 1071 na injini ya GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux)：`IFF_MULTI_QUEUE` kwa kila kiini kina mzunguko wake wa pekee, offload ya GSO/GRO ya TCP/UDP kwa `IFF_VNET_HDR`, udhibiti wa `AF_NETLINK` na `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac)：`utun` pamoja na `recvmsg_x` / `sendmsg_x` kwa usafirishaji wa kikundi wa kielekezo (vectorized) na BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win)：mzunguko wa kumbukumbu ya pamoja ya Wintun umeshikishwa na IOCP kutarajia vitufe, IP Helper inapanga `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock)：kadi ya mtandao baya ya kisasho isiyo na hiari maalum, inayoingia pande zote kwa usahihi (deterministic).
- [itun_mux](https://crates.io/crates/itun_mux)：chati ya ukaguzi wa prefix zinazogongana, mabadiliko madogo zaidi ya udhibiti na kiwelekezi cha kumbukumbu ya mtiririko cha kiini kimoja (inawezeshwa kwa chaguo-msingi la `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)：kuongeza hiari na huduma za mfumo kwa mifumo tofauti, udhibiti wa hot-upgrade ya vitabu vya ushindani na faili za utekelezaji, na kugeuza tofauti za zamani kwa usawa (inawezeshwa kwa chaguo la `hot`).

Kifundo cha mfumo kinachaguliwa kwa vitufe vya wakati wa kufunga `PlatCtl`, `PlatQueue`, `open_plat`; njia ya vitufe na njia ya udhibiti haziwi na `dyn` dispatch.

## Uhusiano na hio

Uendeshaji, viungo na usambazaji wa ishara vimeunganishwa kwa [hio](https://atomgit.com/net3/hio); uwepo wa vitufe umeunganishwa kwa [hio_buf](https://crates.io/crates/hio_buf).

Crate hii inafungua sifa za `chan` na `signal` za hio:

- `CtlHandle` hutumia kichujio cha MPMC kisichoshikamana cha `hio::chan` na kiume cha jibu la mara moja, ikisafirisha agizo la udhibiti kutoka kwenye kiini chochote kwenda kwenye kiini cha kifaa.
- `stop::ctrl_c` hutumia ufuati wa kusimamisha mara moja cha `hio::signal`, ikilinganisha kizamu moja na kifundo cha ishara cha mchakato.

Kifundo kimoja na kimoja cha mfumo hufungua sifa ya `watch`, kikitumia `hio::watch::wait_raw_fd` kutarajia descriptor ya TUN, soketi ya udhibiti au tukio la Wintun kiliipikishwa, bila kuchunguza kwa ururaji (busy-poll).

Kodi ya biashara inanufaika `itun` pekee, bila kuhitaji kuchagua au kuandaa driver ya mfumo ya hio moja kwa moja.

## Njia ya Uendeshaji

`run_pinned` hupokea `&TunCfg` na kizungusho cha "kubuni mtandao baya kwa kiasi cha index"; `serve_local` hupokea mzunguko uliofunguliwa, uso wa udhibiti, pundi ya vitufe na mtandao baya mmoja.

### `serve_local`

Gwanda la sasa linashika mzunguko mmoja peke yake; kutuma na kupokea hufanyika kwa mzunguko mmoja, likiwa sawa na usafirishaji wa kiini kimoja, vipimo, au hali ambapo mtumiaji anadhibiti gwanda lake mwenyewe.

Kichujio cha udhibiti kinadhibitiwa kwa pamoja kwenye kiini kimoja, hivyo agizo la udhibiti lililotolewa ndani au kwenye kiini tofauti linaweza kusisilisha kiini cha udhibiti, bila kufuata uchunguzi wa muda.

### `run_pinned`

Inaendesha kwa kugonga vichungu kwa `queue_cnt`. Mtandao baya wa kila kiini unafanywa na kizungusho kwa kiasi cha index; kizungusho kitakachaguliwa mara mbili: kabla ya kufungua kifaa inaandaa `Vnet::spec` tu ili kuamua kigeometri kinachoshikika, kisha inaunda mfano halisi wa uendeshaji kwenye kiini hicho. Kifungasho cha kubuni haipaswi kushika rasilimali za pekee, kwa sababu mfano wa kuchunguza utakachozungushwa mara moja.

Uhusiano wa idadi ya vizunguko na idadi ya vichungu:

- Ikitolewa vizunguko vya kifundo vikinga na vichungu, kila kiini kinashika mzunguko mmoja peke yake, kikiendesha kifaa moja kwa moja.
- Kifundo kikinatolea mzunguko mmoja tu (`utun`, Wintun), kiini cha namba 0 kinashika kifaa, na vinasekaza vitufe kwenye vichungu visingine kwa kiasi cha hash ya mtiririko.
- Idadi ya vizunguko isiyo sawa na idadi ya vichungu wala 1 (au 0, au zaidi ya mmoja lakisi sawa na vichungu) inachukuliwa kama kifundo kikitakiwi, kikiweka kosa moja kwa moja, badala ya kugawanya vizunguko vilivyobaki kwa vichungu vingi kwa makusanyo.

Ufunguo wa njia wa kusekaza ni hash ya 5-tuple ya mwelekeo mmoja; mwelekeo mbili wa muunganisho mmoja wataja kwenye vichungu tofauti, hivyo hali ya kila mtiririko lazima igawanywe kwa mwelekeo.

Kichujio cha njia ya kusekaza kikiwa kimejaa, vinatengwa kama upotevu wa vitufe vya kadi ya mtandao, bila kuzuia kiini cha udhibiti. Jibu la juu kwa kila kikundi kinashika kiasi cha `64 - 64/(vichungu+1)`, ikiachia nafasi kwa njia ya kutoa ya kiini hicho mwenyewe.

Njia ya kutoa ya direct, owner ya kusekaza na kiini cha kazi vinachunguzwa kwa pamoja na kupokea vitufe/njia ya chini: `poll_tun_tx` inakwenda muda mrefu `Pending` bado inaweza kupokea na kufunga kwenye kusimamisha; lazima iwishaweza kufutwa. Baada ya kurudi `Ok(0)`, inasubiri tukio la kupokea, kujibu au njia ya chini la kisha kabla ya kuchunguza tena.

### Uthibitisho wa Kigeometri

Kigeometri cha buffer ya kupokea kinapatikana na `TunCfg`; `Vnet::spec` inaweza kuomba chini tu. Ukichorishwa mbele, ukichorishwa mwisho au MTU kuzidi kile kilichoandaliwa, `run_pinned` huleka mtandao huo kabla ya kufungua kifaa, haipeki blokuli ndogo kuliko ile iliyoelekewa.

`serve_local` haina `TunCfg`; ukulinganishaji huo ni jukumu la mtumiaji.

### Kusimamisha na Makosa

Kiini chochote kimalizisho (kosa au stop) kinasambaza kusimamisha vichungu visingine; tabia ya direct na kusekaza ni sawa.

Baada ya kila kumalizika, kosa la kiini lenye index ndogo zaidi linarudishwa, sio linaloanza wakati; `Closed` hutumika kama kiokozi tu; ikiwa kuna kosa halisi, kosa halisi linarudishwa.

`run_pinned` mwenyewe haina thamani ya kusimamisha; chanzo cha stop hakikamiliki milele, hivyo inaimba kwa kosa tu. Ikiwa unahitaji kusimamisha kwa usafi, tumia `run_pinned_with_stop`; baada ya kumalizika, vichungu vyote hufuata `on_detach` ya kawaida na kurudi `Ok(())`.

## Kusimamisha kwa Upole

`run_pinned_with_stop` hupokea chanzo cha kusimamisha. Chanzo hicho kinachaguliwa mara moja kwa kila kiini, lakini ikiwa **future yoyote** imakamilika, runner inasambaza tukio la kusimamisha kwa vichungu visingine; ruhusa iliyohifadhiwa ya `Notify::notify_one` inatosha kufunua dirisho la "haijapigiwa", wakati `notify_waiters` unapopoteza tukio pale hakuna wataraji.

`itun::stop::ctrl_c` inakamilika mara ya kwanza ya Ctrl+C; kwenye Unix pia inafunga `SIGTERM`. Inahitaji kuwa hio runtime ndani kabla ya poll ya kwanza ili kutolea; kifundo kinachoshindwa kutolea ishara kitasababisha future kuwinda milele, kinaanzisha kifaa kuaendesha, badala ya kufikisha utaratibu wa ishara usioonekana kama kusimamisha usioonekana.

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
  // Chanzo kinachaguliwa mara moja kwa kila kiini; future yoyote inakamilika inasimamisha vichungu vyote.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Uso wa udhibiti uwepo ni kwenye kiini kinachoshika hila ya udhibiti tu. Kiini hicho kinaendelea kuchakata amri hadi `on_detach` ya vichungu visingine kumalizika; kutarajia kukatwa kwa mlangoni kuna kiwango cha sekunde 5, hivyo kila kiini kinaweza kusafisha maeneo na njia ndani ya detach. Lakini kurudi kwa kuita bado linategemea kama future za vichungu zimekamilika; ikiwa mtandao mwenyewe hutarudhi milele, haizikamiliki kwa nguvu.

`serve_local` pia hupokea future ya `stop`. Mfano kamili wa kusimamisha ndani ya kisasho unaona `examples/ctrl_c.rs`.

Ikiwa unahitaji kuchunguza ndani ya mzunguko wa kuonyesha bila kusubiri future, tumia kizamu cha `CtrlC` cha [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Kutoa Ctrl+C na Unix SIGTERM ndani ya hio runtime.
  if !sig.watch_shutdown() {
    // Gwanda la sasa halijaa hio runtime; ishara haijatolewa.
    return;
  }
  loop {
    // Onyesha fremu moja; kwa fremu kila inakaa mara moja tu ya kusoma atomiki, haiundi future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` na `hio_ctrl_c` zinashiriki kifundo moja cha ishara. Ikiwa `watch` / `watch_shutdown` hazichaguliwi, kushika kizamu mwenyewe hahifadhi mtelemetaji wa mchakato, wala huzalisha athari za kila mahali.

## Udhibiti wa Utendaji wa Wakati

Kila chanzo kinapeleka `CtlHandle` inayoweza kuundwa kwa njia nyingi kwa mtandao baya. Kazi za chini zinaweza kuongeza au kuondoa maeneo ya IPv6 baya na njia wakati kifaa kinaendesha, au kurekebisha MTU.

Hila inatoa agizo moja na inasubiri kiini cha udhibiti kila kutumika: hakuna locking yoyote, agizo linasafirishwa badala ya kuandikishwa tena, mzunguko unaundwa tu wakati wa kugeuza.

- Hila iliyoandaliwa kwa ajili ya uendeshaji uliomalizika anarudi `Closed` mara moja.
- Hila iliyoandaliwa wakati hajatakuwa na runner inayoshika huduma ya udhibiti inasubiri uendeshaji ujao, kwani ndipo kiini cha udhibiti kinawepo na kuchakata agizo.
- Huduma ya udhibiti inafunga zama ya sasa na kufungua zama mpya tupu wakati wa kuacha; hivyo, kumilikiwa chache kati ya race litapata `Closed`, sio kushindwa kujibu milele.

## Mfano wa Kutumia

### Mtandao Baya wa Maingizo na Udhibiti wa Utendaji wa Wakati

Tekeleza `Vnet` ili kuchakata vitufe vya IPv6 vya kiini, na kutumia `CtlSink` wakati wa uendeshaji kuongeza au kuondoa maeneo, njia au kurekebisha MTU:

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
    // Andaa maeneo ya IPv6 baya ya mwanzoni wakati wa kuunganisha.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Ongeza alama ya kufunga kwenye sehemu ya mwisho iliyotengenezwa hapa, bila kusafirisha data ya mzigo.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Kwenye kifungo cha kwanza, ongeza maeneo, njia na kurekebisha MTU mara moja; vikundi vinavyofuata havikosa maingizo ya mfumo tena.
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

Mfano kamili unaosonga unaona `examples/echo_mock.rs`.

### Uendeshaji wa Ndani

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

`MockTunPair` inapatikana kwenye `itun::mock`, haiwepo kwenye mzizi wa crate; `CtlServer`, `serve_local`, `run_pinned_with_stop` huingizwa moja kwa moja kutoka kwenye mzizi wa `itun`.

### Ushawishi wa Mitandao Baya Nyingi Kwa Kadi ya Mtandao Moja

Moduli ya `mux` inayowezeshwa kwa chaguo-msingi inatumia `ClaimTable` kukagua prefix zinazogongana na kutoa mabadiliko madogo zaidi ya udhibiti, ikishikwa na `MuxRouter` kwa kumbukumbu ya mtiririko ikigawanywa kwa mitandao baya inayolingana:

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
  // Thamani ya tatu ni MTU ya kifaa mwenyewe: mtandao wa mwisho unaouja MTU anatumia hii kurejesha.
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

Mfano kamili unaona `examples/mux_demo.rs`.

## Viungo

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

Kwenye kiini cha sasa, endesha mzunguko mmoja na mtandao baya mmoja. Kwanza kagua kama `Vnet::spec` inaweza kubebwa na blokuli ya pundi, kishaunganisha mtandao, usafirishaji na kupokea kwa mzunguko, baada ya kusimamisha au kosa tekeleza `on_detach`. Kosa la mzunguko linasemwa kwanza; vinginevyo kosa la kutoroshwa linasemwa.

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

Inaendesha kwa kugonga vichungu kwa `queue_cnt`, mtandao baya mmoja kwa kila kiini. `Placement` inachagua CPU, kwa chaguo-msingi kichungu cha uwezo cha fiziki kinautiwa kwanza. Bila chanzo cha kusimamisha, inarudi tu wakati wa kosa la kifaa au kumalizika kwa kiini cha kazi ya kusekaza.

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

Inafanana na `run_pinned`, lakini kila kiini kupata future ya kusimamisha; yeyote inakamilika inasambaza kusimamisha na kuisha na `Ok(())`. Idadi ya vichungu, topolojia na kigeometri vinakaguliwa kabla ya kufungua kifaa.

### `CtlServer::new`

Inachiriza hila ya udhibiti ya kifaa ya sync iliyofunguliwa. Kiini kimoja cha kifaa kinaruhusiwa kushika mfano mmoja wa huduma.

### `CtlServer::handle`

Inaunda `CtlHandle` inayoangalia zama sasa ya udhibiti. Baada ya kumalizika kwa uendeshaji, hila hii inatoa agizo inarudi `Closed`; hila iliyoandaliwa kabla ya uendeshaji inasubiri uendeshaji ujao.

### `CtlServer::ctl`

Inaemba hila ya kifaa ya sync iliyooshikwa na huduma, inayotumika kwa kuandaa kabla ya uendeshaji au kusoma tena baada ya uendeshaji.

### `CtlHandle`

Inatekeleza `CtlSink`, `'static + Send + Sync + Clone`. `submit` inaweka `CtlCmd` kwenye mzunguko usio na locking na inakamilika baada ya kutumika kwenye kiini cha udhibiti; njia za haraka za maeneo, njia na MTU zinatoa na `CtlSink`.

### `stop::ctrl_c`

Inasubiri Ctrl+C ya kwanza; kwenye Unix pia inasubiri `SIGTERM`. Inatumika kama chanzo cha kusimamisha cha `run_pinned_with_stop` au future ya stop ya `serve_local`. Bila kifundo cha ishara kinachopatikana, inawinda milele.

### `open_plat`

Inafungua kifaa kwa mfumo lengo na inarudi `(PlatCtl, Vec<PlatQueue>)`. Linux inajenga kitufe; macOS hufungua mzunguko kwanza kisha kuunda uso wa udhibiti kwa jina lake; Windows hufungua au kuboresha adapter ya Wintun na session.

### `PlatCtl` / `PlatQueue`

Aina za hila za udhibiti na vizunguko za mfumo zilizochaguliwa wakati wa kufunga: Linux ina `LinuxTunCtl` / `LinuxTunQueue`, macOS ina `MacTunCtl` / `MacTunQueue`, Windows ina `WinTunCtl` / `WinTunQueue`. Zote mbili zinatekeleza `TunCtl` na `TunQueue<Batch = PktBatch>` mtawalia.

### `Error`

Kosa la ngozi: `Tun(TunError)` linasambaza kushindwa kwa mkataba, `Io(std::io::Error)` linasambaza kosa la OS ya runtime au kifaa.

### `Result`

`Result<T>` ni jina lingine la `std::result::Result<T, Error>`; `serve_local`, `run_pinned` na `run_pinned_with_stop` zinatuma.

## Sifa za Chaguo

- `mux` (chaguo-msingi): inarudi-kusambaza `itun_mux` kama `itun::mux`, ikitumia kadi ya mtandao moja kubeba mitandao baya nyingi.
- `mock`: inarudi-kusambaza `itun_mock` kama `itun::mock`, ikitoa kifaa cha kipimo kisicho na hiari maalum. `MockTunPair` inaweza kuangaliziwa hapa tu.
- `hot`: inarudi-kusambaza `elev` kama inavyo; inarudi-kusambaza `hotup` kama `itun::hot` na `hotup::abi` kama `itun::abi`, kwa ajili ya kuongeza hiari, huduma za mfumo, vitabu vya ushindani na hot-upgrade ya faili za utekelezaji.
- `full`: inawezesha `mux`, `hot` na `mock` pamoja.

## Maelezo ya Kipimo cha Utendaji

${ ./bench/detail.md }
