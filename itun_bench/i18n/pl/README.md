# itun_bench

Zestaw referencyjny przetwarzania pakietów i end-to-end dla `itun`.

Zbiera w ujednolicony sposób przepustowość, opóźnienia P50/P99 na jednostkę, RSS, liczniki przełączeń kontekstu oraz deterministyczny odcisk wyjścia; działa zarówno na urządzeniach pamięciowych bez przywilejów, jak i na rzeczywistych urządzeniach TUN do porównywania z innymi implementacjami.

Narzędzie do użytku wewnętrznego w obszarze roboczym, niedostępne publicznie; punkt wejścia to `examples/bench.rs` oraz dwa wpisy `[[bench]]` z `harness = false`.

## Referencje wydajności

${ ./bench.md }

## Podstawowe użycie

```sh
# Uruchom oba zestawy z wyprowadzaniem do JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Tylko testy przetwarzania pakietów
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Dołącz pętlę rzeczywistego TUN; wymaga uprawnień do otwarcia /dev/net/tun, utun lub Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Można również bezpośrednio uruchomić pojedynczy harness:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Zestawy

### Zestaw przetwarzania pakietów

Bez otwierania urządzenia; bezpośrednio mierzy gorącą ścieżkę `itun_pkt` i `itun_mux`.

| Scenariusz | Zawartość | Jednostka |
| --- | --- | --- |
| `ipv6_parse` | Analiza stałorozmiarowych nagłówków IPv6 i filtrowanie według adresu docelowego; mieszanka pakietów routowalnych, lokalnych w segmencie i multicast | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Przeliczenie sumy kontrolnej TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Agregacja przychodzących fragmentów tego samego przepływu | `batch` |
| `gso_tcp` / `gso_udp` | Podział superpakietu na fragmenty przy wysyłce | `split` |
| `mux_cache_hit` | Routing po trafieniu w cache przepływów | `batch` |
| `mux_lpm_miss` | Najdłuższy przedrostek (LPM) po wyczyszczeniu cache | `batch` |

### Zestaw end-to-end

Domyślny scenariusz `serve_local` uruchamia pełną pętlę na `MockTunPair`: strona przeciwległa wstrzykuje żądanie, wirtualna sieć zamienia adresy i porty i zwraca odpowiedź, a strona przeciwległa ją zużywa. Jeden RTT obejmuje odbieranie pakietów przez urządzenie, filtrowanie, przydzielanie z puli, dystrybucję sieciową i wysyłanie przez urządzenie.

`--real-tun` dołącza scenariusz `real_tun`, uruchamiający tę samą pętlę na rzeczywistym urządzeniu:

- Linux: dwie konfiguracje: `itun+vnet_hdr` i `itun`.
- macOS: `itun` na `utun`.
- Windows: `itun` na Wintun.

Po włączeniu cechy `cmp` scenariusze rzeczywiste uruchamiają także wiersze porównawcze `tun-rs`.

### Zasady pomiaru

Każdy scenariusz najpierw kalibruje partię pracy, aby jedna próbka zbliżyła się do docelowego okna czasowego, a następnie zbiera 31 próbek.

Oba zestawy liczą po bajtach rzeczywistego obciążenia przenoszonego przez urządzenie, więc wiersze z różnych platform można bezpośrednio ze sobą porównywać.

Każdy wiersz raportu zawiera:

- `p50_ns` / `p99_ns`: czas mediany i 99. percentyla na jednostkę pracy.
- `mpps` / `throughput_gbps`: wyliczone z liczby pakietów i bajtów w próbce medianowej.
- `rss_kib`: szczytowa pamięć rezydenta procesu.
- `sys_cnt` / `ctx_sw`: dobrowolne i przymusowe przełączenia kontekstu; w Windows brak odpowiadających liczników, obie kolumny są zawsze zerem.
- `parity`: deterministyczny odcisk wyjścia dla tego scenariusza.

Odciski obu scenariuszy end-to-end pobierane są z bajtów faktycznie zwracanych przez urządzenie; zwrócenie błędnego pakietu zmieni odcisk, a brak odpowiedzi spowoduje oznaczenie wiersza jako pominięty.

Wiersze, które nie osiągnęły docelowej liczby RTT, nie otworzyły urządzenia lub zakończyły się błędem pomiarowym, są w całości oznaczane jako pominięte i nie biorą udziału w porównywaniu odcisków raportu.

## Parametry wiersza poleceń

Parametry w czasie wykonania znajdują się po `--`:

- Parametry pozycyjne `pkt`, `tun`, `all`: wybór zestawu, domyślnie `all`.
- `--json`: wypisuje raport JSON na stdout, do parsowania przez skrypt zbierający z wielu hostów.
- `--real-tun`: dołącza scenariusze wymagające przywilejów na rzeczywistych urządzeniach.
- `--sec <sekundy>`: docelowe okno czasowe dla pojedynczej próbki, zakres `0.001`–`1.0`, domyślnie `0.05`.
- `--filter <podciąg>`: pozostawia tylko wiersze, których nazwa scenariusza lub implementacji zawiera podany podciąg.
- `--bench`: znacznik przekazywany przez Cargo dla celów `harness = false`; program go ignoruje.

`--features cmp` to cecha w fazie kompilacji Cargo, a nie parametr w czasie wykonania; włącza implementację porównawczą `tun-rs` do pliku binarnego.

Nieznane parametry są wypisywane na stderr i ignorowane; skrypt opakowujący może dołączać własne parametry bez przerywania długotrwałego zbierania.

## Raport JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "model CPU"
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

Pole liczbowe ma tylko znaczenie pozycyjne, nie jest wynikiem pomiaru.

Opis pól:

- `parity`: obejmuje wyłącznie niepominięte wiersze w formacie `scenariusz/implementacja:odcisk`, po posortowaniu hashowany; niezależny od czasu trwania, więc różne hosty i buildy o identycznym wyjściu dadzą tę samą wartość.
- `meta`: system operacyjny, architektura, stopień równoległości oraz zdetekowany (best-effort) model CPU.
- `unit`: liczba wykonanych jednostek w jednym pomiarze czasu, np. jeden pakiet, partia lub jeden podział.
- `iter`: liczba jednostek w jednej próbce.
- `skip`: jeśli niepuste, oznacza, że wiersz nie został zmierzony; pozostałe pola liczbowe wynoszą zero.

Pominięte wiersze nie wchodzą do odcisku raportu: jednorazowy błąd uprawnień lub zajętość urządzenia nie oznacza nieterministycznego wyjścia; skrypt zbierający porównuje osobno, które scenariusze zostały pominięte i dlaczego.

## Zbieranie z wielu hostów

Plik `bench/bench.js` zgodnie z listą hostów w `~/.config/action/bench.js` kolejno kompiluje natywnie i zbiera dane na każdym hoście, zapisuje raporty surowe do `bench/data/<host>.json`, weryfikuje odciski palców między hostami, wysyła wykresy i renderuje przegląd oraz szczegóły w `i18n/zh/bench.md` i `bench/detail.md` każdego testowanego crate: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` oraz wiersze dla rzeczywistych interfejsów sieciowych odpowiadające `itun_linux`, `itun_mac` i `itun_win`.

