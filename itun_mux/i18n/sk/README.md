# itun_mux

Umožňuje viacero nezávislých virtuálnych sietí zdieľať rovnaké zariadenie TUN.

Ovládacia rovina najprv preukáže, že adresy a predpony trás jednotlivých sietí sa navzájom nekrížia, a potom stlačí každú zmenu na minimálny prírastok; dátová rovina smeruje podľa najdlhšej predpony cieľovej adresy a pomocou ohraničenej vyrovnávacej pamäte tokov priradí overené toky k príslušnej sieti.

Vhodné pre scenár, kde na rovnakom hostiteľovi beží viacero overlay sietí a všetok dátový tok má zdieľať jednu virtuálnu sieťovú kartu a jednu súpravu viazanú na jadro pre odosielanie a prijímanie.

## Vyhodnotenie výkonu

${ ./bench.md }

## Kľúčové schopnosti

### Výhradné deklarácie

`MuxClaim` popisuje lokálne adresy, trasy a MTU, ktoré sieť chce obsadiť. Zoznamy na oboch stranách sa spracúvajú ako množiny: zoradia sa, odstránia sa duplikáty a potom sa porovnajú; poradie uvedené volateľom na prírastok nemá vplyv.

V rámci tej istej deklarácie sa pre rovnakú adresu zachováva iba najšíršia predpona a pre rovnakú cieľovú predponu iba najnižší metric; to zodpovedá záznamom, ktoré jadro nakoniec zachová.

`ClaimTable::upsert` najprv vykoná všetky kontroly a potom jednorazovo odovzdá:

- Adresa musí byť deklarovateľná; link-local, multicast, loopback a nešpecifikované adresy vráti `NotSupported`.
- Preferovaný zdroj trasy musí patriť adresám tejto siete, inak sa vráti `Conflict`. Jadro pri zmiznutí adresy uvoľní preferovaný zdroj trasy; keď iná sieť túto adresu odstráni, táto deklarácia bude navždy predchádzať zariadeniu a žiaden následný prírastok to nedokáže opraviť.
- Nová deklaráca nesmie prekryvať adresy ani predpony trás ostatných sietí, inak sa vráti `Conflict`; odmietnutá deklaráca sa neaplikuje čiastočne.

Zmena predpony adresy prepíše aj trasy pripnuté k nej, čím obnoví preferovaný zdroj po obnovení adresy; pri trvalom odstránení adresy sa u sietí pripnutých k nej zruší preferovaný zdroj.

### Minimálny prírastok a oprava po zlyhaní

`MuxDelta` nesie iba skutočne zmenené záznamy: pridané alebo odstránené adresy, pridané alebo odstránené trasy, nové minimálne MTU, prípadne označenie, že „posledná sieť deklarujúca MTU opustila".

`ClaimTable::sync_ctl` prehrá prírastok na synchronnom popise zariadenia; tretí parameter je MTU z času otvorenia zariadenia: keď posledná sieť deklarujúca MTU opustí, používa sa na obnovenie.

- Pred prehratím sa overí, že prírastok ešte zodpovedá aktuálnej tabuľke vrátane zdieľaného MTU. Ak počas tohto obdobia vznikol nový prírastok z inej deklarácie, starý prírastok vráti `Superseded` a zariadenie sa neposunie späť do starého stavu.
- Adresy a trasy sa aplikujú skôr, MTU sa odosielá naposledy; ak zariadenie odmieta niektoré MTU, neblokuje sa tým aplikácia adries a trás v tom istom prírastku.
- Odstránenie predchádza pridávaniu, takže adresa sa len krátko neobjaví dvakrát; záznamy, ktoré zariadenie už zodpovedajú, sa preskočia, preto prehratie rovnakého prírastku je idempotentné.
- Odstránenie adresy zruší preferovaný zdroj pripnutých trás, preto sa snímka trás číta po fáze adries, aby následné pridanie mohlo tieto záznamy prepísať.

