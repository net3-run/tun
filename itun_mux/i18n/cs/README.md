# itun_mux

Umožňuje více nezávislým virtuálním sítím sdílet jedno TUN zařízení.

Řadičí rovina nejprve prokáže, že adresy a routovací prefixy jednotlivých sítí se navzájem nepřekrývají, a poté redukuje každou změnu na minimální inkrement; datová rovina rozlišuje podle nejdelšího prefixu cílové adresy a pomocí omezené cache toků fixuje ověřené směry na příslušnou síť.

Vhodné pro scénář, kdy na stejném hostiteli běží více overlay sítí a zároveň se požaduje, aby veškerá data sdílela jednu virtuální síťovou kartu a jeden soubor jádrově vázaných odesílacích i přijímacích smyček.

## Hodnocení výkonu

${ ./bench.md }

## Klíčové schopnosti

### Vzájemně výhradní deklarace

`MuxClaim` popisuje lokální adresy, trasy a MTU, které síť požaduje. Oba seznamy se zpracovávají jako množiny: seřazení, odstranění duplicit a teprve pak porovnání – pořadí zadané volajícím inkrement neovlivňuje.

Uvnitř jedné deklarace se pro danou adresu ponechá pouze nejširší prefix a pro daný cílový prefix pouze nejnižší metrika; to odpovídá položkám, které jádro nakonec ponechá.

`ClaimTable::upsert` nejprve provede všechny validace a teprve poté jednorázově odevzdá:

- Adresa musí být deklarovatelná; link-local, multicast, loopback a nepřiřazené adresy vrací `NotSupported`.
- Preferovaná cesta trasy musí patřit k adresám dané sítě, jinak se vrátí `Conflict`. Jádro při zániku adresy odpojí preferovanou cestu trasy; pokud jiná síť tuto adresu odstraní, tato deklarace trvale předskočí zařízení a žádný následný inkrement to nedokáže opravit.
- Nová deklarace se nesmí překrývat s adresami ani routovacími prefixy zbývajících sítí, jinak se vrátí `Conflict`; zamítnutá deklarace se neprovede částečně.

Změna prefixu adresy způsobí přepsání i trasy na ni ukotvené, takže preferovaná cesta se po obnovení adresy obnoví; při trvalém odstranění adresy se u trasy dané sítě, která je na ni ukotvená, vyčistí preferovaná cesta.

### Minimální inkrement a oprava selhání

`MuxDelta` nese pouze skutečně změněné položky: přidání či odebrání adresy, přidání či odebrání trasy, nový minimální MTU nebo označení „poslední síť deklarující MTU odešla".

`ClaimTable::sync_ctl` přehraje inkrement na synchronním popisovači zařízení; třetí parametr je MTU při otevření zařízení – používá se k obnovení, když odejde poslední síť deklarující MTU.

- Před přehráním se ověří, že inkrement stále odpovídá aktuální tabulce, včetně sdíleného MTU. Pokud mezitím nová deklarace vygenerovala jiný inkrement, starý vrátí `Superseded` a neposune zařízení zpět do starého stavu.
- Adresy a trasy se zavedou nejdřív, MTU se pošle jako poslední; pokud zařízení některé MTU zamítne, nespálí tím i adresy a trasy ve stejném inkrementu.
- Smazání předchází přidání, takže adresa nezahlí na okamžik dvakrát; položky, které zařízení již zná, se přeskočí, proto je přehrání stejného inkumentu idempotentní.
- Smazání adresy vyčistí preferovanou cestu ukotvených tras, proto se snímek tras čte až po fázi adres, následující přidání pak může daný záznam přepsat.

Selhání libovolného kroku označí tabulku jako potřebnou opravy. Další změna deklarace znovu nahlásí všechny aktuální položky a doplní nedokončené smazání z selhajícího inkumentu; jinak by adresy nebo trasy odpojené sítě trvale zůstaly v zařízení.

`ClaimTable::submit` odevzdává prostřednictvím asynchronního `CtlSink` a opotřebuje stejný mechanismus ověření aktuálnosti i evidence selhání. `MuxDelta::submit` je holý vstupní bod pro odevzdání bez tabulky: nedokáže porovnat snímek zařízení ani ověřit, zda je inkrement stále aktuální, používá se pouze tam, kde `ClaimTable` není dostupná.

### Rozdělování bez zámků

`MuxRouter` vytváří hashtabulky podle délky prefixu a dotazuje se od nejdelšího prefixu k nejkratšímu; pokud se zdrojová adresa toku nepřípovídá cílovému prefixu, musí patřit do odpovídající sítě.

Příjmová i odesílací cesta nezamykají, nedotýkají se atomických proměnných, nedělají alokaci na haldě per balík a neprocházejí mezičlánkovou dočasnou šarží:

- `dispatch_rx` podle cílové adresy zvolí síť, ověří náležitost zdrojové adresy, zapíše `PktMeta::net_id` a pak předá zpětnému volání v původním pořadí.
- `collect_tx` ověřuje pouze, že cílová adresa patří odesílací síti. Virtuální síť je kód ve stejném procesu držící popisovač zařízení; podvod se zdrojovou adresou není hranice, kterou by tato vrstva mohla chránit; kontrola pouze cíle zároveň umožňuje síti legitimně používat link-local zdrojové adresy.

