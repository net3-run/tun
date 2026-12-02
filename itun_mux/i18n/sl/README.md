# itun_mux

Omogoči, da več neodvisnih virtualnih omrežij skupaj uporablja isto TUN napravo.

Nadzorna raven najprej potrdi, da se naslovi in predpone usmerjanja posameznih omrežij med seboj ne prekrivajo, nato vsako spremembo stisne v minimalno razliko; podatkovna raven usmerja promet po ustrejanju najdaljše predpone naslova namena in z omejenim predpomniščem tokov pritožene tokove pripravi v ustrezno omrežje.

Ustreza scenarijem, kjer na istem gostitelju teče več prekrivnih omrežij, vendar celoten promet deli eno virtualno mrežno kartico in naboje jedra vezanih oddajnih in prejemnih zank.

## Ocena zmogljivosti

${ ./bench.md }

## Osnovne zmogljivosti

### Izključna trdita

`MuxClaim` opisuje lokalne naslove, usmeritve in MTU, ki jih omrežje zahteva. Oba seznama se obravnavata kot množici: najprej se razvrstita in odstrani podvojenost, šele nato se primerjata; vrstni red, ki ga poda klicatelj, ne vpliva na razliko.

V isti trditvi se za isti naslov ohrani le najširša predpona, za isto predpono namena pa le najnižji metric; to ustreza vnosom, ki jih jedro končno ohrani.

`ClaimTable::upsert` najprej izvede vse preverjanja, nato pa enkratno odda:

- Naslovi morajo biti trditi; lokalno povezani, razširjeni, zanko in neopredeljeni naslovi vrnejo `NotSupported`.
- Preferencni vir usmeritve mora spadati med naslove tega omrežja, sicer se vrne `Conflict`. Jedro razveže preferencni vir, ko naslov izgine; če drugo omrežje odstrani ta naslov, trdita ostane trajno naprej glede na napravo in nobena poznejša razlika tega ne more popraviti.
- Nova trdita se ne sme prekrivati z naslovi ali predponami usmerjanja preostalih omrežij, sicer se vrne `Conflict`; zavržena trdita ne prispejo polovoma.

Zamenjava predpone naslova ponovno zapiše tudi usmeritve, ki so zanj pritrjene, da se preferencni vir ob ponovni namestitvi naslova obnavi; ko se naslov trajno odstrani, usmeritve tega omrežja, pritrjene nanj, počistijo preferencni vir.

### Minimalna razlika in popravilo ob neuspehu

`MuxDelta` nosi le vnos, ki se dejansko spremenil: dodani ali odstranjeni naslovi, dodane ali odstranjene usmeritve, nova najmanjša vrednost MTU ali oznaka, da »zadnje omrežje, ki je trdilo MTU, je odšlo«.

`ClaimTable::sync_ctl` predvaja razliko na sinhroni ročaj naprave; tretji parameter je MTU ob odprtju naprave: uporablja se za obnovitev, ko zadnje omrežje, ki je trdilo MTU, zapusti.

- Pred predvajanjem se preveri, da razlika še ustreza trenutni tabeli, vključno z deljenim MTU. Če je v tem času nova trdita generirala drugo razliko, stara razlika vrne `Superseded` in ne vrne naprave nazaj v staro stanje.
- Naslovi in usmeritve najprej prispejo, MTU se uporabi zadnji; če naprava zavrne določen MTU, to ne blokira tudi naslovov in usmeritev v isti razliki.
- Odstranitev pride pred dodajanjem, zato naslovi nikoli za kratek čas ne nastopita dvakrat; vnos, ki ga naprava že ustreza, se preskoči, zato je ponovno predvajanje iste razlike idempotentno.
- Odstranitev naslova počisti preferencni vir pritrjenih usmeritev, zato se posnetek usmeritev prebere po fazi naslovov, da nato dodajanje lahko ponovno zapiše tisto vrsto.

