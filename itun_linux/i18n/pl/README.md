# itun_linux

Natywny dla Linuksa wielokolejkowy backend TUN z akceleracją odciążania.

Za pomocą `IFF_MULTI_QUEUE` każdy rdzeń otrzymuje niezależny deskryptor kolejki, za pomocą `IFF_VNET_HDR` nagłówek odciążania virtio jest odczytywany i zapisywany w miejscu w zarezerwowanym obszarze nagłówka pakietu, a za pomocą natywnego `AF_NETLINK` zarządzane są adresy IPv6 i trasy.

Przeznaczony do budowy na Linuksie sieci nakładkowych lub programów przekazujących z dedykowaną kolejką na rdzeń, wymagających odciążania GSO/GRO i niskiego narzutu wywołań systemowych.

## Ocena wydajności

${ ./bench.md }

## Główne możliwości

### Urządzenia i kolejki

`LinuxTun::open` tworzy interfejs TUN i zwraca uchwyt sterujący oraz skonfigurowaną liczbę otwartych kolejek. Pierwsza kolejka tworzy interfejs, a jądro nadaje mu nazwę; pozostałe kolejki są dołączane do tego samego interfejsu. Maksymalna liczba kolejek wynosi 256.

Po włączeniu `vnet_hdr` każda kolejka odczytuje i zapisuje 10-bajtowy `virtio_net_hdr` w zarezerwowanym obszarze nagłówka pakietu; rezerwacja nagłówka musi wynosić co najmniej 10 bajtów.

Podczas otwierania urządzenia negocjowane są możliwości odciążania:

- Żądane są `TUN_F_CSUM`, `TUN_F_TSO6` i `TUN_F_USO6`.
- Gdy starsze jądro odrzuci `TUN_F_USO6`, następuje powrót do odciążania wyłącznie dla TCP, a urządzenie nadal można poprawnie otworzyć; `LinuxTunCtl::udp_gso` informuje, czy odciążanie segmentacji UDP jest dostępne.
- Przy wyłączaniu `vnet_hdr` maska odciążania na poziomie urządzenia jest zerowana, aby trwały interfejs nie przejął konfiguracji poprzedniego procesu.

Podczas otwierania za pomocą `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` górny limit agregacji urządzenia jest obniżany do „blok puli − rezerwacja nagłówka − rezerwacja ogona”, aby uniknąć agregacji zbliżonych do 64 KiB, które po odczycie nie mają nośnika. Jeśli starsze jądro nie akceptuje tego atrybutu, jest on pomijany — traci się wtedy tylko jedną agregację bardzo blisko górnego limitu, co nie wpływa na otwarcie.

### Odbiór pakietów

Deskryptory kolejek są otwierane z `O_NONBLOCK`. Przy każdym odbiorze podejmowana jest jedna próba odczytu nieblokującego; pusta kolejka przekazuje deskryptor do `wait_raw_fd` z `hio`, a po gotowości ponownie czyta, bez aktywnego odpytywania.

Po włączeniu `vnet_hdr` używane są dwa segmenty `readv`: pierwszy czyta bezpośrednio do zarezerwowanego obszaru nagłówka pakietu, drugi trafia do wielokrotnie używanego bufora przepełnienia o rozmiarze 64 KiB. Superpakiety GSO przekraczające pierwszy iovec są kopiowane tylko raz do bloku puli, który je pomieści, a następnie normalnie przekazywane.

Po odebraniu pakietu:

- Dekodowany jest nagłówek virtio i usuwana jest 10-bajtowa ramka; ramki, których nie można sparsować, są odrzucane.
- Pakiety z deskryptorem GSO są dzielone na zwykłe segmenty zgodnie z geometrią kolejki; w przypadku niepowodzenia podziału wycofywane są już dołączone segmenty.
- Pakiety z `needs_csum` mają sumę kontrolną uzupełnianą w miejscu, a znacznik jest czyszczony.
- Wykonywane jest filtrowanie adresów lokalnych łącza/grupowych według adresu docelowego, a następnie obliczany jest hash przepływu.

Kolejki, które właśnie odebrały pakiety, wykonują kilka dodatkowych natychmiastowych ponowień, zanim zostaną zawieszone w oczekiwaniu, aby zmniejszyć jedno przełączenie harmonogramu na partię; puste kolejki są zawieszane po pierwszym pustym odczycie.

Bez środowiska wykonawczego `hio` kolejka zwraca `NotSupported` i nie wywołuje paniki.

### Wysyłanie pakietów

Jeśli `vnet_hdr` nie jest włączony, najpierw za pomocą `wire_ready` pakiety GSO i wymagające uzupełnienia sumy kontrolnej są przekształcane w zwykłe pakiety gotowe do bezpośredniego wysłania.

Po włączeniu `vnet_hdr`:

