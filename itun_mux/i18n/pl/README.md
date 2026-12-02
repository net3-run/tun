# itun_mux

Umożliwia wielu niezależnym wirtualnym sieciom współużytkowanie tego samego urządzenia TUN.

Płaszczyzna kontrolna najpierw wykazuje, że prefiksy adresów i tras routowania poszczególnych sieci nie nachodzą na siebie, a następnie sprowadza każdą zmianę do minimalnej delty; płaszczyzna danych kieruje ruch w oparciu o najdłuższe dopasowanie prefiksu adresu docelowego, przypinając zweryfikowane strumienie do odpowiedniej sieci za pomocą ograniczonego bufora strumieni.

Zastosowanie w scenariuszach, w których na jednym hoście działa wiele sieci nakładkowych, a cały ruch ma być współdzielony przez jedną wirtualną kartę sieciową i jeden zestaw pętli odbioru/wysyłki przypiętych do rdzeni.

## Testy wydajności

${ ./bench.md }

## Kluczowe możliwości

### Deklaracje wykluczające

`MuxClaim` opisuje lokalne adresy, trasy i MTU, które dana sieć ma zajść. Listy po obu stronach traktowane są jako zbiory: po sortowaniu i eliminacji duplikatów następuje porównanie – kolejność podana przez wywołującego nie wpływa na deltę.

Wewnątrz jednej deklaracji dla tego samego adresu zachowany zostaje tylko najszerszy prefiks, a dla tego samego prefiksu docelowego tylko najniższa metryka; jest to zgodne z wpisami ostatecznie zachowanymi przez kernel.

`ClaimTable::upsert` najpierw przeprowadza pełną walidację, a następnie dokonuje atomowego commitu:

- Adresy muszą być deklarowalne; adresy link-local, multicast, pętlowe i niezdefiniowane zwracają `NotSupported`.
- Źródło preferowane trasy musi należeć do adresów bieżącej sieci, w przeciwnym razie zwracany jest `Conflict`. Kernel zeruje źródło preferowane trasy przy zniknięciu adresu; usunięcie tego adresu przez inną sieć powoduje trwałe rozbieżności deklaracji z urządzeniem, których żadna późniejsza delta nie jest w stanie naprawić.
- Nowa deklaracja nie może nakładać się na adresy ani prefiksy tras pozostałych sieci, w przeciwnym razie zwracany jest `Conflict`; odrzucona deklaracja nie jest częściowo stosowana.

Zmiana prefiksu adresu powoduje przepisanie przypiętych do niego tras, przywracając źródło preferowane po ponownym zamontowaniu adresu; trwałe usunięcie adresu powoduje wyczyszczenie źródła preferowanego w transach przypiętych do niego w tej sieci.

### Minimalne delty i naprawa po awarii

`MuxDelta` przenosi jedynie faktycznie zmienione wpisy: dodania/usunięcia adresów, dodania/usunięcia tras, nowy minimalny MTU lub znacznik „ostatnia sieć deklarująca MTU odeszła".

`ClaimTable::sync_ctl` odtwarza deltę na deskryptorze synchronicznym urządzenia; trzeci parametr to MTU z momentu otwarcia – używany do przywrócenia, gdy ostatnia sieć deklarująca MTU odeszła.

- Przed odtworzeniem weryfikuje się, że delta nadal odpowiada aktualnej tabeli, w tym wspólnemu MTU. Jeśli w międzyczasie nowa deklaracja wygenerowała deltę, starsza delta zwraca `Superseded` i nie cofnie urządzenia do wcześniejszego stanu.
- Adresy i trasy są stosowane w pierwszej kolejności, MTU jest wydawane na końcu; gdy urządzenie odrzuci dany MTU, nie blokuje to adresów i tras w tej samej delcie.
- Usuwanie poprzedza dodawanie, dzięki czemu adres nie pojawia się krótkotrwale podwójnie; wpisy już zgadzające się ze stanem urządzenia są pomijane, co czyni ponowne odtworzenie tej samej delty idempotentnym.
- Usunięcie adresu czyści źródło preferowane przypiętych tras, dlatego migawkę tras odczytuje się po fazie adresów, aby kolejne dodania mogły przepisać dany wiersz.

