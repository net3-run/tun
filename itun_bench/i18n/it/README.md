# itun_bench

Suite di benchmark per l'elaborazione dei pacchetti e le prestazioni end-to-end di `itun`.

Raccoglie in modo unificato la larghezza di banda, le latenze P50/P99 per unità, la memoria RSS, i conteggi di commutazione di contesto e le impronte digitali deterministiche dell'output; funziona sia su dispositivi in memoria non privilegiati sia su dispositivi TUN reali per confrontare altre implementazioni.

È uno strumento interno al workspace, non pubblicato esternamente; i punti di ingresso sono `examples/bench.rs` e due `[[bench]]` con `harness = false`.

## Valutazione delle prestazioni

${ ./bench.md }

## Utilizzo di base

```sh
# Esegui entrambi i suite con output JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Misura solo l'elaborazione dei pacchetti
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Aggiungi il loopback TUN reale; richiede i permessi per aprire /dev/net/tun, utun o Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

È possibile eseguire direttamente un singolo harness:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suite

### Suite di elaborazione dei pacchetti

Non apre dispositivi; misura direttamente i percorsi caldi di `itun_pkt` e `itun_mux`.

| Scenario | Contenuto | Unità |
| --- | --- | --- |
| `ipv6_parse` | Analisi dell'intestazione IPv6 a lunghezza fissa e filtraggio per indirizzo di destinazione, con pacchetti misti di tipo instradabile, link-local e multicast | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Riscrittura della checksum TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Aggregazione in ricezione di un batch di segmenti dello stesso flusso | `batch` |
| `gso_tcp` / `gso_udp` | Frammentazione in invio di un super-pacchetto | `split` |
| `mux_cache_hit` | Smistamento dopo un colpo nella cache dei flussi | `batch` |
| `mux_lpm_miss` | Match a prefisso più lungo dopo la pulizia della cache | `batch` |

### Suite end-to-end

Lo scenario predefinito `serve_local` esegue un loopback completo su `MockTunPair`: il peer inietta una richiesta, la rete virtuale scambia indirizzi e porte e la restituisce, il peer consuma la risposta. Un round-trip copre ricezione del pacchetto dal dispositivo, filtraggio, allocazione dalla pool, distribuzione di rete e invio dal dispositivo.

`--real-tun` aggiunge lo scenario `real_tun`, che esegue lo stesso loopback su dispositivi reali:

- Linux: due configurazioni, `itun+vnet_hdr` e `itun`.
- macOS: `itun` su `utun`.
- Windows: `itun` su Wintun.

Con la feature `cmp` abilitata, gli scenari reali includono anche una riga di confronto con `tun-rs`.

### Criteri di misura

Ogni scenario calibra prima un batch di lavoro tale da avvicinare un campione alla finestra target, poi raccoglie 31 campioni.

Entrambi i suite conteggiano in base ai byte di payload effettivamente trasferiti dal dispositivo, quindi le righe di piattaforme diverse sono direttamente confrontabili.

Ogni riga riporta:

- `p50_ns` / `p99_ns`: tempo mediano e percentile 99 per unità di lavoro.
- `mpps` / `throughput_gbps`: derivati dal numero di pacchetti e byte del campione mediano.
- `rss_kib`: memoria residente di picco del processo.
- `sys_cnt` / `ctx_sw`: commutazioni di contesto volontarie e non volontarie; su Windows non esistono contatori corrispondenti, entrambe le colonne sono sempre zero.
- `parity`: impronta digitale deterministica dell'output dello scenario.

Le impronte dei due scenari end-to-end provengono dai byte effettivamente restituiti dal dispositivo: un pacchetto errato modifica l'impronta, l'assenza di risposta rende la riga saltata.

Le righe che non raggiungono il numero target di round-trip, falliscono nell'apertura del dispositivo o presentano errori durante la misura sono marcate come saltate per l'intera riga ed escluse dal confronto delle impronte del report.

## Parametri della riga di comando

I parametri di runtime si trovano dopo `--`:

- Argomenti posizionali `pkt`, `tun`, `all`: selezionano il suite, predefinito `all`.
- `--json`: stampa un report JSON sulla stdout, per l'analisi da parte di script di raccolta multi-host.
- `--real-tun`: aggiunge gli scenari su dispositivi reali che richiedono privilegi.
- `--sec <secondi>`: finestra target per campione, intervallo da `0.001` a `1.0`, predefinito `0.05`.
- `--filter <sottostringa>`: mantiene solo le righe il cui nome di scenario o di implementazione contiene la sottostringa.
- `--bench`: flag passato da Cargo ai target con `harness = false`, ignorato dal programma.

`--features cmp` è una feature di compilazione di Cargo, non un parametro di runtime; incorpora l'implementazione di confronto `tun-rs` nel binario.

I parametri sconosciuti vengono stampati sulla stderr e poi ignorati; gli script wrapper possono aggiungere i propri parametri senza interrompere una raccolta prolungata.

## Report JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "modello CPU"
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

I campi numerici sono solo segnaposto, non risultati di misura.

Descrizione dei campi:

- `parity`: copre solo le righe non saltate, formato `scenario/implementazione:impronta_output`, ordinato e hashato; è indipendente dai tempi di esecuzione, quindi host diversi e build diversi producono lo stesso valore purché l'output sia identico.
- `meta`: sistema operativo, architettura, parallelismo disponibile e modello CPU rilevato in modo best-effort.
- `unit`: numero di esecuzioni per unità di misura, ad esempio un pacchetto, un batch o una frammentazione.
- `iter`: numero di unità contenute in un campione.
- `skip`: se non vuoto, indica che la riga non è stata misurata; gli altri campi numerici sono zero.

Le righe saltate non entrano nell'impronta del report: un fallimento di permessi o un dispositivo occupato non equivale a output incerto; lo script di raccolta confronta separatamente quali scenari sono stati saltati e il motivo.

## Raccolta multi-host

`bench/bench.js` compila nativamente e raccoglie i dati host per host secondo l'elenco in `~/.config/action/bench.js`, scrive i report grezzi in `bench/data/<host>.json`, verifica le impronte digitali tra gli host e quindi carica i grafici, ed esegue il rendering di panoramica e dettagli in `i18n/zh/bench.md` e `bench/detail.md` di ciascun crate sottoposto a benchmark: `itun`, `itun_pkt`, `itun_mux`, `itun_bench`, nonché `itun_linux`, `itun_mac` e `itun_win`, corrispondenti alle righe delle schede di rete reali.

```sh
./itun_bench/bench/bench.js                 # tutti gli host dell'elenco
./itun_bench/bench/bench.js --local         # solo l'host locale
./itun_bench/bench/bench.js --host n1,winyx # host specifici
./itun_bench/bench/bench.js --real-tun      # aggiunge righe di dispositivi reali e usa --features cmp
./itun_bench/bench/bench.js --render        # senza raccolta, rigenera dalla cache
./itun_bench/bench/bench.js --offline       # mantiene i collegamenti SVG esistenti, nessun upload
./itun_bench/bench/bench.js --timeout 1800  # limite di wall clock per host, predefinito 1800 s
```

La raccolta scrive tramite un directory di staging, quindi in caso di fallimento o timeout di un host viene conservato l'ultimo risultato valido; file parzialmente scritti non contaminano la sessione corrente.

- Gli host falliti vengono esclusi dalla fusione della sessione corrente; gli altri host continuano con verifica e rendering. L'intera sessione si interrompe solo se non resta alcun host.
- Vengono confrontati: l'insieme delle righe saltate, le impronte del report, le impronte delle righe condivise tra la famiglia loopback e quella dei dispositivi reali, e le impronte interne alle righe di dispositivi reali.
- `--render --offline` legge solo dalla cache per rigenerare tabelle e grafici.

## Dispositivi reali e confronto

Gli scenari reali richiedono i permessi per aprire `/dev/net/tun` (Linux), `utun` (macOS) o Wintun (Windows) e modificano gli indirizzi e la tabella di routing dell'host. Si consiglia di eseguirli su un host dedicato o in un namespace isolato.

- Linux richiede in genere `CAP_NET_ADMIN`, macOS richiede root, Windows richiede privilegi di amministratore.
- Gli host non autorizzati marcano le righe reali come saltate, invece di interrompere l'intera sessione di raccolta.
- Su Windows, entrambe le implementazioni risolvono autonomamente `wintun.dll`; in caso di percorso non predefinito, impostare `ITUN_WINTUN_DLL`, lo script di raccolta lo passa all'ambiente di esecuzione remoto.

Il confronto con `tun-rs` esiste solo quando è abilitata la feature `cmp`. Usa gli stessi indirizzi IPv6, MTU e traffico UDP loopback; i criteri di misura sono allineati alle righe di `itun`, quindi le righe sullo stesso host sono direttamente confrontabili.

Il riepilogo della suite si trova nella sezione «Benchmark di prestazioni» all'inizio del documento; tutti gli scenari e i dettagli delle NIC reali sono nella sezione «Dettagli del benchmark di prestazioni» in fondo al documento; le sezioni corrispondenti di ciascun crate sono generate dallo stesso giro di dati.

## Test

L'aritmetica più soggetta ad errori silenziosi nel report è coperta da `tests/`: interpolazione P50/P99, conversione dei tassi ed esclusione delle righe saltate dall'impronta del report. Eseguito con la feature `test-util` abilitata:

```sh
cargo test -p itun_bench --features test-util
```

## Dettaglio della valutazione delle prestazioni

${ ./bench/detail.md }
