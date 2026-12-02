# itun_linux

Linux natív több-soros és offload-gyorsított TUN háttér.

Az `IFF_MULTI_QUEUE` révén minden maghoz külön sorleírót rendel, az `IFF_VNET_HDR` révén a csomagfejléc fenntartott részében helyben olvassa/írja a virtio offload-fejlécet, és natív `AF_NETLINK`-en keresztül kezeli az IPv6-címeket és útvonalakat.

Alkalmas Linuxon olyan overlay-hálózatok vagy továbbító programok építésére, amelyek magonként dedikált sort, GSO/GRO offloadot és alacsony rendszerhívási terhelést igényelnek.

## Teljesítményértékelés

${ ./bench.md }

## Alapvető képességek

### Eszköz és sorok

A `LinuxTun::open` létrehoz egy TUN-interfészt, és visszaad egy vezérlőfogantyút, valamint a konfigurált számú megnyitott sort. Az első sor hozza létre az interfészt, és a kernel ad neki nevet; a többi sor ugyanahhoz az interfészhez csatlakozik; a sorok száma legfeljebb 256.

A `vnet_hdr` engedélyezésekor minden sor egy 10 bájtos `virtio_net_hdr`-t olvas/ír a csomagfejléc fenntartott részében; a fejléc-fenntartásnak legalább 10 bájtnak kell lennie.

Az eszköz megnyitásakor egyezteti az offload-képességeket:

- Kéri a `TUN_F_CSUM`, `TUN_F_TSO6` és `TUN_F_USO6` képességeket.
- Ha a régi kernel elutasítja a `TUN_F_USO6`-ot, csak TCP-offloadra esik vissza, és az eszköz továbbra is normálisan megnyitható; a `LinuxTunCtl::udp_gso` jelzi, hogy elérhető-e az UDP-szegmentációs offload.
- A `vnet_hdr` kikapcsolásakor nullázza az eszközszintű offload-maszkot, hogy a perzisztens interfész ne örökölje az előző folyamat konfigurációját.

Megnyitáskor `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` használatával az eszköz aggregációs felső határát „pool blokk − fejléc-fenntartás − farok-fenntartás” értékre csökkenti, hogy a 64 KiB-hez közeli aggregáció beolvasása után ne maradjon hordozó nélkül. Ha a régi kernel nem fogadja el ezt az attribútumot, kihagyja; csak a felső határhoz igen közeli egyetlen aggregációt veszíti el, a megnyitást nem érinti.

### Csomagfogadás

A sorleírók `O_NONBLOCK` módban nyílnak meg. Minden csomagfogadás egy nem blokkoló olvasást kísérel meg; üres sor esetén a leírót átadja a `hio` `wait_raw_fd` függvényének, és készenlét után olvas újra, nem végez aktív lekérdezést.

A `vnet_hdr` engedélyezésekor kétszegmenses `readv`-t használ: az első szegmens közvetlenül a csomagfejléc fenntartott részébe olvas, a második egy újrafelhasználható 64 KiB-os túlcsordulási pufferbe kapcsolódik. Az első iovec-en túlnyúló GSO-szupercsomagot csak egyszer másolja egy azt befogadni képes pool blokkba, majd normálisan beadja.

A csomag fogadása után:

- Dekódolja a virtio fejlécet, és eltávolítja a 10 bájtos keretet; a nem értelmezhető kereteket azonnal eldobja.
- A GSO-leírót tartalmazó csomagokat a sor geometriája szerint közönséges szegmensekre bontja; sikertelen bontás esetén visszagörgeti a már hozzáfűzött szegmenseket.
- A `needs_csum` jelzésű csomagoknál helyben kiegészíti az ellenőrző összeget, és törli a jelzőt.
- A célcím alapján link-local/multicast szűrést végez, majd kiszámítja a folyamhash-t.

Az éppen csomagot fogadott sor néhányszor azonnal újrapróbálkozik, majd felfüggesztve vár, hogy csökkentse a kötegenkénti egyszeri ütemezési oda-visszát; a tétlen sor az első üres olvasás után felfüggesztődik.

`hio` futtatókörnyezet nélkül a sor `NotSupported` értéket ad vissza, és nem panicel.

### Csomagküldés

Ha a `vnet_hdr` nincs engedélyezve, először a `wire_ready` segítségével a GSO-t és a kiegészítendő ellenőrző összeget tartalmazó csomagokat közvetlenül a vezetékre küldhető közönséges csomagokká alakítja.

A `vnet_hdr` engedélyezésekor:

- Először eltávolítja a kernel által elutasított hibás leírókat, hogy egyetlen csomag ne buktassa el a teljes írási kört.
- Ha egy kötegben legalább két csomag van, ugyanazon folyam összevonását végzi: a kis szegmenseket szupercsomaggá alakítja, amelyet a kernel egy lépésben szegmentál.
- Az UDP-összevonás csak a `TUN_F_USO6` sikeres egyeztetése után engedélyezett.
- Csomagonként egy állandó 10 bájtos scratch fejléccel végzi a `writev`-t, az eredeti csomagot nem módosítja.

