# itun_mux

Több független virtuális hálózat közös TUN-eszközének használatát teszi lehetővé.

A vezérlési sík először bizonyítja, hogy a hálózatok címei és útválasztási előtagjai nem ütköznek egymással, majd minden módosítást minimális deltára tömörít; az adatsík a célcím leghosszabb előtagos egyeztetésével irányítja a forgalmat, és korlátos áram-pufferral rögzíti a validált áramokat a megfelelő hálózatokhoz.

Alkalmas olyan esetekre, amikor ugyanazon a gazdagépen több overlay-hálózat fut, és az összes forgalom egyetlen virtuális hálózati kártyán és egy maghoz rögzített fogadó-küldő cikluson osztozik.

## Teljesítményértékelés

${ ./bench.md }

## Alapképességek

### Kizáró kitélések

A `MuxClaim` egy hálózat által foglalt helyi címeket, útválasztási bejegyzéseket és MTU-t ír le. Mindkét oldali lista halmakként kezel: rendezés és duplikációmentesítés után kerül összehasonlításra, a hívó által megadott sorrend nem befolyásolja a deltát.

Ugyanabban a kitélésben ugyanahoz a címhez csak a legbővebb előtag megmarad, ugyanahoz a cél-előtaghoz csak a legalacsonyabb metrika; ez megegyezik azokkal a bejegyzésekkel, amelyeket a kernel végül megőriz.

A `ClaimTable::upsert` először megvégez minden ellenőrzést, majd egyetlen lépésben adja át:

- A címnek deklarálni kell lennie; link-local, multicast, loopback és meg nem határozott cím esetén `NotSupported`-t ad vissza.
- Az útválasztási bejegyzés előnyben részesített forrásának a hálózat saját címének kell lennie, egyébként `Conflict`-et ad vissza. A kernel a cím eltűnésekor feloldja az útvonal preferred source-ot; ha egy másik hálózat eltávolítja ezt a címet, a kitélés örökre eltér az eszköz állapottól, és egyetlen későbbi delta sem képes javítani.
- Az új kitélés nem fedheti át a többi hálózat címeit vagy útválasztási előtagjait, egyébként `Conflict`-et ad vissza; az elutasított kitélés nem kerül részben az eszközre.

A cím előtagjának módosítása az ahhoz rögzített útválasztási bejegyzéseket is újraírja, hogy a preferred source a cím visszaterjesztése után újraterveződhessen; a cím végleges eltávolításakor a hálózat ahhoz rögzített útválasztási bejegyzéseiből törli a preferred source-ot.

### Minimális delta és hibajavítás

A `MuxDelta` csak a ténylegesen megváltozott bejegyzéseket tartalmazza: címek és útválasztási bejegyzések hozzáadása/eltávolítása, új minimális MTU, vagy a „az utolsó MTU-t deklarált hálózat távozik" jelző.

A `ClaimTable::sync_ctl` a deltát egy szinkron eszköz-kezelőre játsza vissza; a harmadik paraméter az eszköz megnyitásakor érvényes MTU: az utolsó MTU-t deklarált hálózat távozásakor ezzel állítja vissza.

- A visszaállítás előtt ellenőrzi, hogy a delta még a jelenlegi táblázathoz tartozik-e, a megosztott MTU-t is beleértve. Ha addig új kitélés új deltát generált, a régi delta `Superseded`-et ad vissza, nem tolja vissza az eszközt régi állapotába.
- A címek és útválasztási bejegyzések kerülnek először az eszközre, az MTU pedig utoljára; ha az eszköz elutasít egy MTU-t, az nem blokkolja ugyanabban a deltában a címek és útválasztási bejegyzések alkalmazását.
- Az eltávolítás megelőzi a hozzáadást, a cím nem jelenik meg rövid ideig kétszer; az eszközön már meglévő bejegyzéseket kihagyja, így ugyanannak a deltának a visszajátszása idempotens.
- A cím eltávolítása törli az ahhoz rögzített útválasztási bejegyzés preferred source-ot, ezért az útválasztási snapshot a cím-fázis után készül, és az ezt követő hozzáadás újraírhatja az adott sort.

