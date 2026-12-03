# itun_win

Windows Wintun: współdzielone pierścienie pamięci i backend sterowania IP Helper.

Dynamicznie ładuje `wintun.dll`, podłącza zdarzenia odczytu do mechanizmu pakietów oczekujących IOCP w `hio` i wykonuje jedną niezbędną kopię między pierścieniem współdzielonym a pakietami z puli.

Płaszczyzna sterowania wywołuje IP Helper według LUID interfejsu, konfiguruje MTU, wyłącza wykrywanie zduplikowanych adresów i zarządza adresami IPv6 oraz trasami.

## Ocena wydajności

${ ./bench.md }

## Podstawowe możliwości

### Dynamiczne wiązanie Wintun

`Wintun` przy pierwszym użyciu ładuje bibliotekę i rozwiązuje wszystkie punkty wejścia; ścieżka gorąca wywołuje wyłącznie wskaźniki funkcji.

Domyślna kolejność ładowania:

1. Ścieżka wskazana przez zmienną środowiskową `ITUN_WINTUN_DLL`.
2. `wintun.dll` w tym samym katalogu co plik wykonywalny.
3. Domyślna kolejność wyszukiwania systemu.

Dwa pierwsze kroki są wykonywane najpierw, aby uniknąć przejęcia DLL przez złośliwy wpis `PATH` za pomocą samej nazwy pliku; gdy trzeba całkowicie uniknąć domyślnego wyszukiwania, wdrożenie powinno ustawić zmienną środowiskową lub umieścić DLL obok pliku wykonywalnego.

Jeśli adapter o tej samej nazwie już istnieje, jest otwierany; w przeciwnym razie jest tworzony. GUID adaptera jest wyprowadzany z nazwy, więc tożsamość pozostaje stabilna po ponownym uruchomieniu.

Wintun ma tylko jedną parę pierścieni współdzielonych na adapter, dlatego niezależnie od ustawionej wartości `queue_cnt` otwierana jest tylko jedna kolejka, a wiele rdzeni jest rozdzielanych przez wyższą warstwę na podstawie hashowania przepływów. Jeden adapter dopuszcza tylko jedną sesję; gdy adapter o tej samej nazwie zostanie otwarty przez inny proces, zwracane jest `AlreadyExists`.

### Odbiór pakietów

`WinTunQueue` pobiera pakiety z pierścienia odbiorczego, po analizie i filtrowaniu IPv6 kopiuje je do pakietów z puli, a następnie natychmiast zwalnia slot pierścienia.

Gdy pierścień jest pusty, zdarzenie read-wait sesji jest przekazywane do mostkowania pakietów oczekiwania IOCP w `hio`, bez zajmowania wątku odpytywania. Zdarzenia synchronizacji nie zgłaszają rozłączenia ani błędu, dlatego oczekiwanie ma limit 1 sekundy; następny odbiór pakietów zamieni zniknięty adapter na `ERROR_HANDLE_EOF`, więc nie zawiesi się na stałe.

Jedno wywołanie odbioru pakietów przetwarza maksymalnie 64 rund, aby uniknąć zajęcia całego rdzenia przez burzę filtrowania; oczekiwanie następuje tylko wtedy, gdy w bieżącej rundzie nie uzyskano jeszcze pakietu, a po uzyskaniu pakietu wynik jest natychmiast zwracany do wywołującego.

### Wysyłanie pakietów

Wintun nie obsługuje offloadu segmentacji ani sum kontrolnych, dlatego przed wysłaniem superpakiet GSO jest dzielony przez `wire_ready` na zwykłe segmenty i uzupełniane są sumy kontrolne.

Następnie dla każdego pakietu rezerwowany jest slot pierścienia wysyłania, kopiowany jest ładunek i następuje zatwierdzenie:

- Gdy pierścień jest pełny, najpierw kilka razy oddawane jest prawo wykonania, aby dać wątkowi adaptera czas na opróżnienie.
- Jeśli nadal jest pełny, pozostałe pakiety są zachowywane do następnej rundy, a zwracana jest liczba wysłanych pakietów.
- Pakiety z pustym ładunkiem są od razu uznawane za skonsumowane.

W przypadku błędu zatwierdzone pakiety początkowe pozostają poza partią; wywołujący odrzuca te pozycje, aby ponowienie nie spowodowało duplikatów.

### Płaszczyzna sterowania

`WinTunCtl` adresuje według LUID interfejsu; zmiana nazwy adaptera nie przekieruje poleceń do innego interfejsu.

