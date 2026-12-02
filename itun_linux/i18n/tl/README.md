# itun_linux

Linux na natibog na multi-queue at offload na pang-akselerasyon na TUN backend.

Sa pamagitan ng `IFF_MULTI_QUEUE`, inaakibat ang indibidwang queue descriptor para bawat core; sa pamagitan ng `IFF_VNET_HDR`, pinagbabasa-pagsasulat in-situ ang virtio offload header sa reserved na bahagi ng packet header; at sa pamagitan ng natibong `AF_NETLINK`, pinamamahalaan ang mga IPv6 address at route.

Angkop para sa paggawa ng per-core exclusive queue, pag-require ng GSO/GRO offload at mababang system call overhead ng overlay network o forwarding program sa Linux.

## Pagsusuri ng Pagganap

${ ./bench.md }

## Pangunahing Kakayahan

### Mga Device at Queue

Ang `LinuxTun::open` ay lumilikha ng isang TUN interface at nagbabalik ng control handle at mga queue na buksan ayon sa configured na bilang. Ang unang queue ang may tungkuling gumawa ng interface at pigawanin ng kernel ang pangalan; ang ibang mga queue ay naka-attach sa iisang interface. Ang hangganan ng bilang ng queue ay 256.

Kapag naka-enable ang `vnet_hdr`, bawat queue ay nagbabasa-pagsasulat ng 10-byte na `virtio_net_hdr` sa reserved na bahagi ng packet header; kailangan ng header reservation na kahigit 10 bytes.

Ininintindi ang mga offload capability kapag nabubuksan ang device:

- Hihingi ang `TUN_F_CSUM`, `TUN_F_TSO6`, at `TUN_F_USO6`.
- Kapag tumanggi ang lumang kernel sa `TUN_F_USO6`, bumubalik lamang sa TCP offload; ang device ay muling magbubukas pa rin. Ang `LinuxTunCtl::udp_gso` ay umuulit kung available ang UDP segmentation offload.
- Kapag naka-disable ang `vnet_hdr`, pinapatalsik ang device-level offload mask upang maiwasan ang persistent interface na gumamit ng configuration ng nakaraang process.

Kapag nabubuksan, ginagamit ang `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` upang iwasan ang device aggregation limit sa "pool block − header reservation − tail reservation", upang maiwasan ang walang carrier pagkatapos ng aggregation na maitaas 64 KiB. Kapag tumanggi ang lumang kernel sa attribute na ito, nilalampas lamang; ang tanging mawala ay iisang aggregation na malapit sa limit, at hindi ito naaapektuhan ang pagbuksan.

### Pag-angat ng Packet

Binubuksan ang queue descriptor gamit ang `O_NONBLOCK`. Bawat pag-angat ng packet, isang beses lamang ang non-blocking read; ang empty na queue ay ipinagbibigay ang descriptor sa `wait_raw_fd` ng `hio`, at pagkatapos naka-ready ay muling mababasa, walang busy-wait polling.

Kapag naka-enable ang `vnet_hdr`, ginagamit ang `readv` na may dalawang segmento: ang unang segmento ay direktang nagbabasa sa reserved na bahagi ng packet header, ang pangalawang segmento ay nakapunta sa isang reusable na 64 KiB overflow buffer. Ang GSO super packet na lampas sa unang iovec ay isang beses lamang kopyado sa pool block na kayang akumodahan, tapos normal na isasumite.

Pagkatapos matanggap ang packet:

- Pinapaluhod ang virtio header, tinatanggal ang 10-byte na frame; ang hindi ma-parse na frame ay direktang tinatapon.
- Ang mga pakete na may GSO descriptor ay hinahati ayon sa queue geometry sa ordinaryong mga segmento; kapag nabigo ang paghahati, inu-undo ang mga naipong segmento.
- Ang mga pakete na may `needs_csum` ay pinapawala nang in-situ ang checksum at binubura ang flag.
- Ginagawa ang link-local/multicast filtering ayon sa destination address, tapos inuulit ang flow hash.

Ang queue na bagong natanggap ang packet ay gagawa ng ilang paagad na retry bago huminto para maghintay, upang bawasan ang isang scheduling round-trip bawat batch; ang idle na queue ay humihinto agad pagkatapos ng unang empty read.

Kapag wala ang `hio` runtime, ang queue ay bumubalik ng `NotSupported` at hindi pumapanganak.

### Pagpapadala ng Packet

Kapag hindi naka-enable ang `vnet_hdr`, gamit muna ang `wire_ready` upang i-rewrite ang GSO at mga pakete na kailangan pa ng checksum ng ordinaryong wire-ready na packet.

Kapag naka-enable ang `vnet_hdr`:

