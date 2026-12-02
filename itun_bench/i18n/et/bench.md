Hõlmab 11 hosti; paketitöötluse läbilaskevõime geomeetriline keskmine on 80.82 Gbps ja otsast-otsani loopback’i läbilaskevõime geomeetriline keskmine 47.79 Gbps.

![Hostide otsast-otsani loopback’i läbilaskevõime võrdlus](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

Ühik: Gbps; paketitöötluse puhul on võetud kõigi paketitöötluse stsenaariumide geomeetriline keskmine ja liikluse jaotamise puhul kahe stsenaariumi geomeetriline keskmine.

| Host | Platvorm | Paketitöötlus | Liikluse jaotamine | Loopback |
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

Reaalse võrgukaardi puhul, kui itun on samas hostis paaritatud tun-rs-iga, on viie hosti geomeetriline keskmine kiirendus 1.00 korda.

![Hostide läbilaskevõime võrdlus reaalse võrgukaardiga (itun ja tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Ühik: Gbps; kiirendus on itun-i ja tun-rs-i läbilaskevõime suhe ning väärtus, mis on suurem kui 1, tähendab, et itun on kiirem.

| Host | Platvorm | itun | tun-rs | Kiirendus |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geomeetriline keskmine | - | - | - | 1.00 |
