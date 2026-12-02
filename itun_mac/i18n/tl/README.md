# itun_mac

Batch vector I/O at native BSD control backend para sa macOS `utun`.

Sa isang solong system call ng XNU na `recvmsg_x` / `sendmsg_x`, dadalhin ang hanggang 64 na data packet, at gamit ang dalawang `iovec` upang ihati ang 4-byte protocol family header at IPv6 payload; sa receive path, hindi inilalipat at hindi rin pinapa-zero ang payload.

Ang control plane ay direktang gumagamit ng BSD `ioctl` at `PF_ROUTE` routing message; hindi nagpapatupad ng `ifconfig` o `route` process.

## Pagsusuri ng Performance

${ ./bench.md }

## Pangunahing Kakayahan

### Batch I/O

Isang `utun` control socket ay isang queue, anuman ang bilang ng na-configure na queue; kung kinakailangan ng multi-core, ang upper layer ang gagawa ng fan-out base sa flow hash sa iisang queue.

Ang `MacTunQueue` ay nagsusukod ng mga private symbol na `recvmsg_x` at `sendmsg_x` tuwing binubuksan ito:

- Kung available ang symbol, isang tawag ay magdadala ng hanggang 64 na pakete.
- Kapag tinatago ng sandbox ang symbol, awtomatikong babalik sa isang `recvmsg` / `sendmsg` bawat pakete.

Ang receive slot ay may pre-allocated na pool packet; ang ikalawang iovec ay direktang tumutukoy sa packet payload, ang unang iovec naman ay tumutukoy sa 4-byte protocol family scratch area. Pagkatapos mag-write ang kernel, isusubmit lang ang actual na laki; walang pag-copy, walang pag-zero-clear.

Bawat send, ibubalik ang IPv6 family marker ng bawat slot, at gagamitan ng dalawang iovec ang pagpadala; isang receive round ay susubok sa mga scratch slot na ito, kaya't bawat send ay muling isusulat.

Ang empty queue ay magpa-hold gamit ang kqueue readiness wait ng `hio`; ang queue na kabutihan lang ay magre-retry muni-muni ng mabilis bago magpa-hold. Kung wala ang `hio` runtime, ibabalik ang `NotSupported`.

Ang frame length na kayang i-hold ng receive slot ay tinatakda ng pool block na binawasan ang header at tail reservation, kaya't maaaring mas mababa ang `mtu_bound` kaysa sa block size; ang mga frame na lumalampas sa hanggan ay hindi matatanggap.

### Control Plane

Ang `MacTunCtl` ay kumokontrol ng interface up/down, MTU, IPv6 address at routing:

- Ang interface flags at MTU ay pamamagitan ng `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Ang address ay pamamagitan ng `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, kasama ang `IN6_IFF_NODAD` sa pagdaragdag.
- Ang routing ay pamamagitan ng `RTM_ADD` / `RTM_DELETE` sa `PF_ROUTE` socket.

Sa pagpalit ng prefix ng address, unang tanggalin ang lumang anyo bago magdagdag, dahil tinatanggi ng Darwin ang pangalawang alias pero inaalis ang lumang mask. Ang pagtatanggal ng address ay hindi nag-aaral ng kernel routing entry; naglilinis lang ng pinned preferred source sa snapshot: ang kernel ay mananatili ang entry at pagpili ng ibang source address ng sistema; ang pag-rewrite naman ay maaaring tanggalin ang route.

Sa pagpalit ng prefix ng address, ang route na nakapin dito ay mauna ang ma-capture, at pagkatapos ang pagbalik ng address, ma-reinstall:

- Kung nabigo ang pagtatanggal: baguhin ang snapshot sa anyong walang source.
- Kung matagumpay ang pagtatanggal pero nabigo ang pag-re-add na may source: subukang mag-re-add ng isang route na walang source upang maiwasan ang destination black hole; lamang kung nabigo rin ang fallback na ito ay matatanggal ang entry sa snapshot.

Ang routing snapshot ay may isang entry lang bawat destination prefix, dahil ang routing socket ay sumusukat base sa destination at mask. Kapag nakita ang `EEXIST`, nangangahulugan na may route na ang prefix na iyon, pero hindi garantiyang galing sa current handle, kaya't hindi itinatala sa snapshot; ang pagtatanggal naman ay ipinadala lamang ang mga destination na naka-record sa snapshot, upang maiwasan ang pagtanggal ng sariling route ng host.

## Paggamit

Ang `utun` ay inia-assign ng kernel ang unit name, kaya't buksan muna ang queue para makuha ang name, at ipasa ang name, MTU at maximum bound ng queue sa control plane:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Ang control plane ay unaang mag-apply ng MTU at mag-up ng interface.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Ang pagpadala at pagtanggap ng packet ay katulad ng ibang backend:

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

## Permision

Ang paggawa ng `utun` control socket, pagbabago ng interface flags at MTU, pagdagdag at pagtatanggal ng address at route ay nangangailangan ng root permission.

Kapag kulang ang permission, ang error ay imap sa `TunError::PermissionDenied`. Hindi nangangailangan ang crate ng privilege escalation; kung kinakailangang pataas ng privilege o gagana bilang system service, maaaring gamitin ang `hot` feature ng `itun` kasama ang [elev](https://crates.io/crates/elev).

## Interface

### `MacTunQueue::open`

Buksan ang isang `utun` queue ayon sa `TunCfg`. Ang empty name o `utun` ay ipinapa-assign sa kernel na mag-unit, `utun<N>` ay hinihiling ang tiyak na unit. Kapag invalid ang configuration, ang receive geometry ay hindi kakapit sa pool block, o nabigo ang socket setup, ibabalik ang error; ang buffer tuning failure ay hindi naaapektuhan ang pagbubukas.

### `MacTunQueue::name`

Ibabalik ang interface name na inia-assign ng kernel.

### `MacTunQueue::mtu_bound`

Ibabalik ang maximum MTU na matatanggap base sa current pool block at reservation. Ginagamit nito ng control plane ang pagsuko ng MTU na ma-truncate sa pagtanggap.

### `MacTunCtl::open`

Buksan ang control plane, mag-apply ng MTU at mag-up ng interface. Ang `max_mtu` ay karaniwang naiaabot ang `queue.mtu_bound()`; MTU na mas mababa sa minimum ng IPv6 ay ibabalik ang `InvalidMtu`, mas mataas sa hangganan ay `NoSpace`.

### Implementasyon ng `TunCtl` ng `MacTunCtl`

Nagpapakita ng `name`, `if_idx`, `mtu`, `set_mtu`, pagdagdag at pagtatanggal ng address at route, at pagbubalik. Ang pagtatanggal ng address at route ay idempotent; ang route ay sumusukat base sa destination.

## Mga Kagamitan

- [itun_trait](https://crates.io/crates/itun_trait): queue, control plane at address type.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6 parsing, checksum at segmentation.
- [hio](https://atomgit.com/net3/hio): kqueue readiness wait na ibinibigay ng `watch` feature.
- [libc](https://crates.io/crates/libc): Darwin control socket, ioctl at routing message.

## Detalye ng Pagsusuri ng Performance

${ ./bench/detail.md }
