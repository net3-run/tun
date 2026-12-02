Obejmuje 11 hostów; geometryczna średnia przepustowość rury pętli end-to-end wynosi 47,79 Gbps.

Na rzeczywistych kartach sieciowych, sparowane z tun-rs na tym samym hoście – geometryczna średnia współczynnik przyspieszenia dla 5 hostów wynosi 1,00.

![Porównanie przepustowości rury pętli end-to-end na poszczególnych hostach](https://x-0.kdns.fr/OWFovag5BN3t51HHkZ2RyLwCqYwA7O_OYCSRHV1uBCI)

![Porównanie przepustowości rzeczywistych kart sieciowych na poszczególnych hostach (itun a tun-rs)](https://x-0.kdns.fr/cWozxANBjvmTXDFDkiNDlmcKhSnw1UqiGMZ6D3N2Tkw)

Jednostka: Gbps; współczynnik przyspieszenia to stosunek przepustowości itun do tun-rs – wartość większa niż 1 oznacza, że itun jest szybsza.

| Host | Platforma | itun | tun-rs | Współczynnik przyspieszenia |
| --- | --- | ---: | ---: | ---: |
| c2 | linux/x86_64 | 2.02 | 1.99 | 1.02 |
| local | macos/aarch64 | 1.98 | 1.31 | 1.52 |
| n1 | linux/aarch64 | 2.15 | 2.66 | 0.81 |
| sea | linux/x86_64 | 2.37 | 1.86 | 1.27 |
| winyx | windows/x86_64 | 1.93 | 3.14 | 0.62 |
| Geometryczna średnia | - | - | - | 1,00 |
