Bao gồm 11 máy chủ; thông lượng trung bình hình học của pipeline loopback đầu cuối đạt 47.79 Gbps.

Khi ghép cặp cùng máy với tun-rs trên card mạng thật, tỷ số tăng tốc trung bình hình học trên 5 máy chủ là 1.00 lần.

![So sánh thông lượng loopback đầu cuối giữa các máy chủ](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![So sánh thông lượng trên card mạng thật giữa các máy chủ (itun và tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Đơn vị: Gbps; tỷ số tăng tốc là tỷ lệ giữa thông lượng của itun và tun-rs, lớn hơn 1 nghĩa là itun nhanh hơn.

| Máy chủ | Nền tảng | itun | tun-rs | Tỷ số tăng tốc |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Trung bình hình học | - | - | - | 1.00 |
