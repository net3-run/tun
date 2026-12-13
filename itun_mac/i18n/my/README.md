# itun_mac

macOS `utun` batch vector I/O နှင့် native BSD control backend။

XNU ၏ `recvmsg_x` / `sendmsg_x` single system call တစ်ကြိမ်ဖြင့် အများဆုံး 64 packet များကို move လုပ်ပြီး၊ `iovec` နှစ်ပိုင်းဖြင့် 4-byte protocol family header နှင့် IPv6 payload ကို သီးသန့်ခွဲထားသည်၊ receive path တွင် payload ကို move မလုပ်၊ zero-out မလုပ်။

Control plane သည် BSD `ioctl` နှင့် `PF_ROUTE` route messages တိုက်ရိုက်သုံးပြီး၊ `ifconfig` သို့မဟုတ် `route` process မများကို launch မလုပ်ပါ။

## Performance evaluation

${ ./bench.md }

## အဓိက functionality

### Batch I/O

`utun` control socket တစ်ခုသည် queue တစ်ခုတည်းသာ ဖြစ်ပြီး၊ configure ထားသော queue အရေအတွက်နှင့်မကြောင်းတူ၊ multi-core လိုအပ်လျှင် upper layer က single queue ပေါ်တွင် flow hash ဖြင့် fan-out လုပ်သည်။

`MacTunQueue` ကို open သောအခါ private symbols `recvmsg_x` နှင့် `sendmsg_x` ကို probe လုပ်သည်：

- Symbols များ available ဖြစ်ပါက၊ call တစ်ကြိမ်ဖြင့် အများဆုံး 64 packet များကို move လုပ်သည်။
- Sandbox သည် symbols များကို hide လုပ်ထားလျှင်၊ packet တစ်ခုလျှင် `recvmsg` / `sendmsg` ဖြစ်စေပြီး automatically fallback လုပ်သည်။

Receive slots များတွင် pool packets များကို pre-allocate လုပ်ထားပြီး၊ ဒုတိယ iovec သည် packet payload ထဲကို တိုက်ရိုက်ချည်ထားကာ၊ ပထမ iovec သည် 4-byte protocol family scratch area ထဲကို ချည်ထားသည်။ Kernel ရေးပြီးနောက်၊ actual length သာ commit လုပ်ပြီး၊ copy မလုပ်၊ zero-out မလုပ်။

Slot တစ်ခုစီအတွက် send မမီမီ IPv6 family marker ကို ပြန် restore လုပ်ပြီး၊ `iovec` နှစ်ပိုင်းဖြင့် send လုပ်သည်；receive round တစ်ကြိမ်က ဤ scratch slots များကို overwrite လုပ်သဖြင့်၊ send တစ်ကြိမ်စီတွင် rewrite လုပ်သည်။

Queue များ ဖုတ်နေလျှင် `hio` ၏ kqueue ready wait ဖြင့် suspend လုပ်သည်；just received packets များရှိသည့် queue များက suspend မမီ immediate retry အနည်းငယ် လုပ်သည်။ `hio` runtime မရှိလျှင် `NotSupported` ကို return လုပ်သည်။

Receive slot တစ်ခုက ခံနိုင်သည့် frame length သည် pool block မှ header နှင့် tail reservation ကို ဖြစ်သောကြောင့် `mtu_bound` သည် block size ထက် နည်းနိုင်သည်；limit ထက်သွားသည့် frames များကို receive မလုပ်နိုင်ပါ။

### Control plane

`MacTunCtl` သည် interface start/stop၊ MTU၊ IPv6 addresses နှင့် routes များကို manage လုပ်သည်：

- Interface flags နှင့် MTU များသည် `SIOCGIFFLAGS` / `SIOCSIFMTU` ဖြင့် ဖြတ်သန်းသည်။
- Addresses များသည် `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` ဖြင့် ဖြတ်သန်းပြီး၊ add လုပ်သည့်အခါ `IN6_IFF_NODAD` ဖြင့် လိုက်ညီသည်။
- Routes များသည် `PF_ROUTE` sockets ပေါ်ရှိ `RTM_ADD` / `RTM_DELETE` ဖြင့် ဖြတ်သန်းသည်။

Address ၏ prefix ပြောင်းလိုလျှင် အရှေ့က shape ကို အရင် delete ပြီးမှ add လုပ်သည်，Darwin က secondary alias ကို accept လုပ်ပေမယ့် old mask ကို retain လုပ်သောကြောင့် ဖြစ်သည်။Address ကို delete လုပ်ခြင်းသည် kernel route entry များကို rewrite မလုပ်ဘဲ၊ snapshot တွင် သက်ဆိုင်သော preferred source ကိုသာ clear လုပ်သည်：kernel သည် entry ထိုကို retain လုပ်ပြီး system ကို အခြား source address ရွေးခွင့်ပေးသည်，rewrite လုပ်သည့်အခါ route ကို delete သွားနိုင်သဖြင့် ဖြစ်သည်။

Address ၏ prefix ပြောင်းသည့်အခါ၊ သက်ဆိုင်သော routes များကို အရင် capture လုပ်ပြီး၊ address ပြန် install ဖြစ်မှ reinstall လုပ်သည်：

