# itun_bench

Suica za benchmarkiranje obrade paketa i end-to-end performansi `itun`.

Jedinstveno prikuplja propust, P50/P99 latenciju po jedinici, RSS, broj prekida konteksta i deterministički otisak izlaza; radi i na neprivilegijisanim memorijskim uređajima, i na stvarnim TUN uređajima za poređenje sa drugim implementacijama.

Ovo je alat unutar radnog prostora, ne objavljuje se spolja; ulazne tačke su `examples/bench.rs` i dva `[[bench]]` cilja sa `harness = false`.

## Merenje performansi

${ ./bench.md }

## Osnovna upotreba

```sh
# Pokreni obe suice i ispiši u JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Mera samo obradu paketa
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Dodaj stvarni TUN loopback; zahteva dozvolu za otvaranje /dev/net/tun, utun ili Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Može se pokrenuti i pojedinačni harness direktno:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suice

### Suica za obradu paketa

Ne otvara uređaj, direktno meri tople putanje `itun_pkt` i `itun_mux`.

| Scenario | Sadržaj | Jedinica |
| --- | --- | --- |
| `ipv6_parse` | Parsiranje fiksne dužine IPv6 zaglavlja i filtriranje po adresi odredišta; mešavina routable, link-local i multicast paketa | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Preizračunavanje TCP/UDP checksuma | `pkt` |
| `gro_tcp` / `gro_udp` | RX agregacija segmenata iste struje u lotu | `batch` |
| `gso_tcp` / `gso_udp` | TX segmentacija jednog superpaketa | `split` |
| `mux_cache_hit` | Usmeravanje nakon pogodke u strujnom kešu | `batch` |
| `mux_lpm_miss` | LPM nakon čišćenja keša | `batch` |

### End-to-end suica

Podrazumevani scenario `serve_local` pokreće puni loopback na `MockTunPair`: suprotna strana ubacuje zahtev, virtuelna mreža zamenjuje adrese i portove pa vraća, suprotna strana potroši odgovor. Jedan RTT pokriva primanje paketa na uređaju, filtriranje, dodelu iz poola, mrežno distribuiranje i slanje sa uređaja.

`--real-tun` dodaje scenario `real_tun`, pokreće isti loopback na stvarnom uređaju:

- Linux: dve konfiguracije – `itun+vnet_hdr` i `itun`.
- macOS: `itun` na `utun`.
- Windows: `itun` na Wintun.

Kada se omogući `cmp` feature, stvarni scenariji pokreću i `tun-rs` kontrolnu liniju.

### Metodologija merenja

Svaki scenario prvo kalibriše količinu posla tako da jedan uzorak bude blizu ciljanog prozora, zatim se prikuplja 31 uzoraka.

Obe suice se izračunavaju po stvarnom broju bajtova opterećenja koje uređaj premešta, pa se redovi sa različitih platformi mogu direktno upoređivati.

Svaki red izveštava:

- `p50_ns` / `p99_ns`: medijansko i 99. percentilno vreme po jedinici posla.
- `mpps` / `throughput_gbps`: izvedeno iz broja paketa i bajtova medijanog uzorka.
- `rss_kib`: vršna rezidentna memorija procesa.
- `sys_cnt` / `ctx_sw`: dobrovoljni i nedobrovoljni prekidi konteksta; Windows nema odgovarajuće brojače, obe kolone su uvek nula.
- `parity`: deterministički otisak izlaza tog scenarija.

Otisci oba end-to-end scenarija potiču od bajtova koje uređaj stvarno vraća, pa pogrešan paket menja otisak, a odsustvo paketa čini red preskočenim.

Redovi koji nisu dostigli ciljni broj RTT-ova, gde je otvaranje uređaja neuspešno ili gde je došlo do greške pri merenju – ceo red se označava kao preskočen i ne učestvuje u upoređenju otisaka izveštaja.

## Parametri komandne linije

Parametri radnog vremena nalaze se posle `--`:

- Pozicioni parametri `pkt`, `tun`, `all`: izbor suice, podrazumevano `all`.
- `--json`: ispiše JSON izveštaj na stdout, za skripte za prikupljanje na više hostova.
- `--real-tun`: dodaje scenarije sa stvarnim uređajem koji zahtevaju privilegije.
- `--sec <sek>`: ciljni prozor po uzorku, opseg `0.001` do `1.0`, podrazumevano `0.05`.
- `--filter <substring>`: zadržava samo redove čije ime scenarija ili implementacije sadrži taj podniz.
- `--bench`: flag koji Cargo prosleđuje ciljevima sa `harness = false`, program ga ignoriše.

`--features cmp` je Cargo-time feature, ne runtime parametar; ugrađuje `tun-rs` kontrolnu implementaciju u binarni.

Nepoznati parametri se ispišu na stderr i ignorišu; omotne skripte mogu dodati sopstvene parametre bez prekidanja dugih prikupljanja.

## JSON izveštaj

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "model CPU-a"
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

Numerička polja služe samo za poziciju, nisu rezultati merenja.

Opis polja:

- `parity`: pokriva samo redove koji nisu preskočeni u formatu `scenarij/implementacija:otisak izlaza`, sortirano pa hashirano, nezavisno od trajanja; pa različiti hostovi i buildovi daju istu vrednost ukoliko je izlaz identičan.
- `meta`: operativni sistem, arhitektura, dostupna paralelnost i detektovani model CPU-a (best-effort).
- `unit`: broj izvršenja po jedinici merenja, npr. jedan paket, jedan lot ili jedna segmentacija.
- `iter`: broj jedinica po uzorku.
- `skip`: ako nije prazno, red nije izmeren; sva ostala numerička polja su nula.

Preskočeni redovi ne ulaze u otisak izveštaja: jedan neuspeh zbog dozvole ili zauzet uređaj ne znači nedeterministički izlaz; prikupljačka skripta zasebno poredi koji scenariji su preskočeni i zbog čega.

## Prikupljanje na više hostova

`bench/bench.js` prema listi hostova u `~/.config/action/bench.js` za svaki host kompajlira nativno i prikuplja podatke, upisuje sirove izveštaje u `bench/data/<host>.json`, validira otiske između hostova pa uploaduje grafikone, te u svakom ocenjenom crateu renderuje u `i18n/zh/bench.md` i `bench/detail.md` pregled i detalje: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` te redovi za stvarne NIC-e – `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # svi hostovi sa liste
./itun_bench/bench/bench.js --local         # samo lokalna mašina
./itun_bench/bench/bench.js --host n1,winyx # naznačeni hostovi
./itun_bench/bench/bench.js --real-tun      # doda redove za stvarne uređaje i koristi --features cmp
./itun_bench/bench/bench.js --render        # ne prikuplja, ponovo renderuje iz keša
./itun_bench/bench/bench.js --offline       # zadržava postojeće SVG linkove, ne uploaduje
./itun_bench/bench/bench.js --timeout 1800  # gornja granica zidnog sata po hostu, podrazumevano 1800 s
```

