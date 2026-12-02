# itun_linux

Backendê TUN yê xwecihî yê Linuxê, bi pir-rêz û lezkirina offload.

Bi `IFF_MULTI_QUEUE`, ji bo her korêkê deskriptorek rêzê ya serbixwe tê girêdan; bi `IFF_VNET_HDR`, sereka offload a virtio di qada rezervkirî ya sereka pakêtê de li cihê xwe tê xwendin û nivîsandin; û bi `AF_NETLINK` a xwecihî, navnîşan û rêyên IPv6 tên birêvebirin.

Ji bo avakirina torên overlay an bernameyên forwarding ên ku li ser Linuxê rêzeyên ji her korê re taybet, offload a GSO/GRO û mesrefa kêm a bangên pergalê hewce dikin, guncan e.

## Nirxandina performansê

${ ./bench.md }

## Kapasîteyên bingehîn

### Amûr û rêze

`LinuxTun::open` rûberek TUN diafirîne, handlek kontrolê û rêzeyên ku li gor hejmara di veavakirinê de diyarkirî hatine vekirin vedigerîne. Rêzeya yekem rûberê diafirîne û navê wê ji aliyê kernelê ve tê dayîn; rêzeyên din li heman rûberê tên zêdekirin; sînora hejmara rêzeyan 256 e.

Dema ku `vnet_hdr` çalak be, her rêze di qada rezervkirî ya sereka pakêtê de `virtio_net_hdr` a 10 bayt dixwîne û dinivîse; rezerva serekê divê herî kêm 10 bayt be.

Dema ku amûr tê vekirin, kapasîteyên offload tên danûstandin:

- `TUN_F_CSUM`, `TUN_F_TSO6` û `TUN_F_USO6` tên xwestin.
- Dema ku kerneleke kevn `TUN_F_USO6` red dike, vedigere tenê offload a TCP û amûr hîn jî dikare bi awayekî asayî were vekirin; `LinuxTunCtl::udp_gso` ragihîne ka offload a perçekirina UDP berdest e yan na.
- Dema ku `vnet_hdr` tê neçalakkirin, maskeya offload a asta amûrê tê sifirkirin da ku rûberê domdar veavakirina pêvajoya berê bi kar neyne.

Di vekirinê de, bi `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE`, sînora agregasyonê ya amûrê tê kêmkirin bo “bloka hewzê − rezerva serekê − rezerva dawiyê”, da ku piştî xwendina agregasyonek nêzîkî 64 KiB, cihê wê tune nebe. Ger kerneleke kevn vê taybetmendiyê qebûl neke, ev gav tê derbas kirin; tenê agregasyonek pir nêzîkî sînorê winda dibe û vekirin bandor nabe.

### Wergirtina pakêtan

Deskriptorên rêzeyê bi `O_NONBLOCK` tên vekirin. Di her wergirtina pakêtê de xwendinek ne-blokker tê ceribandin; rêzeya vala deskriptorê dide `wait_raw_fd` ya `hio`, piştî amadebûnê dîsa tê xwendin, bêyî ku pollinga vala were kirin.

Dema ku `vnet_hdr` çalak be, `readv` a du-qonaxî tê bikar anîn: qonaxa yekem rasterast dikeve qada rezervkirî ya sereka pakêtê, qonaxa duyem bi tamponkek overflow a 64 KiB ya ku dikare dîsa were bikar anîn tê girêdan. Super-pakêta GSO a ku ji iovec a yekem derbas dibe tenê carekê tê kopîkirin bo blokkek hewzê ku dikare wê bigire, paşê bi awayekî asayî tê radestkirin.

Piştî wergirtina pakêtê:

- Sereka virtio tê dekodekirin, çarçoveya 10 bayt tê jêbirin; çarçoveyên ku nayên çareserkirin rasterast tên avêtin.
- Pakêtên bi deskriptorê GSO li gor geometriya rêzeyê tên perçekirin bo beşên asayî; ger perçekirin têk biçe, beşên zêdekirî tên paşvekişandin.
- Li pakêtên `needs_csum`, checksum li cihê xwe tê temamkirin û nîşan tê paqijkirin.
- Li gor navnîşana armancê parzûnkirina link-local/multicast tê kirin, paşê hash ya herikê tê hesibandin.

Rêzeyên ku vê dawiyê pakêt wergirtine, berî ku bên sekinandin û li benda bûyerê bimînin, çend ceribandinên tavilê yên zêde dikin da ku rêwîtiya çû û vegerê ya plansaziyê ya carekê ji bo her komê kêm bike; rêzeyên bêkar piştî xwendina vala ya yekem tên sekinandin.

Ger runtime ya `hio` tune be, rêze `NotSupported` vedigerîne û panic nake.

### Şandina pakêtan

Dema ku `vnet_hdr` neçalak be, pêşî bi `wire_ready`, GSO û pakêtên ku li bendê temamkirina checksum in tên nûnivîsîn bo pakêtên asayî yên ku dikarin rasterast werin şandin.

Dema ku `vnet_hdr` çalak be:

- Pêşî deskriptorên xerab ên ku kernel dê wan red bike tên derxistin, da ku pakêtek bibe sedema têkçûna tevahiya qonaxa nivîsandinê.
- Dema ku di komê de herî kêm du pakêt hebin, yekkirina heman herikê tê kirin; beşên biçûk tên yekkirin bo super-pakêtek û kernel wan di carê de perçe dike.
- Yekkirina UDP tenê piştî ku danûstandina `TUN_F_USO6` bi ser keve tê çalakkirin.
- Ji bo her pakêtê bi sereka scratch a 10 bayt a domdar `writev` tê kirin, pakêta orîjînal nayê guhertin.

