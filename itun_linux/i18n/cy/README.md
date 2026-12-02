# itun_linux

Cefn TUN brodorol Linux â chiwiau lluosog a chyflymu dadlwytho.

Trwy `IFF_MULTI_QUEUE`, rhwymir disgrifydd ciw annibynnol i bob craidd; trwy `IFF_VNET_HDR`, darllenir ac ysgrifennir pennawd dadlwytho virtio yn ei le yn rhanbarth neilltuedig pennawd y pecyn; a thrwy `AF_NETLINK` brodorol, rheolir cyfeiriadau a llwybrau IPv6.

Addas ar gyfer adeiladu, ar Linux, rwydweithiau gorchudd neu raglenni anfon ymlaen sydd â chiwiau unigryw fesul craidd, sy'n gofyn am ddadlwytho GSO/GRO, ac sydd â chost isel ar alwadau system.

## Gwerthuso perfformiad

${ ./bench.md }

## Galluoedd craidd

### Dyfeisiau a chiwiau

Mae `LinuxTun::open` yn creu un rhyngwyneb TUN, ac yn dychwelyd handlen reoli a chiwiau wedi'u hagor yn ôl y nifer a ffurfweddwyd. Y giw gyntaf sy'n gyfrifol am greu'r rhyngwyneb, a'r cnewyllyn sy'n dyrannu'r enw; mae'r ciwiau eraill yn ymuno â'r un rhyngwyneb; yr uchafswm nifer o giwiau yw 256.

Pan fydd `vnet_hdr` yn cael ei alluogi, mae pob ciw yn darllen ac yn ysgrifennu `virtio_net_hdr` 10 beit yn rhanbarth neilltuedig pennawd y pecyn; rhaid i'r neilltuad pennawd fod yn 10 beit o leiaf.

Wrth agor y ddyfais, negodir galluoedd dadlwytho:

- Gofynnir am `TUN_F_CSUM`, `TUN_F_TSO6` a `TUN_F_USO6`.
- Os yw cnewyllyn hŷn yn gwrthod `TUN_F_USO6`, dychwelir at ddadlwytho TCP yn unig, ac mae'r ddyfais yn dal i agor yn iawn; mae `LinuxTunCtl::udp_gso` yn adrodd a yw dadlwytho segmentu UDP ar gael.
- Pan fydd `vnet_hdr` yn cael ei ddiffodd, cliriir mwgwd dadlwytho lefel y ddyfais i sero, er mwyn osgoi i ryngwyneb parhaus barhau â ffurfweddiad y broses flaenorol.

Wrth agor, defnyddir `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` i wasgu uchafswm agregu'r ddyfais i “bloc pwll − neilltuad pennawd − neilltuad cynffon”, er mwyn osgoi darlleniad agregu sy'n agos at 64 KiB heb gludydd. Os nad yw cnewyllyn hŷn yn derbyn yr atrribiwt hwn, hepgorir ef, a dim ond un agregiad sydd bron â chyrraedd y terfyn a gollir, heb effeithio ar agor.

### Derbyn pecynnau

Agoreir disgrifydd y ciw gyda `O_NONBLOCK`. Bob tro y derbynnir pecyn, ceisir un darlleniad heb rwystro; os yw'r ciw'n wag, rhoddir y disgrifydd i `wait_raw_fd` `hio`, a darllenir eto pan fydd yn barod, heb arolwg prysur.

Pan fydd `vnet_hdr` yn cael ei alluogi, defnyddir `readv` dwy ran: mae'r rhan gyntaf yn darllen yn syth i ranbarth neilltuedig pennawd y pecyn, ac mae'r ail ran yn cysylltu â byffer gorlif 64 KiB y gellir ei ailddefnyddio. Mae archbaced GSO sy'n fwy na'r iovec cyntaf yn cael ei gopïo unwaith yn unig i floc pwll sy'n gallu ei ddal, ac yna'n cael ei gyflwyno'n normal.

Ar ôl derbyn pecyn:

