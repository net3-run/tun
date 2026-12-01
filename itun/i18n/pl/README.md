# itun

Cross-platformowa biblioteka fasady wirtualnej karty sieciowej IPv6 oparta na [hio](https://atomgit.com/net3/hio).

Ekranuje kod biznesowy przed różnicami interfejsów jądra między Linux, macOS a Windows; dostarcza pętlę nadawania i odbioru przypisaną do rdzenia, jednordezenną pulę pakietów, sterowanie adresami i trasami w czasie wykonania oraz możliwość obsługi wielu sieci wirtualnych przez jedną wirtualną kartę sieciową.

Implementacje protokołów sieciowych, tunelowych i warstwy transportowej wymagają jedynie zależności od tego crate'a, bez bezpośredniego wyboru platformy docelowej.

## Testy wydajności

${ ./bench.md }

## Struktura modułów

- [itun_trait](https://crates.io/crates/itun_trait): sterowanie urządzeniem IPv6, dynamiczna zmiana adresów i tras, asynchroniczne kontraktów `TunQueue` i `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): zerowana, jednordezenna `PktPool` (domyślnie 128 B rezerwy nagłówka i 32 B rezerwy stopki), analiza i filtrowanie IPv6, sumy kontrolne RFC 1071 oraz silnik GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): niezależne kolejki per rdzeń przez `IFF_MULTI_QUEUE`, offloading GSO/GRO TCP/UDP przez `IFF_VNET_HDR`, sterowanie `AF_NETLINK` oraz `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` z wektorowaną komunikacją wsadową `recvmsg_x` / `sendmsg_x` oraz BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): wspólny pierścień pamięci Wintun podłączony do IOCP do oczekiwania na pakiety, konfiguracja IP Helper `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): deterministyczna, dwukierunkowa symulowana karta sieciowa bez uprawnień roota.
- [itun_mux](https://crates.io/crates/itun_mux): tabela walidacji nakładania się prefiksów, minimalne przyrosty sterujące oraz jednordezenny demultiplexor z buforem przepływowym (domyślnie włączany z feature `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): cross-platformowe eskalowanie uprawnień i usługi systemowe, nadzór nad gorącym uaktualnieniem bibliotek dynamicznych i plików wykonywalnych oraz asynchroniczna odzysk starych wersji (włączane z feature `hot`).

Platformę docelową wybiera się przez aliasy w czasie kompilacji: `PlatCtl`, `PlatQueue`, `open_plat`; ścieżki pakietów i sterowania nie zawierają dyspozytu `dyn`.

## Relacja z hio

Runtime, kanały i przetwarzanie sygnałów są ujednolicone w [hio](https://atomgit.com/net3/hio); alokacja bloków pakietów w [hio_buf](https://crates.io/crates/hio_buf).

Ten crate włącza w hio feature `chan` i `signal`:

- `CtlHandle` wykorzystuje kolejkę MPMC bez blokady z `hio::chan` i jednorazową jednostkę odpowiedzi, przekazywując polecenia sterujące z dowolnego rdzenia do rdzenia urządzenia.
- `stop::ctrl_c` używa jednorazowego obserwatora zatrzymania z `hio::signal`, współdzieląc ten sam latch z backendem sygnałów procesowych.

Każdy backend platformowy włącza feature `watch`, korzystając z `hio::watch::wait_raw_fd` do oczekiwania na gotowość deskryptora TUN, gniazda sterującego lub zdarzenia Wintun — bez pusteego polling.

Kod biznesowy zależy wyłącznie od `itun`; nie wymaga bezpośredniego wyboru ani konfiguracji sterownika platformy hio.

## Sposób uruchomienia

`run_pinned` przyjmuje `&TunCfg` i closure tworzącą sieć wirtualną wg indeksu; `serve_local` przyjmuje otwarte kolejki, warstwę sterującą, pulę pakietów i sieć wirtualną.

### `serve_local`

Bieżący wątek ma wyłączny dostęp do jednej kolejki; nadawanie i odbieranie przeplatają się w tej samej iteracji — odpowiednio do przekazywania na jednym rdzeniu, testów lub scenariuszy, w których wywołujący sam zarządza wątkami.

Kanał sterujący jest współbieżnie napędzany na tym samym rdzeniu, więc polecenia sterujące składane lokalnie lub z innego rdzenia wybudzają rdzeń sterujący bez potrzeby okresowego polling.

### `run_pinned`

Uruchomienie przypięte do rdzeni wg `queue_cnt`. Sieć wirtualna każdego rdzenia jest tworzona przez closure wg indeksu; closure jest wywoływany dwukrotnie: przed otwarciem urządzenia odczytuje tylko `Vnet::spec`, aby odrzucić geometrię, która się nie zmieści, a następnie na tym rdzeniu tworzy właściwą instancję roboczą. Konstruktor nie może zajmować wyłącznych zasobów, ponieważ instancja testowa jest natychmiast odrzucana.

Związek między liczbą kolejek a liczbą rdzeni:

- Gdy liczba kolejek zwrócona przez backend jest równa liczbie rdzeni, każdy rdzeń ma wyłączną kolejkę i bezpośrednio napędza urządzenie.
- Gdy backend udostępnia tylko jedną kolejkę (`utun`, Wintun), rdzeń 0 posiada urządzenie i rozdziela pakiety do pozostałych rdzeni wg hasha przepływu.
- Liczba kolejek różna od liczby rdzeni i nie równa 1 (czyli 0 lub więcej niż jedna, ale nie równa liczbie rdzeni) jest traktowana jako brak wsparcia w backendzie — zwracany jest błąd, a nie wymuszony podział pozostałych kolejek na wiele rdzeni.

Klucz routingu fan-out to jednokierunkowy hash pięciu elementów, więc dwa kierunki tego samego połączenia trafiają na różne rdzenie — stan per przepływ musi być utrzymywany osobno dla każdego kierunku.

Przy pełnym kanale w ścieżce fan-out pakiety są gubione jak na karcie sieciowej, bez blokowania rdzenia sterującego. Odpowiedzi w górnych partiach zajmują co najwyżej `64 - 64/(liczba_rdzeni+1)` na partię, zostawiając przestrzeń dla własnego wyjścia danego rdzenia.

Wyjścia trybu bezpośredniego, ownera fan-out i rdzeni roboczych są współbieżnie opytywane z odbiorem pakietów / kierunkiem w dół: gdy `poll_tun_tx` pozostaje `Pending` przez dłuższy czas, nadal można odbierać pakiety i reagować na zatrzymanie; musi być odwoływalny. Po zwróceniu `Ok(0)` ponowne opytywanie następuje dopiero przy kolejnym odbiorze pakietu, odpowiedzi lub zdarzeniu w dół.

### Walidacja geometrii

Geometria bufora odbiorczego jest określana przez `TunCfg`; `Vnet::spec` może żądać tylko mniej. Gdy rezerwa nagłówka, stopki lub MTU przekracza wartości z konfiguracji, `run_pinned` odrzuca tę sieć przed otwarciem urządzenia — nie przekazuje jej bloków węższych niż zapowiedziane.

`serve_local` nie ma dostępu do `TunCfg`; tę porównawczą walidację zapewnia wywołujący.

### Zatrzymanie i błędy

Zakończenie dowolnego rdzenia (błąd lub stop) rozsyła sygnał zatrzymania do pozostałych rdzeni — zachowanie jest spójne w trybie bezpośrednim i fan-out.

Po zakończeniu wszystkich zwracany jest błąd rdzenia o najmniejszym indeksie, nie tego, który zakończył się najwcześniej; `Closed` służy jedynie jako fallback — przy istnieniu prawdziwego błędu zwracany jest ten błąd.

`run_pinned` sam w sobie nie przyjmuje parametru zatrzymania — źródło stopu nigdy się nie kończy, więc zakończyć może tylko błędem. Do czystego zatrzymania użyj `run_pinned_with_stop`; po zakończeniu każdy rdzeń przechodzi normalne `on_detach` i zwraca `Ok(())`.

## Czyste zatrzymanie

`run_pinned_with_stop` przyjmuje fabrykę zatrzymania. Fabryka jest wywoływana raz na rdzeń, ale gdy **dowolny** future się zakończy, runner rozsyła zdarzenie stopu do pozostałych rdzeni; pozwolenie przechowywane przez `Notify::notify_one` jest wystarczające, by pokryć okno „jeszcze nie opytano", podczas gdy `notify_waiters` traci zdarzenie, gdy nie ma oczekujących.

`itun::stop::ctrl_c` kończy się przy pierwszym Ctrl+C; na Unixie reaguje również na `SIGTERM`. Zostaje uzbrojone dopiero przy pierwszym opytaniu wewnątrz runtimu hio; backend niezdolny do uzbrojenia sygnału powoduje, że future zawisnie na zawsze, utrzymując urządzenie w działaniu, zamiast traktować brak infrastruktury sygnałów jako ciche zatrzymanie.

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // Fabryka wywoływana raz na rdzeń; zakończenie dowolnego future'a zatrzymuje wszystkie rdzenie.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Warstwa sterująca istnieje wyłącznie na rdzeniu trzymającym uchwyt sterujący. Ten rdzeń obsługuje polecenia do czasu zakończenia `on_detach` pozostałych rdzeni; oczekiwanie na zamknięcie portu ma limit 5 s, więc każdy rdzeń może w detach posprzątać adresy i trasy. Powrót z wywołania zależy jednak od zakończenia future'ów poszczególnych rdzeni — sieć, która nigdy nie zwróci, nie zostanie przymusowo anulowana.

`serve_local` również przyjmuje future `stop`. Pełny przykład czystego zatrzymania w trybie lokalnym/symulowanym: `examples/ctrl_c.rs`.

Gdy w pętli renderowania trzeba opytowywać bez oczekiwania na future, użyj latchesa `CtrlC` z [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Ubrojenie Ctrl+C i SIGTERM (Unix) wewnątrz runtimu hio.
  if !sig.watch_shutdown() {
    // Bieżący wątek nie jest w runtimie hio — sygnał nie jest uzbrojony.
    return;
  }
  loop {
    // Odrzuć klatkę; jedna atomowa odczyt na klatkę, bez tworzenia future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` i `hio_ctrl_c` współdzielą ten sam backend sygnałów. Dopóki nie wywołano `watch` / `watch_shutdown`, samo trzymanie latchesa nie instaluje handlera procesowego i nie powoduje globalnych skutków ubocznych.

## Sterowanie dynamiczne

Każde wejście przekazuje klonowalny `CtlHandle` sieci wirtualnej. Zadania dalsze mogą podczas pracy urządzenia dodawać/usuwać wirtualne adresy IPv6 i trasy lub zmieniać MTU.

Uchwyt składa polecenie i czeka na jego zastosowanie przez rdzeń sterujący: cały proces bez blokady — polecenie jest przenoszone, a nie kopiowane, a kolejka alokuje pamięć tylko przy rozbudowie.

- Uchwyt utworzony dla zakończonego uruchomienia natychmiast zwraca `Closed`.
- Uchwyt utworzony, gdy żaden runner nie trzyma jeszcze usługi sterującej, czeka do następnego uruchomienia — to właśnie wtedy istnieje rdzeń sterujący i obsługuje polecenia.
- Usługa sterująca na koniec uruchomienia zamyka bieżącą generację i otwiera nową pustą, więc spóźnione wpisy w wyścigu również otrzymają `Closed`, zamiast wieszyć się w nieskończoność.

## Demonstracja użycia

### Własna sieć wirtualna i sterowanie dynamiczne

Zaimplementuj `Vnet` do obsługi pakietów IPv6 z jądra, a przez `CtlSink` w trakcie działania dodawaj/usuwaj adresy i trasy lub zmieniaj MTU:

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // Przy zamontowaniu zapisz początkowy wirtualny adres IPv6.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // W rezerwie stopki dołącz lokalnie znacznik enkapsulacji, bez przenoszenia danych ładunku.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Przy pierwszym pakiecie jednorazowo dodaj adres, trasę i ustaw MTU; kolejne partie nie powtarzają wywołań systemowych.
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

Pełny, działający przykład: `examples/echo_mock.rs`.

### Uruchomienie lokalne

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` znajduje się w `itun::mock` i nie jest ponownie eksportowany z korzenia crate'a; `CtlServer`, `serve_local`, `run_pinned_with_stop` importuje się bezpośrednio z korzenia `itun`.

### Mnożenie sieci wirtualnych na jednej karcie sieciowej

Moduł `mux` (włączany domyślnie) używa `ClaimTable` do walidacji nakładania się prefiksów i wysyłania minimalnych przyrostów sterujących, a `MuxRouter` do rozdziału wg bufora przepływu do odpowiedniej sieci wirtualnej:

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // Trzeci parametr to MTU samego urządzenia: ostatnia sieć, która zadeklarowała MTU, przy wyjściu przywraca tę wartość.
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

Pełny przykład: `examples/mux_demo.rs`.

## Interfejsy

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

Napędza jedną kolejkę i jedną sieć wirtualną na bieżącym rdzeniu. Najpierw waliduje, że `Vnet::spec` zmieści się w blokach puli, potem montuje sieć i przeplata nadawanie z odbiorem; po zatrzymaniu lub błędzie wykonuje `on_detach`. Priorytetowo raportowany jest błąd pętli, w przeciwnym razie błąd odmontowania.

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

Uruchomienie przypięte do rdzeni wg `queue_cnt`, po jednej sieci wirtualnej na rdzeń. `Placement` wybiera CPU; domyślnie priorytet mają fizyczne rdzenie wydajnościowe. Bez źródła zatrzymania funkcja zwraca wartość tylko przy błędzie urządzenia lub zakończeniu rdzenia roboczego fan-out.

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

Identycznie jak `run_pinned`, ale każdy rdzeń otrzymuje future zatrzymania; zakończenie dowolnego z nich rozsyła stop do reszty i kończy `Ok(())`. Liczba rdzeni, topologia i geometria są sprawdzane przed otwarciem urządzenia.

### `CtlServer::new`

Zapakowany otwarty, synchroniczny uchwyt sterujący urządzeniem. Na każdy rdzeń urządzenia powinien istnieć tylko jeden egzemplarz usługi.

### `CtlServer::handle`

Tworzy `CtlHandle` wskazujący na bieżącą generację sterującą. Po zakończeniu uruchomienia uchwyt składający polecenie zwraca `Closed`; uchwyt tworzony przed uruchomieniem czeka do następnego.

### `CtlServer::ctl`

Życzone synchroniczne urządzenie trzymane przez usługę; służy do konfiguracji przed uruchomieniem lub odczytu po zakończeniu.

### `CtlHandle`

Implementuje `CtlSink`, `'static + Send + Sync + Clone`. `submit` wrzuca `CtlCmd` do kolejki bez blokady i kończy się po zastosowaniu na rdzeniu sterującym; metody skrótowe dla adresów, tras i MTU dostarcza `CtlSink`.

### `stop::ctrl_c`

Czeka na pierwsze Ctrl+C; na Unixie równolegle na `SIGTERM`. Służy jako fabryka dla `run_pinned_with_stop` lub future stop dla `serve_local`. Gdy brak dostępnego backendu sygnałów, wisie w nieskończoność.

### `open_plat`

Otwiera urządzenie dla docelowej platformy i zwraca `(PlatCtl, Vec<PlatQueue>)`. Linux podnosi interfejs; macOS najpierw otwiera kolejki, a następnie przez ich nazwę buduje warstwę sterującą; Windows otwiera lub tworzy adapter i sesję Wintun.

### `PlatCtl` / `PlatQueue`

Typy sterujące i kolejki wybrane w czasie kompilacji: Linux — `LinuxTunCtl` / `LinuxTunQueue`, macOS — `MacTunCtl` / `MacTunQueue`, Windows — `WinTunCtl` / `WinTunQueue`. Odpowiednio implementują `TunCtl` i `TunQueue<Batch = PktBatch>`.

### `Error`

Błędy warstwy fasady: `Tun(TunError)` — niezrealizowany kontrakt, `Io(std::io::Error)` — błąd OS w runtimie lub urządzeniu.

### `Result`

`Result<T>` to alias `std::result::Result<T, Error>`, używany przez `serve_local`, `run_pinned` i `run_pinned_with_stop`.

## Opcjonalne funkcje

- `mux` (domyślna): ponownie eksportuje `itun_mux` jako `itun::mux`, obsługując wiele sieci wirtualnych na jednej karcie.
- `mock`: ponownie eksportuje `itun_mock` jako `itun::mock`, dostarczając urządzenie testowe bez uprawnień. `MockTunPair` importuje się stąd wyłącznie.
- `hot`: ponownie eksportuje `elev` bez zmian; `hotup` jako `itun::hot` oraz `hotup::abi` jako `itun::abi` — do eskalacji uprawnień, usług systemowych i gorącego uaktualniania bibliotek dynamicznych oraz plików wykonywalnych.
- `full`: jednocześnie włącza `mux`, `hot` i `mock`.

## Szczegóły testów wydajności

${ ./bench/detail.md }
