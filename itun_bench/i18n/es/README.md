# itun_bench

Suite de pruebas de rendimiento para el procesamiento de paquetes y de punta a punta de `itun`.

Recopila de forma unificada el ancho de banda, la latencia P50/P99 por unidad, la RSS, el recuento de conmutaciones de contexto y la huella digital de salida determinista; puede ejecutarse en dispositivos de memoria sin privilegios y también en dispositivos TUN reales para comparar otras implementaciones.

Herramienta de uso interno en el espacio de trabajo, no se publica; las entradas son `examples/bench.rs` y dos `[[bench]]` con `harness = false`.

## Evaluación de rendimiento

${ ./bench.md }

## Uso básico

```sh
# Ejecuta ambos suites y sale en JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Solo mide el procesamiento de paquetes
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Añade el bucle TUN real; requiere permisos para abrir /dev/net/tun, utun o Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

También se puede ejecutar un solo harness directamente:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suites

### Suite de procesamiento de paquetes

No abre dispositivos; mide directamente la ruta caliente de `itun_pkt` y `itun_mux`.

| Escenario | Contenido | Unidad |
| --- | --- | --- |
| `ipv6_parse` | Analiza cabeceras IPv6 de longitud fija y filtra por dirección de destino, mezclando paquetes enrutables, de enlace local y de multidifusión | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Recalcula la suma de verificación TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Agregación de recepción de segmentos de un mismo flujo en lote | `batch` |
| `gso_tcp` / `gso_udp` | Segmentación de envío de un súperpaquete | `split` |
| `mux_cache_hit` | Enrutamiento tras un acierto en la caché de flujos | `batch` |
| `mux_lpm_miss` | Búsqueda por coincidencia de prefijo más largo tras vaciar la caché | `batch` |

### Suite de punta a punta

El escenario por defecto `serve_local` ejecuta un bucle completo en `MockTunPair`: el par opuesto inyecta la solicitud, la red virtual intercambia direcciones y puertos antes de devolver, y el par opuesto consume la respuesta. Un solo ida y vuelta cubre recepción de paquetes del dispositivo, filtrado, asignación de pool, distribución por la red y envío por el dispositivo.

`--real-tun` añade el escenario `real_tun`, que ejecuta el mismo bucle en dispositivos reales:

- Linux: dos configuraciones, `itun+vnet_hdr` e `itun`.
- macOS: `itun` sobre `utun`.
- Windows: `itun` sobre Wintun.

Con la característica `cmp` habilitada, los escenarios reales también ejecutan la fila de referencia de `tun-rs`.

### Criterio de medición

Cada escenario calibra primero un lote de trabajo para que una muestra se aproxime a la ventana objetivo y luego recopila 31 muestras.

Ambos suites contabilizan los bytes de carga que el dispositivo realmente transfiere, por lo que las filas de distintas plataformas son directamente comparables.

Cada fila informa:

- `p50_ns` / `p99_ns`: tiempo mediano y del percentil 99 por unidad de trabajo.
- `mpps` / `throughput_gbps`: derivados del número de paquetes y bytes de la muestra mediana.
- `rss_kib`: RAM residente pico del proceso.
- `sys_cnt` / `ctx_sw`: conmutaciones de contexto voluntarias y no voluntarias; en Windows no existe el recuento equivalente, por lo que ambas columnas son siempre cero.
- `parity`: huella digital determinista de la salida del escenario.

Las huellas de ambos escenarios de punta a punta se toman de los bytes que el dispositivo realmente devuelve; un paquete erróneo cambia la huella y no devolver paquetes convierte esa fila en omitida.

Las filas que no alcanzan el número objetivo de ida y vuelta, que fallan al abrir el dispositivo o que producen un error durante la medición se marcan como omitidas en su totalidad y no participan en la comparación de la huella del informe.

## Parámetros de línea de comandos

Los parámetros de tiempo de ejecución van tras `--`:

- Argumentos posicionales `pkt`, `tun`, `all`: seleccionan el suite; el valor por defecto es `all`.
- `--json`: imprime un informe JSON en la salida estándar para que el guión de recopilación multihost lo analice.
- `--real-tun`: añade los escenarios de dispositivo real que requieren privilegios.
- `--sec <segundos>`: ventana objetivo de una muestra; rango de `0.001` a `1.0`, por defecto `0.05`.
- `--filter <subcadena>`: conserva solo las filas cuyo nombre de escenario o de implementación contenga dicha subcadena.
- `--bench`: marca que Cargo pasa a los objetivos con `harness = false`; el programa la ignora.

`--features cmp` es una característica de compilación de Cargo, no un parámetro de tiempo de ejecución; compila la implementación de referencia de `tun-rs` en el binario.

Los parámetros desconocidos se escriben en el flujo de error estándar y se ignoran; los guiones envoltorios pueden adjuntar sus propios parámetros sin interrumpir una recopilación prolongada.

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

Los campos numéricos solo indican posición; no son resultados de medición.

Descripción de campos:

- `parity`: cubre solo las filas no omitidas en la forma `escenario/implementación:huella_de_salida`; se ordena y se hace el hash, es independiente del tiempo transcurrido, por lo que distintas máquinas y compilaciones que produzcan la misma salida obtienen el mismo valor.
- `meta`: sistema operativo, arquitectura, grado de paralelismo disponible y modelo de CPU detectado de forma tentativa.
- `unit`: número de ejecuciones por unidad de cronometraje, por ejemplo un paquete, un lote o una segmentación.
- `iter`: número de unidades que contiene una muestra.
- `skip`: si no es vacío, indica que esa fila no se midió; los demás campos numéricos son cero.

Las filas omitidas no entran en la huella del informe: un fallo de permisos o un dispositivo ocupado no equivale a incertidumbre en la salida; el guión de recopilación compara por separado qué escenarios se omitieron y la razón.

## Recopilación multihost

`bench/bench.js` compila y recopila de forma nativa en cada host según la lista de `~/.config/action/bench.js`, escribe los informes brutos en `bench/data/<host>.json`, valida las huellas cruzadas entre hosts y sube los gráficos, y renderiza el resumen y los detalles en `i18n/zh/bench.md` y `bench/detail.md` de cada crate evaluado: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` y, para las filas de NIC reales, `itun_linux`, `itun_mac` y `itun_win`.

