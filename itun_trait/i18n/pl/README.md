# itun_trait

Warstwa kontraktów płaszczyzny danych i płaszczyzny sterowania dla wirtualnych kart sieciowych obsługujących wyłącznie IPv6.

Backendy platformowe, silnik przetwarzania pakietów i wyższe warstwy sieci wirtualnej zależą wyłącznie od zdefiniowanych tutaj typów i cech, dzięki czemu każdą warstwę wystarczy zaimplementować raz, bez konieczności wiedzenia, czy u podstaw znajduje się Linux TUN, macOS `utun`, Wintun czy urządzenie symulowane w pamięci.

Ten crate nie przechowuje urządzeń, buforów ani środowiska uruchomieniowego i nie określa sposobu adresowania drugiej strony przez sieć wirtualną.

Wszystkie metody asynchroniczne zwracają bezpośrednio `impl Future` z jawną listą przechwytywania `use<..>`; nie ma `dyn`, future pakowanych w box ani ograniczeń `Send`: środowisko uruchomieniowe przydziela rdzenie wątkom na wyłączność, a future mogą przez cały czas utrzymywać pożyczki `!Send`.

## Główne możliwości

### Pakiety i partie bez kopiowania

`TunPkt` zachowuje zapisywalny obszar przed ładunkiem i za nim: nagłówek enkapsulacji, wartość nonce AEAD i znacznik uwierzytelniania są odczytywane i zapisywane w miejscu, a bajty ładunku nie są przenoszone.

`TunBatch` przenosi pakiety w kolejności nadejścia i ponownie wykorzystuje leżący u podstaw wektor; ścieżka wysyłania wywołuje bezpośrednio `alloc_one`, aby przydzielić pamięć z puli, do której należy partia, i nie odwołuje się do samej puli.

### Kolejki asynchroniczne

`TunQueue` zapewnia wsadowy odbiór i wysyłanie. Odbiór dołącza pakiety do partii przekazanej przez wywołującego i zwraca liczbę nowo dodanych w tym wywołaniu; `Ok(0)` oznacza, że obecnie nie ma pakietów. Anulowanie future odbioru musi pozostawić partię bez zmian, ponieważ środowisko uruchomieniowe przeprowadza wyścig między nią a sygnałem zatrzymania.

Wysyłanie zwraca liczbę początkowych wpisów rzeczywiście zużytych przez urządzenie, a pozostałe pozostawia na następną rundę. Backend może łączyć pakiety z tego samego strumienia, więc liczba ta może być mniejsza od liczby przekazanych pakietów. W przypadku błędu wysyłania część partii mogła już zostać zużyta; wywołujący może jedynie odrzucić całą partię i nie może ponawiać próby, aby uniknąć duplikatów w sieci.

### Płaszczyzna sterowania

`TunCtl` to synchroniczny uchwyt na rdzeniu urządzenia, `CtlSink` — asynchroniczny punkt zgłaszania, który może być przechowywany na dowolnym rdzeniu, a `CtlCmd` — wspólny dla nich zestaw instrukcji: dodawanie i usuwanie adresów oraz tras, synchronizacja całej tabeli i zmiana MTU.

- Dla jednego adresu zachowywany jest tylko jeden prefiks; usuwanie działa na podstawie tożsamości adresu, a brak wpisu jest traktowany jako powodzenie.
- Dla jednego zarządzanego prefiksu docelowego zachowywana jest tylko jedna trasa; usuwanie działa na podstawie tożsamości, a brak wpisu również jest traktowany jako powodzenie.
- Wiersze utworzone samodzielnie przez system nie są usuwane w ramach operacji usuwania wynikającej z migawki; zwykłe dodawanie i usuwanie również nie modyfikuje wierszy systemowych.
- `sync_addr_li` i `sync_route_li` służą do uzgadniania stanu całego urządzenia: porównują dane według adresu lub prefiksu docelowego i przekazują wyłącznie różnice. Jeśli ten sam adres występuje wielokrotnie, decyduje ostatnia forma zapisu; zmiana prefiksu oznacza jedno usunięcie i jedno dodanie.
- Obie strony porównania tras przechodzą przez `norm_route`. Domyślna implementacja maskuje prefiks docelowy do adresu sieci i zamienia nieokreślone preferowane źródło na `None`; Linux dodatkowo zamienia wartość metric `0` na domyślny priorytet jądra `1024`, dlatego w Linuksie `metric: 0` oznacza domyślny priorytet, a nie symbol wieloznaczny. Implementacja musi być idempotentna i zapewniać, że `add_route`, `del_route` i `route_li` używają tej samej postaci.

### Migawki płaszczyzny sterowania

