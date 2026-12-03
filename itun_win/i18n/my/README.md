# itun_win

Windows Wintun ၏ မျှဝေအသုံးပြုသော မေမိုရီ ring နှင့် IP Helper ထိန်းချုပ်မှု backend။

`wintun.dll` ကို dynamic load လုပ်ပြီး၊ read event ကို `hio` ၏ IOCP wait-packet ယန္တရားသို့ ချိတ်ဆက်ကာ shared ring နှင့် pool packet အကြား လိုအပ်သည့် ကူးယူမှုတစ်ကြိမ်ကို ပြီးစီးစေသည်။

Control plane သည် interface LUID အလိုက် IP Helper ကို ခေါ်ဆိုပြီး MTU ကို သတ်မှတ်၊ duplicate address detection ကို ပိတ်ကာ IPv6 လိပ်စာများနှင့် route များကို စီမံခန့်ခွဲသည်။

## စွမ်းဆောင်ရည် အကဲဖြတ်ချက်

${ ./bench.md }

## အဓိက လုပ်ဆောင်နိုင်စွမ်းများ

### Wintun ကို dynamic binding လုပ်ခြင်း

`Wintun` သည် ပထမဆုံးအသုံးပြုချိန်တွင် library ကို load လုပ်ပြီး entry point အားလုံးကို resolve လုပ်ကာ၊ hot path တွင် function pointer များကိုသာ ခေါ်ဆိုသည်။

မူလအတိုင်း load လုပ်သည့် အစဉ်လိုက်:

1. Environment variable `ITUN_WINTUN_DLL` တွင် သတ်မှတ်ထားသော လမ်းကြောင်း။
2. Executable file ရှိရာ directory ထဲတွင်ရှိသော `wintun.dll`။
3. System ၏ မူလ ရှာဖွေမှုအစဉ်လိုက်။

ပထမ အဆင့်နှစ်ဆင့်ကို ဦးစွာလုပ်ဆောင်ရခြင်းမှာ မသမာသော `PATH` entry များက DLL ကို file name အရင်းဖြင့်သာ hijack လုပ်ခြင်းကို တားဆီးရန်ဖြစ်သည်။ Default search ကို လုံးဝရှောင်ရှားလိုပါက deployment တွင် environment variable ကို သတ်မှတ်ခြင်း သို့မဟုတ် DLL ကို executable file အနားတွင် ထားရှိခြင်း ပြုလုပ်သင့်သည်။

အမည်တူ adapter ရှိပြီးသားဆိုလျှင် တိုက်ရိုက်ဖွင့်ပြီး၊ မရှိလျှင် ဖန်တီးသည်။ Adapter GUID ကို အမည်မှ ဆင်းသက်စေသဖြင့် restart ပြီးနောက်လည်း identity သည် တည်ငြိမ်နေသည်။

Wintun တွင် adapter တစ်ခုလျှင် shared ring တစ်စုံသာ ရှိသောကြောင့် `queue_cnt` ကို မည်မျှသတ်မှတ်ထားသည်ဖြစ်စေ queue တစ်ခုသာ ဖွင့်သည်။ Multi-core အတွက် အပေါ်ယံ layer က flow hash အလိုက် fan-out လုပ်သည်။ Adapter တစ်ခုတွင် session တစ်ခုသာ ခွင့်ပြုသဖြင့် အမည်တူ adapter ကို အခြား process တစ်ခုက ဖွင့်ထားပါက `AlreadyExists` ကို ပြန်ပေးသည်။

### Packet လက်ခံရယူခြင်း

`WinTunQueue` သည် receive ring မှ packet ကို ယူပြီး IPv6 ကို parse လုပ်၍ filter လုပ်ပြီးနောက် pool packet ထဲသို့ ကူးယူကာ ring slot ကို ချက်ချင်းပြန်လွတ်ပေးသည်။

Ring အလွတ်ဖြစ်နေချိန်တွင် session ၏ read-wait event ကို `hio` ၏ IOCP wait-packet bridge သို့ လွှဲပေးသဖြင့် polling thread ကို သိမ်းပိုက်ထားခြင်း မရှိပါ။ Synchronous event များက hang-up သို့မဟုတ် error ကို အကြောင်းမကြားသောကြောင့် စောင့်ဆိုင်းမှုကို 1 စက္ကန့်အထိသာ ကန့်သတ်ထားသည်။ နောက်တစ်ကြိမ် packet လက်ခံရသည့်အခါ ပျောက်သွားသော adapter ကို `ERROR_HANDLE_EOF` အဖြစ် ပြောင်းလဲစေသဖြင့် အမြဲရပ်တန့်သွားခြင်း မရှိပါ။