Awaria na dowolnym etapie oznacza tabelę jako wymagającą naprawy. Następna zmiana deklaracji ponownie zgłasza wszystkie aktualne wpisy i uzupełnia niedokończone usunięcia z awaryjnej delty; w przeciwnym wypadku adresy lub trasy usuniętej sieci pozostałyby na urządzeniu na stałe.

`ClaimTable::submit` wysyła deltę przez asynchroniczny `CtlSink`, ponownie wykorzystując te same sprawdzenia świeżości i księgowanie błędów. `MuxDelta::submit` to surowy punkt wejścia do wysyłania bez tabeli: nie może porównać migawki urządzenia ani zweryfikować, czy delta jest nadal aktualna – stosuje się tam, gdzie nie ma dostępu do `ClaimTable`.

### Kierowanie bez blokad

`MuxRouter` buduje wiadra hashowe według długości prefiksu, przeszukując od najdłuższego do najkrótszego; źródłowy adres strumienia, jeśli nie mieści się w prefiksie docelowym, musi także należeć do dopasowanej sieci.

Ani ścieżka odbioru, ani wysyłki nie bierze blokad, nie dotyka zmiennych atomowych, nie alokuje w stercze per pakiet i nie przechodzi przez pośrednie partie buforowane:

- `dispatch_rx` wybiera sieć po adresie docelowym, weryfikuje przynależność adresu źródłowego, zapisuje `PktMeta::net_id`, a następnie przekazuje pakiety do wywołania zwrotnego w oryginalnej kolejności.
- `collect_tx` weryfikuje jedynie, że adres docelowy należy do sieci wysyłającej. Sieci wirtualne to kod w tym samym procesie posiadający deskryptor urządzenia; podszywanie się adresu źródłowego to granica, której ten poziom nie jest w stanie egzekwować; sprawdzanie wyłącznie adresu docelowego pozwala sieciom legalnie używać adresów źródłowych link-local.

`FlowCache` używa par adresów z `itun_pkt::FlowKey` jako klucza, wybiera grupę przez `addr_hash`, stosuje 4-drożną skojarzeniowość ze stałą górną granicą `FLOW_CACHE_LIMIT` (4096 wpisów); wpisy wygasają po `FLOW_TTL_SEC` (180 s) bezczynności. Typ jest zdefiniowany w `itun_pkt`; `itun_mux` nie eksportuje już typu o tej samej nazwie. Pełne czyszczenie tablicy odbywa się w czasie stałym dzięki licznikowi epoki, bez dotyku stercy.

Gorące aktualizacje bez zmiany listy prefiksów (np. tylko regulacja MTU) zachowują bufor strumieni; każda zmiana prefiksu czyści bufor, ponieważ sieć w buforze może nie posiadać już adresu docelowego, który ją przypina.

### Fasada

`Mux` przechowuje jednocześnie `ClaimTable` i `MuxRouter`. Jedna zmiana deklaracji aktualizuje jednocześnie tabelę kontrolną, prefiksy routowania i deltę, zapobiegając sytuacji, w której zaktualizowana jest tylko tabela, a pominięte trasy powodują, że ruch nadal trafia do usuniętej sieci.

Oba obiekty pozostają dostępne niezależnie: gdy płaszczyzna kontrolna i danych muszą być napędzane z różnych rdzeni, wystarczy bezpośrednio połączyć `ClaimTable` z `MuxRouter`.

## Użycie

