11 ana bilgisayar kapsanıyor; uçtan uca loopback hattının geometrik ortalama verimi 47.79 Gbps'tir.

Gerçek ağ kartında tun-rs ile aynı makinede eşleştirildi; 5 ana bilgisayarın geometrik ortalama hızlanma oranı 1.00 kat.

![Ana bilgisayarlar arası uçtan uca loopback verimi karşılaştırması](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Ana bilgisayarlar arası gerçek ağ kartı verimi karşılaştırması (itun ve tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Birim: Gbps; hızlanma oranı itun ile tun-rs veriminin oranıdır, 1'den büyük olması itun'ün daha hızlı olduğunu gösterir.

| Ana bilgisayar | Platform | itun | tun-rs | Hızlanma oranı |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrik ortalama | - | - | - | 1.00 |
