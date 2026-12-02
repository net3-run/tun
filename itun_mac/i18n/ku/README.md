# itun_mac

`utun` a macOS: şandin-vegunandina komî ya vektorî û paşxana kontrolê ya BSD ya xwezayî.

Bi `recvmsg_x` / `sendmsg_x` a XNU, gotineke sîstemê ya tenê heta 64 paka daneyan vediguhêze û bi du parçeyên `iovec` sernava malbata protokolê ya 4-byte ji nava IPv6 cuda dike; rêya wergirtinê naverê nevediguherîne û naspîr nake.

Dola kontrolê rasterast `ioctl` a BSD û peyamên rênamekirina `PF_ROUTE` bikar tîne, bêyî ku pêvajoyên `ifconfig` an `route` destpêke.

## Pîvana lezê

${ ./bench.md }

## Karîgeriyên bingehîn

### Şandin-vegunandina komî

Soketa kontrolê ya `utun` ya tenê hilgirek e, bêyî hejmara hilgirên hatî sazkirin çend be; dema ku pir-nuk hewce be, qata jorîn li ser hilgira yekane bi heşa herikînê belav dike.

`MacTunQueue` dema ku vedibe, nîşanên taybet ên `recvmsg_x` û `sendmsg_x` lê dibinê:

- Dema ku nîşan bigihêjin, gotineke tenê heta 64 pakê dilerîne.
- Dema ku sandbox nîşanê veşêre, bi xwe vegerîne ser `recvmsg` / `sendmsg` ya pakê tenê.

Cihên wergirtinê pakên hewzê pêş-xêncarî dikin; iovec-a duyem rasterast nava pakê nişan dide, ya yekem jî qada scratch a malbata protokolê ya 4-byte. Kernal piştî nivîsandinê tenê dirêjahiya rastîn bi kar tîne, nekopya nake, nesifir nake.

Her cihê şandinê nîşana malbata IPv6 vegerzîne, piştre bi du parçeyên iovec vediguhêze; goralek wergirtinê van cihên scratch dorpêşê, lewma her şandinê dinya li ser wan dinivîse.

Hilgirê vala bi çavdêriya amadebûna kqueue ya `hio` rawest dide; hilgir ku pakê wergirtine çend hevrikê rasterast dike piştre rawest dide. Bê `hio` dema ku dimeşe `NotSupported` vedigere.

Dirêjahiya çarçoveya ku cihê wergirtinê dikare bigire bi bloka hewzê kêmkirina sernav û dewê veqetandî tê diyarkirin, lewma `mtu_bound` dibe ku ji mezinahiya blokê biçûktir be; çarçoveyên ji sînorê derbasiyî nayên wergirtin.

### Dola kontrolê

`MacTunCtl` destpêkirin-rawestandina raster, MTU, navnîşên IPv6 û rênamekirinê birêve dike:

- Nîşanên raster û MTU bi `SIOCGIFFLAGS` / `SIOCSIFMTU` derbasî dibin.
- Navnîş bi `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` derbasî dibin, dema zêdekirinê bi `IN6_IFF_NODAD` re.
- Rênamekirin bi `RTM_ADD` / `RTM_DELETE` li ser soketa `PF_ROUTE`.

Guhertina pêşgotinê ya navnîşê pêşî forma kevn jê dibe û piştre nû tê zêdekirin, ji ber ku Darwin alias-a duyem qebûl dike lê maskeya kevn diparêze. Jêbirina navnîşê rêzên rênamekirina kernalê naguhêre, tenê çavkanîya bijêrkirî ya girtî di snapshotê de sifir dike: kernal rêzê diparêze û destûya sîstemê dide ku çavkaniyek din hilbijêre; nûnivîsandin bi rastî dibe ku rêname jê bibe.

Dema guhertina pêşgotinê ya navnîşê, rênameyên girtî pêşî tên girtin, piştî vegerandina navnîşê vegerdin:

- Jêbira ne serkeftî: snapshot forma bê-çavkanî dibe.
- Jêbira serkeftî lê zêdekirina dubare bi çavkanî ne serkeftî: hewlê dawî rênameke bê-çavkanî zêde dike da ku çala reş a armancê qeyde bike; tenê dema vê vegera jî ne serkeftî be ew rêz ji snapshotê tê jêbirin.

Snapshota rênameyê ji bo her pêşgotina armancê tenê yek rêz diparêze, ji ber ku soketa rênamekirinê bi armanc û maskeyê texmîn dike. Dema zêdekirinê `EEXIST` dît, wateya rênameke din xwedî wê pêşgotinê ye, lê garantî nake ku ji vê destê hatiye sazkirin, lewma di snapshotê de nayê tomarkirin; jêbirin jî tenê armancên di snapshotê de tomarkirî dide xwarin, da ku ji jêbirina rastê rênameyên xwe yên hostê dûr bikeve.

## Bikaranîn

`utun` navê yekîneyê ji hêla kernalê ve tê belavkirin, lewma pêşî hilgirê veke da ku navê bistîne, piştre nav, MTU û sînorê jorînê yê ku hilgirê dikare bigire bide dola kontrolê:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Dola kontrolê pêşî MTU bi kar tîne û rasteryê destpêke.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Şandin-vegunandina pakeyan wekî paşxaneyên din e:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Îcaze

Çêkirina soketa kontrolê ya `utun`, guhertina nîşanên raster û MTU, zêdekirin/jêbirina navnîş û rênameyê hemî îcaze ya root dixwaze.

Dema îcaze ne bes be, xeletî wekî `TunError::PermissionDenied` tê veguherandin. Crate bi xwe bilind nake; dema ku wekî xizmeta sîstemê an bi bilindkirinê were meşandin, dikare bi taybetmendiya `hot` a `itun` û [elev](https://crates.io/crates/elev) were bikaranîn.

## Raster

### `MacTunQueue::open`

Li gorî `TunCfg` hilgirek `utun` vedike. Navê vala an `utun` destûya kernalê dide ku yekîne belav bike, `utun<N>` yekîneya diyarkirî dixwaze. Sazkirina ne-asa, geometriya wergirtinê nayê nav bloka hewzê an soceta sazkirinê ne serkeftî dema xeletî vedigere; ne-serkeftina rêkûpêkkirina tamponê bandorê li vekirinê nake.

### `MacTunQueue::name`

Navê rasteryê ku kernal nîşan kiri vedigere.

### `MacTunQueue::mtu_bound`

MTU-ya herî mezin a ku bi bloka hewzê ya nûn û dewê veqetandî dikare were wergirtin vedigere. Dola kontrolê wê bikar tîne da ku MTU-ya ku dema wergirtinê dê kurt were qeyde bike red bike.

### `MacTunCtl::open`

Dola kontrolê vedike, MTU bi kar tîne û rasteryê destpêke. `max_mtu` bi gelemperî wekî `queue.mtu_bound()` tê dayîn; MTU-ya ji herî kurt a IPv6 biçûktir `InvalidMtu` vedigere, ji sînorê derbas `NoSpace`.

### Karberiya `TunCtl` a `MacTunCtl`

`name`, `if_idx`, `mtu`, `set_mtu`, zêdekirin/jêbirina navnîş û rênameyê û ve-xwendin peyda dike. Jêbirina navnîş û rênameyê herdu idempotent in; rêname bi armancê texmîn dike.

## Pêwendî

- [itun_trait](https://crates.io/crates/itun_trait): hilgir, dola kontrolê û cureyên navnîş.
- [itun_pkt](https://crates.io/crates/itun_pkt): hewz, parçeyandina IPv6, kontrola miqdarê û qutkirin.
- [hio](https://atomgit.com/net3/hio): çavdêriya amadebûna kqueue ya ku taybetmendiya `watch` peyda dike.
- [libc](https://crates.io/crates/libc): soketên kontrolê yên Darwin, ioctl û peyamên rênamekirinê.

## Detayên pîvana lezê

${ ./bench/detail.md }