```sh
./itun_bench/bench/bench.js                 # wszyscy hosty z listy
./itun_bench/bench/bench.js --local         # tylko lokalnie
./itun_bench/bench/bench.js --host n1,winyx # wskazani hosty
./itun_bench/bench/bench.js --real-tun      # dołącz wiersze rzeczywistych urządzeń, z --features cmp
./itun_bench/bench/bench.js --render        # bez zbierania, ponowny render z cache
./itun_bench/bench/bench.js --offline       # zachowuje istniejące linki SVG, nie wysyła
./itun_bench/bench/bench.js --timeout 1800  # limit czasu rzeczywistego na hosta, domyślnie 1800 s
```

Zbieranie pisze przez katalog tymczasowy, więc przy błędzie hosta lub przekroczeniu limitu zachowany zostaje ostatni dobry wynik; częściowo zapisany plik nie wchodzi do bieżącej rundy.

- Błędne hosty są wyłączane z bieżącej rundy; pozostałe kontynuują weryfikację i renderowanie; cała runda przerywana jest dopiero gdy nie zostanie ani jeden host.
- Porównywany jest zbiór pominiętych, odcisk raportu, odciski wspólnych wierszy z rodziny pętli i rodziny urządzeń rzeczywistych oraz odciski wewnętrzne wierszy urządzeń rzeczywistych.
- `--render --offline` czyta wyłącznie z cache i ponownie generuje tabele oraz wykresy.

## Urządzenia rzeczywiste i porównania

Scenariusze rzeczywiste wymagają uprawnień do otwarcia `/dev/net/tun` (Linux), `utun` (macOS) lub Wintun (Windows) i modyfikują tabele adresów i routingu na hoście. Zaleca się uruchamianie na dedykowanym hoście lub w odizolowanej przestrzeni nazw.

- Linux zwykle wymaga `CAP_NET_ADMIN`, macOS wymaga roota, Windows wymaga uprawnień administracyjnych.
- Host bez uprawnień oznaczy wiersze rzeczywiste jako pominięte, a nie przerwie całej rundy zbierania.
- Obie implementacje po stronie Windows samodzielnie ładują `wintun.dll`; przy niestandardowej lokalizacji należy ustawić `ITUN_WINTUN_DLL` — skrypt zbierający przekaże go do zdalnego środowiska wykonania.

Wiersz porównawczy `tun-rs` istnieje tylko przy włączonej featurze `cmp`. Wykorzystuje te same adresy IPv6, MTU i ruch pętli UDP; zasady pomiaru są identyczne z wierszami `itun`, więc wiersze na tym samym hoście można bezpośrednio porównywać.

Przegląd całego zestawu znajduje się w sekcji „Benchmarki wydajności" na początku dokumentu, a wszystkie scenariusze i szczegóły rzeczywistych interfejsów sieciowych — w sekcji „Benchmarki wydajności: szczegóły" na końcu; odpowiadające im sekcje poszczególnych crate są generowane z tej samej rundy danych.

## Testy

Najłatwiejsze do cichego błędu obliczenia w raporcie pokrywają testy w `tests/`: interpolacja P50/P99, przeliczanie szybkości oraz wykluczenie pominiętych wierszy z odcisku raportu. Uruchom po włączeniu cechy `test-util`:

```sh
cargo test -p itun_bench --features test-util
```

## Szczegóły referencji wydajności

${ ./bench/detail.md }
