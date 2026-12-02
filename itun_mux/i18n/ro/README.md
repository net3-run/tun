# itun_mux

Permite mai multor rețele virtuale independente să reutilizeze același dispozitiv TUN.

Planul de control demonstrează mai întâi că prefixele de adresă și de rutare ale fiecărei rețele nu se suprapun, apoi comprimă fiecare modificare într-un delta minimal; planul de date dirijează traficul pe baza celului mai lung prefix de adresă de destinație și fixează fluxurile validate în rețeaua corespunzătoare printr-o memorie tampon de flux cu limită.

Se aplică în scenarii în care mai multe rețele overlay rulează pe aceeași gazdă, iar tot traficul trebuie să partajeze o singură interfață de rețea virtuală și un ciclu de trimitere/recepție ancorat pe nucleu.

## Evaluarea performanței

${ ./bench.md }

## Capacități de bază

### Declarații exclusive

`MuxClaim` descrie adresele locale, rutele și MTU-urile pe care o rețură le ocupă. Ambele liste sunt tratate ca mulțimi: se sortează, se elimină duplicatele, apoi se compară; ordinea furnizată de apelant nu influențează delta.

În cadrul aceleiași declarații, pentru o adresă dată se păstrează doar prefixul cel mai larg, iar pentru un prefix de destinație, doar metrica cea mai mică; rezultatul este în concordanță cu elementele pe care nucleul le păstrează în final.

`ClaimTable::upsert` realizează mai întâi toate verificările, apoi trimite într-un bloc:

- Adresele trebuie să fie declarabile; adresele link-local, multicast, loopback și nespecificate returnează `NotSupported`.
- Sursa preferată a rutei trebuie să aparțină adresei acestei rețele, altfel se returnează `Conflict`. Nucleul desface sursa preferată a rutei când adresa dispare; dacă o altă rețură elimină acea adresă, declarația rămâne permanent în avans față de dispozitiv, iar niciun delta ulterioar nu o poate remedia.
- Declarația nouă nu trebuie să se suprapună cu adresele și prefixele de rutare ale celorlalte rețele, altfel se returnează `Conflict`; declarația respinsă nu se aplică parțial.

Schimbarea prefixului unei adrese reșcrie concomitent rutele ancorate la ea, restabilind sursa preferată după reactivarea adresei; când adresa este eliminată permanent, rutele rețelei ancorate la ea își șterg sursa preferată.

### Delta minim și remedierea eșecurilor

`MuxDelta` conține doar elementele care s-au modificat efectiv: adăugări/eliminări de adrese, adăugări/eliminări de rute, noul MTU minim sau marcajul „ultima rețură care declara MTU a părăsit".

`ClaimTable::sync_ctl` redă delta pe mașina de control sincronă a dispozitivului; al treilea parametru este MTU-ul la deschiderea dispozitivului, folosit pentru restaurare când ultima rețură care declara MTU părăsește.

- Înainte de redare, se verifică că delta corespunde încă tabelului curent, inclusiv MTU partajat. Dacă în acest interim o declarație nouă a generat deja un delta, delta veche returnează `Superseded` și nu împinge dispozitivul înapoi la starea anterioară.
- Adresele și rutele se aplică mai întâi, MTU-ul se trimite la final; dacă dispozitivul respinge un anumit MTU, adresele și rutele din același delta nu sunt blocate.
- Eliminarea precedă adăugarea, adresa nu apare în mod tranzitoriu de două ori; elementele deja prezente la dispozitiv sunt sărite, deci reexecutarea aceluiași delta este idempotentă.
- Eliminarea unei adrese șterge sursa preferată a rutelor ancorate, de aceea snapshot-ul rutelor se citește după faza de adrese, pentru ca adăugările ulterioare să poată rescrie respectivul rând.

Orice pașă eșuată marchează tabelul ca necesitând remediere. Următoarea modificare a declarației retrimite toate elementele actuale și completează eliminările neterminate din delta eșuată; în caz contrar, adresele sau rutele unei rețele detașate vor rămâne permanent pe dispozitiv.

`ClaimTable::submit` trimite asincron prin `CtlSink`, reutilizând aceeași suită de verificare a prospețimii și contabilizare a eșecurilor. `MuxDelta::submit` este o intrare de trimitere brută, utilizabilă fără tabel: nu poate compara snapshot-ul dispozitivului sau verifica dacă delta este încă curentă; este potrivită doar acolo unde `ClaimTable` nu este disponibil.

### Dirijare fără lock

`MuxRouter` construiește baloți de hash după lungimea prefixului, interogând de la prefixul cel mai lung spre cel mai scurt; dacă adresa sursă a unui flux nu se află în prefixul de destinație, ea trebuie de asemenea să aparțină rețelei identificate.

Niciunul dintre traseele de trimitere/recepție nu ia lock-uri, nu atinge variabile atomice, nu face alocări pe heap per pachet și nu trece prin loturi intermediare de așteptare:

- `dispatch_rx` selectează rețeaua după adresa de destinație, verifică apartenența adresei sursă, scrie în `PktMeta::net_id` și transmite apoi în ordinea originală către callback.
- `collect_tx` verifică doar că adresa de destinație aparține rețelei de trimitere. Rețelele virtuale sunt cod din același proces care deține mașina de control a dispozitivului; falsificarea adresei sursă nu este o graniță pe care acest strat o poate apăra; verificarea doar a destinației permite de asemenea rețelelor să folosească legal adrese sursă link-local.

