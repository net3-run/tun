11개 호스트를 대상으로 하며, 엔드투엔드 루프백 파이프라인의 기하평균 처리량은 47.79 Gbps입니다.

실 NIC에서 tun-rs와 동일 호스트 페어링 시, 5개 호스트의 기하평균 가속 비율은 1.00배입니다.

![각 호스트별 엔드투엔드 루프백 처리량 비교](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![각 호스트별 실 NIC 처리량 비교(itun 및 tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

단위: Gbps; 가속 비율은 itun과 tun-rs 처리량의 비율이며, 1을 초과하면 itun이 더 빠름을 의미합니다.

| 호스트 | 플랫폼 | itun | tun-rs | 가속 비율 |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| 기하평균 | - | - | - | 1.00 |