Bármely lépés sikertelensége a táblázatot javításra váró állapotba hozza. A következő kitélési módosítás újra beküldi az összes jelenlegi bejegyzést, és pótolja a sikertelen delta által nem lefolytatott eltávolításokat; egyébként az eltávolított hálózat címei vagy útválasztási bejegyzései örökre az eszközön maradnak.

A `ClaimTable::submit` aszinkron `CtlSink`-en keresztül adja tovább, és ugyanazt a frissességi ellenőrzést és hibanyilvántartást használja. A `MuxDelta::submit` a tábla nélküli közvetlen beküldési bejárat: nem tud összehasonlítani eszköz-snapshotot, és nem ellenőrizheti, hogy a delta még aktuális-e; csak olyan helyeken használható, ahol `ClaimTable` nem áll rendelkezésre.

### Zár nélküli forgalomirányítás

A `MuxRouter` előtaghossz szerint hoz létre hash-tartályokat, a leghosszabb előtagtól a legrövidebbig keres; ha egy áram forrás-címe nem esik a cél-előtagba, annak a megismert hálózathoz kell tartoznia.

Se a fogadási, se a küldési út lock-ot nem használ, nem ér el atomi változókat, nem végez csomagonként heap-allokációt, és nem megy át köztes ideiglenes batch-en:

- A `dispatch_rx` célcím alapján választ hálózatot, ellenőrzi a forrás-cím tartozását, írja a `PktMeta::net_id`-t, majd az eredeti sorrendben adja át a visszahívásnak.
- A `collect_tx` csak azt ellenőrzi, hogy a célcím a küldő hálózathoz tartozik-e. A virtuális hálózatok a kezelőt tartó, ugyanabban a folyamatban futó kód; a forrás-cím-misszajáték nem ez a réteg határa. A kizárólagos cél-ellenőrzés lehetővé teszi a hálózatok számára, hogy jogszerűen használjanak link-local forrás-címeket is.

A `FlowCache` az `itun_pkt::FlowKey` cím-párját használja kulcsként, az `addr_hash`-sal választ csoportot, 4-útos csoportosított társítást alkalmaz, rögzített felső határral (`FLOW_CACHE_LIMIT`, 4096 bejegyzés); a bejegyzések `FLOW_TTL_SEC` (180 másodperc) használat hiányában lejárnak. A típusokat az `itun_pkt` definiálja, az `itun_mux` már nem exportál hasonló nevű típust. Az egész tábla kiürítése generációs szám alapján állandó időben történik, a heap-hez nem nyúl.

Ha az előtaglista nem változott (pl. csak MTU-csomagolás), a hőtérítés megőrzi az áram-puffert; bármilyen előtag-változás kiüríti a puffert, mert a pufferben tárolt hálózat már nem biztos, hogy rendelkezik az azt rögzítő célcímmel.

### Facade

A `Mux` egyidejűleg tárolja a `ClaimTable`-t és a `MuxRouter`-t. Egy kitélési módosítás egyszerre frissíti a vezérlési táblát, az útválasztási előtagokat és a deltát, megelőzve, hogy csak a táblát frissítsék, de az útválasztást elfelejtsék, ami miatt a forgalom továbbra is az eltávolított hálózathoz kerülne.

Mindkét objektum külön is használható: ha különböző magokról kell meghajtani a vezérlési és az adatsíkot, egyszerűen kombinálják a `ClaimTable`-t és a `MuxRouter`-t.

## Használat

