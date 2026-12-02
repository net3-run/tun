# itun_linux

Backend TUN dùthchasach Linux le ioma-chiutha agus luathachadh offload。

Tro `IFF_MULTI_QUEUE` ceangla tuairisgeul ciutha neo-eisimeileach ri gach core; tro `IFF_VNET_HDR` leugh is sgrìobh ceann offload virtio anns a' cheart àite ann an raon glèidhte ceann na pacaid; agus tro `AF_NETLINK` dhùthchasach stiùir seòlaidhean is slighean IPv6。

Freaagarach airson lìonra còmhdaich no prògram cur air adhart a thogail air Linux le ciutha sònraichte aig gach core, a dh'fheumas offload GSO/GRO agus cosgais ìosal air gairmean siostaim。

## Measadh coileanaidh

${ ./bench.md }

## Prìomh chomasan

### Inneal agus ciuthachan

Tha `LinuxTun::open` a' cruthachadh eadar-aghaidh TUN agus a' tilleadh làmh-riaghlaidh còmhla ri ciuthachan a chaidh am fosgladh a rèir an àireamh a chaidh a rèiteachadh. 'S e a' chiad chiutha a tha an urra ri cruthachadh na h-eadar-aghaidh agus 's e an kernel a shònraicheas an t-ainm; ceanglairear na ciuthachan eile ris an aon eadar-aghaidh; 's e 256 a' chrìoch as àirde air àireamh nan ciuthachan。

Nuair a chuirear `vnet_hdr` an comas, bidh gach ciutha a' leughadh agus a' sgrìobhadh ceann `virtio_net_hdr` 10 byte ann an raon glèidhte ceann na pacaid; feumaidh an glèidheadh aig a' cheann a bhith co-dhiù 10 byte。

Nuair a thèid an t-inneal fhosgladh, nìthear co-rèiteachadh air comasan offload：

- Iarrar `TUN_F_CSUM`, `TUN_F_TSO6` agus `TUN_F_USO6`。
- Ma dhiùltas seann kernel `TUN_F_USO6`, thèidear air ais gu offload TCP a-mhàin, agus faodaidh an t-inneal fhathast fhosgladh gu h-àbhaisteach; bidh `LinuxTunCtl::udp_gso` ag aithris a bheil offload roinneadh UDP ri fhaighinn。
- Nuair a dhùinear `vnet_hdr`, cuirear masg offload ìre an inneil gu neoni, gus nach lean eadar-aghaidh mhaireannach air rèiteachadh pròiseas roimhe。

Nuair a thèid fhosgladh, cleach `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` gus crìoch as àirde cruinneachaidh an inneil a lùghdachadh gu “bloca pool − glèidheadh cinn − glèidheadh earbaill”, gus nach fàgar cruinneachadh a chaidh a leughadh faisg air 64 KiB gun ghiùlan. Ma dhiùltas seann kernel am buadh seo, thèid a leigeil seachad; cha chaillear ach aon chruinneachadh a tha gu math faisg air a' chrìoch as àirde, agus cha chuir seo dragh air fosgladh。

### Glacadh phacaidean

Tha tuairisgeul na ciutha air fhosgladh le `O_NONBLOCK`. Bidh gach glacadh a' dèanamh aon leughadh neo-bhacach; ma bhios a' chiutha falamh, bheir i an tuairisgeul do `wait_raw_fd` aig `hio`, leughaidh i a-rithist nuair a bhios e deiseil, agus chan eil polladh trang ann。

Nuair a chuirear `vnet_hdr` an comas, cleachdar `readv` dà earrann: leughaidh a' chiad earrann gu dìreach a-steach do raon glèidhte ceann na pacaid, agus ceanglaidh an dàrna earrann buidsear cur-thairis 64 KiB a ghabhas ath-chleachdadh. Pacaid mhòr GSO a tha nas motha na a' chiad iovec — cha dèanar leth-bhreac dhith ach aon turas gu bloca pool a ghabhas i, agus an uair sin thèid a cur a-steach gu h-àbhaisteach。

Às dèidh pacaid fhaighinn：

