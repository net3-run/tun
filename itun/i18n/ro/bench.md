Sunt acoperite 11 gazde; media geometrică a debitului pipeline-ului loopback cap-la-cap este de 47.79 Gbps.

Pe plăci de rețea reale, în configurație pereche cu tun-rs pe aceeași mașină, media geometrică a raportului de accelerare pe 5 gazde este de 1.00 ori.

![Comparație între gazde a debitului loopback cap-la-cap](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Comparație între gazde a debitului pe plăci de rețea reale (itun și tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Unitate: Gbps; raportul de accelerare este raportul dintre debitul itun și cel al tun-rs, iar o valoare mai mare de 1 arată că itun este mai rapid.

| Gazdă | Platformă | itun | tun-rs | Raport de accelerare |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Medie geometrică | - | - | - | 1.00 |
