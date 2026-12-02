# itun_bench

Kit de referințe pentru procesarea pachetelor și performanța end-to-end a `itun`.

Colectează uniform: lățimea de bandă, latențele P50/P99 pe unitate, RSS, numărătorile de comutări de context și amprenta deterministă a ieșirii; rulează pe dispozitive de memorie fără privilegii și pe dispozitive TUN reale pentru compararea cu alte implementări.

Instrument intern, utilizat doar în spațiul de lucru și nepublicat extern; punctele de intrare sunt `examples/bench.rs` și două `[[bench]]` cu `harness = false`.

## Evaluarea performanței

${ ./bench.md }

## Utilizare de bază

```sh
# Rulează ambele suite și emite ieșire în JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Testează doar procesarea pachetelor
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Adaugă bucla reală TUN; necesită permisiuni de deschidere a /dev/net/tun, utun sau Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Se poate rula și un singur harness direct:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suite

### Suite de procesare a pachetelor

Nu deschide niciun dispozitiv; măsoară direct calea fierbinte a `itun_pkt` și `itun_mux`.

| Scenariu | Conținut | Unitate |
| --- | --- | --- |
| `ipv6_parse` | Analizează anteturile IPv6 de lungime fixă și filtrează după adresa de destinație, cu pachete mixte rutabile, locale pe legătură și de difuzare | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Recalculează sumele de control TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Agregare la primire a unui lot de fragmente din același flux | `batch` |
| `gso_tcp` / `gso_udp` | Fragmentare la trimitere a unui pachet supradimensionat | `split` |
| `mux_cache_hit` | Distribuire după nuci din cache-ul de fluxuri | `batch` |
| `mux_lpm_miss` | Corespondența cu prefixul cel mai lung după golirea cache-ului | `batch` |

### Suite end-to-end

Scenariul implicit `serve_local` rulează o buclă completă pe `MockTunPair`: partea opusă injectează cereri, rețeaua virtuală schimbă adresele și porturile și trimite răspunsurile înapoi, partea opusă le consumă. O tură acoperă recepția pachetelor de dispozitiv, filtrarea, alocarea din piscină, distribuirea pe rețea și trimiterea de dispozitiv.

`--real-tun` adaugă scenariul `real_tun`, rulând aceeași buclă pe dispozitive reale:

- Linux: două configurații, `itun+vnet_hdr` și `itun`.
- macOS: `itun` pe `utun`.
- Windows: `itun` pe Wintun.

Cu trăsătura `cmp` activată, scenariile reale rulează și un rând de control `tun-rs`.

### Criterii de măsurare

Fiecare scenariu calibrează mai întâi un lot de lucru astfel încât un eșantion să se apropie de fereastra țintă, apoi colectează 31 de eșantioane.

Ambele suite raportează pe octeții de sarcină transportați efectiv de dispozitiv, deci rândurile de pe platforme diferite pot fi citite direct unul alături de celălalt.

Fiecare rând raportează:

- `p50_ns` / `p99_ns`: durata mediană și la percentila 99 pe unitate de lucru.
- `mpps` / `throughput_gbps`: derivate din numărul de pachete și octeți din eșantionul median.
- `rss_kib`: memoria rezidentă de vârf a procesului.
- `sys_cnt` / `ctx_sw`: comutări de context voluntare și nevoluntare; Windows nu are numărători corespunzătoare, cele două coloane sunt permanent zero.
- `parity`: amprenta deterministă a ieșirii scenariului.

Amprentele ambelor scenarii end-to-end derivă din octeții chiar trimiși înapoi de dispozitiv; un pachet greșit modifică amprenta, iar lipsa oricărui pachet face ca rândul să fie marcat ca sărit.

Rândurile care nu ating numărul țintă de tururi, care eșuează la deschiderea dispozitivului sau care dau eroare la măsurare sunt marcate integral ca sărite și nu participă la compararea amprentei raportului.

## Parametri de linie de comandă

Parametrii la runtime se află după `--`:

- Argumentele poziționale `pkt`, `tun`, `all`: aleg suita, implicit `all`.
- `--json`: afișează un raport JSON pe ieșirea standard, pentru a fi analizat de scripturile de colectare multi-gazdă.
- `--real-tun`: adaugă scenarii pe dispozitive reale care necesită privilegii.
- `--sec <secunde>`: fereastra țintă pentru un eșantion, intervalul `0.001` – `1.0`, implicit `0.05`.
- `--filter <subșir>`: păstrează doar rândurile ale căror nume de scenariu sau de implementare conțin subșirul.
- `--bench`: marcaj transmis de Cargo pentru ținte cu `harness = false`, ignorat de program.

`--features cmp` este o trăsătură la compilare a Cargo, nu un parametru la runtime; compilează implementarea de control `tun-rs` în binar.

Parametrii necunoscuți sunt afișați pe ieșirea de eroare și apoi ignorați; scripturile de ambalaj pot adăuga propriile parametri fără a întrerupe o colectare de durată lungă.

## Raport JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "modelul CPU"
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

Câmpurile numerice sunt doar poziționale, nu rezultate de măsurare.

Descrierea câmpurilor:

- `parity`: acoperă doar `scenariu/implementare:amprenta ieșirii` pentru rândurile nesărite, ordonate și hash-uite; nu depinde de timpi, deci pe gazde și compilări diferite se obține aceeași valoare atâta timp ce ieșirea este identică.
- `meta`: sistem de operare, arhitectură, gradul de paralelism disponibil și modelul CPU detectat pe bază de efort.
- `unit`: numărul de execuții pe o unitate de timpuire, de exemplu un pachet, un lot sau o fragmentare.
- `iter`: numărul de unități cuprinse într-un eșantion.
- `skip`: nevid înseamnă că rândul nu a fost măsurat, celelalte câmpuri numerice sunt zero.

Rândurile sărite nu intră în amprenta raportului: un eșec de permisiuni sau un dispozitiv ocupat nu echivalează cu o ieșire incertă; scriptul de colectare compară separat ce scenarii au fost sărite și de ce.

## Colectare multi-gazdă

`bench/bench.js` compilează nativ și colectează gazdă cu gazdă conform listei din `~/.config/action/bench.js`, scrie rapoartele brute în `bench/data/<gazdă>.json`, verifică amprentele trans-gazdă, urcă graficele și randează pe scurt și detaliile în `i18n/zh/bench.md` și `bench/detail.md` pentru fiecare crate evaluat: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` și, pentru rândurile de interfață rețea reală, `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # toate gazdele din listă
./itun_bench/bench/bench.js --local         # doar gazda locală
./itun_bench/bench/bench.js --host n1,winyx # gazde specifice
./itun_bench/bench/bench.js --real-tun      # adaugă rânduri pe dispozitive reale și folosește --features cmp
./itun_bench/bench/bench.js --render        # nu colectează, randează din nou din cache
./itun_bench/bench/bench.js --offline       # păstrează legăturile SVG existente, nu urcă
./itun_bench/bench/bench.js --timeout 1800  # limită de timp real per gazdă, implicit 1800 secunde
```

Colectarea scrie printr-un director de stocare intermediară, astfel încât în caz de eșec sau expirare a unei gazde se păstrează rezultatul bun anterior, fără a amesteca fișiere nescrise complet în runda curentă.

- Gazdele eșuate sunt excluse din agregarea rundei, restul continuă verificarea și randarea; runda se încheie integral doar când nu mai rămâne nicio gazdă.
- Se compară: mulțimea rândurilor sărite, amprenta raportului, amprentele rândurilor comune dintre familia de buclă și familia de dispozitive reale, precum și amprentele interne ale rândurilor de dispozitive reale.
- `--render --offline` citește doar cache-ul și regenerează tabelele și graficele.

## Dispozitive reale și control

Scenariile reale necesită permisiuni de deschidere a `/dev/net/tun` (Linux), `utun` (macOS) sau Wintun (Windows) și modifică tabelele de adrese și de rutare ale gazdei. Se recomandă rulare pe o gazdă dedicată sau într-un spațiu de nume izolat.

- Linux necesită de obicei `CAP_NET_ADMIN`, macOS necesită root, Windows necesită permisiuni de administrator.
- Gazdele neautorizate marchează rândurile reale ca sărite, în loc să întrerupă toată colectarea.
- Ambele implementări de pe Windows parcurg singure `wintun.dll`; pentru o locație diferită de cea implicită, se setează `ITUN_WINTUN_DLL`, iar scriptul de colectare îl transmite mediului de rulare la distanță.

Controlul `tun-rs` există doar cu trăsătura `cmp` activată. Folosește aceleași adrese IPv6, același MTU și același trafic UDP de buclă, cu criterii de măsurare identice cu rândurile `itun`, deci rândurile de pe aceeași gazdă pot fi citite direct unul alături de celălalt.

Prezentarea generală a suitei se găsește la începutul documentului, în „Evaluarea performanței"; detaliile tuturor scenariilor și a interfațelor de rețea reale, la final, în „Detaliile evaluării performanței"; secțiunile corespunzătoare ale fiecărui crate sunt generate din aceeași rundă de date.

## Teste

Aritmetica care poate produce erori tacute în raport este acoperită de `tests/`: interpolarea P50/P99, conversia ratelor și faptul că rândurile sărite nu participă la amprenta raportului. Se rulează cu trăsătura `test-util` activată:

```sh
cargo test -p itun_bench --features test-util
```

## Detalii evaluare performanță

${ ./bench/detail.md }