- Dì-chòdaich an ceann virtio agus thoir air falbh am frèam 10 byte; thèid frèaman nach gabh a mhìneachadh a thilgeil air falbh sa bhad。
- Thèid pacaidean le tuairisgeul GSO a roinn ann an earrannan àbhaisteach a rèir geoimeatraidh na ciutha; mura soirbhich an roinneadh, thèid na h-earrannan a chaidh a chur ris mu thràth a tharraing air ais。
- Thèid an checksum a lìonadh a-steach anns a' cheart àite anns na pacaidean le `needs_csum`, agus thèid a' bhratach a ghlanadh。
- Dèanar criathradh link-local/multicast a rèir an t-seòlaidh ceann-uidhe, agus an uair sin nìthear obrachadh a-mach air hash an t-srutha。

Nì ciutha a tha dìreach air pacaid fhaighinn beagan oidhirpean a-rithist sa bhad mus tèid a chuir gu stad, gus an lùghdaichear aon chuairt clàraidh sa bhaidse; thèid ciutha falamh a chuir gu stad às dèidh a' chiad leughaidh fhalamh。

Nuair nach eil runtime `hio` ann, tillidh a' chiutha `NotSupported`, agus cha tachair panic。

### Cur phacaidean

Nuair nach eil `vnet_hdr` an comas, cleach `wire_ready` an toiseach gus pacaidean GSO agus pacaidean aig a bheil feum air checksum a lìonadh ath-sgrìobhadh gu pacaidean àbhaisteach a ghabhas cur air a' uèir gu dìreach。

Nuair a chuirear `vnet_hdr` an comas：

- An toiseach, thoir air falbh droch-thuairisgealan a dhiùltas an kernel, gus nach fàillig a' chuairt sgrìobhaidh gu lèir air sgàth aon phacaid。
- Nuair a bhios co-dhiù dà phacaid sa bhaidse, thèid co-aonachadh a dhèanamh air pacaidean air an aon t-sruth; ceanglairear earrannan beaga ann an superphacaid, agus roinneas an kernel i ann an aon turas。
- Cha chuirear aonachadh UDP an comas ach às dèidh `TUN_F_USO6` a cho-rèiteachadh gu soirbheachail。
- Airson gach pacaid, cleachdar ceann scratch maireannach 10 byte airson `writev`, gun atharrachadh a dhèanamh air a' phacaid thùsail。

Nuair a thachras `EAGAIN` ann an cur, thèid stad a chur air a' chur gus feitheamh ri sgrìobhadh a bhith deiseil. Tha sgrìobhadh goirid a' ciallachadh gu bheil cuid de bheitean air an cur air an uèir mu thràth; thèid a' phacaid sin a thilgeil air falbh còmhla ris a' mhearachd, agus cha dèanar oidhirp a-rithist。

### Plèana smachd

Bidh `LinuxTunCtl` a' cur ri agus a' toirt air falbh seòlaidhean IPv6 agus slighean staitigeach tro `AF_NETLINK` dùthchasach, gun `ip` no `ifconfig` a ghairm。

- Nuair a thèid seòladh a chur a-steach, cuirear `IFA_F_NODAD` an comas gus an dàil lorgachaidh seòlaidh dùblaichte a sheachnadh。
- Bidh dealbhan-glaca de sheòlaidhean is de shlighean gan ùrachadh nuair a thèid an t-inneal fhosgladh, nuair a thèid an t-eadar-aghaidh a thòiseachadh no a stad, agus nuair a bhios còmhstri ann an ro-leasachan; bidh cur ris àbhaisteach a' clàradh a rèir dearbhadh a' kernel, agus an dèidh seòladh a dhubhadh thèid dealbh-glaca nan slighean a leughadh a-rithist, oir bheir an kernel fuasgladh aig an aon àm air an stòr phrìomh de na slighean a tha air an ceangal。
- Cha chumar ach aon ro-leasachan airson seòlaidh; ma thèid ro-leasachan eile a thoirt dhan aon seòladh, thèid am fear a tha ann a thoirt air falbh an toiseach agus am fear ùr a chur ris; bidh an toirt air falbh a' glanadh an stòir phrìomh de na slighean a tha air an ceangal。
- Thèid metric `0` atharrachadh gu prìomhachas bunaiteach an kernel `1024`。
- Cha thèid ach slighean a tha clàraichte anns an dealbh-glaca a thoirt air falbh; cha thèid slighean leis an aon cheann-uidhe a chruthaich an siostam no pròiseas eile a thoirt air falbh le mearachd。
- Nuair a thèid offload a dhùnadh, cuirear masg an inneil gu neoni。

