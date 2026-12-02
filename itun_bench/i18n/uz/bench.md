11 ta xostni qamrab oladi; paketlarni qayta ishlashda geometrik o‘rtacha o‘tkazuvchanlik 80.82 Gbps, uchdan-uchga loopbackda geometrik o‘rtacha o‘tkazuvchanlik 47.79 Gbps.

![Xostlar bo‘yicha uchdan-uchga loopback o‘tkazuvchanlik taqqoslamasi](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Birlik: Gbps; paketlarni qayta ishlash uchun barcha paketlarni qayta ishlash stsenariylari bo‘yicha geometrik o‘rtacha olinadi, trafikni taqsimlash uchun ikkita stsenariy bo‘yicha geometrik o‘rtacha olinadi.

| Xost | Platforma | Paketlarni qayta ishlash | Trafikni taqsimlash | Loopback |
| --- | --- | ---: | ---: | ---: |
| 6t | linux/aarch64 | 20.34 | 4.50 | 14.59 |
| c1 | linux/x86_64 | 72.48 | 30.11 | 69.79 |
| c2 | linux/x86_64 | 82.00 | 18.43 | 53.65 |
| c3 | linux/x86_64 | 69.92 | 29.99 | 34.07 |
| local | macos/aarch64 | 209.25 | 57.67 | 149.80 |
| m2 | macos/aarch64 | 234.91 | 72.54 | 87.68 |
| n1 | linux/aarch64 | 97.50 | 19.71 | 64.93 |
| s1 | linux/x86_64 | 84.67 | 32.59 | 39.83 |
| sea | linux/x86_64 | 75.91 | 22.58 | 64.12 |
| warm | windows/aarch64 | 30.20 | 5.09 | 8.07 |
| winyx | windows/x86_64 | 122.16 | 30.65 | 90.79 |

Haqiqiy tarmoq kartasida tun-rs bilan bir xil mashinada juftlashtirilganda, 5 ta xost bo‘yicha geometrik o‘rtacha tezlashish nisbati 1.00 marta.

![Xostlar bo‘yicha haqiqiy tarmoq kartasidagi o‘tkazuvchanlik taqqoslamasi (itun va tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Birlik: Gbps; tezlashish nisbati itun va tun-rs o‘tkazuvchanliklarining nisbati bo‘lib, 1 dan katta bo‘lsa, itun tezroq ekanini bildiradi.

| Xost | Platforma | itun | tun-rs | Tezlashish nisbati |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometrik o‘rtacha | - | - | - | 1.00 |
