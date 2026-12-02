# itun_bench

Suite de referència de rendiment de processament de paquets i d'extrem a extrem per a `itun`.

Recull de manera unificada el rendiment, la latència P50/P99 per unitat, la RSS, el recomptatge de commutacions de context i l'emprenta de sortida determinista; funciona tant en dispositius de memòria sense privilegis com en dispositius TUN reals per comparar amb altres implementacions.

És una eina d'ús intern a l'espai de treball que no es publica, amb l'entrada a `examples/bench.rs` i dos `[[bench]]` amb `harness = false`.

## Avaluació de rendiment

${ ./bench.md }

## Ús bàsic

```sh
# Executa els dos suites i surt en format JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Mesura només el processament de paquets
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Afegeix un bucle real de TUN; cal permís per obrir /dev/net/tun, utun o Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

També es pot executar un sol harness directament:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suites

### Suite de processament de paquets

No obre cap dispositiu; mesura directament el camí calent de `itun_pkt` i `itun_mux`.

| Escenari | Contingut | Unitat |
| --- | --- | --- |
| `ipv6_parse` | Analitza capçals IPv6 de longitud fixa i filtra per adreça de destinació, amb una barreja de paquets enrutjables, locals de l'enllaç i de difusió grupal | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Reescriu la suma de comprovació TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Agregació de recepció d'un lot de segments del mateix flux | `batch` |
| `gso_tcp` / `gso_udp` | Segmentació d'enviament d'un superpaquet | `split` |
| `mux_cache_hit` | Distribució després d'un encert a la memòria cau de fluxos | `batch` |
| `mux_lpm_miss` | Coincidència de prefix més llarg després de buidar la memòria cau | `batch` |

### Suite d'extrem a extrem

L'escenari per defecte `serve_local` executa un bucle complet sobre `MockTunPair`: l'extrem contrari injecta sol·licituds, la xarxa virtual intercanvia adreces i ports i retorna la resposta, i l'extrem contrari la consumeix. Un sol vaix i torna cobreix la recepció de paquets del dispositiu, la filtració, l'assignació de la memòria, la distribució de xarxa i l'enviament del dispositiu.

`--real-tun` afegeix l'escenari `real_tun`, que executa el mateix bucle sobre dispositius reals:

- Linux: dues configuracions, `itun+vnet_hdr` i `itun`.
- macOS: `itun` sobre `utun`.
- Windows: `itun` sobre Wintun.

Amb el caràcter `cmp` activat, els escenaris reals també executen una línia de referència de `tun-rs`.

### Criteri de mesura

Cada escenari primer calibra un lot de treball perquè una mostra s'apropi a la finestra objectiu, i aleshores recull 31 mostres.

Els dos suites es comptabilitzen segons els bytes de càrrega que el dispositiu transfa realment, de manera que les línies de plataformes diferents es poden llegir directament en comparació.

Cada línia informa de:

- `p50_ns` / `p99_ns`: temps mediana i del percentil 99 per unitat de treball.
- `mpps` / `throughput_gbps`: deduits del nombre de paquets i bytes de la mostra mediana.
- `rss_kib`: memòria resident de pic del procés.
- `sys_cnt` / `ctx_sw`: commutacions de context voluntàries i no voluntàries; Windows no disposa dels comptadors corresponents, de manera que les dues columnes són sempre zero.
- `parity`: emprenta determinista de la sortida d'aquest escenari.

Les emprentes dels dos escenaris d'extrem a extrem es deriven dels bytes que el dispositiu retorna realment, de manera que un paquet incorrecte canvia l'emprenta i no respondre converteix la línia en omesa.

Les línies que no aconsegueixen el nombre objectiu de vaix i torna, que fallen en obrir el dispositiu o que surten errors durant la mesura es marquen senceres com a omeses i no participen en la comparació de l'emprenta de l'informe.

## Paràmetres de la línia d'ordres

Els paràmetres en temps d'execució van després de `--`:

- Paràmetres posicionals `pkt`, `tun`, `all`: trien el suite; el valor per defecte és `all`.
- `--json`: imprimeix un informe JSON a la sortida estàndard perquè els guions de recollida multihost ho puguin analitzar.
- `--real-tun`: afegeix escenaris de dispositius reals que requereixen privilegis.
- `--sec <segons>`: finestra objectiu d'una sola mostra, amb un interval de `0.001` a `1.0`; el valor per defecte és `0.05`.
- `--filter <subcadena>`: només manté les línies el nom de l'escenari o de la implementació de les quals conté la subcadena.
- `--bench`: marcador que Cargo passa a les destinacions amb `harness = false`; el programa l'ignora.

`--features cmp` és un caràcter de compilació de Cargo, no un paràmetre en temps d'execució; inclou la implementació de referència de `tun-rs` a l'executable.

Els paràmetres desconeguts s'imprimeixen a l'error estàndard i s'ignoren; els guions envoltadors poden afegir els seus propis paràmetres sense interrompre una recollida de llarga durada.

## Informe JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "model de CPU"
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

Els camps numèrics només indiquen la posició; no són resultats de mesura.

Descripció dels camps:

- `parity`: cobreix només les línies no omeses, amb el format `escenari/implementació:emprenta de sortida`; es ordena i es fa hash, i no depèn del temps, de manera que hosts i compiacions diferents obtenen el mateix valor sempre que la sortida sigui idèntica.
- `meta`: sistema operatiu, arquitectura, paral·lelisme disponible i model de CPU detectat de manera òptima.
- `unit`: nombre d'execucions per unitat de cronometratge, per exemple un paquet, un lot o una segmentació.
- `iter`: nombre d'unitats que conté una mostra.
- `skip`: si no és buit, indica que la línia no s'ha mesurat; els altres camps numèrics són zero.

Les línies omeses no entren a l'emprenta de l'informe: un fallament de permís o un dispositiu ocupat no equivalen a una sortida incerta; el guió de recollida compara per separat quins escenaris s'han omès i per què.

## Recollida multihost

`bench/bench.js`, segons la llista d'amfitrions de `~/.config/action/bench.js`, compila i recull dades de manera nativa per a cada amfitrió, escriu els informes bruts a `bench/data/<amfitrió>.json`, valida les empremtes inter-amfitrions abans de pujar els gràfics, i renderitza el resum i el detall a `i18n/zh/bench.md` i `bench/detail.md` de cada crate avaluat: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` i, per a les línies de xarxa real, `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # tots els hosts de la llista
./itun_bench/bench/bench.js --local         # només l'host local
./itun_bench/bench/bench.js --host n1,winyx # hosts especificats
./itun_bench/bench/bench.js --real-tun      # afegeix línies de dispositius reals i usa --features cmp
./itun_bench/bench/bench.js --render        # no recull, re-renderitza des de la memòria cau
./itun_bench/bench/bench.js --offline       # conserva els enllaços SVG existents, no puja
./itun_bench/bench/bench.js --timeout 1800  # límit de rellotge paret per host, 1800 s per defecte
```