Küldéskor `EAGAIN` esetén felfüggesztve megvárja az írásra kész állapotot. A rövid írás azt jelenti, hogy bizonyos bájtok már a vezetékre kerültek; az ilyen csomag a hibával együtt eldobódik, és nem lesz újrapróbálva.

### Vezérlősík

A `LinuxTunCtl` natív `AF_NETLINK`-en keresztül ad hozzá és töröl IPv6-címeket és statikus útvonalakat, nem hívja meg az `ip` vagy az `ifconfig` parancsot.

- Cím injektálásakor engedélyezi az `IFA_F_NODAD`-ot, és kihagyja a duplikált cím észlelésének késleltetését.
- A cím- és útvonal-pillanatképek megnyitáskor, az interfész fel- és lekapcsolásakor és előtagütközéskor frissülnek; a szokásos hozzáadások a kernel visszaigazolása alapján kerülnek nyilvántartásra, cím törlése után pedig újraolvassa az útvonal-pillanatképet, mert a kernel ilyenkor a rögzített útvonalak elsődleges forrását is feloldja.
- Egy címhez csak egy előtagot tart fenn; ugyanazon cím egy másik előtagját előbb törli, majd hozzáadja; a törlés eltávolítja a rögzített útvonalak elsődleges forrását.
- A `0` metrikát a kernel `1024`-es alapértelmezett prioritására normalizálja.
- Csak a pillanatképben rögzített útvonalakat törli; a rendszer vagy más folyamatok által létrehozott, azonos célú útvonalak véletlenül sem törlődnek.
- Az offload kikapcsolásakor nullázza az eszközmaszkot.

## Használat

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // A címek és útvonalak csak azután lépnek életbe, hogy az interfész up állapotba került.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // A kernel nem egyeztette az UDP-szegmentációs offloadot, ezért a küldő oldal nem vonja össze az UDP-adatgramokat.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Minden sort a saját magjához kell kötni; itt csak egyetlen sor csomagfogadási hívását mutatjuk be.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

Címek és útvonalak hozzáadása/törlése a vezérlősíkon:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Az elsődleges forrásnak az ezen az interfészen már bejelentett címnek kell lennie.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Jogosultságok

A `/dev/net/tun` megnyitása, a `TUNSETIFF`, az interfész MTU-jának és jelzőinek módosítása, valamint netlinken keresztül a címek és útvonalak hozzáadása/törlése `CAP_NET_ADMIN` jogosultságot igényel; általában rootként fut.

Elégtelen jogosultságnál az operációs rendszer hibája `TunError::PermissionDenied`-vá képeződik le. A crate nem emel saját maga jogosultságot; ha jogosultságemelésre vagy szolgáltatásként való futtatásra van szükség, az `itun` `hot` funkciójával használható az [elev](https://crates.io/crates/elev).

## Interfész

### `LinuxTun::open`

Létrehozza az eszközt, és visszaadja a `(LinuxTunCtl, Vec<LinuxTunQueue>)` értéket. Érvénytelen konfiguráció, 256-nál több sor, a virtio fejlécet be nem fogadó fejléc-fenntartás, a pool blokkot meghaladó geometria vagy sikertelen operációsrendszer-hívás esetén hibát ad vissza.

### `LinuxTunQueue`

Megvalósítja a `TunQueue<Batch = PktBatch>` típust, és biztosítja a `queue_idx`, `recv_batch`, `send_batch` metódusokat. A sorokat külön-külön maghoz kell kötni.

### `LinuxTunCtl::set_up`

A `SIOCGIFFLAGS` / `SIOCSIFFLAGS` használatával csak az `IFF_UP` jelzőt kapcsolja, a többi jelzőt megtartja, és frissíti a cím- és útvonal-pillanatképet.

### `LinuxTunCtl::udp_gso`

Jelzi, hogy az eszköz elfogadja-e a `TUN_F_USO6`-ot. Csak igaz érték esetén vonja össze a küldő oldal az UDP-szegmenseket.

### A `LinuxTunCtl` `TunCtl` implementációja

Biztosítja a `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route` elemeket. Az MTU nem lehet nagyobb a megnyitáskori értéknél; a cím- és útvonaltörlés az eszköz identitása alapján egyeztet, a már nem létező elem sikeresnek számít.

## Függőségek

- [itun_trait](https://crates.io/crates/itun_trait): sor-, vezérlősík- és cím típusok.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6-értelmezés, ellenőrző összeg és GRO/GSO.
- [hio](https://atomgit.com/net3/hio): a `watch` funkció által biztosított fájlleíró-készenléti várakozás.
- [libc](https://crates.io/crates/libc): TUN ioctl és netlink rendszerhívások.

## Teljesítményértékelés részletei

${ ./bench/detail.md }
