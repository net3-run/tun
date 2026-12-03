# itun_win

Wintun memorien partekatutako errea eta IP Helper kontrol-atzealdea.

`wintun.dll` dinamikoki kargatzen da; irakurketa-gertariak `hio`-ren IOCP itxaromeneko paketa-mekanismora konektatzen dira, eta memoria partekatutako errearen eta pool-paketen artean kopia beharrezkoa egiten da.

Kontrol-zenbakia interfaziaren LUIDren bidez IP Helper deitzen du, MTUa konfiguratzen du, helbide-errepikapen-detekzioa itziten du, eta IPv6 helbideak eta bideak kudeatzen ditu.

## Errendimendu-ebaluazioa

${ ./bench.md }

## Gaitasun nagusiak

### Wintun lotura dinamikoa

`Wintun` lehen erabileran liburua kargatzen du eta sarrera-puntu guztiak deskribatzen ditu; bide berootan funtzio-erroilarrak bakarrik deitzen dira.

Kargatze-ordenaren lehenetsia:

1. `ITUN_WINTUN_DLL` ingurune-aldagaia zehazten duen bidea.
2. Exekutagarri-aren berezko direktorioan dagoen `wintun.dll`.
3. Sistemaren lehenetsirako leke-sarrera.

Lehen bi pausoak lehenago exekutatzen dira `PATH` elementu gaizkideek fitxategi-izen zuri bidez DLL kendu dezaketen saihesteko; leke-sarrera lehenetsia guztiz saihesteko, ezarpenak ingurune-aldagaia konfiguratu behar du edo DLL exekutagarriaren berezko direktorioan jarri.

Izen bereko adaptatorea existitzen bada zuzenean ireki, bestela sortu; adaptatorea GUID-ak izenetik deribatzen dira, berrabiaraztean nortasuna egonkorra mantentzen da.

Wintun-ek adaptatoko bakoitzak erre partekatuko pare bat besterik ez du; beraz, `queue_cnt` nola konfiguratu, ilara bakarra irekitzen da, eta nukleoen hedapena goiko mailak fluxu-hasi bidez egiten du. Adaptatoko bakoitzak saio bakarra baimentzen du; izen bereko adaptatorea prozesu berriak irekitzen duenean `AlreadyExists` itzultzen da.

### Paketa-jasiera

`WinTunQueue` jasotze-errean paketa hartzen du, deskribatzen du eta IPv6 iragazten du, gero pool-paketeetara kopiatzen du eta berehala erre-herria askatzen du.

Reea hutsik dagoenean saioaren read-wait gertaria `hio`-ren IOCP itxaromeneko paketa-zubiari ematen zaio, polizio-ehunik gabe. Sinkrono gertariak ez du atzekorik edo erroreik eman, beraz itxaronen muga 1 segundokoa da; jasotze hurrengoan desagertutako adaptatorea `ERROR_HANDLE_EOF` bihurtzen da, ez da betirako geratuko。

Paketa-jasotze bakar batek itun 64 baino ez ditu kudeatu, iragazki-lasterruak nukleo osoa okupatu ez dezan; itun horretan oraindik paketa lortu ez bada itxaron egin, lortu bada berehala deitzaileari itzuli.

### Paketa-bidalketa

Wintun-ek ez du zatiketa edo egiaztapen-batura kargadurarik; bidali aurretik `wire_ready` erabiliz GSO mega-paketa zatika banatu eta egiaztapen-butarak osatu behar dira.

Ondoren, paketa bakoitzarentzat bidalketa-errean herri bat gordali, karga kopiatu eta bidali:

- Reea betean exekuzioa berriro utzi zenbait aldiz, adaptatoko ehunari huts egitea uzteko.
- Oraindik betean paketa gerorako berriko itunetarako gorde, bidalitako kopurua itzuli.
- Karga hutsen paketa kontsumitutzat hartzen da.

Errarenean aurreko paketa bidaliak kanpoan gordetzen dira, deitzaileak sarrera haiek baztertzen ditu, berriz saiatzean bikoizteak saihesteko.

### Kontrol-zenbakia

`WinTunCtl` interfaziaren LUID bidez helbistatzen da; adaptatokia izena aldatzeak komandoa beste interfazira bideratzen ez du.

Irekitzean interfazi-lerroa honela konfiguratu:

- `DadTransmits = 0`, helbide berriak ez du helbide-errepikapen-detekzioa itxaron.
- Bide-iriak eta kudeatua/egoera-duna konfigurazioa itzi, sistemak injektatutako tunelak helbideak ezabatzeko saihesteko。
- `NlMtu` konfigurazio-balioa erabiltzen du.

Helbide eta bide irudi-argiak nukleotik irekitzean hazten dira, beraz gailua berriro irekitzean idempotentea mantentzen da:

- Helbide bat gehitzean aurretik existitzen bada aurrezizua bestelakoa bada, lerro oraindikoa irakurri eta aurrezizu berriagora eguneratu。
- Ez existitzen den helbide bat ezabatzea arrakastatsutzat hartzen da.
- Bideak interfazia, helburu aurrezizua eta hurrengo saltoaren bidez helbistatzen dira; `MIB_IPPROTO_NETMGMT`-ren on-link lerroak bakarrik instalatu eta ezabatu.
- Bideak ezabatzean irudi-argian idatzitako helburu aurreziziak bakarrik bidaltzen dira, `open` ondoren beste prozesu batek sortutako lerroak akas ezabatzeak saihesteko.
- Sistemak interfaziaren helbidei automatikoki sortutako lerroak ez dira idazten ezta ezabatzen ere.
- Windows-eko aurreztapen-lerroek ez dute iturri lehenetsiriko eremurik, `pref_src` cache-alderdien artean bakarrik parte hartzen du; neurtzia gatazka-lerroetan eskaletako balioa berridazten da.

## Erabilerak

Leke-sarrera lehenetsitik ireki:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

DLL bidea zehaztu:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Bidea ez badago edo liburua ez balitz kargatzeko LibLoad itzultzen da.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Paketa jasiera eta bidalketa beste atzealdeekiko berekoak dira:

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

## Baimenak eta ezarrera

Wintun adaptatorea sortzea edo irekitzea, interfazia eta IP Helper helbide/bideak konfiguratzeak administratzaile-baimenak behar ditu.

`wintun.dll` programarekin batera ezarri behar da; kargatze-errarenean `Error::LibLoad` itzultzen da, sarrera-puntu falta bada `Error::Symbol`. Baimen bakoitza bada Win32 egoera `TunError::PermissionDenied` bihurtzen da.

Crate-ak ez du berez baimenak lortzen eta ez driver-paketa ezabatzen: Wintun driver-a makina-mailako baliabide partekatua da, ezarpenak kudeatzaileek kudeatzen dute.

## Interfazea

### `itun_win::open`

Leke-sarrera lehenetsitik Wintun kargatu, adaptatorea ireki edo sortu, saioa hasi eta `(WinTunCtl, Vec<WinTunQueue>)` itzuli. Konfigurazio baliogabea, geometria pool blokean ez doan, liburu kargatze-erraea edo Win32 deitza errarenean erroria itzultzen da.

### `itun_win::open_with_dll`

`open`-arekin berdina, baina DLL bide zehatzetik kargatzen da; bidea erabili gabe bada `LibLoad` itzultzen da.

### `DLL_ENV`

DLL bidea gainidazteko ingurune-aldagaiaren izena, balioa `ITUN_WINTUN_DLL` da.

### `WinTunQueue`

`TunQueue<Batch = PktBatch>` inplementatzen du, `queue_idx` beti 0 da. Paketa-jasiera pool-paketei kopiatzen du, bidalketa zatita banatuta erre partekatuan idazten du.

### `WinTunCtl`

`TunCtl` inplementatzen du, `name`, `if_idx`, `mtu`, `set_mtu`, helbide eta bide gehi/aba eta irakurketa emanez. MTU irekitzeko balioa baino altuagoa ezin da; ez existitzen den helbide edo bide bat ezabatzea arrakastatsutzat hartzen da.

## Menpekotasunak

- [itun_trait](https://crates.io/crates/itun_trait): ilarak, kontrol-zenbakia eta helbide-motak.
- [itun_pkt](https://crates.io/crates/itun_pkt): pila, IPv6 deskripzioa eta `wire_ready` zatikak.
- [hio](https://atomgit.com/net3/hio): `watch` ezaugarriak eskaintzen duen IOCP itxaromeneko paketa-zubia.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun karga eta IP Helper deitza.

## Errendimendu-ebaluazio xehetasunak

${ ./bench/detail.md }