Prikupljanje piše preko privremenog direktorija, pa pri neuspehu ili isteku vremena zadržava prethodan ispravan rezultat, ne mešajući polupisan fajl u trenutnu rundu.

- Neuspešni hostovi se isključuju iz te runde, ostali nastavljaju validaciju i renderiranje; cela runda se prekida tek ako ne ostane nijedan.
- Poređenje skupa preskočenih redova, otisaka izveštaja, otisaka zajedničkih redova loopback i stvarnih uređaja, kao i unutrašnjih otisaka redova za stvarne uređaje.
- `--render --offline` samo čita keš i ponovo generiše tabele i grafikone.

## Stvarni uređaji i kontrola

Stvarni scenariji zahtevaju dozvolu za otvaranje `/dev/net/tun` (Linux), `utun` (macOS) ili Wintun (Windows) i menjaće adrese i rutne tabele domaćina. Preporučuje se pokretanje na posvećenom hostu ili u izolovanoj namespace-u.

- Linux obično zahteva `CAP_NET_ADMIN`, macOS zahteva root, Windows zahteva administratorska prava.
- Host bez ovlašćenja označiće stvarne redove kao preskočene, umesto da prekine celu rundu prikupljanja.
- Obe strane Windows implementacije same rešavaju `wintun.dll`; ako je potrebna nestandarna lokacija, podesi se `ITUN_WINTUN_DLL`, prikupljačka skripta ga prosleđuje u daljinsko radno okruženje.

`tun-rs` kontrola postoji samo kada je omogućen `cmp` feature. Koristi iste IPv6 adrese, MTU i UDP loopback saobraćaj; metodologija merenja je ista kao za redove `itun`, pa se redovi na istom hostu mogu direktno upoređivati.

Pregled ove suice vidi se na početku teksta pod „Merenje performansi", svi scenariji i detalji za stvarne NIC-e na kraju pod „Merenje performansi – detalji"; odgovarajuće sekcije u svakom crateu generisane su iz istog skupa podataka.

## Testovi

Aritmetika koja se u izveštaju najlakše tiho pogreši pokrivena je u `tests/`: interpolacija P50/P99, konverzija brzina, i to da preskočeni redovi ne ulaze u otisak izveštaja. Pokreće se nakon omogućavanja `test-util` feature-a:

```sh
cargo test -p itun_bench --features test-util
```

## Merenje performansi – detalji

${ ./bench/detail.md }
