# itun_mock

Simulátor bidirekčnej virtuálnej sieťovej karty bez zvýšených oprávnení.

V pamäti spája dve virtuálne kanály. Na prebehnutie celého toku – prijímanie paketov, filtrovanie, distribúcia, spätný tlak a riadená rovina – sa nepotrebujú oprávnenia administrátora, ovladač jadra ani skutočné zariadenie.

Vhodný na jednotkové testy, príklady a referenčné sady; dá sa spúšťať aj v Miri.

## Hlavné vlastnosti

### Párované konečné body

`MockTunPair::new` vytvorí obe strany podľa `TunCfg`. Každá strana má nezávislú riadenú rovinu a `queue_cnt` front; pri prázdnom mení sa strany pomenujú `mock0` a `mock1`, pri zadanom mení zdieľajú obe strany rovnaké meno, pretože opisujú ten istý virtuálny kanál.

Fronty sú postavené na `Rc<RefCell<..>>`, celý objekt je `!Send` – v súlade s jednolinečkovým prostredím, ktoré nahrádza; musí zostať na vlákne, kde bol vytvorený.

### Dátová rovina

Pakety odoslané na jednu stranu najprv prejdú lokálnym filtrovaním šumu a MTU danej strany, potom sa podľa hashu IPv6 päťtupla doručia do jednej zo front na protilehelej strane, čím sa napodobňuje RSS správanie skutočných sieťových kariet s viacerými frontami.

Bloky bazéna sa medzi protistranami odovzdávajú priamo; pri cikle sa presúva len jeden ukazovateľ, bez kopírovania bytov záťaže; keď sa uvoľní posledný držiteľ bloku, vráti sa do pôvodného bazéna.

Každá fronta môže uložiť najviac `QUEUE_CAP` (64) paketov:

- `send_batch` prijme len predponu, ktorá sa zmestí a je už poriadkovo smerovaná; ak sa ani prvý paket nezmestí, vráti 0 a zvyšok zostane v dávke.
- `recv_batch` zavesí na prázdnej fronte, kým protistrana nenapíše a nevyvolá prebudenie; slúži na overenie spätného tlaku a bezpečnosti zrušenia.

Na oboch stranách – odosielaní aj prijímaní – prebieha filtrovanie šumu a prekračovania MTU; skutočné backendy filtrujú len na strane prijímania, simulácia je prísnejšia.

Pri prijímaní sa priamo využije `PktMeta` odosielača, vrátane `net_id` a popisu GSO; simulácia nerekonštruuje popis ako skutočné zariadenie. Testy, ktoré závisia od metadátov naprieč zariadeniami, platia len pre simuláciu.

Počet frontov na každej strane je presne `queue_cnt`, preto prípad viacfrontovej distribúcie reprezentuje len Linux; skutočné backendy pre macOS a Windows otvoria len jednu frontu.

### Riadená rovina

`MockTunCtl` udržiava v pamäti MTU, virtuálnu IPv6 adresu a tabuľku trás; umožňuje v reálnom čase otestovať dynamické riadené efekty. Semantika je v súlade so skutočnými backendmi:

- Jedna adresa – jedna predpona, jeden cieľový predpona – jedna trasa; zmazanie platí podľa identity.
- Viazaný lokálne, multicast, slučka a nespecifikovaná adresa vráťajú `NotSupported`.
- Zmazanie adresy vymaže preferovaný zdroj pripevnených trás.
- `add_route` nahradí riadok len keď sa metrika líši, v súlade s Linuxom a Windows; macOS ponechá starý riadok, zmena metriky vyžaduje jedno zmazanie a jedno pridanie cez `sync_route_li`.
- `del_route` máza podľa cieľovej predpóny, v súlade s macOS a Windows; Linux máza podľa cieľa a metriky a odstráni len riadok zo snapshotu.
- Zmena predpóny neodstráni preferovaný zdroj, v súlade s macOS a Windows; Linux ho odstráni.
- `norm_route` podľa Linuxu prehodí metriku `0` na `1024`.

Simulácia používa Linuxovo zoskupovanie metriky, takže rovnaké deklarácie sa na troch backendoch porovnávajú konzistentne; `del_addr` vymaže preferovaný zdroj pripevnených trás, v súlade s Linuxom a macOS. Ak je potrebná prísna Linuxová semantika mazania trás, použite simuláciu zariadenia v mux testoch.

Pri otváraní sa overí 10-bajtová hlavičková rezervácia `vnet_hdr` a horná hranica počtu frontov 256, v súlade s Linuxom. `set_mtu` odmieta hodnoty nižšie ako IPv6 minimum alebo vyššie ako MTU pri otvorení: okno prijímania sa pri otvorení určuje a, podobne ako skutočné zariadenie, rozšíriť ho možie len opätovným otvorením.

## Použitie

Nasledujúci tok zodpovedá `examples/pair_echo.rs`: pridať adresu na jednej strane, odoslať IPv6/UDP paket z druhej, potom prijať na protistrane a prečítať riadenú rovinu.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Vytvorí IPv6/UDP paket; simulácia zariadenia filtruje a distribuuje len podľa IPv6 hlavičky.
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

    // Protistrana doručuje podľa hashu IPv6 päťtupla; pri jednej fronte sa nutne dopadne do tejto fronty.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Odoslaných {sent} paketov, prijatých {got} paketov, prvá záťaž {} bajtov",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adresa={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Rozhranie

### `MockTunPair::new`

Vytvorí obe strany podľa konfigurácie. Ak je konfigurácia neplatná, geometria prijímania sa nezmestí do bloku bazéna, hlavičková rezervácia `vnet_hdr` je menej ako 10 bajtov, alebo počet frontov je 0 alebo presahuje 256, vráti sa chyba bez zostavenia polovične vytvoreného objektu.

### `MockSide`

Dve verejné polia na jednej strane: `ctl` je riadená rovina, `queue_li` sú fronty zoradené podľa `queue_idx`.

### `MockTunQueue::rx_len`

Vráti aktuálny počet paketov čakajúcich v tejto fronte. Test môže pred zavesením `recv_batch` overiť, že fronta nie je prázdna.

### `QUEUE_CAP`

Kapacita jednej prijímačnej fronty, fixne 64.

### `MockTunCtl`

Implementuje `TunCtl`, poskytuje `name`, `if_idx`, `mtu`, `set_mtu`, pridanie a mazanie adries a trás vrátane prečítania späť, ako aj `norm_route`. Prídanie a mazanie sú idempotentné; `sync_addr_li` a `sync_route_li` konvergujú bez špeciálnych prípadov.

## Závislosti

- [itun_trait](https://crates.io/crates/itun_trait): zmluva o zariadeniach, frontách, riadenej rovine a virtuálnej sieti.
- [itun_pkt](https://crates.io/crates/itun_pkt): bloky bazéna, analýza IPv6 a filtrovanie šumu.
- [hio](https://atomgit.com/net3/hio): jednolinečkové prebudenie prostredníctvom funkcie `sync`.