- Datgodir pennawd virtio, a dynnir y fframwaith 10 beit ymaith; caiff fframweithiau na ellir eu dadansoddi eu gollwng yn syth.
- Mae pecynnau â disgrifydd GSO yn cael eu hollti'n segmentau cyffredin yn ôl geometreg y ciw; os yw'r hollti'n methu, dadwneir y segmentau a atodwyd eisoes.
- Ar gyfer pecynnau â `needs_csum`, cwblheir y swm gwirio yn eu lle a chlirir y faner.
- Gwneir hidlo lleol-i-ddolen/aml-gast yn ôl y cyfeiriad cyrchfan, yna cyfrifir hash ffrwd.

Mae ciw sydd newydd dderbyn pecyn yn gwneud ychydig o ailgeisiadau ar unwaith yn ychwanegol, yna'n crogi i aros, er mwyn lleihau un daith yno ac yn ôl i'r trefnydd ym mhob swp; mae ciw segur yn crogi ar ôl y darlleniad gwag cyntaf.

Pan nad yw amser rhedeg `hio` ar gael, mae'r ciw yn dychwelyd `NotSupported`, ac ni fydd yn mynd i banig.

### Anfon pecynnau

Pan nad yw `vnet_hdr` wedi'i alluogi, defnyddir `wire_ready` yn gyntaf i ailysgrifennu pecynnau GSO a phecynnau y mae angen cwblhau eu swm gwirio fel pecynnau cyffredin sy'n gallu mynd ar y wifren yn syth.

Pan fydd `vnet_hdr` yn cael ei alluogi:

- Yn gyntaf, tynnir disgrifwyr drwg a wrthodir gan y cnewyllyn ymaith, er mwyn osgoi i un pecyn beri i'r ysgrifennu cyfan fethu.
- Pan fydd o leiaf dau becyn mewn swp, cyfunir pecynnau'r un ffrwd; cyfunir segmentau bach yn archbaced, a'r cnewyllyn sy'n eu segmentu unwaith.
- Dim ond ar ôl i `TUN_F_USO6` gael ei negodi'n llwyddiannus y bydd cyfuno UDP yn cael ei alluogi.
- Ar gyfer pob pecyn, defnyddir pennawd crafu parhaol 10 beit i wneud `writev`, heb addasu'r pecyn gwreiddiol.

Pan fydd anfon yn cyfarfod â `EAGAIN`, crogir i aros nes bod ysgrifennu'n barod. Mae ysgrifeniad byr yn golygu bod rhai beitiau eisoes wedi mynd ar y wifren; caiff y pecyn ei ollwng gyda'r gwall, ac ni cheisir eto.

### Y plân rheoli

Mae `LinuxTunCtl` yn ychwanegu ac yn dileu cyfeiriadau IPv6 a llwybrau statig trwy `AF_NETLINK` brodorol, heb alw `ip` nac `ifconfig`.

- Wrth chwistrellu cyfeiriadau, alluogir `IFA_F_NODAD`, gan hepgor yr oedi o ganfod cyfeiriadau dyblyg.
- Adnewyddir cipluniau cyfeiriadau a llwybrau wrth agor, wrth gychwyn a stopio'r rhyngwyneb, ac ar wrthdaro rhagddodiad; cofnodir ychwanegiadau cyffredin yn unol â chadarnhad y cnewyllyn, ac ar ôl dileu cyfeiriad, ail-ddarllenir ciplun y llwybrau, oherwydd bod y cnewyllyn hefyd yn dad-hoelio'r ffynhonnell a ffefrir ar lwybrau sydd wedi'u hoelio.
- Dim ond un rhagddodiad a gedwir ar gyfer cyfeiriad; ar gyfer rhagddodiad arall ar yr un cyfeiriad, dileir ef yn gyntaf ac yna'i ychwanegu, ac mae'r dileu'n clirio'r ffynhonnell a ffefrir ar lwybrau sydd wedi'u hoelio.
- Normalir metrig `0` i flaenoriaeth ddiofyn y cnewyllyn `1024`.
- Dim ond y llwybrau a gofnodwyd yn y ciplun a ddileir; ni fydd llwybrau i'r un cyrchfan a grëwyd gan y system neu brosesau eraill yn cael eu dileu ar gam.
- Pan fydd dadlwytho yn cael ei ddiffodd, cliriir mwgwd y ddyfais i sero.