လက်ခံရယူမှုတစ်ကြိမ်လျှင် အများဆုံး 64 ပတ်သာ လုပ်ဆောင်သဖြင့် filter storm က core တစ်လုံးလုံးကို မသိမ်းပိုက်မိစေရန် ကာကွယ်သည်။ လက်ရှိအပတ်တွင် packet မရသေးမှသာ စောင့်ဆိုင်းပြီး packet ရပြီဆိုလျှင် caller သို့ ချက်ချင်းပြန်ပေးသည်။

### Packet ပေးပို့ခြင်း

Wintun တွင် segmentation သို့မဟုတ် checksum offload မရှိသောကြောင့် မပေးပို့မီ `wire_ready` ကို အသုံးပြုပြီး GSO super packet များကို ပုံမှန် segment များအဖြစ် ခွဲဝေကာ checksum များကို အပြည့်အစုံ ဖြည့်စွက်သည်။

ထို့နောက် packet တစ်ခုချင်းစီအတွက် send ring slot ကို ကြိုတင်ရယူပြီး payload ကို ကူးယူကာ submit လုပ်သည်:

- Ring ပြည့်နေပါက execution ကို အကြိမ်အနည်းငယ် အရင်လွှဲပေးကာ adapter thread များအား ring ထဲက data များကို ရှင်းလင်းရန် အချိန်ပေးသည်။
- ဆက်လက်ပြည့်နေဆဲဆိုလျှင် ကျန်ရှိသော packet များကို နောက်တစ်ပတ်အတွက် ထားရှိပြီး ပေးပို့ပြီးသော အရေအတွက်ကို ပြန်ပေးသည်။
- Payload အလွတ်ရှိသော packet များကို သုံးစွဲပြီးဟု တိုက်ရိုက်သတ်မှတ်သည်။

ကျရှုံးပါက submit လုပ်ပြီးသော ရှေ့ဆောင် packet များကို batch ပြင်ပတွင် ထားရှိပြီး၊ caller က ဤ entry များကို စွန့်ပစ်သဖြင့် ပြန်ကြိုးစားမှုကြောင့် ထပ်နာမှုများ မဖြစ်စေရပါ။

### Control plane

`WinTunCtl` သည် interface LUID ဖြင့် ညွှန်ပြအသုံးပြုသဖြင့် adapter အမည်ပြောင်းလဲခြင်းက command ကို အခြား interface တစ်ခုသို့ redirect လုပ်သွားစေမည် မဟုတ်ပါ။

ဖွင့်သည့်အခါ interface row များကို အောက်ပါအတိုင်း သတ်မှတ်သည်:

- `DadTransmits = 0` ဖြစ်သဖြင့် လိပ်စာအသစ်များအတွက် duplicate address detection ကို စောင့်ဆိုင်းရန် မလိုအပ်ပါ။
- Router advertisement နှင့် managed/stateful configuration ကို ပိတ်ထားပြီး system က tunnel က နောက်ပိုင်းတွင် ဖျက်ဆီးမည့် လိပ်စာများကို ထည့်သွင်းခြင်းကို တားဆီးသည်။
- `NlMtu` တွင် configuration တန်ဖိုးကို အသုံးပြုသည်။

လိပ်စာနှင့် route snapshot များကို ဖွင့်ချိန်တွင် kernel မှ seed လုပ်ထားသဖြင့် device ကို ပြန်ဖွင့်သည့်အခါလည်း idempotent ဖြစ်နေသည်:

- လိပ်စာထည့်သွင်းသည့်အခါ ရှိပြီးသားဖြစ်သော်လည်း prefix ကွာခြားနေပါက၊ ရှိပြီးသား row ကို ဖတ်ယူပြီး prefix အသစ်သို့ update လုပ်စေသည်။
- မရှိသော လိပ်စာကို ဖျက်ခြင်းကို အောင်မြင်မှုအဖြစ် သတ်မှတ်သည်။
- Route များကို interface၊ destination prefix နှင့် next hop ဖြင့် ညွှန်ပြအသုံးပြုပြီး `MIB_IPPROTO_NETMGMT` ပါဝင်သော on-link row များကိုသာ install လုပ်ခြင်းနှင့် ဖျက်ခြင်း ပြုလုပ်သည်။
- Route ဖျက်သည့်အခါ snapshot တွင် မှတ်တမ်းတင်ထားဖူးသော destination prefix များကိုသာ ပေးပို့သဖြင့် `open` ပြီးနောက် အခြား process များက ဖန်တီးထားသော row များကို မှားဖျက်မိခြင်းကို ရှောင်ရှားသည်။
- System က interface လိပ်စာများအတွက် အလိုအလျောက်ဖန်တီးထားသော row များကို ပြင်ဆင်ခြင်း သို့မဟုတ် ဖျက်ခြင်း မပြုလုပ်ပါ။
- Windows forwarding row များတွင် preferred source field မရှိသောကြောင့် `pref_src` သည် cache ကွာခြားချက်တွင်သာ ပါဝင်သည်။ Conflict row များတွင် metric ကို တောင်းဆိုထားသော တန်ဖိုးအဖြစ် ပြန်ရေးသားသည်။