Zlyhanie ktoréhokoľvek kroku označí tabuľku ako takú, ktorá vyžaduje opravu. Ďalšia zmena deklarácie znovu odovzdá všetky aktuálne záznamy a doplní nedokončené odstránenia z prírastku, ktorý zlyhal; inak adresy alebo trasy odstránenej siete by ostali na zariadení navždy.

`ClaimTable::submit` odovzdá cez asynchrónny `CtlSink` a opäť využíva rovnaký systém kontroly čerstvosti a evidencie zlyhaní. `MuxDelta::submit` je holé vstupné miesto na odovzdanie bez dostupnej tabuľky: nedokáže porovnať snímku zariadenia ani overiť, či prírastok ešte platí, a slúži len tam, kde nie je k dispozícii `ClaimTable`.

### Smerovanie bez zámkov

`MuxRouter` vytvára hašové koše podľa dĺžky predpony a pýta sa od najdlhšej po najkratšiu predponu; ak zdrojová adresa daného toku nie je v cieľovej predpone, musí patriť do siete, ktorú odpoveď priradila.

Žiadna odosielacia ani prijímacia cesta nezamyká, nedotýka sa atómových premenných, nerobí po-paketovú alokáciu na kópe a neprechádza cez intermediárnu dočasnú dávku:

- `dispatch_rx` podľa cieľovej adresy vyberie sieť, overí priradenosť zdrojovej adresy, zapíše do `PktMeta::net_id` a ďalej odovzdá kallbacku v pôvodnom poradí.
- `collect_tx` overuje len, že cieľová adresa patrí do odosielajúcej siete. Virtuálne siete sú kód v rovnakom procese držiaci popis zariadenia; podvrhnutie zdrojovej adresy nie je hranica, ktorú dokáže chrániť táto vrstva; kontrola len cieľa tiež dovoľuje sietiam legálne používať link-local zdrojové adresy.

`FlowCache` ako kľúč používa dvojicu adries z `itun_pkt::FlowKey`, vyberá skupinu pomocou `addr_hash`, používa 4-väzbovú asociačnú organizáciu s pevným limitom `FLOW_CACHE_LIMIT` (4096 položiek); položka vyprší po `FLOW_TTL_SEC` (180 s) nečinnosti. Typ definuje `itun_pkt`; `itun_mux` už rovnaký typ neexportuje. Celkové vyčistenie tabuľky prebehne cez generáciu za konštantný čas, bez prístupu na kôpu.

Horúce aktualizácie bez zmeny zoznamu predpon (napr. len úprava MTU) zachovávajú vyrovnávač tokov; akákoľvek zmena predpon vyčistí vyrovnávač, pretože sieť v ňom môže už nedrsievať cieľovú adresu, ktorou je pripnutá.

### Fasáda

`Mux` súčasne drží `ClaimTable` aj `MuxRouter`. Jedna zmena deklarácie aktualizuje ovládaciu tabuľku, predpony trás a prírastok naraz, čím sa predchádza tomu, že by sa aktualizovala len tabuľka a zabudlo sa na trasy, čo by viedlo k pokračovaniu smerovania toku do odstránenej siete.

Oba objekty zostávajú použiteľné nezávisle: keď treba ovládať ovládaciu aj dátovú rovinu z rôznych jadier, stačí ich priamo skombinovať ako `ClaimTable` a `MuxRouter`.

## Použitie

