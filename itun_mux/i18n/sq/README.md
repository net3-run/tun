# itun_mux

Lejon shumë rrjete virtuale të pavarura të ripërdorin të njëjtën pajisje TUN.

Faqja e kontrollit fillimisht vërteton se prefikset e adresave dhe rrugëve të secilës rrjetë nuk mbingulin njëri-tjetrin, pastaj ngjesh çdo ndryshim në inkrement minimal; faqja e të dhënave ndan trafikun sipas përputhjes me prefiksin më të gjatë të adresës së destinacionit dhe fikson rrjedhjet e verifikuara te rrjeti përkatës me një kalendar të kufizuar të rrjedhjeve.

E përshtatshme për skenat ku disa rrjete mbulesë ekzekutohen në të njëjtin vizit dhe të gjitha trafikut dëshirojnë të përbashkëtohen mbi një interfaqe re virtuale dhe një cikël dërgimi-pranimi të fiksuar në bërës.

## Vlerësim i performancës

${ ./bench.md }

## Aftësi kryesore

### Deklarime ekskluzive

`MuxClaim` përshkruan adresat lokale, rrugët dhe MTU-n që një rrjetë synon të zë. Listat e dy anëve trajtohen si bashkësi: renditen, heqin duplikimet dhe pastaj krahasohen; renditja e dhënë nga thirrësi nuk ndikon në inkrement.

Në brendi të të njëjtit deklarimi, për të njëjtën adresë ruhet vetëm prefiksi më i gjerë, dhe për të njëjtin prefiks destinacioni ruhet vetëm metriku më i ulët; kjo përputhet me artikujt që bërësi përfundimtar i ruan.

`ClaimTable::upsert` kryen fillimisht të gjitha kontrollat, pastaj dërgon njëherësh:

- Adresa duhet të jetë e deklarueshme; adresat lokale të lidhjes, grupdërgimit, kthimit dhe jo-treguara kthejnë `NotSupported`.
- Burimi i preferuar i rrugës duhet të i përket adresave të këtij rrjeti, përndryse kthen `Conflict`. Bërësi do ta zbledh burimin e preferuar të rrugës kur adresa të zhduket; heqja e kësaj adrese nga një rrjetë tjetër e bën këtë deklaratë përherë më përpara se pajisja, dhe asnjë inkrement tjetër nuk mund ta riparojë.
- Deklarimi i ri nuk duhet të mbingulet me adresat dhe prefikset e rrugëve të rrjeteve të tjera, përndryse kthen `Conflict`; deklaratat e refuzuara nuk aplikohen pjeshme.

Ndryshimi i prefiksit të adresës e rishkruan rrugën që e fiks atë, duke e kthyer burimin e preferuar pas ripërfshirjes së adresës; kur adresa hiqet përherë, rrugët e fiksuar nga ai rrjetë e pastron burimin e preferuar.

### Inkrementet minimale dhe ripërfundimi i dështimeve

`MuxDelta` transporton vetëm artikujt që ndryshuan vërtet: shtim/heqje adrese, shtim/heqje rrugësh, MTU minimal i ri, ose shenja se "rrjeti i fundit që deklaroi MTU ka larguar".

`ClaimTable::sync_ctl` lëshon inkrementin te doreza sinkrone e pajisjes; parametri i tretë është MTU-ja kur u hap pajisja: përdoret për rikthim kur rrjeti i fundit që deklaroi MTU largohet.

- Para lëshimit, verifikohet se inkrementi përputhet ende me tabelën aktuale, përfshirë MTU-n e përbashkët. Nëse ndër kohë një deklaratë e re ka prodhuar inkrement, inkrementi i vjetër kthen `Superseded` dhe nuk e kthen pajisjen në gjendjen e vjetër.
- Adresat dhe rrugët aplikohen fillimisht, MTU-ja shpërndahet fundit; kur pajisja e refuzon një MTU, nuk e pengon aplikimin e adresave dhe rrugëve të të njëjtit inkrement.
- Heqjet paraqiten para shtimeve, që adresa të mos duket dy herë për një kohë të shkurtër; artikujt që pajisja i ka plotësuar kthehen, prandaj ribashkimi i të njëjtit inkrement është idempotent.
- Heqja e adresës e pastron burimin e preferuar të rrugës së fiksuar, prandaj pamja e rrugëve lexohet pas fazës së adresave, që shtimet më vonë ta rishkruajnë atë rresht.

