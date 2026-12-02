본 플랫폼의 3대 호스트는 tun-rs와 동일 머신에 페어링되어, 기하 평균 가속 비율은 1.01배이다.

![Linux 실제 NIC 스루풋 비교(itun vs tun-rs)](https://x-0.kdns.fr/KhtlioZcxC8KL3YLSWKjtinJQLCFXCGULRLjVFoiF0w)

단위: Gbps; 가속 비율은 itun과 tun-rs의 스루풋 비율이며, 1보다 크면 itun이 더 빠름을 의미합니다.

| 호스트 | itun | tun-rs | 가속 비율 |
| --- | ---: | ---: | ---: |
| c2 | 2.02 | 1.99 | 1.02 |
| n1 | 2.15 | 2.66 | 0.81 |
| sea | 2.37 | 1.86 | 1.27 |
| 기하 평균 | - | - | 1.01 |