`CtlCache` przechowuje adresy i trasy zainstalowane na urządzeniu, dzięki czemu `TunCtl::addr_li` i `TunCtl::route_li` nie muszą za każdym razem odczytywać danych z jądra.

Utrzymuje wyłącznie migawkę i reguły tożsamości; wywołania systemowe, idempotentność związana z errno oraz znormalizowane postaci właściwe poszczególnym platformom pozostają w backendzie:

- Dla jednego adresu zachowywany jest tylko jeden prefiks; usuwanie działa na podstawie tożsamości adresu i usuwa wszystkie postaci prefiksów tego adresu.
- Domyślnie dla jednego prefiksu docelowego zachowywana jest tylko jedna trasa; zarządzane trasy w Linuksie są rozróżniane według prefiksu docelowego i metric, a w systemach macOS i Windows oraz na urządzeniach symulowanych są deduplikowane według prefiksu docelowego.
- Przy zastępowaniu migawki całą tabelą jądra usuwane są tylko całkowicie identyczne duplikaty, więc wiele tras do tego samego celu z różnymi wartościami metric pozostaje widocznych w jądrze, dopóki backend nie usunie starych wierszy.
- Po usunięciu adresu trasy przypięte do niego mają wyczyszczone wyłącznie preferowane źródło, a same wiersze pozostają.

### Cykl życia sieci wirtualnej

`Vnet` określa cztery etapy: montowanie, odbiór pakietów, odpytywanie pod kątem wysyłania i odmontowanie. Uchwyty sterowania są przekazywane przy wywołaniach, a nie przechowywane w sieci, dzięki czemu sieć nie może utrzymywać uchwytów dłużej niż żyje urządzenie.

Rezerwa na początku, rezerwa na końcu i MTU zadeklarowane przez `VnetSpec` mogą być tylko mniejsze lub równe wartościom skonfigurowanym w `TunCfg`. Geometrię bufora odbioru określa urządzenie; `run_pinned` odrzuci szersze deklaracje przed otwarciem urządzenia, natomiast `serve_local` nie ma `TunCfg`, z którym mogłoby porównać wartości, więc odpowiedzialność spoczywa na wywołującym.

### Opis pakietów i typy adresów

`PktMeta` ma stały rozmiar nieprzekraczający 16 bajtów i zawiera skrót strumienia, `NetId`, rozmiar segmentu GSO oraz położenie i stan sumy kontrolnej. Pakiety GSO mają trzy stany: bez odciążania i z kompletną sumą kontrolną, bez odciążania, ale z sumą kontrolną do uzupełnienia, oraz z odciążaniem segmentacji; przy włączonym odciążaniu miejsce sumy kontrolnej wynika z typu odciążania, a `needs_csum` przestaje być źródłem prawdy.

`Ipv6Cidr` zachowuje bity hosta z momentu konstrukcji, ponieważ deklaracje adresów mają trafiać do jądra bez zmian; jedynie `network` i `Ipv6Route::masked` traktują zamaskowaną sieć jako tożsamość. `is_claimable` sprawdza wyłącznie adres i odrzuca adresy lokalne łącza, multiemisji, pętli zwrotnej i nieokreślony; długość prefiksu ocenia wywołujący, a backendy zwracają dla takich deklaracji `NotSupported`.

`pref_src` w `Ipv6Route` działa w Linuksie i macOS; wiersze przekazywania w Windows nie mają tego pola, więc uczestniczy ono jedynie w obliczaniu różnic w pamięci podręcznej. `metric` działa w Linuksie i Windows; komunikaty tras w macOS nie mają tego pola, więc również uczestniczy ono tylko w obliczaniu różnic w pamięci podręcznej.

Wartości domyślne `TunCfg` umożliwiają bezpośrednie otwarcie jednokolejkowej karty sieciowej IPv6: MTU 1500, rezerwa 128 bajtów na początku, rezerwa 32 bajtów na końcu, filtrowanie szumu z ruchu lokalnego łącza i multiemisji oraz włączony `vnet_hdr`. Nazwa może mieć najwyżej 15 bajtów i może zawierać litery, cyfry, `_`, `-` i `.`, a także nie może kończyć się kropką ani spacją.

## Minimalna implementacja

