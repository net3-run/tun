# itun_mux

Omogućuje više neovisnih virtualnih mreža da dijele isti TUN uređaj.

Kontrolna ravnina prvo dokazuje da se adresni i rutni prefiksi pojedinih mreža međusobno ne preklapaju, zatim svaku promjenu sažima u minimalnu inkrementalnu razliku; podatkovna ravnina usmjerava prema najdužem prefiksu odredišne adrese, a ograničenim protokovim kešom fiksira provjerene pravce protoka na odgovarajuću mrežu.

Primjereno za izvođenje više overlay mreža na istom domaćinu, uz želju da sav promet dijeli jednu virtualnu mrežnu karticu i jedan skup jezgri vezanih za slanje i primanje.

## Procjena učinka

${ ./bench.md }

## Ključne mogućnosti

### Isključive izjave

`MuxClaim` opisuje lokalne adrese, rute i MTU koje mreža treba zauzeti. Oba popisa obrađuju se kao skupovi: sortiraju se, uklanjaju duplikati, pa se uspoređuju; redoslijed koji pozivač navede ne utječe na inkrementalnu razliku.

Unutar iste izjave za istu adresu zadržava se samo najširi prefiks, a za isti odredišni prefiks samo najniža metrika; to je u skladu s stavkama koje jezgra konačno zadrži.

`ClaimTable::upsert` prvo izvrši sve provjere, zatim u jednom potezu pošalje:

- Adresa mora biti izjašljiva; link-local, multicast, loopback i nespecificirane adrese vraćaju `NotSupported`.
- Poželjni izvor rute mora pripadati adresama ove mreže, inače se vraća `Conflict`. Jezgra odvaja poželjni izvor rute kad adresa nestane; uklanjanje te adrese od strane druge mreže čini ovu izjavu trajno pred uređajem, i nijedna naknadna inkrementalna razlika je ne može ispraviti.
- Nova izjava smije se preklapati s adresama ni rutnim prefiksima ostalih mreža, inače se vraća `Conflict`; odbijena izjava ne ostaje djelomično primijenjena.

Zamjena prefiksa adrese ponovno upisuje i rute koje su je fiksirale, čime se poželjni izvor oporavlja nakon ponovne instalacije adrese; kad se adresa trajno ukloni, rute te mreže koje su je fiksirale očiste se od poželjnog izvora.

### Minimalna inkrementalna razlika i oporavak od pogreške

`MuxDelta` nosi samo stvarno promijenjene stavke: dodavanje/uklanjanje adresa, dodavanje/uklanjanje ruta, novi minimalni MTU ili oznaku „mreža s posljednjom izjavom o MTU napustila je skup".

`ClaimTable::sync_ctl` reprodukuje inkrementalnu razliku na sinkronom uređaju; treći parametar je MTU pri otvaranju uređaja: koristi se za obnavljanje kada mreža s posljednjom izjavom o MTU napusti skup.

- Prije reprodukcije provjerava se da inkrementalna razlika i dalje odgovara trenutnoj tablici, uključujući zajednički MTU. Ako je u međuvremenu nova izjava generirala drugu razliku, stara razlika vraća `Superseded` i neće vratiti uređaj u staro stanje.
- Adrese i rute prvo se primijene, MTU se šalje posljednji; ako uređaj odbije određeni MTU, adrese i rute iste inkrementalne razlike neće biti blokirane.
- Uklanjanje prethodi dodavanju, adresa se ne pojavi dvaput; stavke koje uređaj već ima preskaču se, pa je ponovna reprodukcija iste inkrementalne razlike idempotentna.
- Uklanjanje adrese čisti poželjni izvor fiksnih ruta, pa se snimka ruta čita nakon faze adresa, što omogućuje da naknadno dodavanje ponovno upiše tu stavku.

Neuspjeh bilo kojeg koraka označi tablicu kao predmet popravka. Sljedeća promjena izjave ponovno prijavi sve trenutne stavke i dovrši nedovršena uklanjanja iz neuspjele inkrementalne razlike; inače adrese ili rute uklonjene mreže trajno ostaju na uređaju.

`ClaimTable::submit` šalje putem asinkronog `CtlSink`, koristeći isti sustav provjere svježine i evidencije neuspjeha. `MuxDelta::submit` je gol ulaz za slanje bez tablice: ne može usporediti snimku uređaja niti provjeriti je li inkrementalna razlika i dalje aktualna; primjenjiv je samo gdje `ClaimTable` nije dostupan.

### Usmjeravanje bez zaključavanja

`MuxRouter` gradi hash košare po duljini prefiksa i upituje od najdužeg prema najkraćem; izvor istog toka, ako nije unutar odredišnog prefiksa, mora pripadati pronađenoj mreži.

Putanje slanja i primanja ne uzimaju zaključave, ne diraju atomske varijable, ne dodjeljuju po paketu na stogu, niti prolaze kroz međuske zapreme:

- `dispatch_rx` bira mrežu prema odredišnoj adresi, provjerava pripadnost izvorne adrese, upisuje `PktMeta::net_id`, zatim predaje pozivnom natrag u izvornom redoslijedu.
- `collect_tx` provjerava samo da odredišna adresa pripada mreži koja šalje. Virtualna mreža je kod istog procesa koji drži ručku uređaja; krivotvorenje izvorne adrese nije granica koju ovaj sloj može čuvati. Provjera samo odredišta dopušta mreži da zakonito koristi link-local izvorne adrese.

`FlowCache` koristi par adresa iz `itun_pkt::FlowKey` kao ključ, `addr_hash` za odabir grupe, primjenjuje 4-putnu set-asocirajuću shemu s fiksnim gornjom granicom `FLOW_CACHE_LIMIT` (4096 stavki); stavke istječu nakon `FLOW_TTL_SEC` (180 sekundi) neaktivnosti. Tip definira `itun_pkt`, a `itun_mux` više ne izvozi tip istog imena. Praznjenje cijele tablice preko generacijskog broja završi u konstantnom vremenu, bez dodira stoga.

