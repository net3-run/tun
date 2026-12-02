# itun_mux

Omogućava više nezavisnih virtualnih mreža da dele isti TUN uređaj.

Kontrolna ravan prvo dokazuje da se adrese i prefiksi ruta između mreža međusobno ne preklapaju, a zatim svaku promenu sabija u minimalni prirastaj; podaci se usmeravaju prema najdužem poklopljenom prefiksu adrese odredišta, a ograničeni keš tokova fiksira potvrđene smerove na odgovarajuću mrežu.

Primerno za scenario u kojem se na istom domaćinu pokreće više overlay mreža, a sav saobraćaj deli jednu virtuelnu mrežnu karticu i skup ciklusa prijema i slanja vezanih na jezgra.

## Procena performansi

${ ./bench.md }

## Ključne mogućnosti

### Isključive izjave

`MuxClaim` opisuje lokalne adrese, rute i MTU koje mreža zauzima. Liste na obe strane se obrađuju kao skupovi: sortiraju se i uklanjaju duplikati pre poređenja; redosled koji pozivnik navede ne utiče na prirastaj.

U istoj izjavi za istu adresu zadržava se samo najširi prefiks, a za isto odredište samo najniži metrik; to se poklapa sa stavkama koje kernel konačno zadrži.

`ClaimTable::upsert` prvo izvodi sve provere, a zatim predaje sve odjednom:

- Adresa mora biti deklarabilna; link-lokalne, multicast, loopback i neodređene adrese vraćaju `NotSupported`.
- Preferisani izvor rute mora pripadati adresi ove mreže, u suprotnom vraća se `Conflict`. Kernel raskida vezu sa preferisanim izvorom rute kad adresa nestane; ako druga mreža ukloni tu adresu, ova izjava zauvek odstupi od uređaja, a nijedan kasniji prirastaj to ne može ispraviti.
- Nova izjava se ne sme preklapati sa adresama ni prefiksima ruta ostalih mreža, u suprotnom vraća se `Conflict`; odbijena izjava se ne primenjuje delimično.

Promena prefiksa adrese rešira i rute koje su za nju fiksirane, čime se preferisani izvor vraća nakon ponovne instalacije adrese; kad se adresa trajno ukloni, rute mreže koje su je fiksirale brišu preferisani izvor.

### Minimalni prirastaj i oporavak od neuspeha

`MuxDelta` nosi samo zaista promenjene stavke: dodavanje/uklanjanje adresa, dodavanje/uklanjanje ruta, novi minimalni MTU ili oznaka da "poslednja mreža koja je izjavila MTU napustila sistem".

`ClaimTable::sync_ctl` reprodukuje prirastaj na sinhronom uređajnom ručka; treći parametar je MTU pri otvaranju uređaja: koristi se za obnovu kad poslednja mreža koja je izjavila MTU napusti sistem.

- Pre reprodukcije proverava se da li prirastaj još uvek odgovara trenutnoj tabeli, uključujući dešareni MTU. Ako je međutim nova izjava generisala prirastaj, stari prirastaj vraća `Superseded` i ne vraća uređaj u staro stanje.
- Adrese i rute se primenjuju prvo, MTU se šalje poslednji; ako uređaj odbije neki MTU, to ne blokira adrese i rute istog prirastaja.
- Brisanje ide pre dodavanja, adresa ne privremeno pojavljuje dva puta; stavke koje uređaj već ima preskaču se, pa je reprodukcija istog prirastaja idempotentna.
- Brisanje adrese briše preferisani izvor fiksiranih ruta, pa se snimak ruta čita nakon faze adresa, što omogućava da kasniji dodaci prerađuju tu stavku.

Neuspeh bilo kog koraka označi tabelu kao zahtevnu ispravku. Sledeća promena izjave ponovo prijava sve trenutne stavke i nadoknađuje neisporučena brisanja iz neuspešnog prirastaja; u suprotnom adrese ili rute uklonjene mreže trajno ostaju na uređaju.

`ClaimTable::submit` predaje preko asinhronog `CtlSink`, koristeći isti mehanizam proverama svežine i evidencijom neuspeha. `MuxDelta::submit` je sirova tačka predaje kada tabela nije dostupna: ne može porediti snimak uređaja ni proveriti da li je prirastaj još aktuelan, pa se koristi samo tamo gde `ClaimTable` nije na raspolaganju.

### Usmeravanje bez blokade

`MuxRouter` gradi haš kuke po dužini prefiksa i pretražuje od najdužeg ka najkraćem; ako adresa izvora istog toka nije unutar prefiksa odredišta, mora pripadati mreži koja je poklopljena.

Niti prijem niti slanje uzimaju lockove, ne diraju atomarne varijable, ne rade po-paketnu alokaciju iz heapa ni prolaze kroz privremeni međubatch:

- `dispatch_rx` bira mrežu prema adresi odredišta, proverava pripadnost adrese izvora, upisuje `PktMeta::net_id`, a zatim u izvornom redosledu predaje pozivu.
- `collect_tx` proverava samo da adresa odredišta pripada mreži koja šalje. Virtualna mreža je kod u istom procesu koji poseduje uređajni ručka; lažno predstavljanje izvorne adrese nije granica koju ovaj sloj može da brani; provera samo odredišta takođe omogućava mrežama da legalno koriste link-lokalne izvorne adrese.

`FlowCache` koristi par adresa iz `itun_pkt::FlowKey` kao ključ, `addr_hash` bira grupu, koristi 4-putnu asocijativnost sa fiksnim limitom `FLOW_CACHE_LIMIT` (4096 stavki); stavke isteknu nakon `FLOW_TTL_SEC` (180 sekundi) neaktivnosti. Tip definiše `itun_pkt`, a `itun_mux` više ne izvozi tip sa istim imenom. Ispraznjenje cele tabele vrši se generisanim brojem za O(1) vremena, bez dodira do heapa.

