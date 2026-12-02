# itun_mac

macOS `utun` tömbös vektoros adatküldés és -vétel, natív BSD vezérlőbackend.

Az XNU `recvmsg_x` / `sendmsg_x` egyetlen rendszerhívásában legfeljebb 64 adatcsomag mozgatása, két `iovec` szakkal elválasztva a 4 bájtú protokollcsalád-fejlécet és az IPv6-terhelést; a fogadási útvonal nem mozgatja és nem töri nullára a terhelést.

A vezérlősík közvetlenül BSD `ioctl`-t és `PF_ROUTE` útválasztási üzeneteket használ, nem indít el `ifconfig` vagy `route` folyamatot.

## Teljesítményértékelés

${ ./bench.md }

## Fő képességek

### Tömbös adatküldés és -vétel

Egy `utun` vezérlőfoglalat egy sor, függetlenül a beállított sorszámától; többmagos igény esetén a felső réteg egyetlen soron stream-hash alapján szétosztja a forgalmat.

A `MacTunQueue` megnyitáskor megkeresi a privát `recvmsg_x` és `sendmsg_x` szimbólumokat:

- Ha a szimbólumok elérhetők, egyetlen hívás legfeljebb 64 csomagot mozgat.
- Ha a homokozat elrejti a szimbólumokat, automatikusan csomagonkénti `recvmsg` / `sendmsg` hívásra tér vissza.

A fogadási zsebek előre pool-csomagokat foglalnak; a második iovec közvetlenül a csomagterhelésre mutat, az első a 4 bájtú protokollcsalád-scratch területre. A kernel írás után csak a tényleges hosszt adja le – nem másol, nem töri nullára.

A küldésnél minden zseb újraírja az IPv6-családjelölést, majd két iovec szakkal küldi; egy fogadási kör felülírja ezeket a scratch-zsebeket, ezért minden küldés újraírja őket.

Az üres sor a `hio` kqueue-készenlét-várásával szünetel; frissen csomagot kapott sor először néhány azonnali újrapróbálkozást végez, aztán szünetel. `hio` futtatható környezet nélkül `NotSupported`-t ad vissza.

A fogadási zsebek által befogadható kerethosszt a pool-blokk mérete mínusz a fejléc- és farag-tartalék határozza meg, így az `mtu_bound` kisebb is lehet a blokk méreténél; a határon túli kereteket nem fogadja.

### Vezérlősík

A `MacTunCtl` kezeli a felület indítását/leállását, az MTU-t, az IPv6-címeket és az útválasztást:

- A felületjelzők és az MTU az `SIOCGIFFLAGS` / `SIOCSIFMTU` ioctl-okon keresztül megy.
- A címek az `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` ioctl-okon keresztül; hozzáadáskor `IN6_IFF_NODAD` jelzővel.
- Az útválasztás a `PF_ROUTE` foglalaton keresztül `RTM_ADD` / `RTM_DELETE` üzenetekkel.

Előtagváltásnál először az előző alakot törli, aztán adja hozzá, mert a Darwin elfogadja a másodlagos alias-t, de a régi maszkot megőrzi. A cím törlése nem írja át a kernel útválasztási sorait, csak a snapshotban törli a hozzá rögzített elsődleges forráscímét: a kernel megőrzi a sort és a rendszer másik forráscímeket választ, az írás át pedig éppen törölheti az útvonalat.

Előtagváltásnál a hozzá rögzített útvonalat először rögzítik, majd a cím visszaállítása után újratöltik:

- Törlési hiba: a snapshot forrásnélküli alakba kerül.
- Sikeres törlés, de a forrással történő visszakeresés sikertelen: törekvési alapú forrásnélküli útvonal hozzáadása, hogy célcím-fekete lyuk ne alakuljon ki; a sort a snapshotból csak akkor távolítják el, ha ez a visszavezetés is elbukik.

Az útválasztási snapshot célelőtagonként csak egy sort őriz meg, mert az útválasztási foglalaton a célcím és maszk szerint illeszkedik. Az `EEXIST` a hozzáadáskor azt jelzi, hogy már létezik útvonal az adott előtagra, de nem biztos, hogy ezt a foglalat tette, ezért nem rögzítik a snapshotban; a törlésnél csak a snapshotban rögzített célcímeket adnak le, hogy a gazda saját útvonalait véletlenül ne töröljék.

## Használat

A `utun` egységnevet a kernel adja meg, ezért először a sort megnyitják a név megkapásához, majd a nevet, az MTU-t és a sor által befogadható felső határt a vezérlősíknak adják:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // A vezérlősík először az MTU-t alkalmazza, majd felhúzza a felületet.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

A csomagok fogadása és küldése megegyezik a többi backendddel:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Jogosultság

A `utun` vezérlőfoglalat létrehozása, a felületjelzők és MTU módosítása, valamint a címek és útvonalak hozzáadása/törlése root jogosultságot igényel.

Jogosultság hiányában a hibát `TunError::PermissionDenied`-ként kezeli. A crate nem emel meg önmagát; rendszerszolgálatként futtatáshoz vagy jogosultság-emeléshez az `itun` `hot` funkciójával használható a [elev](https://crates.io/crates/elev).

## Felület

### `MacTunQueue::open`

`TunCfg` szerint megnyit egy `utun` sort. Üres név vagy `utun`: a kernel adja meg az egységet; `utun<N>`: adott egység kérése. Hibás beállítás, ha a fogadási geometria nem fér a pool-blokkba, vagy a foglalati beállítás sikertelen, hiba esetén; a puffertuning elbukása nem befolyásolja a megnyitást.

### `MacTunQueue::name`

Visszaadja a kernel által megadott felületnevet.

### `MacTunQueue::mtu_bound`

Visszaadja a jelenlegi pool-blokk és a tartalék után fogadható maximális MTU-t. A vezérlősík ezzel utasítja el azt az MTU-t, amely fogadáskor levágásra kerülne.

### `MacTunCtl::open`

Megnyitja a vezérlősikot, alkalmazza az MTU-t és felhúzza a felületet. A `max_mtu` általában `queue.mtu_bound()`; IPv6 minimális érték alatti MTU esetén `InvalidMtu`, felső határ feletti esetén `NoSpace` hiba.

### A `MacTunCtl` `TunCtl` megvalósítása

Nyújt `name`, `if_idx`, `mtu`, `set_mtu`, címek és útvonalak hozzáadása/törlése és újraolvasás. A címek és útvonalak törlése idempotens; az útvonalak célcím szerint illeszkednek.

## Függőségek

- [itun_trait](https://crates.io/crates/itun_trait): sorok, vezérlősík és címtípusok.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6-eldolgozás, ellenőrzőösszeg és szeletelés.
- [hio](https://atomgit.com/net3/hio): a `watch` funkcióval biztosított kqueue-készenlét-várakozás.
- [libc](https://crates.io/crates/libc): Darwin vezérlőfoglalati, ioctl- és útválasztási üzenetkezelés.

## Teljesítményértékelés részletei

${ ./bench/detail.md }
