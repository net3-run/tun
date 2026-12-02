# itun_bench

Skupina za mjerenje performansi obrade paketa i kraj-to-kraj za `itun`.

Jedinstveno prikuplja propusnost, P50/P99 latenciju po jedinici, RSS, broj prekida konteksta i deterministički otisak izlaza; radi i na neovlaštenim uređajima u memoriji te omogućuje usporedbu s drugim implementacijama na stvarnim TUN uređajima.

Ovo je alat isključivo za upotrebu unutar radnog prostora, nije javno objavljen; ulazne točke su `examples/bench.rs` i dva `[[bench]]` s `harness = false`.

## Ocjena performansi

${ ./bench.md }

## Osnovna upotreba

```sh
# Pokretanje obje skupine s izlazom u JSON obliku
cargo run --profile bench --example bench -p itun_bench -- --json all

# Samo mjerenje obrade paketa
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Dodavanje stvarnog TUN pulta; zahtijeva privilegije za otvaranje /dev/net/tun, utun ili Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Može se i izravno pokrenuti pojedinacni harness:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Skupine

### Skupina za obradu paketa

Ne otvara uređaj, izravno mjeri vruće staze `itun_pkt` i `itun_mux`.

| Scenarij | Sadržaj | Jedinica |
| --- | --- | --- |
| `ipv6_parse` | Parsiranje fiksne duljine IPv6 zaglavlja i filtriranje po odredbenoj adresi, s mješavinom rutabilnih, link-lokalnih i multicast paketa | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Preracun TCP/UDP zbroja provjere | `pkt` |
| `gro_tcp` / `gro_udp` | Primanje i agregacija serije segmenata istog toka | `batch` |
| `gso_tcp` / `gso_udp` | Cijepanje i slanje segmenata iz superpaketa | `split` |
| `mux_cache_hit` | Usmjeravanje nakon pogotka u kešu tokova | `batch` |
| `mux_lpm_miss` | Najdulji prefiks nakon čišćenja keša | `batch` |

### Skupina kraj-to-kraj

Zadani scenarij `serve_local` pokreće puni pul na `MockTunPair`: protivna strana ubacuje zahtjev, virtualna mreža razmjenjuje adrese i portove te vraća, protivna strana troši odgovor. Jedan put-povrat pokriva primanje na uređaju, filtriranje, dodjelu iz spremnika, distribuciju kroz mrežu i slanje s uređaja.

`--real-tun` dodaje scenarij `real_tun`, pokreće isti pul na stvarnom uređaju:

- Linux: konfiguracije `itun+vnet_hdr` i `itun`.
- macOS: `itun` na `utun`.
- Windows: `itun` na Wintun.

Nakon uključivanja značajke `cmp`, stvarni scenariji pokreću i red za usporedbu s `tun-rs`.

### Kriteriji mjerenja

Svaki scenarij prvo kalibrira seriju radnog opterećenja tako da jedan uzorak bude blizu ciljnog prozora, zatim se prikuplja 31 uzorak.

Obje skupine statistički obrađuju bajtove opterećenja koja uređaj stvarno prenosi, pa se redovi na različitim platformama mogu izravno uspoređivati.

Svaki red izvješćuje:

- `p50_ns` / `p99_ns`: medijana i 99. percentil trajanja po jedinici rada.
- `mpps` / `throughput_gbps`: izvedeno iz broja paketa i bajtova medijanskog uzorka.
- `rss_kib`: vršna rezidentna memorija procesa.
- `sys_cnt` / `ctx_sw`: dobrovoljni i prinudni prekidi konteksta; na Windowsu nema odgovarajućih brojača, obje stupce su stalno nula.
- `parity`: deterministički otisak izlaza za taj scenarij.

Otisci za oba kraj-to-kraj scenarija izvedeni su iz bajtova koje uređaj stvarno vrati, pa pogrešan odgovornik mijenja otisak, a nedostatak odgovora čini red preskočenim.

Redovi koji nisu dostigli ciljani broj put-povrata, gdje je otvaranje uređaja završilo greškom ili gdje je tijekom mjerenja došlo do greške, označeni su u cijelosti kao preskočeni i ne sudjeluju u usporedbi otiska izvješća.

## Parametri naredbene linije

Parametri za vrijeme izvršavanja nalaze se nakon `--`:

- Pozicijski parametri `pkt`, `tun`, `all`: odabir skupine, zadano `all`.
- `--json`: ispisuje JSON izvješće na standardni izlaz za parsiranje skriptom za prikupljanje na više domaćina.
- `--real-tun`: dodaje stvarne scenarije uređaja koji zahtijevaju privilegije.
- `--sec <sek>`: ciljni prozor za pojedinačni uzorak, raspon `0.001` do `1.0`, zadano `0.05`.
- `--filter <podniska>`: zadržava samo redove čije imeno scenarija ili implementacije sadrže tu podnisku.
- `--bench`: oznaku koju Cargo proslijeđuje ciljevima s `harness = false`, program je ignora.

`--features cmp` je Cargo značajka na razini kompilacije, a ne parametar za vrijeme izvršavanja; u binarnu datoteku ugrađuje referentnu implementaciju `tun-rs`.

Nepoznati parametri ispišu se na standardnu grešku pa se ignoriraju, omotače skripte mogu dodati svoje parametre bez prekidanja dugog prikupljanja.

## JSON izvješće

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "Tip CPU-a"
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

Brojčana polja služe samo za označavanje položaja, nisu rezultat mjerenja.

Opis polja:

- `parity`: pokriva samo nepreskočene redove u obliku `scenarij/impl:otisak_izlaza`, nakon sortiranja se hasira; neovisno o trajanju, pa različiti domaćini i izgradnje daju istu vrijednost sve dok su izlazi identični.
- `meta`: operacijski sustav, arhitektura, dostupna razina paralelizma i CPU tip otkriven s najboljom mogućom točnošću.
- `unit`: broj izvršenja jedne vremenske jedinice, npr. jedan paket, jedna serija ili jedno cijepanje.
- `iter`: broj jedinica u jednom uzorku.
- `skip`: ako nije prazno, red nije izmjeren, ostala brojčna polja su nula.

Preskočeni redovi ne ulaze u otisak izvješća: jedan neuspjeh privilegija ili zauzet uređaj ne znači nedeterministički izlaz; skripta za prikupljanje odvojeno uspoređuje koji su scenariji preskočeni i zbog čega.

## Prikupljanje na više domaćina

`bench/bench.js` prema popisu domaćina u `~/.config/action/bench.js` kompajlira i prikuplja nativno po svakom, upisuje sirovo izvješće u `bench/data/<domaćin>.json`, provjerava otiske između domaćina pa uploada graf, te u svakom testiranom crateu renderira sažetak i detalje u `i18n/zh/bench.md` i `bench/detail.md`: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` te `itun_linux`, `itun_mac`, `itun_win` za redove stvarnih mrežnih kartica.

