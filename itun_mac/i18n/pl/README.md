# itun_mac

macOS `utun` – masowy przesył wektorowy oraz natywny backend kontrolny BSD.

Dzięki jednemu wywołaniu systemowemu `recvmsg_x` / `sendmsg_x` w XNU przesyła się do 64 pakietów naraz, a dwa segmenty `iovec` rozdzielają 4-bajtowy nagłówek rodziny protokołu od ładunku IPv6; ścieżka odbierania nie przenosi ani nie zeruje ładunku.

Warstwa kontrolna korzysta bezpośrednio z `ioctl` BSD i pakietów routowania `PF_ROUTE`, nie uruchamiając procesów `ifconfig` ani `route`.

## Wymiarowanie wydajności

${ ./bench.md }

## Kluczowe możliwości

### Masowy przesył

Pojedyncze gniazdo kontrolne `utun` to pojedyncza kolejka, niezależnie od liczby skonfigurowanych kolejek; gdy potrzebna jest wielordzeniowość, wyższa warstwa wykonuje fan-out po haśhu przepływu na tej jednej kolejce.

`MacTunQueue` podczas otwierania wykrywa prywatne symbole `recvmsg_x` i `sendmsg_x`:

- Gdy symbole są dostępne, pojedyncze wywołanie przenosi do 64 pakietów.
- Gdy sandbox ukrywa symbole, automatycznie cofa się do jednego wywołania `recvmsg` / `sendmsg` na pakiet.

Sloty odbierania prealokują pakiety z puli; drugi iovec wskazuje bezpośrednio na ładunek pakietu, a pierwszy – na 4-bajtowy obszar roboczy rodziny protokołu. Po zakończeniu zapisu jądro przekazuje wyłącznie faktyczną długość, bez kopiowania ani zerowania.

Przy nadawaniu każdy slot przywraca znacznik rodziny IPv6, a następnie wysyła za pomocą dwóch segmentów iovec; jedna tura odbierania nadpisuje te sloty robocze, więc każde nadawanie ponownie je zapisuje.

Pusta kolejka jest zawieszana przez oczekiwanie kqueue na gotowość z `hio`; kolejka, która właśnie odebrała pakiety, najpierw wykonuje kilka natychmiastowych ponowień, zanim się zawiesi. W braku runtime'u `hio` zwracane jest `NotSupported`.

Maksymalna długość ramki, jaką pomieści slot odbierania, jest określana przez blok puli pomniejszony o rezerwy nagłówka i stopki, dlatego `mtu_bound` może być mniejsze niż rozmiar bloku; ramki przekraczające ten próg nie są odbierane.

### Warstwa kontrolna

`MacTunCtl` zarządza uruchamianiem i zatrzymywaniem interfejsu, MTU, adresami IPv6 oraz trasami:

- Flagi interfejsu i MTU obsługiwane są przez `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adresy przez `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, z `IN6_IFF_NODAD` przy dodawaniu.
- Trasy przez `RTM_ADD` / `RTM_DELETE` na gnieździe `PF_ROUTE`.

Przy zmianie prefiksu adresu najpierw usuwa się starą postać, a potem dodaje nową, ponieważ Darwin akceptuje dwukrotne aliasy, ale zachowuje starą maskę. Usunięcie adresu nie modyfikuje wpisu routingu w jądrze – jedynie zdejmuje z migawki źródło preferowane, które go przypinało: jądro zachowa ten wpis i pozwoli systemowi wybrać inny adres źródłowy, a nadpisanie mogłoby go w rzeczywistości usunąć.

Przy zmianie prefiksu adresu trasa go przypinająca jest najpierw przechwycona, a po ponownym zainstalowaniu adresu – przywrócona:

- Nieudane usunięcie: migawkę zmienia się na postać bez źródła.
- Usunięcie powiodło się, ale ponowne dodanie ze źródłem nie powiodło się: dąży się do ponownego dodania trasy bez źródła, by uniknąć czarnej dziury dla celu; wpis usuwa się z migawki dopiero gdy i ten fallback się nie uda.

Migawka tras zachowuje po jednym wpisie na każdy prefiks celu, ponieważ gniazdo routingu dopasowuje po celu plus masce. Napotkanie `EEXIST` przy dodawaniu oznacza, że istniejąca trasa już obejmuje ten prefiks, ale nie jest gwarantowane, że to właśnie ten uchwyt ją zainstalował, więc nie zapisuje się jej w migawce; usuwanie wydaje wyłącznie cele zarejestrowane w migawce, by nie usunąć tras własnych hosta.

## Użycie

`utun` – jądro przydziela nazwę jednostki, więc najpierw otwiera się kolejkę, by uzyskać nazwę, a następnie przekazuje nazwę, MTU oraz górny limit kolejkowemu warstwie kontrolnej:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Warstwa kontrolna najpierw stosuje MTU i uruchamia interfejs.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Odbieranie i nadawanie pakietów jest spójne z innymi backendami:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Uprawnienia

Tworzenie gniazda kontrolnego `utun`, modyfikacja flag i MTU interfejsu oraz dodawanie/usuwanie adresów i tras wymagają uprawnień root.

Przy braku uprawnień błąd jest mapowany do `TunError::PermissionDenied`. Crate nie eskaluje uprawnień samodzielnie; gdy konieczne jest uruchamianie jako usługa systemowa lub eskalacja, można połączyć cechę `hot` pakietu `itun` z [elev](https://crates.io/crates/elev).

## Interfejs

### `MacTunQueue::open`

Otwiera kolejkę `utun` według `TunCfg`. Pusta nazwa lub `utun` pozwala jąдру przydzielić jednostkę, `utun<N>` żąda konkretnej jednostki. Błąd zwracany jest przy nieprawidłowej konfiguracji, gdy geometria odbierania nie mieści się w bloku puli lub ustawienia gniazda się nie powiodą; niepowodzenie w dostrojeniu bufora nie blokuje otwarcia.

### `MacTunQueue::name`

Zwraca nazwę interfejsu przydzieloną przez jądro.

### `MacTunQueue::mtu_bound`

Zwraca maksymalny MTU możliwy do odbioru przy bieżącym bloku puli z uwzględnieniem rezerw. Warstwa kontrolna używa go, by odrzucić MTU, który zostałby obcięty przy odbieraniu.

### `MacTunCtl::open`

Otwiera warstwę kontrolną, stosuje MTU i uruchamia interfejs. `max_mtu` zwykle przekazuje się jako `queue.mtu_bound()`; MTU poniżej minimum IPv6 zwraca `InvalidMtu`, powyżej limitu – `NoSpace`.

### Implementacja `TunCtl` dla `MacTunCtl`

Udostępnia `name`, `if_idx`, `mtu`, `set_mtu`, dodawanie/usuwanie adresów i tras oraz odczyt z powrotem. Usunięcie adresów i tras jest idempotentne; trasy są dopasowywane po celu.

## Zależności

- [itun_trait](https://crates.io/crates/itun_trait): kolejkę, warstwę kontrolną i typy adresów.
- [itun_pkt](https://crates.io/crates/itun_pkt): pulę, parsowanie IPv6, sumę kontrolną i fragmentację.
- [hio](https://atomgit.com/net3/hio): oczekiwanie na gotowość kqueue dostarczane przez cechę `watch`.
- [libc](https://crates.io/crates/libc): gniazda kontrolne Darwin, ioctl i pakiety routowania.

## Szczegóły pomiaru wydajności

${ ./bench/detail.md }