- Najpierw usuwane są błędne deskryptory, które jądro odrzuci, aby jeden pakiet nie powodował niepowodzenia całej rundy zapisu.
- Gdy w partii są co najmniej dwa pakiety, wykonywana jest konsolidacja w obrębie tego samego przepływu — małe segmenty są łączone w superpakiet, który jądro segmentuje jednorazowo.
- Konsolidacja UDP jest włączana dopiero po pomyślnym wynegocjowaniu `TUN_F_USO6`.
- Dla każdego pakietu `writev` używa stałego 10-bajtowego nagłówka scratch, bez modyfikowania oryginalnego pakietu.

Gdy podczas wysyłania wystąpi `EAGAIN`, następuje zawieszenie w oczekiwaniu na gotowość zapisu. Krótki zapis oznacza, że część bajtów została już wysłana; taki pakiet jest odrzucany wraz z błędem i nie jest ponawiany.

### Płaszczyzna sterowania

`LinuxTunCtl` dodaje i usuwa adresy IPv6 oraz trasy statyczne za pomocą natywnego `AF_NETLINK`, nie wywołując `ip` ani `ifconfig`.

- Podczas wstrzykiwania adresów włączane jest `IFA_F_NODAD`, co pomija opóźnienie wykrywania zduplikowanych adresów.
- Migawki adresów i tras są odświeżane przy otwieraniu, włączaniu/wyłączaniu interfejsu oraz w przypadku konfliktu prefiksów; zwykłe dodawanie jest księgowane zgodnie z potwierdzeniem jądra, a po usunięciu adresu migawka tras jest ponownie odczytywana, ponieważ jądro jednocześnie odłącza preferowane źródło przypięte do trasy.
- Dla jednego adresu zachowywany jest tylko jeden prefiks; inny prefiks tego samego adresu jest najpierw usuwany, a następnie dodawany — usunięcie czyści preferowane źródło przypięte do trasy.
- Metryka `0` jest normalizowana do domyślnego priorytetu jądra `1024`.
- Usuwane są tylko trasy zapisane w migawce; trasy o tym samym celu utworzone przez system lub inne procesy nie zostaną przypadkowo usunięte.
- Przy wyłączaniu odciążania maska urządzenia jest zerowana.

## Użycie

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adresy i trasy zaczną obowiązywać dopiero po przełączeniu interfejsu w stan up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Jeśli jądro nie wynegocjowało odciążania segmentacji UDP, strona wysyłająca nie będzie łączyć datagramów UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Każda kolejka powinna być przypisana do własnego rdzenia; tutaj pokazano tylko wywołanie odbioru dla pojedynczej kolejki.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

Płaszczyzna sterowania dodaje i usuwa adresy oraz trasy:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Preferowane źródło musi być adresem zadeklarowanym już na tym interfejsie.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Uprawnienia

Otwieranie `/dev/net/tun`, `TUNSETIFF`, modyfikacja MTU i flag interfejsu oraz dodawanie i usuwanie adresów i tras przez netlink wymagają `CAP_NET_ADMIN`, zwykle uruchamiane jako root.

W przypadku braku uprawnień błąd systemu operacyjnego jest mapowany na `TunError::PermissionDenied`. Crate nie podnosi uprawnień samodzielnie; gdy potrzebne jest podniesienie uprawnień lub uruchomienie jako usługa, można użyć [elev](https://crates.io/crates/elev) w połączeniu z funkcją `hot` z `itun`.

## Interfejs

### `LinuxTun::open`

Tworzy urządzenie i zwraca `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Błąd jest zwracany, gdy konfiguracja jest nieprawidłowa, liczba kolejek przekracza 256, rezerwacja nagłówka nie mieści nagłówka virtio, geometria przekracza blok puli lub wywołanie systemowe systemu operacyjnego nie powiedzie się.

### `LinuxTunQueue`

Implementuje `TunQueue<Batch = PktBatch>`, udostępniając `queue_idx`, `recv_batch`, `send_batch`. Każda kolejka powinna być przypisana do oddzielnego rdzenia.

### `LinuxTunCtl::set_up`

Za pomocą `SIOCGIFFLAGS` / `SIOCSIFFLAGS` przełącza tylko `IFF_UP`, zachowując pozostałe flagi i odświeżając migawki adresów i tras.

### `LinuxTunCtl::udp_gso`

Informuje, czy urządzenie akceptuje `TUN_F_USO6`. Strona wysyłająca łączy segmenty UDP tylko wtedy, gdy jest to prawda.

### Implementacja `TunCtl` dla `LinuxTunCtl`

Udostępnia `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU nie może być wyższe niż wartość przy otwarciu; usuwanie adresów i tras jest dopasowywane według tożsamości urządzenia, a nieistnienie jest uznawane za sukces.

## Zależności

- [itun_trait](https://crates.io/crates/itun_trait): typy kolejek, płaszczyzny sterowania i adresów.
- [itun_pkt](https://crates.io/crates/itun_pkt): pule, parsowanie IPv6, sumy kontrolne oraz GRO/GSO.
- [hio](https://atomgit.com/net3/hio): oczekiwanie na gotowość deskryptora pliku udostępniane przez funkcję `watch`.
- [libc](https://crates.io/crates/libc): wywołania systemowe ioctl TUN oraz netlink.

## Szczegóły oceny wydajności

${ ./bench/detail.md }
