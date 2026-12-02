# itun_trait

Kizsen IPv6 virtuális NIC adathálósínes és irányítási réteg szerződési rétege.

A platform-backendok, a csomagfeldolgozó motorok és a felső szintű virtuális hálózatok kizárólag itt definiált típusokhoz és trait-ekhez kötik; így minden réteg csak egyszer kerül implementálásra, és nem kell tudnia, hogy az alapszint Linux TUN, macOS `utun`, Wintun vagy memórián belüli szimulált eszköz.

Ez a crate nem tart eszközöket, puffereket vagy futtató környezetet, és nem írja elő, hogy a virtuális hálózatok hogyan címkéznek a távoli végpontokra.

Az összes aszinkron metódus csupasz `impl Future`-t ad vissza, explicit `use<..>` fogási listával, `dyn`-nal, dobozolt future-ekkel és `Send`-kötések nélkül: a futtató környezet szálanként szedi le a magokat, a future pedig teljes életcikluson át tarthat `!Send` hivatkozást.

## Fő képességek

### Zérusmásolásos csomagok és batch-ek

A `TunPkt` a terjedelem előtt és után is írható területet tart fenn: a burkoló fejlécet, az AEAD noncet és a hitelesítési címkét helyben olvassák-írják, a terjedelmet nem helyezik át.

A `TunBatch` érkezési sorrendben hordozza a csomagokat, és újrafelhasználja az alapszintű vektort; az adási útvonal közvetlenül az `alloc_one`-t hívja meg a batchhez tartozó poolból, magát a pool-t nem érinti.

### Aszinkron sorok

A `TunQueue` batch-es adáshoz-vételt biztosít. A vétel a hívó által átadott batch-höz fűzi a csomagokat, és a most érkezett darabszámot adja vissza; `Ok(0)` azt jelenti, hogy jelenleg nincs csomag. A vételi future megszakítása esetén a batch-nek érintetlennek kell maradnia, mert a futtató környezet leállási jelzellel versenyezteti.

Az adás az eszköz által ténylegesen befogadott vezető elemek számát adja vissza, a többi elem a következő körre marad. A backend ugyanazoz a folyamathoz tartozó csomagokat egyesíthet, ezért a szám lehet kisebb, mint az áthelyezett csomagoké. Sikertelen adás esetén a csomagok részben már bekerülhettek, a hívónak az egész batch-et el kell dobnia, újrapróbálkozás tilos, hogy elkerüljük a duplikálódást.

### Irányítási sík

A `TunCtl` szinkron fogantyú az eszköz magjához, a `CtlSink` aszinkron beküldőnyílás, amelyet bármely mag tartaszthat, a `CtlCmd` pedig a kettő közös parancskészlete: címek hozzáadása/törlése, útvonalak hozzáadása/törlése, teljes tábla szinkronizálása és MTU módosítása.

- Egy címen csak egy prefix maradh; a törlés cím-azonosság alapján hat, és ha az elem már nem létezik, az sikernek minősül.
- Egy kezelt célprefixen csak egy útvonal maradh; a törlés azonosítás szerint hat, és ha már nem létezik, szintén sikernek minősül.
- A rendszer által létrehozott elemeket a snapból származtított törlés nem érinti; az általános hozzáadást/törlést a rendszer-elemek átírása semmiben nem módosítja.
- A `sync_addr_li` és a `sync_route_li` teljes gépes egyeztetés: cím vagy célprefix alapján hasonlítanak, és csak a különbségeket küldik le. Ha ugyanaz a cím többször szerepel, az utolsó írásmód nyer; prefixcsere egy törlés és egy hozzáadás.
- Az útvonal-összehasonlítás mindkét oldala átmegy a `norm_route`-on. Az alapértelmezett implementáció a célprefixet hálózati címre maszkolja, és a meg nem adott preferált forrást `None`-ra hajt. Linuxon a metric `0`-t a kernel alapértelmezett prioritása, a `1024`-re hajt, ezért Linuxon a `metric: 0` az alapértelmezett prioritást jelenti, nem joker-t. Az implementációnak idempotensnek kell lennie, és az `add_route`, `del_route`, `route_li` ugyanazt az alakot használja.

### Irányítási sík snapshot

