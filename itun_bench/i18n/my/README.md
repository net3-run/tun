# itun_bench

`itun` ၏ packet processing နှင့် end-to-end performance benchmark suite။

throughput, per-unit P50/P99 latency, RSS, context switch count နှင့် deterministic output fingerprint များအား ရောသားစုစည်းပြီး၊ privilege မရှိသော memory device မှာလည်း run လုပ်နိုင်သကဲ့သို့၊ real TUN device မှာ အခြား implementation များနှင့် နှိုင်းယှဉ်နိုင်သည်။

၎င်းသည် workspace အတွင်း သက်သက်အသုံးပြုပြီး ပြင်ပတွင် မထုတ်ဝေသော tool ဖြစ်ကာ၊ entry point မှာ `examples/bench.rs` နှင့် `harness = false` သော `[[bench]]` နှစ်ခု ဖြစ်သည်။

## Performance Benchmark

${ ./bench.md }

## Basic Usage

```sh
# suite နှစ်ခုကို run ပြီး JSON output ထုတ်သည်
cargo run --profile bench --example bench -p itun_bench -- --json all

# packet processing သာမည်
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# real TUN loopback ထပ်ဖြည့်သည်; /dev/net/tun, utun သို့ Wintun ကို ဖွင့်နိုင်သည့် permission လိုအပ်သည်
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

harness တစ်ခုတည်းကို တိုက်ရိုက် run လည်း ပြုလုပ်နိုင်သည်:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suite

### ပက်ကေ့ချ် စီမံခန့်ခွဲရေး အစုံတစ်စု

device မဖွင့်ဘဲ `itun_pkt` နှင့် `itun_mux` ၏ hot path ကို တိုက်ရိုက် ချိန်သည်။

| scenario | အသေးစိတ် | unit |
| --- | --- | --- |
| `ipv6_parse` | fixed-length IPv6 header ကို parse လုပ်ပြီး destination address ဖြင့် filter၊ routable, link-local နှင့် multicast packet များအရောအနှော | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | TCP/UDP checksum ပြန်ရေးသားခြင်း | `pkt` |
| `gro_tcp` / `gro_udp` | same-flow segment များ၏ receive aggregation တစ် batch | `batch` |
| `gso_tcp` / `gso_udp` | super packet တစ်ခု၏ send segmentation | `split` |
| `mux_cache_hit` | flow cache hit ဖြစ်ပြီးနောက် dispatching | `batch` |
| `mux_lpm_miss` | cache မှလွှတ်ပြီး longest prefix match သွားသည် | `batch` |

### အစမှအဆုံး အစုံတစ်စု

default scenario `serve_local` သည် `MockTunPair` ပေါ်တွင် full loopback ကို run ပြီး - peer မှ request ထည့်၊ virtual network သည် address နှင့် port များကို exchange လုပ်ပြီး ပြန်ပို့၊ peer မှ reply ကို consume လုပ်သည်။ round-trip တစ်ကြိမ်တွင် device receive, filter, pool allocation, network dispatch နှင့် device send များအားလုံး ကွက်ထိသည်။

`--real-tun` သည် scenario `real_tun` ကို ထပ်ဖြည့်ပြီး၊ real device ပေါ်တွင် တူညီသော loopback ကို run ပြီး:

- Linux: `itun+vnet_hdr` နှင့် `itun` configuration နှစ်ခု။
- macOS: `utun` ပေါ်တွင် `itun`။
- Windows: Wintun ပေါ်တွင် `itun`။

`cmp` feature ကို enable ပြီးလျှင်၊ real scenarios များတွင် `tun-rs` control row များကိုလည်း run လုပ်သည်။

### Measurement criteria

scenario တစ်ခုတိုင်းတွင် workload batch တစ်ခုကို calibrate လုပ်ပြီး၊ sample တစ်ခုချင်း target window နီးစပ်အောင် လုပ်ကာ sample ၃၁ ခုကို စုစည်းသည်။

suite နှစ်ခုစလုံးသည် device မှာ actually move လုပ်သော payload bytes ဖြင့် တွက်ပြီး၊ ၎င်းကြောင့် platform မတူသော်လည်း row များကို တိုက်ရိုက် ဖတ်နိုင်သည်။

row တစ်ခုတိုင်းတွင် report လုပ်သည်:

- `p50_ns` / `p99_ns`: unit-of-work တစ်ခုလျှင် median နှင့် 99th percentile ခဲ့ချိန်။
- `mpps` / `throughput_gbps`: median sample ၏ packet count နှင့် byte count မှ တွက်သည်။
- `rss_kib`：ပရိုဆက်၏ အမြင့်ဆုံး အမြဲတမ်းမှတ်ဉာဏ်။
- `sys_cnt` / `ctx_sw`: voluntary နှင့် involuntary context switch; Windows တွင် corresponding count မရှိ၍၊ column နှစ်ခုလုံး သာကွာ ၀ ဖြစ်သည်။
- `parity`: ဤ scenario ၏ output ၏ deterministic fingerprint။

end-to-end scenario နှစ်ခု၏ fingerprint များသည် device မှာ actually ပြန်ပို့သော bytes မှ ရယူပြီး၊ ၎င်းကြောင့် ပြန်ပို့မှုမှားလျှင် fingerprint ပြောင်းသွားပြီး၊ ပြန်ပို့မှုမရှိလျှင် row ထဲ skip ဖြစ်သွားမည်။

target round-trip count သက်တောက်ခြင်း၊ device ဖွင့်မိခြင်း၊ measurement အတွင်း ဖြစ်ပျက်သော error - ၎င်း row များအားလုံး skip ဖြင့် mark လုပ်ပြီး၊ report fingerprint comparison တွင် မပါဝင်။

## ကွန်မန်းလိုင်း ပါရာမီတာများ

runtime parameters များသည် `--` အောက်တွင် ရှိသည်:

- positional arguments `pkt`, `tun`, `all`: suite ရွေးရန်၊ default မှာ `all`။
- `--json`: stdout တွင် JSON report တစ်ဦးကို print လုပ်ပြီး၊ multi-host collection script များအတွက် parse လုပ်ရန်။
- `--real-tun`: privilege လိုအပ်သော real device scenario များကို ထပ်ဖြည့်သည်။
- `--sec <seconds>`: sample တစ်ခုတစ်ခုချင်း၏ target window၊ range `0.001` မှ `1.0`၊ default `0.05`။
- `--filter <substring>`: scenario name သို့ implementation name တွင် ထို substring ပါဝင်သော row များသာ ပြန်ခံရန်။
- `--bench`: Cargo ၏ `harness = false` target သို့ ပေးပို့သော marker၊ program တွင် ignore လုပ်သည်။

`--features cmp` သည် Cargo compile-time feature ဖြစ်ပြီး runtime parameter မဟုတ်ပါ; ၎င်းက `tun-rs` control implementation ကို binary ထဲ compile လုပ်ပေးသည်။

unknown parameter များကို stderr တွင် print လုပ်ပြီး ignore သည်; wrapper script များသည် ကိုယ့် parameters များကို ထပ်ဖြည့်နိုင်ပြီး long collection ကို မရပ်တန့်စေမည်။

## JSON report

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU မော်ဒယ်"
  },
  "row_li": [
    {
      "scene": "ipv6_parse",
      "imp": "itun",
      "unit": "pkt",
      "iter": 0,
      "p50_ns": 0.0,
      "p99_ns": 0.0,
      "mpps": 0.0,
      "throughput_gbps": 0.0,
      "rss_kib": 0,
      "sys_cnt": 0,
      "ctx_sw": 0,
      "parity": "fedcba9876543210",
      "skip": ""
    }
  ]
}
```

numeric fields များသည် position သာပြပြီး၊ measurement results မဟုတ်ပါ။

field descriptions:

- `parity`: skip မလုပ်ထားသော rows များ၏ `scenario/impl:output fingerprint` များကိုသာ cover လုပ်ပြီး၊ sort လုပ်၍ hash သည်။ timing နှင့် မသက်ဆိုင်သဖြင့်၊ host မတူ၊ build မတူသော်လည်း output တူညီလျှင် တူညီသော value ရမည်။
- `meta`: OS, architecture, available parallelism နှင့် best-effort ဖြင့် detect လုပ်ထားသော CPU model။
- `unit`: timing unit တစ်ခုလျှင် execute လုပ်သော count၊ ဥပမာ packet တစ်ခု၊ batch တစ်ခု၊ segmentation တစ်ကြိမ်။
- `iter`: sample တစ်ခုတစ်ခုလျှင် ပါဝင်သော unit count။
- `skip`: မကွာဆေးလျှင် ၎င်း row မှာ measure မလုပ်သည့်အချက်ကို ပြသပြီး၊ ကျန် numeric fields များသည် ၀ ဖြစ်သည်။

skip rows များသည် report fingerprint ထဲ မဝင်ပါ; permission failure တစ်ခု သို့ device busy ဖြစ်ခြင်းသည် output က မသေချာတော့ခြင်း မဟုတ်ပါ၊ collection script သည် scenario များထဲ skip ဖြစ်သွားသော 것과 အကြောင်းရင်းများကို သီးခြား နှိုင်းယှဉ်လုပ်မည်။

## မူလစက်များစွာမှ စုဆောင်းခြင်း