## Cleachdadh

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Bidh seòlaidhean is slighean a' toirt buaidh a-mhàin an dèidh don eadar-aghaidh a bhith san staid up。
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Chan eil an kernel air offload roinneadh UDP a cho-rèiteachadh, agus cha cho-aonaich an taobh cur datagraman UDP。
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Bu chòir gach ciutha a cheangal ri core fa leth; seo a-mhàin a' sealltainn gairm glacadh phacaidean airson aon chiutha。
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

A' phlèana smachd a' cur ri agus a' toirt air falbh seòlaidhean is slighean：

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Feumaidh an stòr phrìomh a bhith na sheòladh a chaidh a dhearbhadh mar-thà air an eadar-aghaidh seo。
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Ceadan

Feumaidh na leanas `CAP_NET_ADMIN`: fosgladh `/dev/net/tun`, `TUNSETIFF`, atharrachadh MTU is brataichean na h-eadar-aghaidh, agus cur-ris no toirt air falbh sheòlaidhean is shlighean tro netlink; mar as trice bithidh iad a' ruith mar root。

Nuair nach eil ceadan gu leòr ann, thèid mearachd an t-siostaim obrachaidh a mhapadh gu `TunError::PermissionDenied`. Cha dèan an crate àrdachadh ceadan dha fhèin; ma tha feum air àrdachadh ceadan no a' chùis a dhèanamh mar sheirbheis, faodar [elev](https://crates.io/crates/elev) a chleachdadh còmhla ri feart `hot` aig `itun`。

## Eadar-aghaidh

### `LinuxTun::open`

Cruthaichidh an t-inneal agus tillidh e `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Tillidh mearachd nuair a bhios an rèiteachadh mì-laghail, nuair a thèid àireamh nan ciuthachan thairis air 256, nuair nach eil àite aig glèidheadh a' chinn airson ceann virtio, nuair a thèid a' gheoimeatraidh thairis air bloca pool, no nuair a dh'fhàilligeas gairm an t-siostaim obrachaidh。

### `LinuxTunQueue`

A' cur an gnìomh `TunQueue<Batch = PktBatch>`, a' solar `queue_idx`, `recv_batch`, `send_batch`. Bu chòir gach ciutha a cheangal ri core neo-eisimeileach。

### `LinuxTunCtl::set_up`

Cleach `SIOCGIFFLAGS` / `SIOCSIFFLAGS` gus dìreach `IFF_UP` a thionndadh, gus brataichean eile a ghleidheadh, agus gus dealbhan-glaca sheòlaidhean is shlighean ùrachadh。

### `LinuxTunCtl::udp_gso`

Ag aithris a bheil an t-inneal a' gabhail ri `TUN_F_USO6`. Cha cho-aon an taobh cur earrannan UDP ach nuair a tha seo fìor。

### Cur an gnìomh `TunCtl` aig `LinuxTunCtl`

A' solar `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. Chan fhaod an MTU a bhith nas àirde na an luach fhosglaidh; bidh toirt air falbh sheòlaidhean is shlighean a' freagairt ri dearbh-aithne an inneil, agus thathar a' meas soirbheachas ma nach eil e ann mar-thà。

## Eisimeileachdan

- [itun_trait](https://crates.io/crates/itun_trait): ciuthachan, plèana smachd agus seòrsaichean seòlaidh。
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, mìneachadh IPv6, checksum agus GRO/GSO。
- [hio](https://atomgit.com/net3/hio): feitheamh ri file descriptor a bhith deiseil a bheir am feart `watch`。
- [libc](https://crates.io/crates/libc): ioctl TUN agus gairmean siostaim netlink。

## Mion-fhiosrachadh measadh coileanaidh

${ ./bench/detail.md }
