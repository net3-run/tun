Dữ liệu gốc: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), mỗi máy chủ một báo cáo JSON, chứa tất cả các kịch bản và dấu vân tay tất định.

### Card mạng thật

Thu thập thành cặp cùng máy, cùng tần suất; giá trị tuyệt đối trên máy chủ dùng chung sẽ dao động theo tải ngoài.

Đơn vị: P50/P99 là ns, thông lượng là Gbps.

#### macOS

| Máy chủ | Thực hiện | P50 | P99 | Thông lượng |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |

