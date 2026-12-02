원본 데이터: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), 호스트마다 JSON 리포트 1개, 전체 시나리오 및 결정적 지문 포함.

### 실제 NIC

동일 호스트, 동일 주파수에서 페어 채집; 공유 호스트에서는 절대값이 외부 부하에 따라 변동.

단위: P50/P99는 ns, 처리량은 Gbps.

#### macOS

| 호스트 | 구현 | P50 | P99 | 처리량 |
| --- | --- | ---: | ---: | ---: |
| local | itun | 10060.7 | 10961.2 | 1.98 |
| local | tun-rs | 15285.5 | 16655.1 | 1.31 |

