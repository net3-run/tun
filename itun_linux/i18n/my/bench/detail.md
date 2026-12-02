မူရင်းဒေတာ- [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data)၊ host တစ်လုံးချင်းစီအတွက် scenario အားလုံးနှင့် deterministic fingerprint များ ပါဝင်သည့် JSON report တစ်ခုစီ ရှိသည်။

### အစစ်အမှန် NIC

တူညီသော host တစ်လုံးတည်းပေါ်တွင် တူညီသော frequency ဖြင့် အတွဲလိုက် စာရင်းကောက်ယူထားပြီး shared host ပေါ်ရှိ absolute value များသည် external load အလိုက် အတက်အကျ ရှိနိုင်သည်။

ယူနစ်- P50/P99 အတွက် ns ဖြစ်ပြီး throughput အတွက် Gbps ဖြစ်သည်။

#### Linux

| Host | အကောင်အထည်ဖော်မှု | P50 | P99 | Throughput |
| --- | --- | ---: | ---: | ---: |
| c2 | itun+vnet_hdr | 10316.6 | 16149.3 | 1.94 |
| c2 | itun | 9896.1 | 17775.7 | 2.02 |
| c2 | tun-rs | 10048.8 | 13034.6 | 1.99 |
| n1 | itun+vnet_hdr | 9811.4 | 10988.4 | 2.04 |
| n1 | itun | 9275.2 | 10709.5 | 2.15 |
| n1 | tun-rs | 7509.7 | 9783.7 | 2.66 |
| sea | itun+vnet_hdr | 7935.6 | 9730.8 | 2.52 |
| sea | itun | 8440.7 | 10234.2 | 2.37 |
| sea | tun-rs | 10708.9 | 16160.1 | 1.86 |