Az alábbi folyamat megegyezik az `examples/claim_router.rs`-sel: két átfedő nem lévő előtag deklarációja, az ütköző kitélés elutasításának ellenőrzése, majd a csomagok cél-előtag alapján a megfelelő hálózatnak való átvitele.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Egy IPv6/UDP-csomag létrehozása; az irányítás csak a címeket olvassa, nem ellenőrzi a transport-réteg ellenőrzőösszegeit.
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
    "net_a +{} cím +{} útvonal; net_b +{} cím +{} útvonal; érvényes MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Egy cím vagy útvonal csak egy hálózathoz tartozhat, az átfedő kitélések az eszközre kerülés előtt elutasítva.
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
    println!("Irányítva: {net:?}, terhelés: {} byte", pkt.payload().len());
  });
  Ok(())
}
```

A delta eszközre történő alkalmazásakor szinkron kezelőt használjon:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // A harmadik paraméter az eszköz megnyitásakor érvényes MTU; az utolsó MTU-kitéles távozásakor ezzel állítják vissza.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interfész

### `ClaimTable::upsert`

Egy hálózat teljes kitélésének kicserélése, minimális delta-ral. Ellenőrzési hiba esetén sem a tábla, sem az eszköz nem változik.

### `ClaimTable::add_addr` / `del_addr`

Egy cím hozzáadása vagy eltávolítása a meglévő kitéléshez, delta-ral. Ha a cím már szerepel a kitélésben vagy már nem létezik, üres delta-ral tér vissza, nem keletkezik rendszerhívás.

### `ClaimTable::add_route` / `del_route`

Egy útválasztási bejegyzés hozzáadása vagy eltávolítása a meglévő kitéléshez, delta-ral. Az útvonal először a hálózati címek alapján normalizálva kerül összehasonlításra.

### `ClaimTable::remove`

Egy hálózat eltávolítása, az általa felszabadított összes cím és útválasztási bejegyzés visszaadásával.

### `ClaimTable::claim` / `effective_mtu`

Egy hálózat aktuális kitélésének, valamint az összes csatolt hálózat által deklarált minimális MTU-nak kiolvasása.

### `ClaimTable::sync_ctl`

A delta visszatüzelése a `TunCtl`-ra. Először frissességi ellenőrzés, hiba esetén javításra váró állapot rögzítése; az MTU utolsóként kerül kiszállításra.

### `ClaimTable::submit`

A delta aszinkron beküldése `CtlSink`-en keresztül, az ellenőrzés és a hibanyilvántartás megegyezik a `sync_ctl`-lel.

### `MuxDelta::is_empty`

Megállapítás, hogy a delta nem tartalmaz-e egyetlen műveletet sem az eszközön.

### `MuxDelta::submit`

Delta közvetlen beküldése `ClaimTable` nélkül: először eltávolítás, aztán hozzáadás, utoljára MTU. A frissességet nem lehet ellenőrizni, az ismételt beküldés csak az eszköz-műveletek idempotenciájára támaszkodik a konvergenciához.

### `MuxRouter::upsert`

Egy hálózat cél-előtagjainak telepítése vagy kicserélése. Az előtag-lista normalizálás után kerül összehasonlításra; csak a lista változása építi újra a tartályokat és üríti ki az áram-puffert.

### `MuxRouter::remove`

Hálózat eltávolítása és a rögzített áramok kiürítése.

### `MuxRouter::dispatch_rx`

Célcím leghosszabb előtagos egyeztetése, forrás-cím-tartozás ellenőrzése, `net_id` írás után visszahívásnak átadás. Nem egyező vagy nem a hálózathoz tartozó forrású csomagok eldobják.

### `MuxRouter::collect_tx`

A `net`-hez tartozó célcímű csomagok a hálózati kártya kimeneti batch-be becsatolása, `net_id` írással; a többi csomag eldobásra kerül.

### `MuxRouter::flow_len`

Az aktuálisan rögzített áramok számának visszaadása, a cache-ingadozás megfigyelésére.

### `FlowCache::get` / `insert`

Nyilvános cache-kereső és beíró interfész, a kulcs-típus az `itun_pkt`-ből származik:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Csak cím-párt tartalmazó kulcs; a többi mező az itun_pkt belső megvalósítása.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

A `get` nem frissíti a timestamp-et, az `insert` csoport telítettségekor felülírja a lejárt vagy legidősebb bejegyzést.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. Az `upsert` egyszerre frissíti a kitélési táblát és az útválasztási előtagokat; elutasítás esetén egyik fele sem változik.

## Függőségek

- [itun_trait](https://crates.io/crates/itun_trait): címek, útválasztási bejegyzések, `TunCtl`, `CtlSink` és `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6-feldolgozás, csomag-batch és áram-puffer kulcs `FlowKey`.
- [ihash](https://crates.io/crates/ihash): előtag-tábla és áram-puffer hash.
- [coarsetime](https://crates.io/crates/coarsetime): az áram-puffer nagyszemcsés órája.

## Teljesítményértékelés részletei

${ ./bench/detail.md }