```sh
./itun_bench/bench/bench.js                 # todos los hosts de la lista
./itun_bench/bench/bench.js --local         # solo la máquina local
./itun_bench/bench/bench.js --host n1,winyx # hosts específicos
./itun_bench/bench/bench.js --real-tun      # añade filas de dispositivo real y usa --features cmp
./itun_bench/bench/bench.js --render        # no recopila; vuelve a renderizar desde caché
./itun_bench/bench/bench.js --offline       # conserva los enlaces SVG existentes; no sube
./itun_bench/bench/bench.js --timeout 1800  # límite de reloj real por host; por defecto 1800 s
```

La recopilación escribe a través de un directorio temporal; si un host falla o se agota el tiempo, se conserva el último resultado válido y no se mezclan archivos a medio escribir en la ronda actual.

- Los hosts fallidos se excluyen de la fusión de la ronda; los restantes continúan con la verificación y el renderizado; la ronda se interrumpe solo si no queda ningún host.
- Se comparan el conjunto de omitidas, la huella del informe, las huellas de las filas compartidas entre la familia de bucle y la familia de dispositivos reales, y las huellas internas de las filas de dispositivos reales.
- `--render --offline` solo lee la caché para regenerar tablas y gráficos.

## Dispositivos reales y referencia

Los escenarios reales requieren permisos para abrir `/dev/net/tun` (Linux), `utun` (macOS) o Wintun (Windows) y modifican las tablas de direcciones y enrutamiento del host. Se recomienda ejecutarlos en un host dedicado o en un espacio de nombres aislado.

- Linux suele requerir `CAP_NET_ADMIN`, macOS requiere root y Windows requiere permisos de administrador.
- Los hosts sin autorización marcan las filas reales como omitidas en lugar de abortar toda la ronda de recopilación.
- En Windows, ambas implementaciones resuelven `wintun.dll` por sí solas; si se necesita una ubicación no predeterminada, se define `ITUN_WINTUN_DLL` y el guión de recopilación la transmite al entorno de ejecución remoto.

La fila de referencia de `tun-rs` solo existe con la característica `cmp` habilitada. Usa las mismas direcciones IPv6, MTU y tráfico UDP de bucle; el criterio de medición es idéntico al de las filas de `itun`, por lo que en el mismo host las filas son directamente comparables.

El resumen general de esta suite se encuentra en la sección «Evaluación de rendimiento» al inicio del documento, y los detalles de todos los escenarios y de las NIC reales, en «Detalles de evaluación de rendimiento» al final; las secciones correspondientes de cada crate se generan a partir de la misma ronda de datos.

## Pruebas

La aritmética más propensa a fallos silenciosos en el informe está cubierta por `tests/`: interpolación P50/P99, conversión de tasas y que las filas omitidas no participan en la huella del informe. Ejecutar con la característica `test-util` habilitada:

```sh
cargo test -p itun_bench --features test-util
```

## Detalle de la evaluación de rendimiento

${ ./bench/detail.md }
