원시 데이터: [itun_bench/bench/data](https://atomgit.com/net3/tun/tree/main/itun_bench/bench/data), 각 호스트당 JSON 보고서 1개, 전체 시나리오와 결정론적 지문 포함.

### 실제 NIC

동일 호스트·동일 주파수 페어 수집; 공유 호스트의 절대값은 외부 부하에 따라 변동함.

단위: P50/P99는 ns, 처리량은 Gbps.

#### Windows

| 호스트 | 구현 | P50 | P99 | 처리량 |
| --- | --- | ---: | ---: | ---: |
| winyx | itun | 10320.4 | 18273.5 | 1.93 |
| winyx | tun-rs | 6367.2 | 17589.9 | 3.14 |