`FlowCache` jako klíč používá adresní pár z `itun_pkt::FlowKey`, volí skupinu přes `addr_hash`, používá 4-bankou asociativní strukturu s pevným stropem `FLOW_CACHE_LIMIT` (4096 položek); položka vyprší po `FLOW_TTL_SEC` (180 s) bez použití. Typ definuje `itun_pkt`, `itun_mux` stejný typ již neexportuje. Vyčištění celé tabulky probíhá přes generaci v konstantním čase, bez dotyku haldy.

Teplé obnovení, při kterém se seznam prefixů nemění (např. pouze úprava MTU), cache toků zachovává; jakákoliv změna prefixu cache vyčistí, protože síť v cache již nemusí vlastnit cílovou adresu, na kterou je ukotvená.

### Fasáda

`Mux` drží zároveň `ClaimTable` i `MuxRouter`. Jedna změna deklarace současně aktualizuje řídící tabulku, routovací prefixy i inkrement, čímž se zamezí tomu, že by se aktualizovala jen tabulka a na trasy se zapomnělo, a provoz by dál tekl do odpojené sítě.

Oba objekty zůstávají použitelné i samostatně: když je potřeba řídit řídící a datovou rovinu z různých jader, stačí přímo kombinovat `ClaimTable` a `MuxRouter`.

## Použití

Následující tok odpovídá `examples/claim_router.rs`: deklarují se dva nepřekrývající se prefixy, ověří se, že konflikt deklarací byl zamítnut, a poté se balíky podle cílového prefixu předají příslušné síti.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Sestaví balík IPv6/UDP; rozdělování čte jen adresy, neprovádí kontrolu transportní vrstvy.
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
    "net_a +{} adres +{} tras; net_b +{} adres +{} tras; aktivní MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Jedna adresa nebo trasa může patřit pouze jedné síti, překrývající se deklarace se zamítne ještě před aplikací.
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
    println!("Trasa do {net:?}, payload {} B", pkt.payload().len());
  });
  Ok(())
}
```

Při aplikování inkumentu do zařízení se používá synchronní popisovač:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Třetí parametr je MTU při otevření zařízení; při odchodu poslední deklarace MTU se jím obnovuje původní hodnota.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Rozhraní

### `ClaimTable::upsert`

Nahradí kompletní deklaraci sítě a vrátí minimální inkrement. Při selhání validace se tabulka ani zařízení nezmění.

### `ClaimTable::add_addr` / `del_addr`

Přidá nebo odeberá jednu adresu v rámci existující deklarace a vrátí inkrement. Pokud adresa již v deklaraci je nebo neexistuje, vrátí prázdný inkrement bez systémového volání.

### `ClaimTable::add_route` / `del_route`

Přidá nebo odeberá jednu trasu v rámci existující deklarace a vrátí inkrement. Trasa se nejprve normalizuje podle adresy sítě a teprve pak se účastní srovnání.

### `ClaimTable::remove`

Odpojí síť a vrátí všechny adresy i trasy, které tím uvolní.

### `ClaimTable::claim` / `effective_mtu`

Vráti aktuální deklaraci zadané sítě i minimální MTU ze všech připojených sítí.

### `ClaimTable::sync_ctl`

Přehraje inkrement do `TunCtl`. Nejdřív zkontroluje aktuálnost; při selhání zaznamená stav vyžadující opravu; MTU se pošle jako poslední.

### `ClaimTable::submit`

Asynchronně odevzdá inkrement přes `CtlSink`; validace a evidence selhání odpovídají `sync_ctl`.

### `MuxDelta::is_empty`

Zjistí, zda inkrement neobsahuje žádné operace se zařízením.

### `MuxDelta::submit`

Přímé odevzdání inkumentu bez `ClaimTable`: nejdřív smazání, pak přidání, nakonec MTU. Aktuálnost se nedá ověřit; opakované odevzdání konverguje pouze v důsledku idempotence operací se zařízením.

### `MuxRouter::upsert`

Nainstaluje nebo nahradí cílové prefixy dané sítě. Seznam prefixů se normalizuje a teprve pak porovná; teprve při změně seznamu se buckety znovu postavi a cache toků vyčistí.

### `MuxRouter::remove`

Odpojí síť a vyčistí ukotvené toky.

### `MuxRouter::dispatch_rx`

Podle nejdelšího prefixu cílové adresy vybere síť, ověří náležitost zdrojové adresy, zapíše `net_id` a předá zpětnému volání. Balíky bez shody nebo se zdrojem napatřícím do dané sítě se zahodí.

### `MuxRouter::collect_tx`

Balíky, jejichž cílová adresa patří do `net`, se sloučí do výstupní šarže síťové karty a zapíše se `net_id`; ostatní balíky se zahodí.

### `MuxRouter::flow_len`

Vráti aktuální počet ukotvených toků, slouží k monitorování fluktuace cache.

### `FlowCache::get` / `insert`

Veřejné rozhraní pro dotaz a zápis do cache; typ klíče pochází z `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Klíč obsahující jen adresní pár; zbylé pole jsou interní implementace `itun_pkt`.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` neobnovuje časové razítko; `insert` při plné skupině přepíše vypršenou položku nebo nejstarší.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` současně aktualizuje tabulku deklarací i routovací prefixy; při zamítnutí se ani jedna polovina nezmění.

## Závislosti

- [itun_trait](https://crates.io/crates/itun_trait): adresy, trasy, `TunCtl`, `CtlSink` a `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): parsování IPv6, balíkové šarže a klíč cache toků `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hashe tabulky prefixů a cache toků.
- [coarsetime](https://crates.io/crates/coarsetime): hrubé hodinové rozlišení pro cache toků.

## Detail hodnocení výkonu

${ ./bench/detail.md }