Nesreča kateregakoli koraka tabelo označi za popravilo. Naslednja sprememba trditi ponovno poroča vse trenutne vnose in doda nedokončane odstranitve iz neuspešne razlike; sicer bi naslovi ali usmeritve odstranjenega omrežja trajno ostali na napravi.

`ClaimTable::submit` odda prek asinhronega `CtlSink`, pri čemer ponovno uporabi isto preverjanje svežine in evidenco napak. `MuxDelta::submit` je gola vstopna točka za oddajo, ko tabela ni na voljo: ne more primerjati posnetkov naprave niti preveriti, ali razlika še velja, in je primerna le tam, kjer `ClaimTable` ni dosegljiv.

### Razdeljanje brez blokad

`MuxRouter` po dolžini predpone zgradi hashke košare in išče od najdaljše k najkrajši; če virski naslov toka ni znotraj predpone namena, mora pripadati ustreznemu omrežju.

Niti oddajna niti prejemna pot ne prevzame zaklepa, ne dotika atomskih spremenljivk, ne opravlja progo allocations po paketu in ne gre skozi začasno medpredhodno serijo:

- `dispatch_rx` po naslovu namena izbere omrežje, preveri pripadnost virskega naslova, zapiše `PktMeta::net_id` in nato v prvotnem vrstnem redu odda povratnemu klicu.
- `collect_tx` preveri le, da naslov namena pripada oddajalnemu omrežju. Virtualna omrežja so koda v istem procesu, ki drži ročaj naprave; ponarejanje virskega naslova ni meja, ki jo ta raven lahko ohrani; preverjanje le namena omrežjem omogoča tudi zakonito uporabo lokalno povezanih virskih naslovov.

`FlowCache` kot ključ uporabi naslovni par iz `itun_pkt::FlowKey`, s `addr_hash` izbere skupino, uporablja 4-potno skupinsko asociativnost, z fiksno zgornjo mejo `FLOW_CACHE_LIMIT` (4096 vnosov); vnosi zapadejo po `FLOW_TTL_SEC` (180 sekundah) neaktivnosti. Tip opredeljuje `itun_pkt`; `itun_mux` ne izvozi več tipa z istim imenom. Počistitev celotne tabele se v konstantnem času izvede s številom generacije, brez dotikanja skladišča.

Toplo posodobitev, kjer seznam predpon ni spremenjen (npr. le prilagoditev MTU), ohrani predpomnišče tokov; vsaka sprememba predpon počisti predpomnišče, saj omrežje v predpomnišču morda ni več lastnik naslova namena, ki ga je pritrilo.

### Fasada

`Mux` hkrati drži `ClaimTable` in `MuxRouter`. Sprememba trditi hkrati posodobi nadzorno tabelo, predpone usmerjanja in razliko, da se izogne posodobitvi samo tabele brez usmerjanja, kar bi povzročilo, da se promet še naprej usmerja v odstranjeno omrežje.

Oba predmeta ostajata ločeno uporabljiva: kadar nadzorno in podatkovno raven poganjamo z različnih jedrov, preprosto sestavimo `ClaimTable` in `MuxRouter`.

## Uporaba

