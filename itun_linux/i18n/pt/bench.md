Os 3 hosts desta plataforma foram emparelhados na mesma máquina com o tun-rs; a razão de aceleração média geométrica é de 1,01×.

![Comparação de throughput de NIC real no Linux (itun vs. tun-rs)](https://x-0.kdns.fr/KhtlioZcxC8KL3YLSWKjtinJQLCFXCGULRLjVFoiF0w)

Unidade: Gbps; a razão de aceleração é a relação entre o throughput do itun e do tun-rs — valor maior que 1 indica que o itun é mais rápido.

| Host | itun | tun-rs | Aceleração |
| --- | ---: | ---: | ---: |
| c2 | 2.02 | 1.99 | 1.02 |
| n1 | 2.15 | 2.66 | 0.81 |
| sea | 2.37 | 1.86 | 1.27 |
| Média geométrica | - | - | 1.01 |