```sh
./itun_bench/bench/bench.js                 # svi domaćini iz popisa
./itun_bench/bench/bench.js --local         # samo lokalno
./itun_bench/bench/bench.js --host n1,winyx # specificirani domaćini
./itun_bench/bench/bench.js --real-tun      # dodaje redove stvarnih uređaja i koristi --features cmp
./itun_bench/bench/bench.js --render        # bez prikupljanja, ponovni render iz keša
./itun_bench/bench/bench.js --offline       # zadržava postojeće SVG veze, bez uploada
./itun_bench/bench/bench.js --timeout 1800  # zidni satni limit po domaćinu, zadano 1800 s
```

Prikupljanje piše kroz privremeni direktorij, pa se pri neuspjehu ili isteku domaćina zadržava prethodni ispravan rezultat, a poluupisane datoteke ne ulaze u tekuću rundu.

- Neuspjeli domaćini isključe se iz spajanja te runde, ostali nastavljaju s provjerom i renderom; cijela runda prekida se tek kada ne ostane nijedan.
- Uspoređuju se skupovi preskočenih, otisak izvješća, otisci zajedničkih redova pultne i stvarne uređajne skupine te unutarnji otisci redova stvarnih uređaja.
- `--render --offline` samo čita keš i ponovno generira tablice i grafove.

## Stvarni uređaji i usporedba

Stvarni scenariji zahtijevaju privilegije za otvaranje `/dev/net/tun` (Linux), `utun` (macOS) ili Wintun (Windows) te mijenjaju adrese i tablice usmjeravanja domaćinskog sustava. Preporučuje se pokretanje na namjenjenom domaćinu ili u izoliranom imenosnim prostoru.

- Linux obično zahtijeva `CAP_NET_ADMIN`, macOS zahtijeva root, Windows zahtijeva administrativne privilegije.
- Nedozvoljeni domaćini označavaju stvarne redove kao preskočene, a ne prekidaju cijelu rundu prikupljanja.
- Obje implementacije na Windowsu same rješavaju `wintun.dll`; ako treba netipična lokacija, postavi `ITUN_WINTUN_DLL`, skripta za prikupljanje proslijedit će je u daljinom izvršnom okruženju.

Referentna implementacija `tun-rs` postoji samo kada je uključena značajka `cmp`. Koristi iste IPv6 adrese, MTU i UDP pulne, kriteriji mjerenja uskladeni su s redovima `itun`, pa se redovi na istom domaćinu mogu izravno uspoređivati.

Pregled ove skupine vidjeti u "Ocjena performansi" na početku, svi scenariji i detalji stvarnih mrežnih kartica u "Detalji ocjene performansi" na kraju; odgovarajuće odjeljke svakog cratea generira ista runda podataka.

## Testiranje

Arithmeticu koja u izvješćima najlakše tiho završi s greškom pokrivaju `tests/`: interpolacija P50/P99, pretvorba brzina te da preskočeni redovi ne ulaze u otisak izvješća. Pokreni nakon uključivanja značajke `test-util`:

```sh
cargo test -p itun_bench --features test-util
```

## Detalji ocjene performansi

${ ./bench/detail.md }
