හෝස්ට් 11 ක් ආවර්ණය කරයි; අඛුරේ සිට අඛුර දක්වා loopback පයිප්ලයේ ජ්‍යාමිතික සාමාන්‍ය throughput එක 47.79 Gbps වේ.

සැබෑ NIC මත tun-rs සමඟ එකම මැසීන්, හෝස්ට් 5 ක් සඳහා ජ්‍යාමිතික සාමාන්‍ය වේගෝත්සාරක අනුපාතය 1.00 වේ.

![හෝස්ට් අනුව අඛුරේ සිට අඛුර දක්වා loopback throughput සංසන්දනය](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![හෝස්ට් අනුව සැබෑ NIC throughput සංසන්දනය (itun සහ tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

ඒකකය: Gbps; වේගෝත්සාරක අනුපාතය itun සහ tun-rs throughput අතර අනුපාතය වන අතර, 1 ට වඩා විශාල නම් itun වේගවත් බවයි.

| හෝස්ට් | ප්ලැට්ෆෝම් | itun | tun-rs | වේගෝත්සාරක |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| ජ්‍යාමිතික සාමාන්‍ය | - | - | - | 1.00 |