Nasledujúci postup zodpovedá `examples/claim_router.rs`: deklaruju sa dve nekryjúce sa predpony, overí sa, že konfliktovú deklaráciu sa odmieta, a ďalej sa pakety podľa cieľovej predpony odovzdajú príslušnej sieti.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Vytvorí IPv6/UDP paket; smerovanie číta iba adresy, neoveruje kontrolný súčet transportnej vrstvy.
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
    "net_a +{} adries +{} trás; net_b +{} adries +{} trás; efektívne MTU={:?}"
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Adresa alebo trasa môže patriť len do jednej siete; prekrývajúca sa deklarácia sa odmieta ešte pred aplikáciou.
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
    println!("Trasa do {net:?}, dátová časť {} B", pkt.payload().len());
  });
  Ok(())
}
```

Pri aplikácii prírastku na zariadenie sa používa synchronný popis:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Tretí parameter je MTU z času otvorenia zariadenia; keď posledná deklarácia MTU opustí, slúži na obnovenie.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Rozhranie

### `ClaimTable::upsert`

Nahradí kompletnú deklaráciu danej siete a vráti minimálny prírastok. Pri zlyhaní kontroly sa mení ani tabuľka ani zariadenie.

### `ClaimTable::add_addr` / `del_addr`

Pridá alebo odstráni adresu z existujúcej deklarácie a vráti prírastok. Ak adresa už v deklarácií je alebo už neexistuje, vráti sa prázdny prírastok bez systémového volania.

### `ClaimTable::add_route` / `del_route`

Pridá alebo odstráni trasu z existujúcej deklarácie a vráti prírastok. Trasa sa najprv normalizuje podľa adries siete a potom sa zahŕňa do porovnávania.

### `ClaimTable::remove`

Odstráni sieť a vráti všetky adresy a trasy, ktoré uvoľnila.

### `ClaimTable::claim` / `effective_mtu`

Vráti aktuálnu deklaráciu danej siete aj minimálne MTU deklarované všetkými pripojenými sietami.

### `ClaimTable::sync_ctl`

Prehrá prírastok na `TunCtl`. Najprv skontroluje čerstvosť; pri zlyhaní zaznamená stav ako vyžadujúci opravu; MTU sa odosielá naposledy.

### `ClaimTable::submit`

Odovzdá prírastok asynchrónne cez `CtlSink`; kontrola a evidencia zlyhaní zodpovedajú `sync_ctl`.

### `MuxDelta::is_empty`

Zistí, či prírastok neobsahuje žiadnu operáciu so zariadením.

### `MuxDelta::submit`

Bez `ClaimTable` odovzdá prírastok priamo: najprv odstránenie, potom pridanie, nakoniec MTU. Čerstvosť sa nedá overiť; opakované odovzdávanie konverguje výhradne na idempotentnosti operácií so zariadením.

### `MuxRouter::upsert`

Inštaluje alebo nahradí cieľové predpony vlastnené danou sieťou. Zoznam predpon sa po normalizácii porovná; koše sa rekonštruujú a vyrovnávač tokov sa vyčistí len pri zmene zoznamu.

### `MuxRouter::remove`

Odstráni sieť a vyčistí pripnuté toky.

### `MuxRouter::dispatch_rx`

Podľa najdlhšej predpony cieľovej adresy priradí, overí priradenosť zdrojovej adresy, zapíše `net_id` a odovzdá kallbacku. Pakety, ktoré sa nezhodujú alebo ktorých zdroj nepatrí do danej siete, sa zahodia.

### `MuxRouter::collect_tx`

Pakety, ktorých cieľová adresa patrí do `net`, sa zlúčia do výstupnej dávky sieťovej karty a zapíše sa `net_id`; ostatné pakety sa zahodia.

### `MuxRouter::flow_len`

Vráti počet aktuálne pripnutých tokov; slúži na sledovanie tlmenia vyrovnávača.

### `FlowCache::get` / `insert`

Verejné rozhranie pre dotaz a zápis do vyrovnávača; typ kľúča pochádza z `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Kľúč obsahuje len dvojicu adries; ostatné polia sú internou implementáciou itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` neobnovuje časovú pečiatku; `insert` pri plnej skupine prepíše expirovanú alebo najstaršiu položku.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` súčasne aktualizuje tabuľku deklarácií aj predpony trás; pri odmietnutí sa mení žiadna z dvoch častí.

## Závislosti

- [itun_trait](https://crates.io/crates/itun_trait): adresy, trasy, `TunCtl`, `CtlSink` a `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): analizovanie IPv6, dávky paketov a kľúč vyrovnávača tokov `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hašovanie tabuľky predpon a vyrovnávača tokov.
- [coarsetime](https://crates.io/crates/coarsetime): hodiny s hrubým rozlíšením pre vyrovnávač tokov.

## Podrobnosti hodnotenia výkonu

${ ./bench/detail.md }
