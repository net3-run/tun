Las 3 máquinas host de esta plataforma se emparejan con tun-rs en la misma máquina, y el factor de aceleración medio geométrico es de 1,01.

![Comparación de throughput de la NIC real en Linux (itun y tun-rs)](https://x-0.kdns.fr/KhtlioZcxC8KL3YLSWKjtinJQLCFXCGULRLjVFoiF0w)

Unidad: Gbps; el factor de aceleración es la relación entre el throughput de itun y el de tun-rs; un valor mayor que 1 indica que itun es más rápido.

| Host | itun | tun-rs | Factor de aceleración |
| --- | ---: | ---: | ---: |
| c2 | 2.02 | 1.99 | 1.02 |
| n1 | 2.15 | 2.66 | 0.81 |
| sea | 2.37 | 1.86 | 1.27 |
| Media geométrica | - | - | 1.01 |