Toplota izmena gde se lista prefiksa ne menja (npr. samo podesavanje MTU) zadržava keš tokova; bilo koja promena prefiksa isprazni keš, jer mreže u kešu možda više ne poseduju adrese odredišta za koje su fiksirane.

### Façade

`Mux` istovremeno drži `ClaimTable` i `MuxRouter`. Jedna promena izjave ažurira kontrolnu tabelu, prefiks rute i prirastaj odjednom, izbegavajući situaciju da se ažurira samo tabela a zaboravi ruta, čime bi saobraćaj i dalje išao ka uklonjenoj mreži.

Oba objekta i dalje mogu se koristiti nezavisno: kad je potrebno pokretati kontrolnu i podaci ravnan sa različitih jezgara, jednostavno se kombinuju `ClaimTable` i `MuxRouter`.

## Korišćenje

Sledeći tok poklapa se sa `examples/claim_router.rs`: deklaracija dva nepreklopljena prefiksa, proveravanje da konfliktne izjave budu odbijene, a zatim isporuka paketa odgovarajućoj mreži prema prefiksu odredišta.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Pravljenje IPv6/UDP paketa; usmeravanje čita samo adrese, ne proverava kontrolni zbir transportnog sloja.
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
    "net_a +{} adresa +{} ruta; net_b +{} adresa +{} ruta; važeći MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Jedna adresa ili ruta može pripadati samo jednoj mreži; preklapajuće izjave se odbijaju pre primene.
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
    println!("Usmereno na {net:?}, teret {} B", pkt.payload().len());
  });
  Ok(())
}
```

Kada se prirastaj primenjuje na uređaj, koristi se sinhroni ručka:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Treći parametar je MTU pri otvaranju uređaja; koristi se za obnovu kad poslednja izjava o MTU napusti sistem.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interfejs

### `ClaimTable::upsert`

Zamena kompletne izjave mreže i vraćanje minimalnog prirastaja. U slučaju neuspeha proveravanja, niti tabela niti uređaj se menjaju.

### `ClaimTable::add_addr` / `del_addr`

Dodavanje ili uklanjanje jedne adrese na postojećoj izjavi i vraćanje prirastaja. Ako adresa već postoji u izjavi ili je već uklonjena, vraća se prazan prirastaj bez poziva na sistem.

### `ClaimTable::add_route` / `del_route`

Dodavanje ili uklanjanje jedne rute na postojećoj izjavi i vraćanje prirastaja. Ruta se prvo normalizuje po adresi mreže, a tek onda učestvuje u poređenju.

### `ClaimTable::remove`

Uklanjanje mreže i vraćanje svih adresa i ruta koje oslobađa.

### `ClaimTable::claim` / `effective_mtu`

Čitanje trenutne izjave mreže i minimalnog MTU koji su izjavile sve priključene mreže.

### `ClaimTable::sync_ctl`

Reprodukcija prirastaja na `TunCtl`. Prvo se proverava svežina, pri neuspehu se beleži stanje za ispravku; MTU se šalje poslednji.

### `ClaimTable::submit`

Asinhrona predaja prirastaja preko `CtlSink`, sa proverama i evidencijom neuspeha po istom principu kao `sync_ctl`.

### `MuxDelta::is_empty`

Provera da li prirastaj ne sadrži nijednu operaciju na uređaju.

### `MuxDelta::submit`

Direktna predaja prirastaja bez `ClaimTable`: prvo brisanje, zatim dodavanje, na kraju MTU. Ne može se proveriti svežina; ponovna predaja se oslanja na idempotentnost operacija uređaja da bi konvergirao.

### `MuxRouter::upsert`

Instalacija ili zamena prefiksa odredišta koje mreža poseduje. Lista prefiksa se normalizuje pre poređenja; samo promena liste izaziva izgradnju kuki i pražnjenje keša tokova.

### `MuxRouter::remove`

Uklanjanje mreže i čišćenje fiksiranih tokova.

### `MuxRouter::dispatch_rx`

Najduže prefiksno poklapanje po adresi odredišta, provera pripadnosti izvorne adrese, upis `net_id` i predaja pozivu. Paketi koji ne poklapaju ili čija izvorna adresa ne pripada toj mreži odbacuju se.

### `MuxRouter::collect_tx`

Paketi čija adresa odredišta pripada `net` spajaju se u batch izlaza mrežne kartice, upisuje se `net_id`; ostali paketi odbacuju se.

### `MuxRouter::flow_len`

Vraća broj trenutno fiksiranih tokova, za praćenje fluktuacije keša.

### `FlowCache::get` / `insert`

Javni interfejs za upit i pisanje keša, tip ključa potiče iz `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Ključ sadrži samo par adresa; ostala polja su interna implementacija itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` ne osvežava vremensku oznaku, a `insert` pri punoj grupi prepisuje isteklu ili najstariju stavku.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` istovremeno ažurira tabelu izjava i prefiks rute; pri odbijanju ni jedna ni druga ne menjaju se.

## Zavisnosti

- [itun_trait](https://crates.io/crates/itun_trait): adrese, rute, `TunCtl`, `CtlSink` i `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6 parsiranje, batch paketa i ključ keša tokova `FlowKey`.
- [ihash](https://crates.io/crates/ihash): haš tabela prefiksa i keša tokova.
- [coarsetime](https://crates.io/crates/coarsetime): klok sa grubom granularnošću za keš tokova.

## Detalji procene performansi

${ ./bench/detail.md }
