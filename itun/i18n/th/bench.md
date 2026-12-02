ครอบคลุม 11 โฮสต์; throughput ค่าเฉลี่ยเรขาคณิตของ pipeline ลูปลุกแบบ end-to-end เท่ากับ 47.79 Gbps

จับคู่กับ tun-rs บน NIC จริงบนเครื่องเดียวกัน, ค่าเฉลี่ยเรขาคณิตของอัตราเร่งบน 5 โฮสต์ เท่ากับ 1.00 เท่า

![การเปรียบเทียบ throughput ลูปลุก end-to-end ของแต่ละโฮสต์](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![การเปรียบเทียบ throughput บน NIC จริงของแต่ละโฮสต์ (itun และ tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

หน่วย: Gbps; อัตราเร่งคืออัตราส่วน throughput ของ itun ต่อ tun-rs, มากกว่า 1 หมายความว่า itun เร็วกว่า

| โฮสต์ | แพลตฟอร์ม | itun | tun-rs | อัตราเร่ง |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| ค่าเฉลี่ยเรขาคณิต | - | - | - | 1.00 |