Dështimi i çdo hapi e shënon tabelën si që nevojitet ripërfundim. Ndryshimi tjetër i deklaratës rishqet të gjithë artikujt aktualë dhe plotëson heqjet e papërfunduara të inkrementit të dështuar; përndryse adresat ose rrugët e rrjeteve të hequra do të mbeten përherë në pajisje.

`ClaimTable::submit` dërgon përmes `CtlSink` asinkrone, duke ripërdorur të njëjtat verifikime të freskisë dhe regjistrimin e dështimeve. `MuxDelta::submit` është hyrje dërgimi e thjeshtë kur nuk ka tabelë: nuk mund ta krahasojë pamjen e pajisjes ose të verifikojë nëse inkrementi është ende aktual, e përshtatshme vetëm aty ku `ClaimTable` nuk është e disponueshme.

### Ndajje pa kyçje

`MuxRouter` ndërton shputje me hash sipas gjatësisë së prefiksit dhe kërkon nga prefiksi më i gjatë drejt më të shkurtërit; adresa e burimit të një rrjedheje, nëse nuk është brenda prefiksit të destinacionit, duhet edhe të i përket rrjetit të përputhur.

As rruga e dërgimit as ajo e pranimit nuk marrin kyçje, nuk prekin ndryshore atomike, nuk bëjnë caktime në stog për çdo paketë dhe nuk kalojnë nëpër grupe mesatarë përkohore:

- `dispatch_rx` zgjedh rrjetin sipas adresës së destinacionit, verifikon përkatësinë e adresës së burimit, shkrin `PktMeta::net_id`, pastaj ia kalon thirrjes kthimore në rendin origjinal.
- `collect_tx` verifikon vetëm se adresa e destinacionit i përket rrjetit dërues. Rrjetet virtuale janë kod i të njëjtit proces që mban dorezën e pajisjes; mashtrimi i adresës së burimit nuk është kufi që ky shtresë mund ta mbrojë; kontrolli vetëm i destinacionit lejon gjithashtu rrjetet të përdorin legjitimisht adresat lokale të lidhjes si burim.

`FlowCache` përdor çiftin e adresave të `itun_pkt::FlowKey` si çelës, `addr_hash` për zgjedhjen e grupit, 4-egë asociativitet, kufi të fiksuar `FLOW_CACHE_LIMIT` (4096 artikuj), artikujt eksperojnë pas `FLOW_TTL_SEC` (180 sekonda) pa përdorim. Lloji përcaktohet nga `itun_pkt`, `itun_mux` nuk e eksporton më tipin me të njëjtin emër. Pastrojimi i të gjithë tabelës kryhet në kohë konstante përmes numrit të brezit, pa prekur stogun.

Përditësimi në nxehtë ku lista e prefikseve nuk ndryshoi (p.sh. vetëm rregullim MTU) e ruan kalendarin e rrjedhjeve; çdo ndryshim i prefiksit e pastroj kalendarin, sepse rrjetet në kalendar mund të mos e kenë më adresën e destinacionit që i fiksonte.

### Fasada

`Mux` mban njëkohësisht `ClaimTable` dhe `MuxRouter`. Një ndryshim deklarimi përditëson njëherësh tabelën e kontrollit, prefikset e rrugëve dhe inkrementin, duke shmangur përditësimin e vetëm të tabelës pa rrugët, që do të çonte që trafiku të vazhdojë të drejtohet te rrjeti i hequr.

Dy objektet mund të përdoren edhe veç e veç: kur kërkohet të drejtohen faqet e kontrollit dhe të dhënave nga bërës të ndryshëm, mjafton të kombinoje direkt `ClaimTable` me `MuxRouter`.

## Përdorim