- Tinatanggal muna ang mga bad descriptor na tutanggi ng kernel, upang maiwasan ang isang packet na pagkabalot ng buong write round.
- Kapag may kahigit na dalawang packet sa batch, ginagawa ang same-flow coalescing: ang maliit na mga segmento ay pinagsasama sa super packet, at isang beses lamang na hinahati ng kernel.
- Ang UDP coalescing ay pinagagandang lamang kapag matagumpay ang `TUN_F_USO6` negotiation.
- Bawat packet, ginagamit ang resident na 10-byte scratch header para sa `writev`, hindi binabago ang orihinal na packet.

Kapag nakasandal sa `EAGAIN` sa pagpapadala, humihinto at naghihintay hanggang sa mag-ready ang write. Ang partial write ay ibig sabihin ang bahagi ng bytes ay nasa-wire na; ang packet ay tinatapos kasama ang error at hindi muling ipinapadala.

### Control Plane

Ang `LinuxTunCtl` ay nagdadagdag at nagtatanggal ng IPv6 address at static route gamit ang natibong `AF_NETLINK`, hindi tinatawag ang `ip` o `ifconfig`.

- Kapag inia-inject ang address, pinagagandang ang `IFA_F_NODAD` upang mabayan ang duplicate address detection delay.
- Ang address at route snapshot ay pinapanalita pagkabuksan, pag-toggle ng interface, at sa prefix conflict. Ang ordinaryong pagdagdag ay base sa kernel confirmation; pagkatapos ng pagtatanggal ng address, muling binabasa ang route snapshot dahil pinagsasama ng kernel ang pag-ungkop ng preferred source ng pinned route.
- Bawat address ay may isang prefix lamang; ang ibang prefix ng iisang address ay tinatanggal muna bago madagdag, at ang pagtatanggal ay pinapanatalsik ang preferred source ng pinned route.
- Ang metric na `0` ay ini-normalize sa kernel default priority na `1024`.
- Tinatanggal lamang ang mga route na nakatala sa snapshot; ang mga route na may parehong destination na gawa ng system o ibang process ay hindi sasagabalangin.
- Kapag pinuputol ang offload, pinapatalsik ang device mask.

## Paggamit

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Kailangan ang interface na nasa up state bago makapaganap ang mga address at route.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Hindi na-negotiate ng kernel ang UDP segmentation offload; ang sender side ay hindi mag-coalesce ng UDP datagram.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Bawat queue ay dapat akinit sa sariling core; dito lang pinapakita ang single-queue packet receive call.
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

Control plane add/remove address at route:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Kailangan ang preferred source na naka-declare na sa interface na ito.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Mga Karapatan

Ang pagbubukas ng `/dev/net/tun`, `TUNSETIFF`, pagbabago ng interface MTU at flags, at pagdagdag-pagtatanggal ng address at route gamit ang netlink ay nangangailangan ng `CAP_NET_ADMIN`, karaniwang pinagana gamit ang root.

Kapag kulang ang karapatan, ang OS error ay inilalipat sa `TunError::PermissionDenied`. Ang crate ay hindi nagsasagawa ng privilege escalation; kung kailangan ito o pagiging service, maaaring gamitin ang `hot` feature ng `itun` kasama ang [elev](https://crates.io/crates/elev).

## Mga Interface

### `LinuxTun::open`

Lumilikha ng device at nagbabalik ng `(LinuxTunCtl, Vec<LinuxTunQueue>)`. May error kung maling configuration, ang queue count ay lampas sa 256, ang header reservation ay hindi kaya ang virtio header, ang geometry ay lampas sa pool block, o nabigo ang OS call.

### `LinuxTunQueue`

Nag-iimplement ng `TunQueue<Batch = PktBatch>`, nag-aalok ng `queue_idx`, `recv_batch`, `send_batch`. Bawat queue ay dapat akinit sa sariling core.

### `LinuxTunCtl::set_up`

Ginagamit ang `SIOCGIFFLAGS` / `SIOCSIFFLAGS` upang i-toggle lamang ang `IFF_UP`, pinapanatili ang ibang mga flag, at pinapanalita ang address at route snapshot.

### `LinuxTunCtl::udp_gso`

Umulit kung tinitanggap ng device ang `TUN_F_USO6`. Kapag totoo lamang, ang sender side ang mag-coalesce ng UDP segments.

### Implementasyon ng `TunCtl` ng `LinuxTunCtl`

Nag-aalok ng `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. Hindi maaaring tumama ang MTU sa open value; ang address at route deletion ay nakabatay sa device identity match; kung wala na, itinuturing na tagumpay.

## Mga Dependency

- [itun_trait](https://crates.io/crates/itun_trait): queue, control plane, at address types.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6 parsing, checksum, at GRO/GSO.
- [hio](https://atomgit.com/net3/hio): file descriptor ready-wait gamit ang `watch` feature.
- [libc](https://crates.io/crates/libc): TUN ioctl at netlink system calls.

## Mga Detalye ng Pagsusuri ng Pagganap

${ ./bench/detail.md }