- Delete မအောင်မြင်ပါက：snapshot ကို source-မရှိသော shape ပြောင်းလိုက်သည်။
- Delete အောင်မြင်ပေမယ့် source ဖြင့် ပြန် add မအောင်မြင်ပါက：source-မရှိသော route တစ်ခုကို best-effort ဖြင့် ပြန် add လုပ်ပြီး destination blackhole ကို ခဏတားထားသည်；ဤ fallback ကပါ မအောင်မြင်မှသာ snapshot တွင် entry ထိုကို remove လုပ်သည်။

Route snapshot တွင် destination prefix တစ်ခုလျှင် entry တစ်ခုတည်းသာ retain လုပ်သည်，route socket သည် destination + mask ဖြင့် match လုပ်သောကြောင့် ဖြစ်သည်။Add လုပ်ရင်း `EEXIST` ပြီဆိုရင်，ထို prefix ကိုယ်ပိုင် route ရှိပြီးဖြစ်သော်လည်း，ဤ handle က install လုပ်ထားကြောင်း confirm မလုပ်နိုင်သဖြင့် snapshot တွင် record မလုပ်ပါ；delete လုပ်သည့်အခါ snapshot တွင် record ထားသည့် destinations များသာ send လုပ်ပြီး，host ကိုယ်ပိုင် routes များကို မလွဲချက်မရှိ delete မသွေစေရန် ဖြစ်သည်။

## အသုံးပြုနည်း

`utun` unit names များသည် kernel က allocate လုပ်သောကြောင့်，queue ကို အရင် open လုပ်ပြီး name ကို ရယူကာ，name၊ MTU နှင့် queue က ခံနိုင်သည့် upper limit ကို control plane သို့ pass လုပ်သည်：

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Control plane သည် MTU ကို အရင် apply လုပ်ပြီး interface ကို up လုပ်သည်။
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Packet I/O သည် အခြား backends များနှင့် တူညီသည်：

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

## Permission များ

`utun` control socket ကို create လုပ်ခြင်း，interface flags နှင့် MTU ကို modify လုပ်ခြင်း，addresses နှင့် routes များကို add/remove လုပ်ခြင်းတို့အားလုံးအား root permission လိုအပ်သည်။

Permission မလုံလောက်ပါက，errors များကို `TunError::PermissionDenied` သို့ map လုပ်သည်။crate သည် ကိုယ်တိုင် privilege မတင်ပါ；system service အဖြစ် run လုပ်ရခြင်း သို့မဟုတ် privilege တင်ရခြင်း လိုအပ်လျှင်，`itun` ၏ `hot` feature နှင့် [elev](https://crates.io/crates/elev) ကို သုံးနိုင်သည်။

## Interface

### `MacTunQueue::open`

`TunCfg` အရ `utun` queue တစ်ခုကို open လုပ်သည်။Name ဖုတ်နေသော်သို့မဟုတ် `utun` ဆိုရင် kernel က unit ကို allocate လုပ်စေပြီး，`utun<N>` ဆိုရင် specific unit ကို request လုပ်သည်။Config မှားယွင်းသည့်အခါ，receive geometry က pool block တွင် fit မပြည့်သည့်အခါ，သို့မဟုတ် socket setup မအောင်မြင်သည့်အခါ error များကို return လုပ်သည်；buffer tuning မအောင်မြင်ခြင်းက open ကို ထိခိုက် မစေပါ။

### `MacTunQueue::name`

Kernel က allocate လုပ်ထားသော interface name ကို return လုပ်သည်။

### `MacTunQueue::mtu_bound`

လက်ရှိ pool block နှင့် pre-reserve လုပ်ထားသည့် maximum receivable MTU ကို return လုပ်သည်။Control plane သည် receive တွင် truncate ဖြစ်မည့် MTU များကို reject လုပ်ရန် သုံးသည်။

### `MacTunCtl::open`

Control plane ကို open လုပ်ပြီး，MTU ကို apply လုပ်ကာ，interface ကို up လုပ်သည်။`max_mtu` သည် ပုံမှန်အားဖြင့် `queue.mtu_bound()` ကို pass လုပ်သည်；MTU သည် IPv6 minimum ထက်နည်းပါက `InvalidMtu` ကို return လုပ်ပြီး，limit ထက်ပိုပါက `NoSpace` ကို return လုပ်သည်။

### `MacTunCtl` ၏ `TunCtl` implementation

`name`၊ `if_idx`၊ `mtu`၊ `set_mtu`၊ address နှင့် route add/remove နှင့် readback များကို provide လုပ်သည်။Address နှင့် route deletion များသည် နှစ်ခုလုံး idempotent ဖြစ်သည်；routes များသည် destination ဖြင့် match လုပ်သည်။

## Dependency များ

- [itun_trait](https://crates.io/crates/itun_trait)：queue၊ control plane နှင့် address types များ။
- [itun_pkt](https://crates.io/crates/itun_pkt)：pool၊ IPv6 parsing၊ checksums နှင့် segmentation များ။
- [hio](https://atomgit.com/net3/hio) က `watch` feature မှ ပေးထားသော kqueue readiness waiting ဖြစ်သည်။
- [libc](https://crates.io/crates/libc)：Darwin control socket၊ ioctl နှင့် route messages များ။

## Performance evaluation ချိတ်ဆက်

${ ./bench/detail.md }