Zaimplementuj sieć, która jedynie czyści partię odebranych pakietów i deklaruje adres podczas montowania:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Zapisuje wirtualny adres IPv6 podczas montowania; niepowodzenie kończy to uruchomienie.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Partia jest ponownie używana; jeśli sieć ma zachować pakiety, musi samodzielnie skopiować je na zewnątrz.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Gdy nie ma pakietów oczekujących na wysłanie, zwraca 0; ścieżka wysyłania czeka do następnego zdarzenia urządzenia, zanim ponownie przeprowadzi odpytywanie.
    Ok(0)
  }
}
```

## Interfejsy

### `Vnet`

Jedyny punkt wejścia do cyklu życia sieci. `on_attach` i `on_detach` domyślnie kończą się powodzeniem; `on_tun_rx` i `poll_tun_tx` muszą zostać zaimplementowane. Środowisko uruchomieniowe współbieżnie odpytuje odbiór pakietów i `poll_tun_tx`; jeśli odbiór zakończy się pierwszy, odrzuca future wysyłania. Sieć może więc wcześniej umieszczać pakiety w partii, ale każdy pakiet umieszczony w partii musi dać się wysłać niezależnie.

### `VnetSpec`

Deklaruje rezerwę na początku, rezerwę na końcu i maksymalną długość pakietu wymagane przez sieć. Wartości domyślne są zgodne z `TunCfg`.

### `TunQueue`

Kolejka urządzenia. `recv_batch` wolno anulować tylko podczas oczekiwania na pakiety; `send_batch` nie gwarantuje bezpieczeństwa anulowania i jest porzucany tylko podczas demontażu urządzenia.

### `TunCtl`

Synchroniczny uchwyt sterowania. `apply_cmd` przekazuje `CtlCmd` do konkretnych metod; `sync_addr_li` i `sync_route_li` zapewniają uzgadnianie z minimalnym zbiorem różnic; `norm_route` określa postać, w jakiej urządzenie przechowuje trasy.

### `CtlSink`

Asynchroniczny punkt zgłaszania poleceń sterowania. `submit` zgłasza instrukcję i kończy działanie po jej zastosowaniu przez urządzenie; pozostałe metody są skrótami do operacji o tych samych nazwach w `TunCtl`. Synchronizacja całej tabeli również uzgadnia stan całego urządzenia, dlatego przy współdzieleniu urządzenia przez wiele sieci należy dodawać i usuwać wpisy pojedynczo.

### `CtlCache`

Wspólna dla backendów migawka adresów i tras. `addr_li` / `route_li` zwracają posortowane, pozbawione duplikatów listy tylko do odczytu; `replace_addr_li` / `replace_route_li` zastępują je całą tabelą jądra; `record_addr` / `forget_addr` utrzymują jeden prefiks zgodnie z tożsamością adresu, `addr` pobiera pierwszą postać tego adresu, a `contains_addr` sprawdza, czy istnieje dokładna postać; `record_route` / `forget_route` utrzymują jedną trasę dla prefiksu docelowego, `record_route_at` / `forget_route_at` umożliwiają Linuksowi utrzymywanie tras według prefiksu docelowego i metric; `route_other_metric` wyszukuje stare wiersze do tego samego celu z innym metric; `clear_pref_src` po usunięciu adresu czyści preferowane źródło przypiętych tras. Obsługa wywołań systemowych i errno nie należy do tego typu.

### `CtlCmd`

Typ wyliczeniowy instrukcji sterowania: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Interfejs edycji początku i końca pojedynczego pakietu w miejscu. Każda operacja albo kończy się powodzeniem, albo pozostawia pakiet bez zmian: przy niewystarczającej rezerwie zwracane jest `false` lub `None`, a ładunek nie jest obcinany.

### `TunBatch`

Kontener uporządkowanej partii pakietów: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` służy do usuwania początkowych pakietów odebranych przez urządzenie.

### `TunCfg`

Konfiguracja urządzenia. `validate` przed otwarciem sprawdza minimalne MTU, niezerową liczbę kolejek i poprawność nazwy interfejsu; platforma nadal może odrzucić wartości zaakceptowane przez ten typ, a zgłoszenie takiego błędu należy do konkretnego backendu.

### `Ipv6Cidr`

Adres i długość prefiksu. Obsługuje `FromStr`: sam adres jest analizowany jako `/128`, a `addr/prefix` jako odpowiedni prefiks; prefiks przekraczający 128 powoduje zwrócenie `InvalidCidr`. `is_claimable` określa, czy adres można zadeklarować.

### `Ipv6Route`

Prefiks docelowy, preferowane źródło i metric. `masked` maskuje cel do adresu sieci i zamienia nieokreślone preferowane źródło na `None`.

### `NetId`

Identyfikator sieci wirtualnej, przenoszony z pakietem do `PktMeta`, który umożliwia demultiplekserowi rozróżnianie sieci bez ponownego analizowania ładunku.

### `TunError`

Jednolity błąd kontraktu. Backend mapuje błędy systemu operacyjnego na warianty semantyczne, takie jak `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; błędy, których nie można sklasyfikować, pozostają `Io`.