Spodnji tok ustreza `examples/claim_router.rs`: trditi dve neločeni predponi, preveriti, da se konfliktne trditve zavrnejo, nato pa pakete po predponi namena oddati ustreznemu omrežju.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Zgradi IPv6/UDP paket; usmerjanje bere le naslove, ne preverja kontrolnih vsot na prenosni stopnji.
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
    "net_a +{} naslovov +{} usmeritev; net_b +{} naslovov +{} usmeritev; veljaven MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Naslov ali usmeritev lahko pripada le enemu omrežju; prekrivajoče se trditve se zavrnejo pred prispejo.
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
    println!("Usmerjeno v {net:?}, obremenitev {} bytov", pkt.payload().len());
  });
  Ok(())
}
```

Ko se razliko nanaša na napravo, uporabi sinhroni ročaj:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Tretji parameter je MTU ob odprtju naprave; uporabi se za obnovitev, ko zadnja trditev MTU odide.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Vmesnik

### `ClaimTable::upsert`

Zamenja celotno trditev omrežja in vrne minimalno razliko. Ob neuspehu preverjanja se ne tabela niti naprava ne spremenita.

### `ClaimTable::add_addr` / `del_addr`

Dodaj ali odstrani naslov na obstoječi trditi in vrni razliko. Če naslov že obstaja v trditvi ali ne obstaja več, vrne prazno razliko, brez sistemskega klica.

### `ClaimTable::add_route` / `del_route`

Dodaj ali odstrani usmeritev na obstoječi trditi in vrni razliko. Usmeritve se najprej normalizirajo po naslovu omrežja, šele nato sodelujejo v primerjavi.

### `ClaimTable::remove`

Odstrani omrežje in vrni vse naslove in usmeritve, ki jih sprosti.

### `ClaimTable::claim` / `effective_mtu`

Preberi trenutno trditev omrežja ter najmanjši MTU med trditvami vseh priključenih omrežij.

### `ClaimTable::sync_ctl`

Predvajaj razliko na `TunCtl`. Najprej preveri svežino; ob neuspehu zabeleži stanje za popravilo; MTU se uporabi zadnji.

### `ClaimTable::submit`

Oddaj razliko asinhrono prek `CtlSink`; preverjanje in evidenca napak sta enaki kot pri `sync_ctl`.

### `MuxDelta::is_empty`

Ugotovi, ali razlika ne vsebuje nobenih operacij naprave.

### `MuxDelta::submit`

Oddaj razliko neposredno, ko `ClaimTable` ni na voljo: najprej odstrani, nato dodaj, na koncu MTU. Svežine ni mogoče preveriti; ponovljene oddaje konvergirajo le zaradi idempotentnosti operacij naprave.

### `MuxRouter::upsert`

Namesti ali zamenja predpone namena, ki jih omrežje lasti. Seznam predpon se primerja po normalizaciji; le sprememba seznama ponovno zgradi košare in počisti predpomnišče tokov.

### `MuxRouter::remove`

Odstrani omrežje in počisti pritrjene tokove.

### `MuxRouter::dispatch_rx`

Ustrezanje po najdaljši predponi naslova namena, preverjanje pripadnosti virskega naslova, zapis `net_id` in nato oddaja povratnemu klicu. Paketi, ki ne ustrezejo ali katerih vir ne pripada omrežju, se zavrnejo.

### `MuxRouter::collect_tx`

Pakete, katerih naslov namena pripada `net`, združi v oddajno serijo mrežne kartice in zapiši `net_id`; ostale pakete zavrne.

### `MuxRouter::flow_len`

Vrne trenutno število pritrjenih tokov, za opazovanje zamenjav v predpomnišču.

### `FlowCache::get` / `insert`

Javno vmesno za iskanje in pisanje predpomnišča, tip ključa iz `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Ključ vsebuje le naslovne pare; ostala polja so notranja implementacija itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` ne osveži časovne oznake; `insert` ob polni skupini prepisuje izteklo ali najstarejše postavko.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` hkrati posodobi tabelo trditev in predpone usmerjanja; ko se zavrne, se nobena polovica ne spremeni.

## Odvisnosti

- [itun_trait](https://crates.io/crates/itun_trait): naslovi, usmeritve, `TunCtl`, `CtlSink` in `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): razčep IPv6, paketi v serijah in ključ predpomnišča tokov `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hashke tabele predpon in predpomnišča tokov.
- [coarsetime](https://crates.io/crates/coarsetime): grobo zrnato ure za predpomnišče tokov.

## Podrobnosti ocene zmogljivosti

${ ./bench/detail.md }
