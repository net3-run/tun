# itun_pkt

Poola pakietów, parsowanie nagłówków, filtrowanie szumu, sumy kontrolne i silnik GRO/GSO dla wirtualnych kart sieciowych czysto IPv6.

Backend platformy wykorzystuje go do obsługi pakietów nadawczo-odbiorczych, a wirtualna sieć do implementacji enkapsulacji i segmentacji; obie strony dzielą tę samą geometrię bufora, aby uniknąć przesuwania lub zerowania obciążenia na gorącej ścieżce.

Jednowątkowa pula pamięci oparta na [hio_buf](https://crates.io/crates/hio_buf), przydzielana w blokach wyrównanych do strony.

## Ocena wydajności

${ ./bench.md }

## Kluczowe możliwości

### Bufory bez zerowania

`PktPool` zawęża `hio_buf::BufPool` do czterech klas rozmiarów wymaganych przez pakiety; przydział następuje jednorazowo przez `alloc_one`.

`PktBuf` zapisuje początek obciążenia, jego długość oraz zainicjalizowany zakres `init_lo..init_hi`. Nowe bloki nie są zerowane – tylko gdy API musi udostępnić niezainicjalizowane bajty jako `&[u8]`, uzupełnia odpowiednią granicę, dlatego ścieżka odbierania pakietów nie generuje żadnego ruchu zerowania.

Rezerwa nagłówka i stopki to przesunięcia wskaźnika: edycje `push_head` / `pull_head`, `push_tail` / `pull_tail` nie przesuwają obciążenia, a `spare_head_mut` i `spare_tail_mut` zapisują bezpośrednio do obszaru rezerwy przed zatwierdzeniem.

Domyślna rezerwa nagłówka to 128 bajtów, rezerwa stopki 32 bajty, a partia ma wstępnie przydzielone 64 sloty. `block_byte` zwraca rozmiar bloku puli, w który mieści się dana geometria, `block_cap` zwraca pojemność obciążenia tego bloku po odjęciu rezerw nagłówka i stopki, `cfg_fits_block` sprawdza, czy geometria odbierania mieści się w największym bloku puli (z uwzględnieniem stałoznaczeniowego nagłówka IPv6), a `max_block_byte` podaje górny limit bloku puli.

### Parsowanie i filtrowanie

`Ipv6View::parse` wykonuje jedno sprawdzenie granic dla stałoznaczeniowego nagłówka IPv6 i obcina widok do długości obciążenia zadeklarowanej w nagłówku; zwraca `None`, jeśli wersja nie jest 6 lub zadeklarowana długość wykracza poza bufor.

`flow_hash` haszuje wyłącznie pola niezmiennicze w ramach pojedynczego pakietu: etykietę strumienia, adresy źródłowy/docelowy, kolejny nagłówek oraz porty TCP/UDP/SCTP bezpośrednio za stałoznaczeniowym nagłówkiem. Długość obciążenia, klasa przepływu i licznik skoków nie biorą udziału, dlatego pakiety o różnej wielkości z tego samego strumienia trafiają do tej samej kolejki.

Odczyt portów wymaga, aby nagłówek warstwy transportowej bezpośrednio następował za stałoznaczeniowym nagłówkiem; w przypadku nagłówków rozszerzonych `src_port` i `dst_port` zwracają `None`, bez przeszukiwania nagłówków.

`should_keep` filtruje wyłącznie po adresie docelowym, ponieważ to on decyduje, czy pakiet jest kierowany do tej maszyny. `FilterCfg::strict` odrzuca zarówno `fe80::/10`, jak i `ff00::/8`; pakiety inne niż IPv6 są zawsze odrzucane.

### Tożsamość strumienia

`FlowKey` to współdzielona tożsamość strumienia dla GRO i mux. `FlowKey::new(src, dst)` konstruuje klucz zawierający wyłącznie parę adresów z dwóch adresów `u128`; `addr_hash` zwraca hasz pary adresów, którego cache strumieni mux używa do wybierania grupy. Pola należą do implementacji wewnętrznej i nie wchodzą do interfejsu publicznego.

### Sumy kontrolne

Implementacja sumy kontrolnej zgodnie z RFC 1071 sumuje 32-bitowe słowa w natywnej kolejności końców w 8 równoległych kanałach akumulacji `u64`, a następnie składa do 16 bitów, co unika długich łańcuchów zależności i ułatwia automatyczną wektoryzację.

- `inet_csum` dodaje sekwencję bajtów do sumy początkowej podanej przez wywołującego.
- `ipv6_pseudo_sum` akumuluje pseudo-nagłówek IPv6; `compute_partial_csum` zwraca sumę częściową, którą urządzenie offload może bezpośrednio kontynuować.
- `fill_l4_csum` przyjmuje pakiety TCP/UDP w stałoznaczeniowym IPv6, zeruje w miejscu pole sumy kontrolnej i zapisuje pełną wartość; zwraca `false` i nie zmienia pakietu, gdy nagłówek jest ucięty, pole długości jest niespójne lub protokół nie jest wspierany.
- Gdy wynik wynosi 0, zapisuje się `0xffff`, aby strona docelowa nie zinterpretowała zera jako „suma kontrolna niewłączona".

### Agregacja odbierania

`GroTable::coalesce` łączy liniowo w ramach jednej partii segmenty tego samego strumienia według sześcioelementu (wraz z `NetId`), zachowując oryginalną kolejność przetrwałych pakietów; zwraca liczbę połączeń.

Łączy wyłącznie segmenty TCP ACK z danymi; handshake, rozłączanie i segmenty z innymi flagami nie biorą udziału. UDP domyślnie nie jest łączone – włącza się przez `coalesce_with(batch, true)`, przeznaczone dla ścieżki nadawczej z negocjowanym offloadem segmentacji UDP.

Agregacja przestrzega limitu 16-bitowej długości obciążenia IPv6 oraz limitu bloku puli: po przekroczeniu bieżąca agregacja się kończy, a kolejne segmenty stają się nowym głowem agregacji. Każda zmodyfikowana agregacja przelicza sumę kontrolną warstwy transportowej tylko raz, na końcu partii; niezmodyfikowane pakiety zachowują oryginalną sumę kontrolną.

`UDP_GSO_SEG_MAX` to limit liczby segmentów akceptowanych przez jądro w pojedynczym superpakieta UDP GSO (w starszych jądrach 64); agregacja po stronie nadawczej nie powinna go przekraczać.

### Segmentacja nadawcza

`gso_split` dzieli superpakiet TCP/UDP według `PktMeta::gso_size` i dopisuje do partii wyjściowej; ostatni segment przyjmuje pozostałe bajty. Każdy segment dziedziczy `net_id` i `flow_hash` pakietu źródłowego oraz czyści deskryptor GSO. `gso_split_with` pozwala określić rezerwę nagłówka i stopki dla każdego segmentu, co umożliwia kolejkę realizowanie własnych zobowiązań geometrycznych.

`GSO_SEG_MAX` ogranicza liczbę segmentów rozwijanych w jednej operacji, zapobiegając rozdzieleniu pojedynczego pakietu na dziesiątki tysięcy alokacji przy ekstremalnie małym `gso_size`. Superpakiet o zerowym obciążeniu nadal generuje zwykły pakiet. Segmenty TCP zwiększają numer sekwencji i zachowują `FIN`/`PSH` wyłącznie w ostatnim segmencie; pierwszy segment zachowuje `CWR`.

Przy nieudanej segmentacji już dopisane wiodące segmenty nadal pozostają w partii wyjściowej – wywołujący musi wycofać lub odrzucić partię, nie można wysłać gotowego produktu.

`wire_ready` przepisuje całą partię do postaci nadawalnej bez offloadu: superpakiety są w oryginalnej kolejności zastępowane segmentami, a oczekujące sumy kontrolne są dokonywane w miejscu. Pakiety, których nie da się przepisać, są usuwane z partii zamiast powodować porażkę całej rundy, ponieważ każdy pozostały pakiet musi nadawać się do wysłania bez zmian. Gdy w partii brak jest pakietów offload, wykonywane jest tylko jedno sprawdzenie deskryptora, bez dotykania danych.

### Narzędzia testowe

Funkcja `test-util` dostarcza budownicze pakietów `udp6`, `udp6_flow`, `tcp6` z poprawnymi sumami kontrolnymi oraz `echo_swap`, który zamienia adresy i porty i przelicza sumę kontrolną – udostępniane testom, przykładom i zestawom referencyjnym.

## Użycie

Poniższy przebieg jest zgodny z `examples/pkt_pool.rs`: przydzielenie pakietu z puli, zapisanie obciążenia IPv6/UDP, sparsowanie nagłówka, a następnie uzupełnienie sumy kontrolnej.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("nie jest pakietem IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Pole sumy kontrolnej początkowo wynosi zero, fill_l4_csum uzupełni je w miejscu.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("błąd obliczania sumy kontrolnej".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interfejs

### `PktPool::alloc_one`

Wybiera najmniejszą dostępną klasę rozmiaru dla `headroom + tailroom + cap` i przydziela pusty pakiet. Jeśli wszystkie trzy wartości wynoszą zero, następuje przepełnienie dodawania lub żadna klasa nie mieści – zwraca `NoSpace`. Klasa może być większa niż żądanie; nadmiar trafia do rezerwy stopki.

### `PktBuf::rx_buf_mut`

Zwraca okno zapisowe od `head - prefix` do końca bloku; bajty pozostają w stanie „możliwo niezainicjalizowane". Backend umieszcza wskaźnik odczytu jądra bezpośrednio w tym oknie, bez wcześniejszego zerowania.

### `PktBuf::commit_rx`

Po powrocie wywołania odbierania faktycznie zapisanych `total` bajtów jest zatwierdzonych jako obciążenie, a początek przesuwa się o `prefix`. To metoda `unsafe`: gdy zwraca `true`, jądro musiało zainicjalizować pierwsze `total` bajty tego okna.

### `PktBuf::put_payload`

Dopisuje sekwencję bajtów na końcu obciążenia, zapisując bezpośrednio do obszaru docelowego bez wcześniejszego zerowania. Przy braku miejsca zwraca `false`, a pakiet pozostaje bez zmian.

### `PktBatch`

`new` wstępnie przydziela partie slotów, `with_capacity` określa niestandardową pojemność; `drain` i `drain_prefix` zachowują wektor bazowy i czyścą elementy; `retain` w miejscu utrzymuje pakiety spełniające warunek. Partia implementuje jednocześnie `TunBatch`, dlatego `alloc_one` może przydzielać bezpośrednio z puli macierzystej.

### `Ipv6View::parse`

Parsuje stałoznaczeniowy nagłówek IPv6 i sprawdza deklarowaną długość obciążenia. Zwrócony widok pożycza przedrostek pakietu; dalsze odczty i zapisy powinny jak najszybciej zakończyć pożyczkę.

### `Ipv6View::should_keep`

Decyduje o zachowaniu na podstawie adresu docelowego. Równoważne z niezależnym `should_keep(pkt, cfg)`, które jest jedynie połączeniem parsowania i sprawdzenia.

### `Ipv6View::flow_hash`

Zwraca hasz strumienia, służący do wybierania kolejki i utrzymania affinitetu strumienia. Nagłówki rozszerzone nie powodują błędu – część portowa jest traktowana jako nieodczytywalna.

### `FlowKey`

Współdzielona tożsamość strumienia dla GRO i mux. `FlowKey::new(src, dst)` konstruuje klucz zawierający wyłącznie parę adresów z dwóch adresów `u128`; `addr_hash` zwraca hasz pary adresów, którego cache strumieni mux używa do rozkładania na kubełki. Pola należą do implementacji wewnętrznej i nie wchodzą do interfejsu publicznego.

### `fill_l4_csum`

Uzupełnia sumę kontrolną dla pakietów TCP/UDP w stałoznaczeniowym IPv6. Akceptuje wyłącznie nagłówki warstwy transportowej, które ten crate może w pełni zdekodować; inne protokoły lub zniekształcone pakiety zwracają `false`.

### `GroTable::coalesce`

Łączy w miejscu i zwraca liczbę połączeń. `coalesce_with(batch, udp)` steruje, czy łączyć UDP; ścieżka nadawcza bez znegocjowanego offloadu segmentacji UDP powinna przekazać `false`.

### `gso_split` / `gso_split_with`

Dzieli superpakiet według deskryptora i dopisuje do partii wyjściowej. Domyślnie stosuje rezerwę 128/32 bajtów; gdy kolejka zobowiązuje inną geometrię, używa `gso_split_with`.

### `GSO_SEG_MAX`

Górny limit liczby segmentów rozwijanych w jednej operacji `gso_split`, stały na 2048.

### `wire_ready`

Przepisuje wszystkie pakiety w partii z GSO lub oczekującą sumą kontrolną na zwykłe pakiety gotowe do nadania. Przy braku pakietów offload kosztuje jedynie jedno sprawdzenie deskryptora na pakiet.

### Funkcje pomocnicze sum kontrolnych

- `inet_csum(data, initial)`: akumuluje sekwencję bajtów zgodnie z RFC 1071 do 64-bitowej sumy początkowej podanej przez wywołującego.
- `csum_fold(acc)`: składa 64-bitowy akumulator do 16-bitowej sumy ujemnego dopełnienia.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: suma częściowa pseudo-nagłówka IPv6.
- `compute_partial_csum(...)`: zwraca ziarno sumy kontrolnej, które urządzenie offload może bezpośrednio kontynuować.

### Stałe protokołowe

`IPV6_HDR_LEN` wynosi 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` to odpowiednio 6, 17, 58 – używane przy budowaniu pakietów i decyzjach o parsowaniu.

### Funkcje pomocnicze geometrii i filtrowania

- `block_byte(headroom, tailroom, mtu)`: zwraca liczbę bajtów bloku puli dla danej geometrii; gdy nie mieści się, zwraca `None`.
- `block_cap(headroom, tailroom, mtu)`: zwraca pojemność obciążenia tego bloku puli po odjęciu rezerw nagłówka i stopki; gdy nie mieści się, zwraca `None`.
- `cfg_fits_block(headroom, tailroom, mtu)`: sprawdza, czy geometria odbierania mieści się w największym bloku puli (z uwzględnieniem stałoznaczeniowego nagłówka IPv6).
- `max_block_byte()`: górny limit bloku puli.
- `should_keep(pkt, cfg)`: parsuje i decyduje, czy pakiet należy zachować; `FilterCfg::strict()` odrzuca adresy docelowe lokalne dla linku i wieloszersze.

### Budownice testowe

Funkcja `test-util` eksportuje `udp6`, `udp6_flow`, `tcp6` i `echo_swap`. Tworzą one pakiety z poprawnymi sumami kontrolnymi, udostępnione testom, przykładom i zestawom referencyjnym; nie wchodzą do budowy wydawniczej.

## Zależności

- [itun_trait](https://crates.io/crates/itun_trait): umowa dla pakietów i partii, `PktMeta` oraz `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): pula bloków wyrównanych do strony z podziałem na klasy rozmiarów.
- [ihash](https://crates.io/crates/ihash): hasz strumienia.

## Szczegóły oceny wydajności

${ ./bench/detail.md }
