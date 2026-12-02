# itun_mock

Symulator dwukierunkowej wirtualnej karty sieciowej nie wymagający uprawnień uprzywilejowanych.

Łączy w pamięci dwa wirtualne łącza, umożliwiając pełny przepływ odbioru pakietów, filtrowania, rozdziału obciążenia, ciśnienia zwrotnego oraz warstwy kontrolnej — bez uprawnień administratora, sterowników jądra ani rzeczywistych urządzeń.

Nadaje się do testów jednostkowych, przykładów i zestawów benchmarków; działa również pod Miri.

## Zdolności rdzenia

### Węzły w parach

`MockTunPair::new` tworzy oba końce zgodnie z `TunCfg`. Każdy koniec ma własną warstwę kontrolną i `queue_cnt` kolejek; przy pustej nazwie końce otrzymują nazwy `mock0` i `mock1`, a przy podanej nazwie oba współdzielą tę samą, ponieważ opisują to samo wirtualne łącze.

Kolejki opierają się na `Rc<RefCell<..>>`; cały obiekt jest `!Send`, co jest zgodne z jednowątkową implementacją, którą zastępuje — musi pozostać w wątku, który go utworzył.

### Warstwa danych

Pakiety wysyłane do jednego końca przechodzą najpierw przez własne filtrowanie szumu i MTU tego końca, a następnie są rozkładane haszem pięciopola IPv6 do jednej z kolejek po drugiej stronie, imitując zachowanie RSS rzeczywistych wielokolejkowych kart sieciowych.

Bloki puli są przekazywane bezpośrednio między końcami; w obiegu przesuwa się tylko jeden wskaźnik, bez kopiowania bajtów obciążenia; gdy ostatni posiadacz bloku go zwolni, wraca do oryginalnej puli.

Każda kolejka mieści maksymalnie `QUEUE_CAP` (64) pakietów:

- `send_batch` przyjmuje tylko przedrostek, który się zmieści i został już zarutowany sekwencyjnie; gdy pierwszy pakiet nie mieści się, zwraca 0, a pozostałe pozostają w partii.
- `recv_batch` wstrzymuje się na pustej kolejce, aż drugi koniec zapisze i go obudzi; służy do weryfikacji ciśnienia zwrotnego i bezpieczeństwa anulowania.

Oba końce (wysyłka i odbiór) wykonują filtrowanie szumu i pakietów przekraczających MTU; rzeczywiste backendy filtrują jedynie po stronie odbioru, symulator jest bardziej restrykcyjny.

Odbiór bezpośrednio powiela `PktMeta` nadawcy, w tym `net_id` i deskryptory GSO, bez symulowania odbudowy deskryptorów przez rzeczywiste urządzenie. Testy oparte na metadanych międzyurządzeniowych są poprawne wyłącznie dla symulatora.

Liczba kolejek po każdej stronie jest ściśle równa `queue_cnt`, więc przypadki testowe wielokolejkowego rozdziału obciążenia reprezentują wyłącznie Linux; rzeczywiste backendy macOS i Windows otwierają tylko jedną kolejkę.

### Warstwa kontrolna

`MockTunCtl` utrzymuje w pamięci MTU, wirtualne adresy IPv6 i tabelę tras, umożliwiając odczyt w czasie rzeczywistym w celu weryfikacji efektów dynamicznego sterowania. Semantyka jest spójna z rzeczywistymi backendami:

- Jeden adres – jeden prefiks, jeden prefiks docelowy – jedna trasa; usuwanie działa według tożsamości.
- Adresy link-local, multicast, pętlowe i nieokreślone zwracają `NotSupported`.
- Usunięcie adresu czyści preferowane źródło przypiętych tras.
- `add_route` podmienia wpis wyłącznie przy różnej metryce, zgodnie z Linux i Windows; macOS zachowuje stary wpis — zmiana metryki wymaga jednego usunięcia i jednego dodania przez `sync_route_li`.
- `del_route` usuwa według prefiksu docelowego, zgodnie z macOS i Windows; Linux usuwa według prefiksu docelowego i metryki, usuwając jedynie wiersze snapshotu.
- Zmiana prefiksu nie czyści preferowanego źródła, zgodnie z macOS i Windows; Linux czyści.
- `norm_route` zgodnie z Linux zamienia metrykę `0` na `1024`.

