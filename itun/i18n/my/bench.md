Host 11 ခုကို လွှမ်းခြုံသည်။ end-to-end loopback pipeline ၏ geometric mean throughput မှာ 47.79 Gbps ဖြစ်သည်。

Physical NIC ပေါ်တွင် tun-rs နှင့် တစ်စက်တည်း တွဲဖက်စမ်းသပ်ရာ host 5 ခု၏ geometric mean speedup မှာ 1.00 ဆ ဖြစ်သည်。

![Host အလိုက် end-to-end loopback throughput နှိုင်းယှဉ်ချက်](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Host အလိုက် physical NIC throughput နှိုင်းယှဉ်ချက်（itun နှင့် tun-rs）](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

ယူနစ်: Gbps; speedup သည် itun ၏ throughput ကို tun-rs ၏ throughput ဖြင့် စားရသော အချိုးဖြစ်ပြီး 1 ထက်ကြီးပါက itun သည် ပိုမြန်ကြောင်း ဆိုလိုသည်。

| ဟို့စ်စတ် | ပလက်ဖောင်း | itun | tun-rs | မြန်ဆန်မှုအဆ |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometric mean | - | - | - | 1.00 |
