# itun

Կրոս-հարթակային IPv6 չուտուցական ցանցային քարտի facade գրադարան, հիմնված [hio](https://atomgit.com/net3/hio)-ի վրա։

Արգելափակում է Linux, macOS և Windows-ի ցանցային միջուկի սպասարկունական միջերեսների տարբերությունները ծառայությունների կոդից և ապահովում է կորին զուգորդված ընդունման/մղման ցիկլ, մեկ կորի փաթեթների ավազան, իրացման ժամանակ հասցեների և ռեժիմների կառավարում, ինչպես նաև մեկ չուտուցական ցանցային քարտով մի քանի չուտուցական ցանցեր սպասարկելու ուժունք։

Ծածկում է ցանցային, թունելային և փոխադրման արվեստի իրականացումները՝ պահանջելով միայն այս crate-ի կախվածությունը, առանց ուղղակիորեն հարթակային backend ընտրելու։

## Կատարողականի գնահատական

${ ./bench.md }

## Մոդուլների կառուցվածք

- [itun_trait](https://crates.io/crates/itun_trait)՝ IPv6 սարքի կառավարում, դինամիկ հասցե/ռեժիմ փոփոխություններ, `TunQueue` և `Vnet` ասիներոն խոստումներ։
- [itun_pkt](https://crates.io/crates/itun_pkt)՝ գոյունումից զրոյեման մեկ կորի `PktPool` (կայուն 128 բայթ հատիկի պահուստ և 32 բայթ հետիոտքի պահուստ), IPv6 լուծման/զտման, RFC 1071 վերապնդված գումարի և GRO/GSO շարժիչի միջոցառումներ։
- [itun_linux](https://crates.io/crates/itun_linux)՝ `IFF_MULTI_QUEUE` ամեն կորի առանձին հաջորդականություն, `IFF_VNET_HDR` TCP/UDP GSO/GRO փոխանցում, `AF_NETLINK` կառավարում և `IFA_F_NODAD`։
- [itun_mac](https://crates.io/crates/itun_mac)՝ `utun`-ի հետ `recvmsg_x` / `sendmsg_x` ծավալային վեկտորային ընդունում/մղում և BSD `ioctl` / `PF_ROUTE`։
- [itun_win](https://crates.io/crates/itun_win)՝ Wintun բաշխված հիշողության օղակի միացում IOCP-ի փաթեթների սպասման համար, IP Helper-ը կարգավորում է `DadTransmits = 0`։
- [itun_mock](https://crates.io/crates/itun_mock)՝ առանց իրավունքների դետերմինիստիկ երկուս ուղղության սիմուլյացիոն ցանցային քարտ։
- [itun_mux](https://crates.io/crates/itun_mux)՝ նախածանցի վերապատվածության ստուգման աղյուսակ, նվազագույն կառավարման ավելացումներ և մեկ կորի հոսքային բուֆերային բաշխիչ (կայուն կերպով `mux` հատկանիշի հետ միացված)։
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup)՝ կրոս-հարթակային իրավունքների բարձրացում և համակարգային ծառայություններ, ֆունկցիոնալ գրադարանների և կատարվող ֆայլերի տաք բարձրացման հսկում և հին տարբերությունների ասիներոն վերադարձ (միացված `hot` հատկանիշով)։

Հարթակային backend-ը ընտրվում է հավաքման փուլի alias-ներով՝ `PlatCtl`, `PlatQueue`, `open_plat`։ Փաթեթների ու կառավարման ուղիներում `dyn` դիսպաչինգ չկա։

## Կապը hio-ի հետ

Իրացման ժամանակ, անցումներ և սեգնալների մշակումը ընդհանրացվել են [hio](https://atomgit.com/net3/hio)-ի մեջ, փաթեթների բլոկների բաշխումը՝ [hio_buf](https://crates.io/crates/hio_buf)-ում։

Այս crate-ը բացում է hio-ի `chan` և `signal` հատկանիշները։

- `CtlHandle`-ը օգտագործում է `hio::chan`-ի արագացված MPMC անցումն և մեկ-անգամյա պատասխանի միավորը՝ կառավարման հրամանները ուղարկելու համար ցանկացած կորից դեպի սարքի կոր։
- `stop::ctrl_c`-ը օգտագործում է `hio::signal`-ի մեկ-անգամյա կանգի դիտարկումը՝ բաշխելով նույն արգելակը պրոցեսի սեգնալների backend-ի հետ։

Հարթակային backend-ը բացում է `watch` հատկանիշը՝ օգտագործելով `hio::watch::wait_raw_fd`-ը TUN դեսկրիպտորի, կառավարման socket-ի կամ Wintun իրադարձության պատրաստության սպասման համար, առանց դատարկ փաթույժի։

Կոնկրետ ծառայության կոդը կախված է միայն `itun`-ից, առանց ուղղակիորեն hio-ի հարթակային driver-ը ընտրելու կամ կարգավորելու։

## Գործարկման եղանակ

`run_pinned`-ը ստանում է `&TunCfg` և «ինդեքսով չուտուցական ցանց ստեղծելու» բաշարված իմաստալից։ `serve_local`-ը ստանում է արդեն բացված հաջորդականություն, կառավարման մակարդակ, փաթեթների ավազան և մեկ չուտուցական ցանց։

### `serve_local`

Ներկայիս թելը մեկ հաջորդականությունն իրավունքով սեփականավորում է, ընդունումն ու մղումը մեկ ցիկլում միասնականացվում են, հարմար է մեկ կորի փոխանցման, փորձարկման կամ կանչող կողմի թելերի ինքնուրույն կառավարման սցենարների համար։

Կառավարման անցումը համաձայնեցված կերպով խրափում է նույն կորում, ուստի ինչպես տեղական, այնպես էլ միջկորային հրամաններ կարող են արթնցնել կառավարման կորը, առանց ժամանակահատվածների պարբերական փաթույժի։

### `run_pinned`

Գործարկվում է `queue_cnt`-ով կորերին զուգորդված։ Ամեն կորի չուտուցական ցանցը ստեղծվում է բաշարված իմաստալիցից՝ ինդեքսով։ Բաշարված իմաստալիցը կանչվում է երկու անգամ։ Սարքը բացելուց առաջ կարդացվում է միայն `Vnet::spec`-ը՝ փաթեթը տեղավորող երկրաչափությունը մերժելու համար, իսկ հետո նույն կորում ստեղծվում է իրական գործարկվող օրինակը։ Կոնստրուկտորը չի կարող զբաղեցնել բացառական ռեսուրսներ, քանի որ հետազոտական օրինակը անմիջապես ջնջվում է։

Հաջորդականությունների քանակի և կորերի քանակի համապատասխանությունը։

- Երբ backend-ը վերադարձրած հաջորդականությունների քանակը հավասար է կորերի քանակին, ամեն կորը մեկ հաջորդականությունն իրավունքով սեփականավորում է և ուղղակիորեն խրափում է սարքը։
- Երբ backend-ը բացում է միայն մեկ հաջորդականություն (`utun`, Wintun), 0 համար կորը սեփականավորում է սարքը և հոսքի հաշվիչով փաթեթները բաշխում է մնացած կորերին։
- Երբ հաջորդականությունների քանակը նեղ հավասար է կորերի քանակին կամ 1-ին (0 է կամ ավելի է, բայց նեղ հավասար կորերին), դա համարվում է backend-ի անարժեք, և հիմնական խնդիր է, իսկ մնացած հաջորդականությունները չեն բաշխվում մի քանի կորերի միջև։

Բաշխման ուղղության բանալին մեկ ուղղության հինգ տարրի հաշվիչն է։ Կապի երկու ուղղությունները ընկնում են տարբեր կորեր, ուստի ամեն հոսքի վիճակը պետք է բաժանված լինի ուղղությամբ։

Բաշխման ուղու անցումը լից լինելիս սարքի փաթեթների թողարկում է, առանց կառավարման կորի խնդրելու։ Ուղղության պատասխանները ամեն ծավալի ամենաբարձր շառավիղը կազմում է մոտ `64 - 64/(կորեր+1)`, իրավունք թողնելով ներկայիս կորի մեկնարկի համար։

Ուղղակի, բաշխման owner և աշխատանքային կորերի մեկնարկները ամբողջացվում են փաթեթի ընդունում/լայն անցման համաձայնեցված փաթույժի հետ։ `poll_tun_tx` երկար ժամանակ `Pending` լինելիս էլ կարող է փաթեթ ընդունել և կանգի վրա շարժվել։ Այն պետք է արգելվի։ `Ok(0)` վերադարձից հետո նորից փաթույժ իրականացվում է միայն հաջորդ փաթեթի ընդունում, պատասխանի փաթեթ կամ լայն անցման իրադարձությանց։

### Երկրաչափության ստուգում

Փաթեթների բուֆերի երկրաչափությունը որոշվում է `TunCfg`-ով, `Vnet::spec`-ը կարող է պահանջել միայն ավելի քիչ։ Երբ հատիկի պահուստը, հետիոտքի պահուստը կամ MTU-ն գերազանցում է կարգավորված արժեքը, `run_pinned`-ը մերժում է ցանցը սարքը բացելուց առաջ և անհրաժեշտից ավելի նեղ բլոկ չի հանձնում։

`serve_local`-ը չի ստանում `TunCfg`, այս համեմատությունը կանչող կողմի պատասխանատվությունն է։

### Կանգը և խնդիրները

Ամեն կորի ավարտը (խնդիր կամ stop) հաղորդում է մնացած կորերի կանգը, ուղղակի և բաշխման վարքագծով նույնական։

Որոշ ավարտից հետո վերադարձվում է ինդեքսը ամենափոքր ձախողված կորի խնդիրը, ոչ ժամանակագծական նախորդը։ `Closed` ծայրաստիճան է, իրական խնդրի առկայության դեպքում վերադարձվում է իրական խնդիրը։

`run_pinned`-ը ինքնուրույն կանգի արգումենտ չունի, stop աղբյուրը երբեք չի ավարտվում, ուստի կարող է ավարտվել միայն խնդրով. Հարմար կանգի համար օգտագործվում է `run_pinned_with_stop`, ավարտից հետո ամեն կորը անցնում է նորմալ `on_detach` և վերադարձնում `Ok(())`.

## Կարգավորված կանգ

`run_pinned_with_stop`-ը ստանում է կանգի ֆաբրիկան։ Ֆաբրիկան ամեն կորի համար կանչվում է մեկ անգամ, բայց **մեկ** future-ի ավարտի դեպքում runner-ը հաղորդում է կանգի իրադարձությունը մնացած կորերին։ `Notify::notify_one`-ի պահուստի արտոնագիրը բավական է «եվոք poll չստացված» հատվածի համար, իսկ `notify_waiters`-ը սպասողներ չլինելիս իրադարձությունը կորցնում է։

`itun::stop::ctrl_c`-ը ավարտվում է առաջին Ctrl+C-ի ժամանակ, Unix-ում միաժամանակ պատասխանում է `SIGTERM`-ին։ Այն պետք է արժեքավորվի hio runtime-ում առաջին poll-ից հետո։ Ահազանգի արժեքավորումից զրկված backend-ը future-ը հմենատեղ դափեցնում է, սարքը շարունակում է գործել, իսկ ոչ ահազանգային հասանելիությունը թաքուն կանգ չի դարձնում։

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
  // Բաշարված իմաստալիցը ամեն կորի համար կանչվում է մեկ անգամ։ Մեկ future-ի ավարտը կանգնեցնում է բոլոր կորերը։
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Կառավարման մակարդակը գոյություն ունի միայն կառավարման մեխիչ պահող կորում։ Այս կորը հրամանները մշակում է մինչև մնացած կորերի `on_detach`-ի ավարտը։ Պորտի փակման սպասումը սահմանափակված է 5 վայրկյանով, ուստի ամեն կոր կարող է detach-ում մաքրել հասցեներն ու ռեժիմները։ Կանչի վերադարձը կախված է ամեն կորի future-ի ավարտից, ցանցը ուժով չի չեղարկվում, եթե ինքնուրույն չի վերադարձում։

`serve_local`-ը նույնպես ընդունում է `stop` future. Կատարյալ տեղական սիմուլյացիոն կանգի օրինակը՝ `examples/ctrl_c.rs`.

Երբ անհրաժեշտ է ցուցման ցիկլում փաթույժ առանց future սպասելու, օգտագործում ենք [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c)-ի `CtrlC` արգելակը։

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio runtime-ում արժեքավորվում է Ctrl+C-ը և Unix SIGTERM-ը.
  if !sig.watch_shutdown() {
    // Ներկայիս թելը hio runtime-ի մեջ չէ, ահազանգը չի արժեքավորվել.
    return;
  }
  loop {
    // Ցուցվում է մեկ կադր. Յուրաքանչյուր կադրում մեկ ատոմային կարդալ, առանց future ստեղծելու.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c`-ը և `hio_ctrl_c`-ը բաշխում են նույն ահազանգային backend-ը. Եթե չի կանչվում `watch` / `watch_shutdown`, արգելակի սեփականությունը չի տեղադրում պրոցեսի մշակիչ, և չի առաջացնում գլոբալ կողմնակի էֆեկտներ.

## Դինամիկ կառավարում

Ամեն մուտքը հանձնում է քլոնավորվող `CtlHandle` չուտուցական ցանցին. Ավազանային ֆունկցիաները կարող են սարքի գործելիս ավելացնել կամ հանել չուտուցական IPv6 հասցեներ և ռեժիմներ, կամ ճշտել MTU-ն.

Մեխիչը ստորագրում է մեկ հրաման և սպասում, թե կառավարման կորը կիրառի՝ ամբողջական արագացված, հրամանը տեղափոխվում է, ոչ թե քոփիավորվում, հաջորդականությունը բաշխվում է միայն ընդլայնման ժամանակ.

- Ավարտված գործարկման համար ստեղծված մեխիչը անմիջապես վերադարձնում է `Closed`.
- Առանց runner-ի կառավարման ծառայություն պահողի ստեղծված մեխիչը սպասում է հաջորդ գործարկման, քանի որ հենց այն ժամանակ է, երբ կառավարման կորը գոյություն ունի և հրամանները մշակում է.
- Կառավարման ծառայությունը գործարկման ավարտին փակում է ընթացիկ սերունդը և բացում դատարկ նոր սերունդ, ուստի race-ում ուշ ժամանակավորված ստորագրությունները ևս `Closed` են ստանում, ոչ հմենատեղ պատասխան.

## Օգտագործման ցույց

### Ինքնահարուցված չուտուցական ցանց և դինամիկ կառավարում

`Vnet`-ի իրականացումը մշակում է միջուկից եկող IPv6 փաթեթները և `CtlSink`-ի միջոցով իրացման ժամանակ ավելացնում, հանում հասցեներ, ռեժիմներ կամ ճշտում MTU-ն:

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
    // Միացնելիս գրվում է սկզբնական չուտուցական IPv6 հասցեն.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Պահուստված հետիոտքում տեղում ավելացվում է փաթեթի նշան, առանց բովանդակային տվյալների տեղափոխելու.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Առաջին փաթեթի ժամանակ մեկ անգամ ավելացվում են հասցեն, ռեժիմը, ճշտվում է MTU-ն, հաջորդ ծավալներում համակարգային կանչները չեն կրկնվում.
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

Կատարյալ աշխատանքային օրինակը՝ `examples/echo_mock.rs`.

### Թվիսական գործարկում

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

`MockTunPair`-ը գտնվում է `itun::mock`-ում, crate-ի արմատից չի վերափոխակենսաբանվում; `CtlServer`, `serve_local`, `run_pinned_with_stop`-ը ուղղակիորեն ներմուծվում են `itun` արմատից.

### Շատ չուտուցական ցանցերի մեկ ցանցային քարտով բաշխում

Կայուն ընդարձակված `mux` մոդուլը `ClaimTable`-ի միջոցով ստուգում է նախածանցի վերապատվածությունը և տրվում է նվազագույն կառավարման ավելացումներ, `MuxRouter`-ի միջոցով հոսքային բուֆերից բաշխում է համապատասխան չուտուցական ցանցերին:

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
  // Երրորդ արգումենտը սարքի իսկական MTU-ն է: Վերջին MTU հայտարարող ցանցի հեռացման ժամանակ արժեքը վերականգնվում է.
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

Կատարյալ օրինակը՝ `examples/mux_demo.rs`.

## Սպասարկունական միջերես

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

Ներկայիս կորում խրափում է մեկ հաջորդականություն և մեկ չուտուցական ցանց. Նախ ստուգվում է, որ `Vnet::spec`-ը բարձրվում է ավազանի բլոկի վրա, հետո միանում է ցանցը, ընդունում/մղումը միասնականացվում է, կանգի կամ խնդրից հետո կատարվում է `on_detach`. Ցիկլի ձախողումը նախապահում է, իսկ բաց ձայնում՝ մաքրման ձախողումը.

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

Գործարկվում է `queue_cnt`-ով կորերին զուգորդված, ամեն կորում մեկ չուտուցական ցանց. `Placement`-ը ընտրում է CPU-ն, կայուն կերպով նախապահում է ֆիզիկական կատարողական կորերը. Առանց կանգի աղբյուրի վերադարձը հնարավոր է միայն սարքի ձախողման կամ բաշխման աշխատանքային կորի ավարտի դեպքում.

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

Նույնն է, ինչ `run_pinned`-ը, բայց ամեն կոր ստանում է մեկ կանգի future; Մեկի ավարտը կանգը հաղորդում է բոլորին և ավարտում `Ok(())`-ով. Կորերի քանակը, տոպոլոգիան և երկրաչափությունը ստուգվում են սարքը բացելուց առաջ.

### `CtlServer::new`

Փաթաթում է արդեն բացված համաձայնեցված սարքի կառավարման մեխիչ. Ամեն սարքի կորում պետք է լինի միայն մեկ ծառայության օրինակ.

### `CtlServer::handle`

Ստեղծում է ընթացիկ կառավարման սերնդին ուղղված `CtlHandle`. Գործարկման ավարտից հետո մեխիչը հրաման ուղարկելիս վերադարձնում է `Closed`; Գործարկումից առաջ ստեղծված մեխիչը սպասում է հաջորդ գործարկմանը.

### `CtlServer::ctl`

Օգտագործում է ծառայության պահած համաձայնեցված սարքի մեխիչը, հնարավոր է գործարկումից առաջ կարգավորելու կամ գործարկումից հետո վերաձայնելու համար.

### `CtlHandle`

Իրականացնում է `CtlSink`, `'static + Send + Sync + Clone`. `submit`-ը `CtlCmd`-ն ուղարկում է արագացված հաջորդականություն և ավարտվում է կառավարման կորի կիրառումից հետո; Հասցեների, ռեժիմների և MTU-ի արագ մեթոդները տրվում են `CtlSink`-ի միջոցով.

### `stop::ctrl_c`

Սպասում է առաջին Ctrl+C-ին, Unix-ում միաժամանակ սպասում է `SIGTERM`-ին. Օգտագործվում է որպես `run_pinned_with_stop`-ի ֆաբրիկա կամ `serve_local`-ի stop future. Եթե ահազանգային backend-ը հասանելի չէ, հմենատեղ դափեցվում է.

### `open_plat`

Բացում է սարքը նպատակային հարթակով և վերադարձնում `(PlatCtl, Vec<PlatQueue>)`. Linux-ը միացնում է ինտերֆեյսը; macOS-ը նախ բացում է հաջորդականությունը, հետո անվանումով ստեղծում է կառավարման մակարդակը; Windows-ը բացում կամ ստեղծում է Wintun ադապտատոր և քննարկում.

### `PlatCtl` / `PlatQueue`

Հավաքման փուլում ընտրված հարթակի կառավարման մեխիչի և հաջորդականության տեսակները: Linux-ում՝ `LinuxTunCtl` / `LinuxTunQueue`, macOS-ում՝ `MacTunCtl` / `MacTunQueue`, Windows-ում՝ `WinTunCtl` / `WinTunQueue`. Երկուսն առանձնապես իրականացնում են `TunCtl` և `TunQueue<Batch = PktBatch>`.

### `Error`

Facade շերտի խնդիրները: `Tun(TunError)`՝ խնդիրների փոխանցման ձախողում, `Io(std::io::Error)`՝ runtime-ի կամ սարքի օպերացիոն համակարգի ձախողումների փոխանցում.

### `Result`

`Result<T>`-ը `std::result::Result<T, Error>`-ի alias-ն է, `serve_local`, `run_pinned` և `run_pinned_with_stop`-ը օգտագործում են այն.

## Տարբերակային հատկանիշներ

- `mux` (կայուն)՝ `itun_mux`-ը վերափոխակենսաբանվում է որպես `itun::mux`, մեկ ցանցային քարտով մի քանի չուտուցական ցանցեր սպասարկելու համար.
- `mock`՝ `itun_mock`-ը վերափոխակենսաբանվում է որպես `itun::mock`, առանց իրավունքների փորձարկման սարձի համար. `MockTunPair`-ը կարող է ներմուծվել միայն այստեղից.
- `hot`՝ `elev`-ը վերափոխակենսաբանվում է ինչպես կապի քարտից; `hotup`-ը՝ որպես `itun::hot`, `hotup::abi`-ը՝ որպես `itun::abi`, իրավունքների բարձրացման, համակարգային ծառայությունների, ֆունկցիոնալ գրադարանների և կատարվող ֆայլերի տաք բարձրացման համար.
- `full`՝ միաժամանակ արժեքավորում է `mux`, `hot` և `mock`-ը.

## Կատարողականի գնահատականի մանրամասներ

${ ./bench/detail.md }