A `CtlCache` egy eszköz telepített címeit és útvonalait őrzi, így a `TunCtl::addr_li` és a `TunCtl::route_li` nem kell minden alkalommal a kernelből olvasson.

Csak a snapot és az azonosítási szabályokat karbantartja; a rendszerhívások, az errno-idempotencia és a platformfüggő normalizált alakok a backendekhez tartoznak:

- Egy címen csak egy prefix maradh; a törlés cím-azonosság szerint hat, és törli az adott cím összes prefix-alkot.
- Alapértelmezetten egy célprefixen csak egy útvonal maradh; a Linux kezelt útvonalai célprefix + metric szerint differenciálnak, a macOS, Windows és a szimulált eszközök célprefix alapján deduplikálnak.
- Kernel-teljes táblával történő felülírás esetén csak a teljes duplikátumokat távolítja el, ezért a kernelben ugyanarra a célra több metrickel rendelkező útvonalak tovább láthatók, amíg a backend a régi elemeket ki nem törli.
- Cím törlése után a hozzá rögzített útvonalak csak a preferált forrást ürítik ki; az elem önmagában megmarad.

### Virtuális hálózat élettartama

A `Vnet` négy szakaszt határoz meg: csatolás, fogadás, adási polling és leválasztás. Az irányító fogantyúkat hívásonként adják át, nem a hálózatban tárolják, így a hálózat nem tarthat fogantyút, amely az eszköz élettartamát meghaladná.

A `VnetSpec` által deklarált fejléctartalék, végi tartalék és MTU nem haladhatja meg a `TunCfg` beállított értékeit. A fogadópuffer méretét az eszköz határozza meg; a `run_pinned` az eszköz megnyitása előtt elutasítja a tágabb deklarációkat, a `serve_local`-nak nincs `TunCfg`-hez mérhető referencia, azt a hívó biztosítja.

### Csomagleírások és cím típusok

A `PktMeta` fix, 16 bájtig terjed, és hordozza a folyamat-hash-et, a `NetId`-t, a GSO szegmensemret, a kifizetési pozíciót és állapotot. A GSO csomagok három állapota: kikapcsolás nélkül teljes kifizetés, kikapcsolás nélkül hiányos kifizetés, szegmentációs offloaddel; offload jelenlétében a kifizetési slot-ot az offload típusa határozza meg, a `needs_csum` már nem tekintet mérvadó.

Az `Ipv6Cidr` megőrzi a konstruáláskori hostbiteket, mert a cím-deklarációkat változtatás nélkül kell a kernelnek továbbítani; csak a `network` és az `Ipv6Route::masked` tekinti maszkolt hálózati címet azonosítónak. Az `is_claimable` kizárólag a címet ellenőrzi, elutasítva a helyi, multicast, loopback és meg nem határozott címeket; a prefix hosszát a hívó ítéli meg, a backendek ilyen deklarációkra egységesen `NotSupported`-t adnak.

Az `Ipv6Route` `pref_src` mezője Linuxon és macOS-en hat, a Windows forward-elemei nem tartalmazzák ezt a mezőt, csak a cache-különbségekben vesznek részt. A `metric` Linuxon és Windows-on hat, a macOS útvonalüzenetek nem tartalmazzák, szintén csak cache-különbségekben szerepel.

A `TunCfg` alapértelmezett értékei azonnal alkalmasak egy egyes soros IPv6 NIC megnyitásához: MTU 1500, 128 bájt fejléctartalék, 32 bájt végi tartalék, helyi és multicast zaj szűrése, `vnet_hdr` engedélyezése. A név 15 bájtig terjedhet, betűkből, számokból, `_`, `-`, `.` jellekből állhat, és nem zárhat ponttal vagy szóközzel.

## Minimális implementáció

Implementáljunk egy olyan hálózatot, amely csak a fogadó batchet üríti, és csatolásnál egy címet jelent be:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Csatolásnál írjuk be a virtuális IPv6 címet; hiba esetén a futás megszakad.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // A batch újrafelhasználásra kerül; ha a hálózat meg akarja tartani a csomagokat, magának kell másolni.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Ha nincs várakozó adnivaló csomag, 0-at ad vissza; az adási útvonal a következő eszköz-eseményre vár, mielőtt újra pollolna.
    Ok(0)
  }
}
```

## interfészek

### `Vnet`

A hálózati élettartam kizárólagos belépési pontja. Az `on_attach` és az `on_detach` alapértelmezetten sikeres; az `on_tun_rx` és a `poll_tun_tx` implementálása kötelező. A futtató környezet párhuzamosan pollolja a fogadást és a `poll_tun_tx`-et; ha a fogadás korábban befejeződik, az adási future-t eldobjuk, így a hálózat előre helyezhet csomagokat a batch-be, de minden már a batch-ben lévő csomagnak egyedül is adhatónak kell lennie.

### `VnetSpec`

Deklarálja a hálózat által igényelt fejléctartalékot, végi tartalékot és maximális csomagméretet. Az alapértelmezett értékek megegyeznek a `TunCfg`-gal.

### `TunQueue`

Eszközsor. A `recv_batch` csak csomagvárás alatt tartható fel; a `send_batch` nem garantál megszakításbiztonságot, csak az eszköz lebontásakor dobjuk el.

### `TunCtl`

Szinkron irányító fogantyú. Az `apply_cmd` a `CtlCmd`-t konkrét módszerekre osztja szét; a `sync_addr_li` és a `sync_route_li` minimális diff-egyeztetést nyújt; a `norm_route` megadja az útvonalak tárolási alakját az eszközön.

### `CtlSink`

Aszinkron irányító beküldőnyílás. A `submit` egy parancsot küld be, és az eszköz alkalmazása után fejezi be; a többi metódus a `TunCtl` azonos nevű műveleteinek gyorsbűrüzése. A teljes táblaszinkronizáció szintén teljes eszköz-egyeztetés; ha több hálózat osztozik egy eszközön, elemenként kell hozzáadni/törleni.

### `CtlCache`

Backendek közötti közös cím- és útvonal-snapshot. Az `addr_li` / `route_li` rendezett, deduplikált, olvashatós listát ad; a `replace_addr_li` / `replace_route_li` kernel-teljes táblával ír felül; a `record_addr` / `forget_addr` címazonosság szerint egy prefixet karbantart, az `addr` az adott cím első alakját adja, a `contains_addr` az pontos alak létezését ellenőrzi; a `record_route` / `forget_route` célprefix szerint egy útvonalat karbantart, a `record_route_at` / `forget_route_at` Linuxon célprefix + metric szerint karbantart; a `route_other_metric` ugyanarra a célra, más metrickel rendelkező régi elemet keres; a `clear_pref_src` cím törlése után üríti ki a rögzített útvonalak preferált forrását. Rendszerhívások és errno-kezelés nem ebbe a típusba tartozik.

### `CtlCmd`

Irányító parancs enum: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Egy csomag fejléc- és végi helyi szerkesztési interfész. Minden művelet vagy sikerrel jár, vagy a csomag érintetlen marad: hiányos tartalék esetén `false` vagy `None` jön vissza, a terjedelmet nem metszi el.

### `TunBatch`

Sorrendes batch-tároló: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. A `drop_front` az eszköz által már befogadott vezető csomagok eltávolítására szolgál.

### `TunCfg`

Eszköztartás. A `validate` megnyitás előtt ellenőrzi a minimális MTU-t, a nem null queue-számot és a interfész név érvényességét; a platform mégis elutasíthat olyan értékeket, amelyeket ez a típus elfogad, az adott backend jelenti.

### `Ipv6Cidr`

Cím prefix-hosszal. `FromStr` támogatás: mező cím `/128`-ra, `addr/prefix` a megfelelő prefixre parsol; 128 feletti prefix esetén `InvalidCidr` jön. Az `is_claimable` eldönti, hogy a cím deklarációra alkalmas-e.

### `Ipv6Route`

Célprefix, preferált forrás és metric. A `masked` a célt hálózati címre maszkolja, és a meg nem adott preferált forrást `None`-ra hajt.

### `NetId`

Virtuális hálózati azonosító, a csomaggal együtt beépül a `PktMeta`-ba, lehetővé téve a demultiplexer számára, hogy a hálózatokat a terjedelmet újból nem feldolgozva differenciálja.

### `TunError`

Egységes szerződésbeli hiba. A backendek az operációs rendszer hibáit `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` stb. jelentőségi variánsokra leképezik; az oszthatatlan hibák `Io`-ként maradván.