La recollida s'escriu mitjançant un directori d'intermediació, de manera que si un host falla o s'atura per temps, es conserva el bon resultat anterior i no es barregen fitxers mig escrits en el cicle actual.

- Els hosts que fallen s'eliminen de la fusió del cicle; els hosts restants continuen validant i renderitzant; només quan no en queda cap s'interromp tot el cicle.
- Es comparen el conjunt de línies omeses, l'emprenta de l'informe, les emprentes de les línies compartides entre la família de bucles i la família de dispositius reals, i l'emprenta interna de les línies de dispositius reals.
- `--render --offline` només llegeix la memòria cau per regenerar les taules i els gràfics.

## Dispositius reals i referència

Els escenaris reals calen permís per obrir `/dev/net/tun` (Linux), `utun` (macOS) o Wintun (Windows) i modifiquen la taula d'adreces i de ruta de l'host. Es recomana executar-los en un host dedicat o en un espai de noms aïllat.

- A Linux normalment cal `CAP_NET_ADMIN`, a macOS cal root i a Windows cal permís d'administrador.
- Els hosts sense permís marquen les línies reals com a omeses en lloc d'interrompre tot el cicle de recollida.
- A Windows, les dues implementacions resolen `wintun.dll` per elles mateixes; si cal una ubicació no prèvia, s'ha de configurar `ITUN_WINTUN_DLL` i el guió de recollida el passa a l'entorn d'execució remota.

La referència de `tun-rs` només existeix amb el caràcter `cmp` activat. Utilitza les mateixes adreces IPv6, MTU i tràfic de bucle UDP; el criteri de mesura és idèntic al de les línies d'`itun`, de manera que les línies del mateix host es poden llegir directament en comparació.

El panorama d'aquest conjunt es troba a l'inici del document sota «Avaluació de rendiment»; tots els escenaris i el detall de les xarxes reals es troben al final sota «Detall de l'avaluació de rendiment»; els capítols corresponents de cada crate es generen amb la mateixa ronda de dades.

## Proves

L'aritmètica més susceptible d'errors silenciosos a l'informe està coberta per `tests/`: interpolació P50/P99, conversió de velocitats i que les línies omeses no participin a l'emprenta de l'informe. Executeu amb el caràcter `test-util` activat:

```sh
cargo test -p itun_bench --features test-util
```

## Detall de l'avaluació de rendiment

${ ./bench/detail.md }