## Defnydd

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Mae cyfeiriadau a llwybrau ond yn dod i rym ar ôl i'r rhyngwyneb fod yn up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Nid yw'r cnewyllyn wedi negodi dadlwytho segmentu UDP, felly ni fydd yr ochr anfon yn cyfuno datagramau UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Dylai pob ciw gael ei rwymo i'w graidd ei hun; dim ond galwad derbyn un ciw a ddangosir yma.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

Y plân rheoli yn ychwanegu ac yn dileu cyfeiriadau a llwybrau:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Rhaid i'r ffynhonnell a ffefrir fod yn gyfeiriad sydd eisoes wedi'i ddatgan ar y rhyngwyneb hwn.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Caniatâd

Mae agor `/dev/net/tun`, `TUNSETIFF`, addasu MTU a baneri'r rhyngwyneb, ac ychwanegu a dileu cyfeiriadau a llwybrau trwy netlink i gyd angen `CAP_NET_ADMIN`, ac fel arfer rhedegir fel root.

Pan nad oes digon o ganiatâd, mae gwall y system weithredu yn cael ei fapio i `TunError::PermissionDenied`. Nid yw'r crate yn dyrchafu ei freintiau ei hun; pan fydd angen dyrchafu breintiau neu ei redeg fel gwasanaeth, gellir defnyddio [elev](https://crates.io/crates/elev) gyda nodwedd `hot` `itun`.

## Rhyngwyneb

### `LinuxTun::open`

Yn creu dyfais ac yn dychwelyd `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Dychwelir gwall pan fydd y ffurfweddiad yn annilys, nifer y ciwiau'n fwy na 256, y neilltuad pennawd yn methu dal pennawd virtio, y geometreg yn fwy na bloc pwll, neu alwad y system weithredu'n methu.

### `LinuxTunQueue`

Yn gweithredu `TunQueue<Batch = PktBatch>`, gan ddarparu `queue_idx`, `recv_batch` a `send_batch`. Dylai pob ciw gael ei rwymo i graidd annibynnol.

### `LinuxTunCtl::set_up`

Defnyddir `SIOCGIFFLAGS` / `SIOCSIFFLAGS` i doglo `IFF_UP` yn unig, gan gadw'r baneri eraill, ac i adnewyddu cipluniau cyfeiriadau a llwybrau.

### `LinuxTunCtl::udp_gso`

Adroddir a yw'r ddyfais yn derbyn `TUN_F_USO6`. Dim ond pan fydd yn wir y bydd yr ochr anfon yn cyfuno segmentau UDP.

### Gweithrediad `TunCtl` yn `LinuxTunCtl`

Yn darparu `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li` a `norm_route`. Ni chaiff MTU fod yn uwch na'r gwerth wrth agor; mae dileu cyfeiriad a llwybr yn cyfateb yn ôl hunaniaeth y ddyfais, ac os nad yw'n bodoli mwyach, ystyrir ei fod wedi llwyddo.

## Dibyniaethau

- [itun_trait](https://crates.io/crates/itun_trait): ciwiau, y plân rheoli a mathau cyfeiriad.
- [itun_pkt](https://crates.io/crates/itun_pkt): pwll, dosrannu IPv6, swm gwirio a GRO/GSO.
- [hio](https://atomgit.com/net3/hio): aros i ddisgrifydd ffeil fod yn barod, a ddarperir gan y nodwedd `watch`.
- [libc](https://crates.io/crates/libc): ioctl TUN a galwadau system netlink.

## Manylion gwerthuso perfformiad

${ ./bench/detail.md }
