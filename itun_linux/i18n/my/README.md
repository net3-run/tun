# itun_linux

Linux native multi-queue နှင့် offload acceleration ပါသော TUN backend။

`IFF_MULTI_QUEUE` ဖြင့် core တစ်ခုစီအတွက် independent queue descriptor ကို bind လုပ်ပြီး၊ `IFF_VNET_HDR` ဖြင့် packet header reserved area ထဲတွင် virtio offload header ကို in-place read/write လုပ်ကာ၊ native `AF_NETLINK` ဖြင့် IPv6 address နှင့် route များကို manage လုပ်သည်။

Linux ပေါ်တွင် per-core exclusive queue များကို build လုပ်ရန်၊ GSO/GRO offload နှင့် system call overhead နိမ့်သော overlay network သို့မဟုတ် forwarding program များအတွက် သင့်တော်သည်။

## Performance evaluation

${ ./bench.md }

## Core capabilities

### စက်ပစ္စည်းများနှင့် Queue များ

`LinuxTun::open` သည် TUN interface တစ်ခုကို create လုပ်ပြီး control handle နှင့် configured count အလိုက် open လုပ်ထားသော queue များကို return လုပ်သည်။ ပထမ queue သည် interface ကို create လုပ်ပြီး kernel က name assign လိုက်ပေးသည်။ ကျန် queue များသည် same interface သို့ attach လုပ်သည်။ Queue count upper limit သည် 256 ဖြစ်သည်။

`vnet_hdr` ကို enable လုပ်ထားပါက queue တစ်ခုစီသည် packet header reserved area ထဲတွင် 10-byte `virtio_net_hdr` ကို read/write လုပ်သည်။ Header reservation သည် minimal 10 bytes အနည်းဆုံး ဖြစ်ရမည်။

Device ကို open လုပ်ရင်း offload capabilities များကို negotiate လုပ်သည် -

- `TUN_F_CSUM`၊ `TUN_F_TSO6` နှင့် `TUN_F_USO6` ကို request လုပ်သည်။
- Old kernel များက `TUN_F_USO6` ကို reject လုပ်ပါက TCP offload-only သို့ fallback လုပ်သည်။ Device သည် normal မှာ open လုပ်နိုင်ဆဲဖြစ်သည်။ `LinuxTunCtl::udp_gso` သည် UDP segmentation offload available ဖြစ်မဖြစ်ကို report လုပ်သည်။
- `vnet_hdr` ကို disable လုပ်ပါက device-level offload mask ကို zero out လုပ်ပြီး persistent interface များက previous process ၏ config ကို inherit လုပ်တာ ကာကွယ်သည်။

Open လုပ်ရင်း `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` ဖြင့် device aggregation upper limit ကို "pool block − header reservation − tail reservation" သို့ cap လုပ်ပြီး 64 KiB အနီးက aggregation read များက carrier မရှိတော့တာ ကာကွယ်သည်။ Old kernel များက property ဤကို accept မလုပ်ပါက skip လုပ်ပြီး limit အနီးက aggregation တစ်ခုသာ lose လုပ်သည်။ Open လုပ်တာကို impact မပြုသည်။

### Packet receiving

Queue descriptor များကို `O_NONBLOCK` ဖြင့် open လုပ်ထားသည်။ Receive attempt တစ်ခုစီသည် non-blocking read တစ်ကြိမ်သာ လုပ်သည်။ Empty queue များသည် descriptor ကို `hio` ၏ `wait_raw_fd` သို့ hand လုပ်ပြီး ready ဖြစ်မှ read ပြန်လုပ်သည်။ Busy-polling မရှိပါ။

`vnet_hdr` ကို enable လုပ်ထားပါက two-segment `readv` ကို အသုံးပြုသည်။ ပထမ segment သည် packet header reserved area ထဲသို့ direct read လုပ်ပြီး၊ ဒုတိယ segment သည် reusable 64 KiB overflow buffer သို့ connect လုပ်သည်။ First iovec ကို overpass လုပ်သော GSO superpacket များသည် hold လုပ်နိုင်သော pool block သို့ copy တစ်ကြိမ်သာ လုပ်ပြီး normal မှာ submit လုပ်သည်။

Packet ရရှိပြီးနောက် -