Poniższy przebieg odpowiada `examples/claim_router.rs`: deklaruje się dwa nie nakładające się prefiksy, weryfikuje, że konfliktująca deklaracja jest odrzucana, a następnie kieruje pakiety do odpowiedniej sieci po prefiksie docelowym.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Tworzy pakiet IPv6/UDP; kierowanie odczytuje jedynie adresy, nie walidując sumy kontrolnej warstwy transportu.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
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

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} adresów +{} tras; net_b +{} adresów +{} tras; aktywny MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Adres lub trasa może należeć tylko do jednej sieci; nakładające się deklaracje są odrzucane przed zastosowaniem.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("Trasa do {net:?}, ładunek {} bajtów", pkt.payload().len());
  });
  Ok(())
}
```

Przy stosowaniu delty na urządzeniu użyj deskryptora synchronicznego:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Trzeci parametr to MTU z momentu otwarcia urządzenia; używany do przywrócenia, gdy ostatnia deklaracja MTU odeszła.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interfejs

### `ClaimTable::upsert`

Zamienia pełną deklarację danej sieci i zwraca minimalną deltę. Przy błędzie walidacji zarówno tabela, jak i urządzenie pozostają nietknięte.

### `ClaimTable::add_addr` / `del_addr`

Dodaje lub usuwa jeden adres z istniejącej deklaracji i zwraca deltę. Gdy adres jest już w deklaracji lub nie istnieje, zwracana jest pusta delta bez wywołań systemowych.

### `ClaimTable::add_route` / `del_route`

Dodaje lub usuwa jedną trasę z istniejącej deklaracji i zwraca deltę. Trasa jest najpierw normalizowana względem adresów sieci, a dopiero potem porównywana.

### `ClaimTable::remove`

Odejmuje sieć i zwraca wszystkie zwolnione adresy i trasy.

### `ClaimTable::claim` / `effective_mtu`

Odczytuje bieżącą deklarację danej sieci oraz minimalny MTU wszystkich zamontowanych sieci.

### `ClaimTable::sync_ctl`

Odtwarza deltę na `TunCtl`. Najpierw sprawdza świeżość; przy awarii zapisuje stan wymagający naprawy; MTU jest wydawane na końcu.

### `ClaimTable::submit`

Wysyła deltę asynchronicznie przez `CtlSink`; walidacja i księgowanie błędów identyczne jak w `sync_ctl`.

### `MuxDelta::is_empty`

Sprawdza, czy delta nie zawiera żadnych operacji na urządzeniu.

### `MuxDelta::submit`

Bezpośrednio wysyła deltę, gdy nie ma `ClaimTable`: najpierw usuwanie, potem dodawanie, na końcu MTU. Nie można zweryfikować świeżości; powtarzana wysyłka konwerguje jedynie dzięki idempotencji operacji urządzenia.

### `MuxRouter::upsert`

Instaluje lub zamienia prefiksy docelowe należące do danej sieci. Lista prefiksów jest porównywana po normalizacji; wiadra są odbudowywane i bufor strumieni czyszczony tylko przy zmianie listy.

### `MuxRouter::remove`

Odejmuje sieć i czyści przypięte strumienie.

### `MuxRouter::dispatch_rx`

Dokonuje najdłuższego dopasowania prefiksu adresu docelowego, weryfikuje przynależność adresu źródłowego, zapisuje `net_id` i przekazuje do wywołania zwrotnego. Pakiety bez dopasowania lub o źródle nie należącym do tej sieci są odrzucane.

### `MuxRouter::collect_tx`

Łączy pakiety, których adres docelowy należy do `net`, w partię wyjściową karty sieciowej, zapisując `net_id`; pozostałe pakiety są odrzucane.

### `MuxRouter::flow_len`

Zwraca bieżącą liczbę przypiętych strumieni, służącą do obserwacji fluktuacji bufora.

### `FlowCache::get` / `insert`

Publiczne interfejsy odczytu i zapisu bufora; typ klucza pochodzi z `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Klucz zawierający tylko parę adresów; pozostałe pola to implementacja wewnętrzna itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` nie odświeża znacznika czasu, `insert` przy pełnej grupie nadpisuje wpis przeterminowany lub najstarszy.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` aktualizuje jednocześnie tabelę deklaracji i prefiksy routowania; przy odrzuceniu żadna z dwóch części nie zostaje zmodyfikowana.

## Zależności

- [itun_trait](https://crates.io/crates/itun_trait): adresy, trasy, `TunCtl`, `CtlSink` i `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): parsowanie IPv6, partie pakietów i klucz bufora strumieni `FlowKey`.
- [ihash](https://crates.io/crates/ihash): haszowanie tabeli prefiksów i bufora strumieni.
- [coarsetime](https://crates.io/crates/coarsetime): zegar o grubej granulacji dla bufora strumieni.

## Szczegóły testów wydajności

${ ./bench/detail.md }