Dema ku di şandinê de `EAGAIN` çêbibe, şandin tê sekinandin heta amadebûna nivîsandinê. Nivîsandina kurt tê wateya ku hin bayt jê ketine ser xetê; ev pakêt bi xeletiyê re tê avêtin û dîsa nayê ceribandin.

### Rûyê kontrolê

`LinuxTunCtl` bi `AF_NETLINK` a xwecihî navnîşan û rêyên statîk ên IPv6 zêde dike û jê dibe, bêyî ku bang li `ip` an `ifconfig` bike.

- Dema ku navnîşan tê danîn, `IFA_F_NODAD` tê çalakkirin û derengiya kontrolkirina navnîşana dubare tê derbas kirin.
- Snapshotsên navnîşan û rêyan di vekirinê, destpêk û rawestandina rûberê û nakokiya pêşgiran de tên nûkirin; zêdekirinên asayî li gor piştrastkirina kernelê tên tomar kirin, û piştî jêbirina navnîşanê snapshot a rêyan dîsa tê xwendin, ji ber ku kernel di heman demê de çavkaniya tercîhkirî ya rêyên pin-kirî jê dibe.
- Ji bo navnîşanekê tenê yek pêşgir tê girtin; pêşgirek din a heman navnîşanê pêşî tê jêbirin û paşê tê zêdekirin, û jêbirin çavkaniya tercîhkirî ya rêyên pin-kirî paqij dike.
- Metric a `0` tê normalîzekirin bo `1024` a pêşdiyarkirî ya kernelê.
- Tenê rêyên di snapshotê de tomarkirî tên jêbirin; rêyên bi heman armancê ku pergal an pêvajoyên din ava kirine bi xeletî nayên jêbirin.
- Dema ku offload tê neçalakkirin, maskeya amûrê tê sifirkirin.

## Bikaranîn

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Navnîşan û rê tenê piştî ku rûber di rewşa up de be dibin bi bandor.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Ger kernel offload a perçekirina UDP nedanûstandibe, aliyê şandinê datagramên UDP yek nake.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Divê her rêze bi kora xwe ve were girêdan; li vir tenê banga wergirtina pakêtê ya rêzeyekê tê nîşandan.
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

Rûyê kontrolê navnîşan û rêyan zêde dike û jê dibe:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Divê çavkaniya tercîhkirî navnîşanek be ku berê li ser vê rûberê hatî ragihandin.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Destûr

Vekirina `/dev/net/tun`, `TUNSETIFF`, guhertina MTU û alayên rûberê, û zêdekirin an jêbirina navnîşan û rêyan bi netlink, hemû `CAP_NET_ADMIN` hewce dikin û bi gelemperî wek root tên xebitandin.

Dema ku destûr bes nebe, xeletiya pergalê xebitandinê wek `TunError::PermissionDenied` tê nexşekirin. Crate bi xwe destûrên xwe bilind nake; ger bilindkirina destûran an kirin wek xizmet hewce be, [elev](https://crates.io/crates/elev) dikare bi taybetmendiya `hot` ya `itun` re were bikar anîn.

## Rûber

### `LinuxTun::open`

Amûr diafirîne û `(LinuxTunCtl, Vec<LinuxTunQueue>)` vedigerîne. Ger veavakirin ne derbasdar be, hejmara rêzeyan ji 256 zêdetir be, rezerva serekê cihê sereka virtio nebe, geometri ji bloka hewzê derbas bibe an banga pergalê xebitandinê têk biçe, xeletî tê vegerandin.

### `LinuxTunQueue`

`TunQueue<Batch = PktBatch>` tê pêk anîn û `queue_idx`, `recv_batch`, `send_batch` tên peydakirin. Divê her rêze bi korekî serbixwe ve were girêdan.

### `LinuxTunCtl::set_up`

Bi `SIOCGIFFLAGS` / `SIOCSIFFLAGS` tenê `IFF_UP` tê guhertin, alayên din tên parastin û snapshotsên navnîşan û rêyan tên nûkirin.

### `LinuxTunCtl::udp_gso`

Ragihîne ka amûr `TUN_F_USO6` qebûl dike yan na. Tenê dema ku ev rast be, aliyê şandinê perçeyên UDP yek dike.

### Pêkanîna `TunCtl` ya `LinuxTunCtl`

`name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route` tên peydakirin. MTU nikare ji nirxa vekirinê bilindtir be; jêbirina navnîşan û rêyan li gor nasnameya amûrê tê lihevxistin û nebûna wan wek serkeftin tê hesibandin.

## Girêbûn

- [itun_trait](https://crates.io/crates/itun_trait)：Tîpên rêzeyê, rûyê kontrolê û navnîşanê.
- [itun_pkt](https://crates.io/crates/itun_pkt)：Hewz, analîza IPv6, checksum û GRO/GSO.
- [hio](https://atomgit.com/net3/hio)：Li benda amadebûna deskriptorên pelan ku taybetmendiya `watch` peyda dike.
- [libc](https://crates.io/crates/libc)：Bangên pergalê yên TUN ioctl û netlink.

## Hûrguliyên nirxandina performansê

${ ./bench/detail.md }