Podczas otwierania ustawiane są następujące wpisy interfejsu:

- `DadTransmits = 0`, nowy adres nie wymaga oczekiwania na wykrywanie zduplikowanych adresów.
- Wyłącza ogłaszanie tras oraz konfigurację zarządzaną/stanową, aby uniknąć wstrzykiwania przez system adresów, które następnie zostaną usunięte przez tunel.
- `NlMtu` przyjmuje skonfigurowaną wartość.

Migawka adresów i tras jest zasiewana z jądra podczas otwierania, więc ponowne otwarcie urządzenia pozostaje idempotentne:

- Jeśli podczas dodawania adres już istnieje, ale ma inny prefiks, odczytywany jest istniejący wiersz, aby zaktualizować go do nowego prefiksu.
- Usunięcie nieistniejącego adresu jest uznawane za sukces.
- Trasy są adresowane według interfejsu, prefiksu docelowego i następnego skoku; instalowane i usuwane są tylko wiersze on-link `MIB_IPPROTO_NETMGMT`.
- Przy usuwaniu tras wysyłane są tylko prefiksy docelowe zapisane w migawce, aby uniknąć przypadkowego usunięcia wierszy utworzonych przez inne procesy po `open`.
- Wiersze tworzone automatycznie przez system dla adresów interfejsu nie są modyfikowane ani usuwane.
- Wiersze przekazywania w Windows nie mają pola preferowanego źródła; `pref_src` uczestniczy tylko w różnicach pamięci podręcznej; metryka w konfliktowych wierszach jest zapisywana z powrotem jako wartość żądana.

## Użycie

Otwieranie w domyślnej kolejności wyszukiwania:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Określanie ścieżki DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Zwraca LibLoad, gdy ścieżka nie istnieje lub nie można załadować biblioteki.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Odbiór i wysyłanie pakietów są zgodne z innymi backendami:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Uprawnienia i wdrożenie

Tworzenie lub otwieranie adaptera Wintun, konfigurowanie interfejsu oraz adresów/tras IP Helper wymagają uprawnień administratora.

`wintun.dll` musi być wdrażana razem z programem; niepowodzenie ładowania zwraca `Error::LibLoad`, a brak punktu wejścia zwraca `Error::Symbol`. W przypadku braku uprawnień stan Win32 jest mapowany na `TunError::PermissionDenied`.

Crate nie podnosi samodzielnie uprawnień ani nie odinstalowuje pakietu sterownika: sterownik Wintun jest zasobem współdzielonym na poziomie maszyny i jest zarządzany przez osobę wdrażającą.

## Interfejs

### `itun_win::open`

Ładuje Wintun w domyślnej kolejności wyszukiwania, otwiera lub tworzy adapter, uruchamia sesję i zwraca `(WinTunCtl, Vec<WinTunQueue>)`. Zwraca błąd, gdy konfiguracja jest nieprawidłowa, geometria nie mieści się w bloku puli, niepowodzenie ładowania biblioteki lub wywołanie Win32 zakończy się niepowodzeniem.

### `itun_win::open_with_dll`

To samo co `open`, ale DLL jest ładowana z jawnej ścieżki; gdy ścieżka jest niedostępna, zwracane jest `LibLoad`.

### `DLL_ENV`

Nazwa zmiennej środowiskowej zastępującej ścieżkę DLL, o wartości `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementuje `TunQueue<Batch = PktBatch>`, a `queue_idx` zawsze wynosi 0. Odbierane pakiety są kopiowane do pakietów z puli, a wysyłane pakiety po podziale są zapisywane do pierścienia współdzielonego.

### `WinTunCtl`

Implementuje `TunCtl`, udostępniając `name`, `if_idx`, `mtu`, `set_mtu`, dodawanie, usuwanie i odczyt adresów oraz tras. MTU nie może być wyższe niż wartość przy otwarciu; usunięcie nieistniejącego adresu lub trasy jest uznawane za sukces.

## Zależności

- [itun_trait](https://crates.io/crates/itun_trait): kolejki, płaszczyzna sterowania i typy adresów.
- [itun_pkt](https://crates.io/crates/itun_pkt): pula, analiza IPv6 i segmentacja `wire_ready`.
- [hio](https://atomgit.com/net3/hio): mostkowanie pakietów oczekiwania IOCP udostępniane przez cechę `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): ładowanie Wintun i wywołania IP Helper.

## Szczegóły oceny wydajności

${ ./bench/detail.md }
