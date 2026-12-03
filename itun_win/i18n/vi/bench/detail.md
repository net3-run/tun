Dữ liệu gốc: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), mỗi máy chủ một báo cáo JSON, bao gồm toàn bộ kịch bản và dấu vân tay tất định.

### Card mạng thật

Thu thập theo cặp trên cùng máy, cùng tần số; các giá trị tuyệt đối trên máy chủ dùng chung sẽ biến động theo tải bên ngoài.

Đơn vị: P50/P99 là ns, thông lượng là Gbps.

#### Windows

| Máy chủ | Triển khai | P50 | P99 | Thông lượng |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |

