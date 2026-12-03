# itun_win

Windows Wintun megosztott memóriaszel és IP Helper vezérlési backend.

Dinamikus `wintun.dll` betöltés, az olvasási események bekötése a `hio` IOCP-alapú várakozási csomagmechanizmusába, valamint egy szükséges másolás végrehajtása a megosztott szejel és a pool-csomagok között.

A vezérlési sík az interfész LUID-ja alapján hívja meg az IP Helpert, beállítja az MTU-t, kikapcsolja a duplikált címvizsgálatot, valamint kezeli az IPv6-címeket és útválasztási szabályokat.

## Teljesítményteszt

${ ./bench.md }

## Alapvető képességek

### Dinamikus Wintun-kötés

A `Wintun` az első használatkor tölti be a könyvtárat, és elemez az összes belépési pontot; a kritikus út csak függőmutatókat hív.

Alapértelmezett betöltési sorrend:

1. Az `ITUN_WINTUN_DLL` környezeti változó által megadott útvonal.
2. A futtatható fájl könyvtárában található `wintun.dll`.
3. A rendszer alapértelmezett keresési sorrendje.

Az első két lépést először hajtja végre, hogy megakadályozza a rosszindulatú `PATH`-bejegyzések által végzett DLL-hijack-ot meztelen fájlnévvel; ha teljesen el kell kerülni az alapértelmezett keresést, a telepítésnek be kell állítania a környezeti változót, vagy a DLL-t a futtatható fájl mellé kell helyeznie.

Ha már létezik azonos nevű adapter, azt közvetlenül megnyitja, egyébként létrehozza; az adapter GUID-je a névből származik, így újraindítás után is stabil marad az azonosító.

A Wintun adapterenként csak egy megosztott szejel párt biztosít, ezért bármilyen `queue_cnt` beállítás mellett is csak egy sor kerül megnyitásra; a többmagos támogatást a felső réteg áram-hash-alapú szétágazással kezeli. Egy adapter csak egy sessziót enged meg; ha azonos nevű adaptert egy másik folyamat nyit meg, `AlreadyExists` értéket ad vissza.

### Csomagok fogadása

A `WinTunQueue` a fogadó szejlellől veszi ki a csomagokat, az IPv6-csomagok feldolgozása és szűrése után átmásolja őket a pool-csomagokba, majd azonnal felszabadítja a szejel-slotot.

Üres szejel esetén a sesszió read-wait eseményét átadjuk a `hio` IOCP-alapú várakozási csomaghídjának, anélkül, hogy egy polláló szál foglalkoztatva lenne. A szinkron események nem jeleznek lezárást vagy hibát, ezért a várakozásnak 1 másodperces határa van; a következő fogadás az eltűnt adaptert `ERROR_HANDLE_EOF`-tá alakítja, így nem függ le véglegesen.

Egyetlen fogadási ciklus legfeljebb 64 kereket dolgoz fel, hogy a szűrővihar ne foglalja le egy teljes magot; csak akkor vár, ha az adott körben még nem érkezett csomag, ha már van, azonnal visszatéríti a hívónak.

### Csomagok küldése

A Wintun nem támogat szegmenseket vagy checksum offload-ot, ezért küldés előtt a `wire_ready` feloldja a GSO szuperpackageokat normál szegmensekre és kiegészíti a checksumokat.

Ezután minden csomagnál fenntartunk egy küldő szejel-slotot, átmásoljuk a terhet és beküldjük:

- Teljes szejel esetén először több alkalommal átadjuk a futtatási jogosultságot, hogy az adapter szálnak legyen ideje kiüríteni a szejlet.
- Ha továbbra is tele van, a maradék csomagokat a következő körre tartogatjuk, és a már elküldött csomagok számát adjuk vissza.
- Az üres teherű csomagokat közvetlenül fogyasztottnak tekintjük.

Hibás kimenetel esetén a már beküldött csomagok a batchen kívülre kerülnek; a hívó elvetíti ezeket a bejegyzéseket, hogy a megismétlés ne okozzon duplikátumot.

### Vezérlési sík

A `WinTunCtl` az interfész LUID-ja szerint címzi; az adapter átkeresztelése nem tereli át a parancsokat egy másik interfészre.

Megnyitáskor az interfészbejegyzést az alábbiakra állítja:

- `DadTransmits = 0`, az újonnan létrehozott címeknél nincs szükség várni a duplikált cím vizsgálatára.
- Kikapcsolja az útválasztási hirdetést és a kezelt/állapotfüggő konfigurációt, hogy elkerülje a rendszer által a tunnelbe bejelt, majd később törlött címeket.
- A `NlMtu` a beállított értéket használja.

A címek és útválasztási szabályok snapshot-ja megnyitáskor a magból töltődik, így a készülék újramegnyitása idempotens marad:

- Cím hozzáadásakor, ha már létezik, de más előtaggal, a meglévő sort lekéri és az új előtagra frissíti.
- A nem létező cím törlése sikernek minősül.
- Az útválasztási szabályokat interfész, cél-előtag és következő ugrás alapján címzi; csak a `MIB_IPPROTO_NETMGMT` on-link bejegyzéseit telepíti és törli.
- Az útválasztási szabály törlése csak a snapshot-ban rögzített cél-előtagokat adja le, hogy elkerülje az `open` után más folyamatok által létrehozott bejegyzések véletlen törlését.
- A rendszer által az interfész címekhez automatikusan létrehozott bejegyzéseket nem írja felül és nem törli.
- A Windows forwarding bejegyzéseiben nincs elsődleges forrás mező; a `pref_src` csak a cache diff-ben jelenik meg; a metric konfliktusos bejegyzéseknél a kért értéket írja vissza.

## Használat

Megnyitás az alapértelmezett keresési sorrendből:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

DLL-útvonal megadása:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // LibLoad-ot ad vissza, ha az útvonal nem létezik vagy a könyvtár nem tölthető be.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

A fogadás és küldés a többi backenddel megegyezik:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Jogosultságok és telepítés

A Wintun adapter létrehozása vagy megnyitása, az interfész és az IP Helper címek/útválasztási szabályok konfigurálása mind adminisztrátori jogosultságot igényel.

A `wintun.dll`-t a programmal együtt kell telepíteni; a betöltési hiba `Error::LibLoad`-t ad vissza, a hiányzó belépési pont `Error::Symbol`-t. Jogosultsági hiány esetén a Win32 állapot `TunError::PermissionDenied`-re térképeződik.

A crate nem emel jogosultságot önmagában, és nem telepíti le a driver csomagot: a Wintun driver gépi szintű megosztott erőforrás, amelyet a telepítő kezel.

## Interfész

### `itun_win::open`

Wintun betöltése az alapértelmezett keresési sorrendből, adapter megnyitása vagy létrehozása, sesszió indítása és `(WinTunCtl, Vec<WinTunQueue>)` visszaadása. Hiba esetén: érvénytelen konfiguráció, a geometria nem fér bele a pool-blokkba, könyvtár betöltési hiba vagy sikertelen Win32-hívás.

### `itun_win::open_with_dll`

Hasonló az `open`-höz, de a DLL-t egy nyíltan megadott útvonalból tölti be; ha az útvonal nem érhető el, `LibLoad`-ot ad vissza.

### `DLL_ENV`

A DLL-útvonal felülírásához szolgáló környezeti változó neve, értéke: `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementálja a `TunQueue<Batch = PktBatch>`-t, a `queue_idx` mindig 0. A fogadás másolja a pool-csomagokba, a küldés szétválasztja és a megosztott szejle írja.

### `WinTunCtl`

Implementálja a `TunCtl`-t, biztosítva a `name`, `if_idx`, `mtu`, `set_mtu`, címek és útválasztási szabályok hozzáadása/törlése és visszaolvasása lehetőséget. Az MTU nem lehet nagyobb a megnyitáskor beállított értéknél; a nem létező cím vagy útválasztási szabály törlése sikernek minősül.

## Függőségek

- [itun_trait](https://crates.io/crates/itun_trait): sorok, vezérlési sík és címtípusok.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6-feldolgozás és `wire_ready` szegmentálás.
- [hio](https://atomgit.com/net3/hio): a `watch` funkció által biztosított IOCP-alapú várakozási csomaghíd.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun betöltése és IP Helper hívások.

## Teljesítményteszt részletei

${ ./bench/detail.md }