`FlowCache` folosește perechea de adrese din `itun_pkt::FlowKey` ca cheie, selectează grupa prin `addr_hash`, are o asociativitate de 4 căi și o limită fixă `FLOW_CACHE_LIMIT` (4096 de intrări); intrările expiră la `FLOW_TTL_SEC` (180 de secunde) de la ultima utilizare. Tipul este definit de `itun_pkt`; `itun_mux` nu mai exportă un tip cu același nume. Golirea completă a tabelului se realizează printr-un număr de generație în timp constant, fără a aloca pe heap.

Actualizarea pe cald cu lista de prefixe neschimbată (de exemplu, doar ajustarea MTU) păstrează cache-ul de flux; orice modificare a prefixelor golește cache-ul, deoarece o rețură din cache ar putea să nu mai dețină adresa de destinație care o ancora.

### Fațadă

`Mux` deține simultan `ClaimTable` și `MuxRouter`. O modificare a declarației actualizează concomitent tabelul de control, prefixele de rutare și delta, evitând ca doar tabelul să fie actualizat în vreme ce rutele sunt uitate, ceea ce ar face ca traficul să continue să fie dirijat către o rețură deja detașată.

Cele două obiecte rămân utilizabile independent: când planul de control și planul de date trebuie operate de nuclee diferite, se combină direct `ClaimTable` și `MuxRouter`.

## Utilizare

Fluxul de mai jos corespunde cu `examples/claim_router.rs`: se declară două prefixe fără suprapunere, se verifică că o declarație în conflict este respinsă, apoi pachetele sunt livrate către rețeaua corespunzătoare în funcție de prefixul de destinație.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Construiește un pachet IPv6/UDP; dirijarea citește doar adresele, nu verifică suma de control a stratului de transport.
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
    "net_a +{} adrese +{} rute; net_b +{} adrese +{} rute; MTU activ={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // O adresă sau o rută poate aparține unei singure rețele; declarațiile suprapuse sunt respinse înainte de aplicare.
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
    println!("Rutare către {net:?}, sarcină {} octeți", pkt.payload().len());
  });
  Ok(())
}
```

Pentru aplicarea delta pe dispozitiv, se folosește mașina de control sincronă:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Al treilea parametru este MTU-ul la deschiderea dispozitivului; se folosește pentru restaurare când ultima declarație MTU părăsește.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interfață

### `ClaimTable::upsert`

Înlocuiește declarația completă a unei rețele și returnează delta minim. În caz de eșec al verificărilor, nici tabelul, nici dispozitivul nu se modifică.

### `ClaimTable::add_addr` / `del_addr`

Adaugă sau elimină o adresă în/de o declarație existentă și returnează delta. Dacă adresa este deja în declarație sau nu mai există, se returnează un delta gol, fără apel de sistem.

### `ClaimTable::add_route` / `del_route`

Adaugă sau elimină o rută în/de o declarație existentă și returnează delta. Ruta este mai întâi normalizată conform adreselor rețelei, apoi participă la comparare.

### `ClaimTable::remove`

Detașează o rețură și returnează toate adresele și rutele eliberate de ea.

### `ClaimTable::claim` / `effective_mtu`

Citește declarația curentă a unei rețele și cel mai mic MTU dintre toate rețelele atașate.

### `ClaimTable::sync_ctl`

Redă delta pe `TunCtl`. Se verifică mai întâi prospețimea; la eșec se marchează starea de remediere; MTU se trimite la final.

### `ClaimTable::submit`

Trimite delta asincron prin `CtlSink`; verificările și contabilizarea eșecurilor sunt identice cu `sync_ctl`.

### `MuxDelta::is_empty`

Determină dacă delta nu conține nicio operație pe dispozitiv.

### `MuxDelta::submit`

Trimite delta direct, fără `ClaimTable`: mai întâi eliminări, apoi adăugări, la final MTU. Prospețimea nu poate fi verificată; resubmiterea converge doar prin idempotența operațiilor pe dispozitiv.

### `MuxRouter::upsert`

Instalează sau înlocuiește prefixele de destinație deținute de o rețură. Lista de prefixe este comparată după normalizare; doar o modificare a listei reconstruiește baloții și golește cache-ul de flux.

### `MuxRouter::remove`

Detașează rețeaua și golește fluxurile ancorate.

### `MuxRouter::dispatch_rx`

Afișează cel mai lung prefix de destinație, verifică apartenența adresei sursă, scrie în `net_id` și transmite către callback. Pachetele fără potrivire sau cu sursă care nu aparține acelei rețele sunt aruncate.

### `MuxRouter::collect_tx`

Coalează pachetele a căror adresă de destinație aparține lui `net` în lotul de ieșire al cardului de rețea și scrie `net_id`; celelalte pachete sunt aruncate.

### `MuxRouter::flow_len`

Returnează numărul de fluxuri ancorate curent, pentru monitorizarea fluctuației cache-ului.

### `FlowCache::get` / `insert`

Interfața publică de interogare și scriere a cache-ului; tipul cheii provine din `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Cheie care conține doar perechea de adrese; restul câmpurilor fac parte din implementarea internă a `itun_pkt`.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` nu actualizează marcajul temporal, `insert` suprascrie intrarea expirată sau cea mai veche când grupa este plină.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` actualizează concomitent tabelul de declarații și prefixele de rutare; dacă este respins, niciuna dintre cele două părți nu se modifică.

## Dependențe

- [itun_trait](https://crates.io/crates/itun_trait): adrese, rute, `TunCtl`, `CtlSink` și `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): analiză IPv6, loturi de pachete și cheia de cache de flux `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash pentru tabelul de prefixe și cache-ul de flux.
- [coarsetime](https://crates.io/crates/coarsetime): ceas cu granularitate mare pentru cache-ul de flux.

## Detalii evaluare performanță

${ ./bench/detail.md }