Symulator przyjmuje regułę zwijania metryki z Linux, dzięki czemu ta sama deklaracja zachowuje spójność na trzech backendach; `del_addr` czyści preferowane źródło przypiętych tras, zgodnie z Linux i macOS. Gdy wymagana jest ścisła semantyka usuwania tras Linux, należy użyć symuatora urządzenia w testach mux.

Przy otwarciu waliduje 10-bajtowe rezerwowanie nagłówka `vnet_hdr` oraz górny limit 256 kolejek, zgodnie z Linux. `set_mtu` odrzuca wartości poniżej minimum IPv6 lub powyżej MTU z chwili otwarcia: okno odbioru jest ustalone przy otwarciu — tak jak w przypadku rzeczywistych urządzeń, można je poszerzyć jedynie przez ponowne otwarcie.

## Użycie

Poniższy przebieg jest zgodny z `examples/pair_echo.rs`: dodanie adresu do jednego końca, wysłanie pakietu IPv6/UDP z drugiego końca, a następnie odbiór na przeciwnej stronie i odczyt warstwy kontrolnej.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Tworzy pakiet IPv6/UDP; urządzenie symulowane filtruje i rozkłada obciążenie wyłącznie po nagłówku IPv6.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(1500);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg)?;
  let local: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  side_a.ctl.add_addr(local)?;

  let mut server = side_a.queue_li.remove(0);
  let mut client = side_b.queue_li.remove(0);
  let peer: Ipv6Addr = "2001:db8:1::2".parse()?;
  let rt = Runtime::new()?;

  rt.block_on(async {
    let raw = udp_packet(peer, local.addr(), b"ping");
    let mut tx = PktBatch::new(PktPool::new());
    let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    tx.push(pkt);
    let sent = client.send_batch(&mut tx).await?;

    // Druga strona rozkłada pakiety haszem pięciopola IPv6; przy jednej kolejce zawsze trafia do tej samej.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Wysłano {sent} pakietów, odebrano {got} pakietów, pierwszy payload {} bajtów",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adresy={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interfejs

### `MockTunPair::new`

Tworzy oba końce zgodnie z konfiguracją. Zwraca błąd, gdy konfiguracja jest nieprawidłowa, geometria odbioru nie mieści się w bloku puli, rezerwowanie nagłówka `vnet_hdr` jest mniejsze niż 10 bajtów lub liczba kolejek wynosi 0 albo przekracza 256 — nie pozostawia częściowo zbudowanego obiektu.

### `MockSide`

Dwa publiczne pola danego końca: `ctl` to warstwa kontrolna, `queue_li` to kolejki uporządkowane wg `queue_idx`.

### `MockTunQueue::rx_len`

Zwraca liczbę pakietów oczekujących w tej kolejce. Test może przed zawieszeniem w `recv_batch` potwierdzić, że kolejka nie jest pusta.

### `QUEUE_CAP`

Pojemność pojedynczej kolejki odbiorczej, stała wartość 64.

### `MockTunCtl`

Implementuje `TunCtl`, udostępnia `name`, `if_idx`, `mtu`, `set_mtu`, dodawanie/usuwanie i odczyt adresów oraz tras, a także `norm_route`. Operacje dodawania i usuwania są idempotentne; `sync_addr_li` i `sync_route_li` zbiegają się bez przypadków szczególnych.

## Zależności

- [itun_trait](https://crates.io/crates/itun_trait): kontrakt urządzenia, kolejek, warstwy kontrolnej i sieci wirtualnej.
- [itun_pkt](https://crates.io/crates/itun_pkt): bloki puli, analiza IPv6 i filtrowanie szumu.
- [hio](https://atomgit.com/net3/hio): prymityw budzenia pojedynczego wątku udostępnione przez feature `sync`.