## အသုံးပြုနည်း

Default search order မှ ဖွင့်ရန်:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

DLL လမ်းကြောင်းကို သတ်မှတ်ရန်:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // လမ်းကြောင်းမရှိပါက သို့မဟုတ် library ကို load မလုပ်နိုင်ပါက LibLoad ကို ပြန်ပေးသည်။
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Packet ပေးပို့ခြင်းနှင့် လက်ခံရယူခြင်းသည် အခြား backend များနှင့် တူညီသည်:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## ခွင့်ပြုချက်များနှင့် Deployment

Wintun adapter ကို ဖန်တီးခြင်း သို့မဟုတ် ဖွင့်ခြင်း၊ interface နှင့် IP Helper လိပ်စာ/route များကို configure လုပ်ခြင်းအတွက် administrator ခွင့်ပြုချက် လိုအပ်သည်။

`wintun.dll` ကို program နှင့် အတူ deploy လုပ်ရမည်။ Load မအောင်မြင်ပါက `Error::LibLoad` ကို ပြန်ပေးပြီး entry point လိုအပ်ပါက `Error::Symbol` ကို ပြန်ပေးသည်။ ခွင့်ပြုချက်မလုံလောက်ပါက Win32 status ကို `TunError::PermissionDenied` အဖြစ် mapping လုပ်သည်။

crate သည် ကိုယ်တိုင် privilege တိုးမြှင့်ခြင်း မပြုလုပ်ပါ၊ driver package ကိုလည်း uninstall မလုပ်ပါ။ Wintun driver သည် machine-level shared resource ဖြစ်သဖြင့် deployment လုပ်သူက စီမံခန့်ခွဲရမည်။

## Interface

### `itun_win::open`

Default search order မှ Wintun ကို load လုပ်ပြီး adapter ကို ဖွင့်ခြင်း သို့မဟုတ် ဖန်တီးခြင်း၊ session ကို စတင်ကာ `(WinTunCtl, Vec<WinTunQueue>)` ကို ပြန်ပေးသည်။ Configuration မမှန်ကန်ခြင်း၊ geometry ကို pool block ထဲသို့ မထည့်နိုင်ခြင်း၊ library load မအောင်မြင်ခြင်း သို့မဟုတ် Win32 call မအောင်မြင်ခြင်း ဖြစ်ပါက error ကို ပြန်ပေးသည်။

### `itun_win::open_with_dll`

`open` နှင့် တူညီသော်လည်း DLL ကို တိတိကျကျသတ်မှတ်ထားသော လမ်းကြောင်းမှ load လုပ်သည်။ လမ်းကြောင်းကို အသုံးမပြုနိုင်ပါက `LibLoad` ကို ပြန်ပေးသည်။

### `DLL_ENV`

DLL လမ်းကြောင်းကို override လုပ်သည့် environment variable အမည်ဖြစ်ပြီး တန်ဖိုးမှာ `ITUN_WINTUN_DLL` ဖြစ်သည်။

### `WinTunQueue`

`TunQueue<Batch = PktBatch>` ကို implement လုပ်ပြီး `queue_idx` သည် အမြဲ 0 ဖြစ်သည်။ Packet လက်ခံရသည့်အခါ pool packet ထဲသို့ ကူးယူပြီး ပေးပို့သည့်အခါ packet ခွဲဝေပြီးနောက် shared ring ထဲသို့ ရေးသားသည်။

### `WinTunCtl`

`TunCtl` ကို implement လုပ်ပြီး `name`、`if_idx`、`mtu`、`set_mtu` နှင့် လိပ်စာ/route ထည့်သွင်းခြင်း၊ ဖျက်ခြင်းနှင့် ပြန်ဖတ်ခြင်းတို့ကို ပေးဆောင်သည်။ MTU သည် ဖွင့်ထားသည့်တန်ဖိုးထက် မမြင့်နိုင်ပါ။ မရှိတော့သော လိပ်စာ သို့မဟုတ် route ကို ဖျက်ခြင်းကို အောင်မြင်မှုအဖြစ် သတ်မှတ်သည်။

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait)- queue၊ control plane နှင့် လိပ်စာအမျိုးအစားများ။
- [itun_pkt](https://crates.io/crates/itun_pkt)- pool၊ IPv6 parsing နှင့် `wire_ready` segmentation။
- [hio](https://atomgit.com/net3/hio)- `watch` feature မှ ပေးဆောင်သော IOCP wait-packet bridge။
- [windows-sys](https://crates.io/crates/windows-sys)- Wintun load လုပ်ခြင်းနှင့် IP Helper ခေါ်ဆိုမှုများ။

## စွမ်းဆောင်ရည် အကဲဖြတ်ချက် အသေးစိတ်

${ ./bench/detail.md }