- Virtio header ကို decode လုပ်ပြီး 10-byte framing ကို strip လုပ်သည်။ Parse မလုပ်နိုင်သော framing များကို direct မှာ discard လုပ်သည်။
- GSO descriptor ပါသော packet များကို queue geometry အရ normal segment များအဖြစ် split လုပ်သည်။ Split fail ဖြစ်ပါက append လုပ်ထားသော segment များကို roll back လုပ်သည်။
- `needs_csum` ပါသော packet များကို in-place မှာ checksum ကို complete လုပ်ပြီး flag ကို clear လုပ်သည်။
- Destination address အရ link-local/multicast filtering လုပ်ပြီးနောက် flow hash ကို compute လုပ်သည်။

Packet များကို လတ်တလောရရှိထားသော queue များသည် suspend မတိုင်မီ immediate retry လက်ခန့်ခန့် လုပ်ပြီး batch တစ်ခုအတွက် scheduling round-trip တစ်ကြိမ်ကို ကျေရောက်စေသည်။ Idle queue များသည် ပထမ empty read ပြီးနောက် suspend လုပ်သည်။

`hio` runtime မရှိပါက queue များသည် `NotSupported` ကို return လုပ်ပြီး panic မဖြစ်ပါ။

### Packet sending

`vnet_hdr` ကို enable မလုပ်ထားပါက၊ `wire_ready` ဖြင့် GSO နှင့် pending checksum packet များကို wire ပေါ်တင်နိုင်သော regular packet များအဖြစ် rewrite လုပ်သည်။

`vnet_hdr` ကို enable လုပ်ထားပါက -

- Kernel က reject လုပ်မည့် bad descriptor များကို ပထမဆုံး ထုတ်ပစ်ပြီး packet တစ်ခုက write round တစ်ခုလုံးကို fail စေတာ ကာကွယ်သည်။
- Batch ထဲ packet နှစ်ခုအနည်းဆုံး ပါရှိပါက same-flow merging လုပ်ပြီး small segment များကို superpacket အဖြစ် combine လုပ်ကာ kernel ကို one-shot segmentation လုပ်ခိုက်သည်။
- UDP merging သည် `TUN_F_USO6` negotiation အောင်မြင်ပြီးနောက်သာ enable လုပ်သည်။
- Packet တစ်ခုချင်းစီတွင် resident 10-byte scratch header ကို `writev` အတွက် အသုံးပြုပြီး original packet ကို modify မလုပ်ပါ။

Send လုပ်ရင်း `EAGAIN` တွေ့ရပါက write ready တာကို စောင့်ရန် suspend လုပ်သည်။ Short write ဆိုတာက bytes တချို့က wire ပေါ်တင်ပြီးဖြစ်တာ ဆိုလိုသည်။ Packet အဲဒီ error နဲ့အတူ discard လုပ်သည်။ Retry မရှိပါ။

### Control plane

`LinuxTunCtl` သည် native `AF_NETLINK` ဖြင့် IPv6 address များနှင့် static route များကို add/remove လုပ်ပြီး `ip` သို့မဟုတ် `ifconfig` ကို call မလုပ်ပါ။

- Address များကို inject လုပ်ရင်း `IFA_F_NODAD` ကို enable လုပ်ပြီး duplicate address detection delay ကို skip လုပ်သည်။
- Address နှင့် route snapshot များကို open၊ interface up/down၊ prefix conflict များဖြစ်သည့်အခါ refresh လုပ်သည်။ Normal add များကို kernel confirmation ဖြင့် record လုပ်ပြီး၊ address ကို delete လုပ်ပြီးနောက် route snapshot ကို re-read လုပ်သည်။ Kernel သည် pinned route များ၏ preferred source ကို simultaneously unpin လုပ်လို့ဖြစ်သည်။
- Address တစ်ခုတွင် prefix တစ်မျိုးသာ maintain လုပ်သည်။ Same address အပေါ် prefix အခြားမျိုးရှိပါက ပထမဆုံး delete လုပ်ပြီးမှ add လုပ်သည်။ Delete လုပ်တာက pinned route များ၏ preferred source ကို clear လုပ်သည်။
- Metric `0` ကို kernel default priority `1024` သို့ normalize လုပ်သည်။
- Snapshot ထဲ record လုပ်ထားသော route များသာ delete လုပ်သည်။ System သို့မဟုတ် process အခြားများက establish လုပ်ထားသော same-destination route များကို accidental မှာ delete မလုပ်ပါ။
- Offload ကို disable လုပ်ပါက device mask ကို zero out လုပ်သည်။