Rrjedha e mëposhtme përputhet me `examples/claim_router.rs`: deklaro dy prefikse jo-mbinguluese, verifikoni se deklarimet konfliktuese refuzohen, pastaj dërgoni paketat te rrjeti përkatës sipas prefiksit të destinacionit.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Ndërton një paketë IPv6/UDP; ndarja lexon vetëm adresat, nuk verifikon shumën e verifikimit të shtresës së transportit.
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
    "net_a +{} adresa +{} rrugë; net_b +{} adresa +{} rrugë; MTU në fuqi={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Një adresë ose rrugë mund t'i përket vetëm një rrjeti, deklarimet mbinguluese refuzohen para aplikimit.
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
    println!("Rruga te {net:?}, ngarkesa {} bajte", pkt.payload().len());
  });
  Ok(())
}
```

Kur inkrementi aplikohet te pajisja, përdor dorezën sinkrone:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Parametri i tretë është MTU-ja kur u hap pajisja, përdoret për rikthim kur deklarimi i fundit i MTU-ve largohet.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Ndërfaqe

### `ClaimTable::upsert`

Zëvendëson deklaratën e plotë të një rrjeti dhe kthen inkrementin minimal. Kur kontrolli dështon, as tabela as pajisja nuk ndryshojnë.

### `ClaimTable::add_addr` / `del_addr`

Shton ose heq një adresë në deklaratën ekzistuese dhe kthen inkrementin. Nëse adresa është tashmë në deklaratë ose nuk ekziston, kthen inkrement bosh, pa thirrje sistemi.

### `ClaimTable::add_route` / `del_route`

Shton ose heq një rrugë në deklaratën ekzistuese dhe kthen inkrementin. Rruga normalizohet fillimisht sipas adresave të rrjetit, pastaj pjesë në krahasim.

### `ClaimTable::remove`

Heq një rrjetë dhe kthen të gjitha adresat dhe rrugët e liruara.

### `ClaimTable::claim` / `effective_mtu`

Lexon deklaratën aktuale të një rrjeti, si dhe MTU-n minimal të deklaratave të të gjitha rrjeteve të montuara.

### `ClaimTable::sync_ctl`

Lëshon inkrementin te `TunCtl`. Fillimisht kontrollon freskinë, kur dështon regjistron gjendjen për ripërfundim; MTU-ja shpërndahet fundit.

### `ClaimTable::submit`

Dërgon inkrementin asinkronisht përmes `CtlSink`, me verifikim dhe regjistrim dështimesh si `sync_ctl`.

### `MuxDelta::is_empty`

Përcakton nëse inkrementi nuk përmban asnjë veprim të pajisjes.

### `MuxDelta::submit`

Dërgon inkrementin direkt pa `ClaimTable`: fillimisht heqje, pastaj shtim, fundit MTU. Nuk mund të verifikohet freskinë, dërgimi i përsëritur konvergon vetëm përmes idempotencës së veprimeve të pajisjes.

### `MuxRouter::upsert`

Instalon ose zëvendëson prefikset e destinacionit që i mban një rrjetë. Lista e prefikseve krahasohet pas normalizimit; vetëm ndryshimi i listës ndërton shputet përsëri dhe e pastroj kalendarin e rrjedhjeve.

### `MuxRouter::remove`

Heq rrjetin dhe e pastroj rrjedhjet e fiksuar.

### `MuxRouter::dispatch_rx`

Përputhje me prefiksin më të gjatë sipas adresës së destinacionit, verifikon përkatësinë e adresës së burimit, shkrin `net_id` dhe ia kalon thirrjes kthimore. Paketat që nuk përputhen ose burimi nuk i përket atij rrjeti hidhen.

### `MuxRouter::collect_tx`

Bashkon paketat me adresë destinacioni të `net` në grupin e daljes së kartës së re, shkrin `net_id`; paketat e tjera hidhen.

### `MuxRouter::flow_len`

Kthen numrin e rrjedhjeve aktualisht të fiksuar, të përdorur për vëzhgimin e titrimit të kalendarit.

### `FlowCache::get` / `insert`

Ndërfaqet e hapura për kërkim dhe shkrim në kalendar, tipi i çelësit vjen nga `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Çelës me vetëm çift adresash; fushat e tjera janë implementim i brendshëm i `itun_pkt`.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` nuk rifreskon etiketën kohore, `insert` kur grupi plotësohet mbanë mbi artikullin eksperi ose më të vjetër.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` përditëson njëherësh tabelën e deklaratave dhe prefikset e rrugëve; kur refuzohet, asnjëra anë nuk ndryshon.

## Varësi

- [itun_trait](https://crates.io/crates/itun_trait): adresat, rrugët, `TunCtl`, `CtlSink` dhe `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): çodhja IPv6, grupe paketash dhe çelësi i kalendarit të rrjedhjeve `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash për tabelat e prefikseve dhe kalendarin e rrjedhjeve.
- [coarsetime](https://crates.io/crates/coarsetime): orë me granullaritet të lartë për kalendarin e rrjedhjeve.

## Detaje vlerësimi të performancës

${ ./bench/detail.md }
