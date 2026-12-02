# itun_bench

O suite de referencia de rendemento de procesamento de paquetes e de punta a punta de `itun`.

Recolle de forma unificada a través, a latencia P50/P99 por unidade, RSS, os contaxes de conmutación de contexto e a pegada dixital determinista da saída. Pode executarse en dispositivos TUN en memoria sen privilexos e tamén en dispositivos TUN reais para comparar outras implementacións.

É unha ferramenta de uso interno no espazo de traballo, non publicada externamente; a entrada son `examples/bench.rs` e dous `[[bench]]` con `harness = false`.

## Avaliación de rendemento

${ ./bench.md }

## Uso básico

```sh
# Executar dous suites e saír en JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Só medir o procesamento de paquetes
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Engadir un bucle TUN real; require permisos para abrir /dev/net/tun, utun ou Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Tamén se pode executar un harness individual directamente:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suites

### Suite de procesamento de paquetes

Non abre ningún dispositivo; mide directamente as vías quentes de `itun_pkt` e `itun_mux`.

| Escenario | Conteúdo | Unidade |
| --- | --- | --- |
| `ipv6_parse` | Analiza cabeceiras IPv6 de lonxitude fixa e filtra polo enderezo de destino cunha mestura de paquetes enrutables, de enlace local e multicast | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Reescribir a suma de verificación TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Agregación de recepción dun lote de segmentos do mesmo fluxo | `batch` |
| `gso_tcp` / `gso_udp` | Segmentación do envío dun superpaquete | `split` |
| `mux_cache_hit` | Enrutamento tras un acerto na caché de fluxos | `batch` |
| `mux_lpm_miss` | Tras borrar a caché, usar o emparellamento de prefixo máis longo | `batch` |

### Suite de punta a punta

O escenario por defecto `serve_local` executa un bucle completo sobre `MockTunPair`: o extremo oposto inxeita peticións, a rede virtual intercambia enderezos e portas e reenvía, e o extremo oposto consome a resposta. Un só ida e volta cubre a recepción no dispositivo, a filtraxe, a asignación de pool, a distribución de rede e o envío polo dispositivo.

`--real-tun` engade o escenario `real_tun`, executando o mesmo bucle en dispositivos reais:

- Linux: dúas configuracións, `itun+vnet_hdr` e `itun`.
- macOS: `itun` sobre `utun`.
- Windows: `itun` sobre Wintun.

Con a característica `cmp` activada, os escenarios reais executan tamén a liña de referencia de `tun-rs`.

### Criterios de medición

Cada escenario calibra primeiro un lote de carga para que unha mostra se achegue á fiestra obxectivo e despois recóllese 31 mostras.

Ambos os dous suites agrúpanse polos bytes de carga que o dispositivo transporta realmente, polo que as liñas de diferentes plataformas poden compararse directamente.

Cada liña informa de:

- `p50_ns` / `p99_ns`: tempo mediano e percentil 99 por unidade de traballo.
- `mpps` / `throughput_gbps`: derivado do número de paquetes e bytes da mostra mediana.
- `rss_kib`: memoria residente de pico do proceso.
- `sys_cnt` / `ctx_sw`: conmutacións de contexto voluntaria e involuntaria; Windows non ten contaxes correspondentes, así que ambas as columnas son sempre cero.
- `parity`: pegada dixital determinista da saída deste escenario.

As pegadas dixitais dos dous escenarios de punta a punta obtéñense dos bytes que o dispositivo efectivamente reenvía; reenviar paquetes errados cambiará a pegada e non responder fará que a liña pase a estar omitida.

As liñas que non alcancen o número obxectivo de ida e voltas, que fallen ao abrir o dispositivo ou que erro durante a medición marcanse integramente como omitidas e non participan na comparación de pegadas dixitais do informe.

## Argumentos da liña de ordes

Os argumentos en tempo de execución van despois de `--`:

- Argumentos posicionais `pkt`, `tun`, `all`: escolle o suite, por defecto `all`.
- `--json`: imprime un informe en JSON na saída estándar para que o script de recollida multihost o analice.
- `--real-tun`: engade escenarios de dispositivos reais que requiren privilexos.
- `--sec <segundos>`: fiestra obxectivo por mostra, rango `0.001` a `1.0`, por defecto `0.05`.
- `--filter <subcadea>`: só garda as liñas cuxo nome de escenario ou nome de implementación conteña esa subcadea.
- `--bench`: marca que Cargo transmite aos obxectivos con `harness = false`; o programa ignórala.

`--features cmp` é unha característica de compilación de Cargo, non un argumento en tempo de execución; incorpora a implementación de referencia de `tun-rs` no binario.

Os argumentos descoñecidos imprímense na saída de erro e despois ignorense; os scripts envoltorio poden engadir os seus propios argumentos sen abortar recollidas de longa duración.

## Informe JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "modelo de CPU"
  },
  "row_li": [
    {
      "scene": "ipv6_parse",
      "imp": "itun",
      "unit": "pkt",
      "iter": 0,
      "p50_ns": 0.0,
      "p99_ns": 0.0,
      "mpps": 0.0,
      "throughput_gbps": 0.0,
      "rss_kib": 0,
      "sys_cnt": 0,
      "ctx_sw": 0,
      "parity": "fedcba9876543210",
      "skip": ""
    }
  ]
}
```