Vruće ažuriranje bez promjene popisa prefiksa (npr. samo prilagoda MTU-a) zadržava protokovim keš; bilo koja promjena prefiksa prazni keš, jer mreže u kešu možda više ne posjeduju odredišnu adresu koja ih fiksira.

### Fasada

`Mux` istovremeno drži `ClaimTable` i `MuxRouter`. Jedna promjena izjave istovremeno ažurira kontrolnu tablicu, rutne prefikse i inkrementalnu razliku, izbjegavajući da se ažurira samo tablica a preskoči se usmjeravanje, čime bi promet i dalje išao na uklonjenu mrežu.

Dva objekta i dalje ostaju neovisno upotrijebiva: kad treba pokretati kontrolnu i podatkovnu ravninu s različitih jezgri, jednostavno se kombiniraju `ClaimTable` i `MuxRouter`.

## Uporaba

Sljedeći tijek je u skladu s `examples/claim_router.rs`: izjavi se dva nepreklopljena prefiksa, provjeri se da se sukobljavajuća izjava odbija, zatim se paketi usmjeravaju prema odredišnom prefiksu na odgovarajuću mrežu.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Konstruira IPv6/UDP paket; usmjeravanje čita samo adrese, ne provjerava transportne kontrolne zbrojeve.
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
    "net_a +{} adrese +{} rute; net_b +{} adrese +{} rute; važeći MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Jedna adresa ili ruta može pripadati samo jednoj mreži; preklapajuće izjave odbijaju se prije primjene.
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
    println!("Usmjereno na {net:?}, opterećenje {} bajtova", pkt.payload().len());
  });
  Ok(())
}
```

Kad se inkrementalna razlika primjenjuje na uređaju, koristi se sinkroni handle:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Treći parametar je MTU pri otvaranju uređaja; koristi se za obnavljanje kad mreža s posljednjom MTU izjavom napusti skup.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Sučelje

### `ClaimTable::upsert`

Zamijeni punu izjavu mreže i vrati minimalnu inkrementalnu razliku. Kod neuspjela provjere niti tablica niti uređaj se mijenjaju.

### `ClaimTable::add_addr` / `del_addr`

Dodaj ili ukloni adresu iz postojeće izjave i vrati inkrementalnu razliku. Ako adresa već postoji u izjavi ili više ne postoji, vraća se prazna razlika, bez poziva sustava.

### `ClaimTable::add_route` / `del_route`

Dodaj ili ukloni rutu iz postojeće izjave i vrati inkrementalnu razliku. Ruta se prvo normalizira prema adresama mreže, tek onda sudjeluje u usporedbi.

### `ClaimTable::remove`

Ukloni mrežu i vrati sve adrese i rute koje oslobađa.

### `ClaimTable::claim` / `effective_mtu`

Pročitaj trenutnu izjavu određene mreže te minimalni MTU izjava svih priključenih mreža.

### `ClaimTable::sync_ctl`

Reproduciraj inkrementalnu razliku na `TunCtl`. Prvo se provjeri svježina, kod neuspjega zabilježi se stanje predmet popravka; MTU se šalje posljednji.

### `ClaimTable::submit`

Asinkrono pošalji inkrementalnu razliku putem `CtlSink`; provjere i evidencija neuspjeha iste kao u `sync_ctl`.

### `MuxDelta::is_empty`

Procijeni sadrži li inkrementalna razlika bilo koje operacije na uređaju.

### `MuxDelta::submit`

Bez `ClaimTable` direktno pošalji inkrementalnu razliku: prvo uklanjanje, zatim dodavanje, na kraju MTU. Svježina se ne može provjeriti; ponovno slanje oslanja se isključivo na idempotentnost operacija na uređaju za konvergenciju.

### `MuxRouter::upsert`

Instalira ili zamjenjuje odredišne prefikse koje posjeduje mreža. Popis prefiksa normalizira se pa usporedi; samo promjena popisa ponovno gradi košare i prazni protokovim keš.

### `MuxRouter::remove`

Ukloni mrežu i očisti fiksirane tokove.

### `MuxRouter::dispatch_rx`

Usmjeravanje prema najdužem odredišnom prefiksu, provjera pripadnosti izvorne adrese, upisivanje `net_id`, zatim predaja pozivu. Paketi koji ne odgovaraju ili čija izvorna adresa ne pripada toj mreži odbačeni su.

### `MuxRouter::collect_tx`

Pakete čija je odredišna adresa u `net` spoji u izlaznu zapremu kartice, upiše `net_id`; ostali paketi odbačeni su.

### `MuxRouter::flow_len`

Vrati broj trenutno fiksiranih tokova, služi za promatranje treperenja keša.

### `FlowCache::get` / `insert`

Javno sučelje za upit i upis keša, tip ključa iz `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Ključ sadrži samo par adresa; ostala polja su unutarnja implementacija itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` ne osvježava vremensku oznaku; `insert` kod pune grupe prepisuje isteklu ili najstariju stavku.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` istovremeno ažurira tablicu izjava i rutne prefikse; kod odbijanja niti jedna polovica se ne mijenja.

## Ovisnosti

- [itun_trait](https://crates.io/crates/itun_trait): adrese, rute, `TunCtl`, `CtlSink` i `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6 razrada, paketne zapreme i protokovski ključ keša `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash tablice prefiksa i protokovog keša.
- [coarsetime](https://crates.io/crates/coarsetime): sat grubog rješavanja za protokovim kešom.

## Detalji procjene učinka

${ ./bench/detail.md }