`bench/bench.js` သည် `~/.config/action/bench.js` ၏ host list ဖြင့် host တစ်ခုချင်း native compile လုပ်ပြီး collect လုပ်ကာ၊ raw report များကို `bench/data/<host>.json` တွင် ဖော်ပြသွင်းသည်၊ cross-host fingerprint များကို verify လုပ်ပြီး charts များကို upload လုပ်ကာ၊ benchmark ချိန်သော crate တိုင်း၏ `i18n/zh/bench.md` နှင့် `bench/detail.md` တွင် overview နှင့် details များကို render လုပ်သည်: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` နှင့် real NIC row များနှင့် သက်ဆိုင်သော `itun_linux`, `itun_mac`, `itun_win`။

```sh
./itun_bench/bench/bench.js                 # list ထဲရှိ host အားလုံး
./itun_bench/bench/bench.js --local         # ယနေ့ machine သာ
./itun_bench/bench/bench.js --host n1,winyx # host သီးသန့်ရွေး
./itun_bench/bench/bench.js --real-tun      # real device rows ထပ်ဖြည့်ပြီး --features cmp သုံးသည်
./itun_bench/bench/bench.js --render        # collect မလုပ်၊ cache ဖြင့် render ပြန်လုပ်သည်
./itun_bench/bench/bench.js --offline       # ရှိပြီးသား SVG links များကို ခံပြီး upload မလုပ်
./itun_bench/bench/bench.js --timeout 1800  # host တစ်ခုတစ်ခုချင်း wall-clock limit၊ default ၁၈၀၀ စက္ကန့်
```

collection သည် staging directory မှတစ်ဆင့် ဖော်ပြသွင်းလုပ်သဖြင့်၊ host မအောင်မြင်ခြင်း သို့ timeout ဖြစ်ခြင်းတွင် မိနစ်ရသော ရလဒ်အသစ်ကို ပြန်ခံပြီး၊ ကึ่งပိုင်းရေးသားထားသော file များကို ၎င်း round တွင် မထည့်ပါ။

- မအောင်မြင်သော host များကို ၎င်း round ၏ merge မှ သေလွှတ်ပြီး၊ ကျန် host များသည် verify နှင့် render ဆက်လုပ်သည်; host တစ်ခုတည်းမှ မကျန်လျှင် round အလုံးလုံး ရပ်တန့်မည်။
- skip set များ၊ report fingerprint များ၊ loopback family နှင့် real device family ၏ shared rows ၏ fingerprint များ၊ နှင့် real device row များ၏ internal fingerprint များကို နှိုင်းယှဉ်သည်။
- `--render --offline` သည် cache မှသာ ဖတ်ပြီး tables နှင့် charts များကို ပြန် generate လုပ်သည်။

## Real device နှင့် control

real scenarios သည် `/dev/net/tun` (Linux), `utun` (macOS) သို့ Wintun (Windows) ကို ဖွင့်နိုင်သည့် permission လိုအပ်ပြီး၊ host ၏ address နှင့် routing table များကို ပြောင်းလဲလိမ့်မည်။ dedicated host သို့ isolated namespace တွင် run လုပ်ရန် အကြံပြုသည်။

- Linux တွင် ပုံမှန်အားဖြင့် `CAP_NET_ADMIN` လိုအပ်ပြီး၊ macOS တွင် root လိုအပ်ကာ၊ Windows တွင် admin privileges လိုအပ်သည်။
- permission မရှိသော host များသည် real rows များကို skip ဖြင့် mark လုပ်ပြီး၊ round အလုံးလုံးကို မရပ်တန့်စေမည်။
- Windows ၏ implementation နှစ်ခုလုံးသည် `wintun.dll` ကို ကိုယ်တိုင် parse လုပ်သည်; non-default location လိုအပ်လျှင် `ITUN_WINTUN_DLL` ကို set လုပ်ပြီး၊ collection script သည် remote runtime environment သို့ ပေးပို့မည်။

`tun-rs` control သည် `cmp` feature ကို enable လုပ်ထားချိန်သာ ရှိသည်။ ၎င်းသည် တူညီသော IPv6 address, MTU နှင့် UDP loopback traffic ကို သုံးပြီး၊ measurement criteria သည် `itun` rows နှင့် တူညီသဖြင့်၊ host တစ်ခုတည်းပေါ်ရှိ rows များကို တိုက်ရိုက် ဖတ်နိုင်သည်။

၎င်း suite ၏ overview သည် စာ၏ အရှေ့ပိုင်း "Performance Benchmark" တွင် ရှိပြီး၊ scenario အပြည့်နှင့် real NIC details များသည် စာ၏ နောက်ပိုင်း "Performance Benchmark Details" တွင် ရှိသည်; crate တိုင်း၏ သက်ဆိုင်သော sections များကို ရလဒ် data တစ်ခုတည်းမှ generate လုပ်သည်။

## Testing

report တွင် အခက်ဆုံးသော silent error ဖြစ်နိုင်သော arithmetic များသည် `tests/` တွင် cover လုပ်ထားသည်: P50/P99 interpolation, rate conversion၊ နှင့် skip rows များသည် report fingerprint တွင် မပါဝင်ခြင်း။ `test-util` feature ကို enable လုပ်ပြီး run လုပ်ရန်:

```sh
cargo test -p itun_bench --features test-util
```

## စွမ်းဆောင်ရည် စစ်ဆေးမှု အသေးစိတ်

${ ./bench/detail.md }