Os campos numéricos son só ilustrativos, non son resultados de medición.

Descrición dos campos:

- `parity`: só cubre as liñas non omitidas co formato `escenario/implementación:pegada_de_saída`, ordenadas e con hash; non depende do tempo, polo que hosts distintos e compilacións distintas obtén o mesmo valor sempre que a saída coincida.
- `meta`: sistema operativo, arquitectura, paralelización dispoñible e modelo de CPU detectado a mellor esmo.
- `unit`: número de execucións por unidade de cronometaxe, por exemplo un paquete, un lote ou unha segmentación.
- `iter`: número de unidades que contén unha mostra.
- `skip`: se non está baleiro, indica que a liña non se mediu; os demais campos numéricos son cero.

As liñas omitidas non entran na pegada dixital do informe: un fallo de permisos ou un dispositivo ocupado non equivale a saída incerta; o script de recollida compara separadamente cales escenarios se omitiron e a causa.

## Recollida multihost

`bench/bench.js` segue a lista de hosts en `~/.config/action/bench.js` para compilar nativamente e recoller hoste a hoste, escribe os informes orixinais en `bench/data/<hoste>.json`, valida as pegadas dixitais entre hosts e despois sobe os gráficos, e rende a sinopse e o detalle en `i18n/zh/bench.md` e `bench/detail.md` de cada crate avaliado: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` e as liñas de interfaces reais que corresponden a `itun_linux`, `itun_mac` e `itun_win`.

```sh
./itun_bench/bench/bench.js                 # todos os hosts da lista
./itun_bench/bench/bench.js --local         # só este hoste
./itun_bench/bench/bench.js --host n1,winyx # hosts especificados
./itun_bench/bench/bench.js --real-tun      # engade liñas de dispositivos reais e usa --features cmp
./itun_bench/bench/bench.js --render        # non recoller, volver a renderizar desde a caché
./itun_bench/bench/bench.js --offline       # manter os vínculos SVG existentes, non sobe
./itun_bench/bench/bench.js --timeout 1800  # límite de reloxe real por hoste, por defecto 1800 segundos
```

A recollida escribe mediante un directorio provisional, polo que se un hoste falla ou esgota o tempo, consérvase o resultado bo anterior e non se mestura ningún arquivo medio escrito nesta ronda.

- Os hosts en fallo exclúense da fusión desta ronda; os demais continúan validando e renderizando; só se aborta a ronda completa cando non quede nin un.
- Compara os conxuntos de omitidas, as pegadas dixitais do informe, as pegadas dixitais das liñas compartidas entre a familia de bucle e a familia de dispositivos reais, e as pegadas dixitais internas das liñas de dispositivos reais.
- `--render --offline` só le a caché para rexenerar táboas e gráficos.

## Dispositivos reais e referencia

Os escenarios reais requiren permisos para abrir `/dev/net/tun` (Linux), `utun` (macOS) ou Wintun (Windows) e modifícan a táboa de enderezos e de rutas do hoste. Recoméndase execualos nun hoste dedicado ou nun espazo de nomes illado.

- Linux adoita necesitar `CAP_NET_ADMIN`, macOS require root e Windows require permisos de administrador.
- Un hoste sen permisos marca as liñas reais como omitidas en vez de abortar a recollida enteira.
- En Windows, ambas as dous implementacións cargan por si mesmas `wintun.dll`; cando sexa necesario un lugar non predeterminado, defínase `ITUN_WINTUN_DLL` e o script de recollida pásao ao entorno de execución remota.

A referencia `tun-rs` só existe coa característica `cmp` activada. Usa os mesmos enderezos IPv6, MTU e tráfico de bucle UDP; os criterios de medición son idénticos aos das liñas de `itun`, polo que as liñas do mesmo hoste poden compararse directamente.

A sinopse deste suite está en «Avaliación de rendemento» no comezo do documento; todos os escenarios e os detalles das interfaces reais están en «Avaliación de rendemento – detalle» ao final; as seccións correspondentes de cada crate xéranse a partir da mesma ronda de datos.

## Probas

A aritmética máis propensa a erros silenciosos no informe cóbrea `tests/`: interpolación P50/P99, conversión de taxas e o feito de que as liñas omitidas non participan na pegada dixital do informe. Executar coa característica `test-util` activada:

```sh
cargo test -p itun_bench --features test-util
```

## Avaliación de rendemento – detalle

${ ./bench/detail.md }