## Usage

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Address နှင့် route များသည် interface သည် up state တွင်ရှိမှသာ effect ပြသသည်။
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Kernel သည် UDP segmentation offload ကို negotiate မလုပ်သေးပါ။ Sender သည် UDP datagram များကို merge မလုပ်ပါ။
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Queue တစ်ခုချင်းစီကို own core သို့ bind လုပ်သင့်သည်။ ဒီမှာ single-queue receive call ကိုသာ demonstrate လုပ်ထားသည်။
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

Control plane မှ address နှင့် route များကို add/remove လုပ်ခြင်း -

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Preferred source သည် interface ဤပေါ်တွင် declare လုပ်ပြီးသား address ဖြစ်ရမည်။
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Permissions

`/dev/net/tun` ကို open လုပ်ခြင်း၊ `TUNSETIFF`၊ interface MTU နှင့် flags ကို modify လုပ်ခြင်း၊ netlink ဖြင့် address နှင့် route များကို add/remove လုပ်ခြင်းတို့အားလုံး `CAP_NET_ADMIN` လိုအပ်သည်။ ပုံမှန်အားဖြင့် root အဖြစ် run လုပ်သည်။

Permission မလုံလောက်ပါက OS error များကို `TunError::PermissionDenied` သို့ map လုပ်သည်။ Crate သည် self-elevate မလုပ်ပါ။ Elevation သို့မဟုတ် service-ization လိုအပ်ပါက `itun` ၏ `hot` feature နှင့် [elev](https://crates.io/crates/elev) နဲ့အတူ အသုံးပြုနိုင်သည်။

## Interface

### `LinuxTun::open`

Device ကို create လုပ်ပြီး `(LinuxTunCtl, Vec<LinuxTunQueue>)` ကို return လုပ်သည်။ Config သည် invalid ဖြစ်ခြင်း၊ queue count သည် 256 ကို overpass ဖြစ်ခြင်း၊ header reservation သည် virtio header ကို hold မရခြင်း၊ geometry သည် pool block ကို overpass ဖြစ်ခြင်း၊ သို့မဟုတ် OS call fail ဖြစ်ခြင်းများတွင် error ကို return လုပ်သည်။

### `LinuxTunQueue`

`TunQueue<Batch = PktBatch>` ကို implement လုပ်ပြီး `queue_idx`၊ `recv_batch`၊ `send_batch` များကို provide လုပ်သည်။ Queue များကို independent core များအပေါ်တွင် bind လုပ်သင့်သည်။

### `LinuxTunCtl::set_up`

`SIOCGIFFLAGS` / `SIOCSIFFLAGS` ဖြင့် `IFF_UP` တစ်ခုတည်းကို toggle လုပ်ပြီး၊ flag အခြားများကို preserve လုပ်ကာ address နှင့် route snapshot များကို refresh လုပ်သည်။

### `LinuxTunCtl::udp_gso`

Device သည် `TUN_F_USO6` ကို accept လုပ်မလုပ်ကို report လုပ်သည်။ True ဖြစ်မှသာ sender သည် UDP segmentation ကို merge လုပ်သည်။

### `LinuxTunCtl` ၏ `TunCtl` implementation

`name`၊ `if_idx`၊ `mtu`၊ `set_mtu`၊ `add_addr`၊ `del_addr`၊ `addr_li`၊ `add_route`၊ `del_route`၊ `route_li`၊ `norm_route` များကို provide လုပ်သည်။ MTU သည် open value ထက် များမရပါ။ Address နှင့် route deletion ကို device identity ဖြင့် match လုပ်ပြီး၊ မရှိတော့ပါက success အဖြစ် consider လုပ်သည်။

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait) - queue များ၊ control plane နှင့် address type များ။
- [itun_pkt](https://crates.io/crates/itun_pkt) - pool၊ IPv6 parsing၊ checksum နှင့် GRO/GSO။
- [hio](https://atomgit.com/net3/hio) - `watch` feature မှ provide လုပ်သော file descriptor ready wait။
- [libc](https://crates.io/crates/libc) - TUN ioctl နှင့် netlink system call များ။

## စွမ်းဆောင်ရည်စမ်းသပ်မှုအသေးစိတ်

${ ./bench/detail.md }
