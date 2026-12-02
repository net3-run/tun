Đã kiểm tra trên 11 máy chủ; thông lượng trung bình hình học xử lý gói là 80.82 Gbps, thông lượng trung bình hình học vòng lặp đầu-cuối là 47.79 Gbps.

![So sánh thông lượng vòng lặp đầu-cuối trên các máy chủ](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Đơn vị: Gbps; xử lý gói lấy trung bình hình học của toàn bộ các kịch bản xử lý gói, phân luồng lấy trung bình hình học của hai kịch bản.

| Máy chủ | Nền tảng | Xử lý gói | Phân luồng | Vòng lặp |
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

Trên NIC thực, ghép đôi trên cùng máy với tun-rs, tỷ lệ tăng tốc trung bình hình học trên 5 máy chủ là 1.00 lần.

![So sánh thông lượng NIC thực trên các máy chủ (itun và tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Đơn vị: Gbps; tỷ lệ tăng tốc là tỷ số thông lượng giữa itun và tun-rs, lớn hơn 1 nghĩa là itun nhanh hơn.

| Máy chủ | Nền tảng | itun | tun-rs | Tỷ lệ tăng tốc |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Trung bình hình học | - | - | - | 1.00 |
