3 máy chủ trên nền tảng này được ghép đôi với tun-rs trên cùng máy, tỷ số tăng tốc trung bình hình học là 1.01 lần.

![So sánh throughput thẻ mạng thực trên Linux (itun và tun-rs)](https://x-0.kdns.fr/KhtlioZcxC8KL3YLSWKjtinJQLCFXCGULRLjVFoiF0w)

Đơn vị: Gbps; tỷ số tăng tốc là tỷ lệ throughput giữa itun và tun-rs, lớn hơn 1 nghĩa là itun nhanh hơn.

| Máy chủ | itun | tun-rs | Tỷ số tăng tốc |
| --- | ---: | ---: | ---: |
| c2 | 2.02 | 1.99 | 1.02 |
| n1 | 2.15 | 2.66 | 0.81 |
| sea | 2.37 | 1.86 | 1.27 |
| Trung bình hình học | - | - | 1.01 |
