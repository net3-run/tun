# itun_win

Gergeha bîrgehê hevpar a Windows Wintun û paşveka kontrolê ya Alîkara IP.

Dînamîk `wintun.dll` bar dike, bûyerên xwendinê bi mekanîzmaya çavdêriya pakeya IOCP ya `hio` ve girê dide û yek kopiyekê pêwîst di navbera gergeha hevpar û pakeya havzê de temam dike.

Rûbera kontrolê li gorî LUIDa rûberê Alîkara IP dikimîne, MTU diyar dike, dîtina naveroka dubare radike, û naverokên IPv6 û rêyên birêve dibe.

## Nirxandina Pêşketinê

${ ./bench.md }

## Karûbariya Bingehîn

### Girandina Dînamîk a Wintun

`Wintun` dema yekem bikaranînê gerokê bar dike û hemû xalên vebûnê çareser dike; rêyên germ tenê nîşanderên fonksiyonê bikar tîne.

Rêza barkîna bingehîn:

1. Rêya ku ji hêla guherîna hawîrdorê `ITUN_WINTUN_DLL` ve hatiye diyarkirin.
2. `wintun.dll` di heman pergalê wekî bernameya cûrbijartinê de.
3. Rêza lêgerîna bingehîn a sîstemê.

Dû qatên yekem pêşî tên birêvebirin da ku termên `PATH` ên xerabker bi navê pelê tenê DLL rîxan nekin; dema divê bi temamî ji lêgerîna bingehîn dûr bikeve, rêxistin divê guherîna hawîrdorê diyar bike an DLL li serê bernameya cûrbijartinê deyne.

Dema adaptîvek bi heman navê heye raster ve dike, neyînî çêdike; GUIDa adaptîv ji navê tê wergirtin, nasname piştî vegerandinê aram dimîne.

Wintun her adaptîvekî tenê yek cûpê gergeha hevpar heye, ji ber vê yekê bêyî nirxa `queue_cnt` tenê yek rêz tê vekirin; pir-çirak ji hêla belavbûna hashê berhemê li qatê jor ve tê birêvebirin. Yek adaptîv tenê yek seyon dihêle; dema adaptîvek bi heman navê ji hêla pêvajoyekî din ve hatibe vekirin, `AlreadyExists` vedigerîne.

### Wergirtin

`WinTunQueue` pakeyên ji gergeha wergirtinê digire, IPv6 şirove dike û parve dike, ber pakeya havzê kopî dike, paşê derhal cihê gergehê ber dide.

Dema gergeh vala be, bûyera çavdêriya xwendinê ya seyonê bi pirê pakeya çavdêriya IOCP ya `hio` re tê dayîn, bêyî ku xêzê polînê bidige. Bûyerên senkron qutbûn an şaxil nîşan nadin, ji ber vê yekê çavdêriyê sînorekî 1-çirkeyê heye; wergirtina paşê adaptîvekî winda bûyî veguherîne `ERROR_HANDLE_EOF`, domdewr nayê qutkirin.

Wergirtinek tenê hîna zêde 64 qat lê dixe, tofanîna parvekirinê ji digirtina çirakekî temam dûr dixe; tenê dema ku di vê qatê de hîn pakek nehatiye wergirtin çavdêriyê dike; eger pakek hatibe wergirtin, derhal ji bixwîner ve vedigerîne.

### Şandîn

Wintun parçekirin an valakirina kontrola xweş nîne; berî şandinê, `wire_ready` pakeyên super ên GSO parçe dike ber parçeyên normal û kontrolên xweş temam dike.

Paşê ji bo her pakeyê cihên gergeha şandinê tenê dike, bar kopî dike û pêkanîne:

- Dema gergeh tije be, çend caran berdanê xêzkirinê dike da ku xêza adaptîv dema xwe ji bo valakirinê bide.
- Eger hîn jî tije be, pakeyên mayî ji bo qata paşê diparêze û hejmara şandî vedigerîne.
- Pakeyên bi barê vala rasterast wekî vexwardî têne hesibandin.

Dema şaxilbûn, pakeyên pêşîn ên pêkhatî derveyî komê tên parastin; bixwîner van gotaran jêter dike da ku dubarebûn ji nûvekirinê dûr bixe.

### Rûbera Kontrolê

`WinTunCtl` li gorî LUIDa rûberê naverokê dide; navguyandina adaptîv emiran ber rûberekî din naguherîne.

Dema vekirinê, rêza rûberê wiha diyar dike:

- `DadTransmits = 0`, naverokên nû hewce nîne ku ji dîtina naveroka dubare re çavdêriyê bikin.
- Ragihandina rêyê û sazûmana birêvebirî/bi-rewşê radike da ku sîstem tuhalan binaxe ku paşê naveroka jêder bike.
- `NlMtu` nirxa sazûmanekî bikar tîne.

Wêneyên yekser ê naverokan û rêyan ji dilê di dema vekirinê de tên tokirin, ji ber vê yekê vegerandina amûrê hîn jî îdempont dimîne:

- Dema naverokek tê zêdekirin ku jixwe heye lê bi prefixekî cuda, rêza hezkirî dixwîne û wê ber prefixa nû nûve dike.
- Jêbirina naverokê ku tune ye wekî serkeftî tê hesibandin.
- Rêyên li gorî rûberê, prefixa arasteyê û pişta din naverokê didin; tenê rêzên li-ser-girê yên bi `MIB_IPPROTO_NETMGMT` tên sazkirin û jêbirin.
- Jêbirina rêyan tenê prefixên arasteyê yên ku di wêneya yekser de hatine tomar kirin dide şandin, jêbirina bêhûniya rêzan ên ku ji hêla pêvajoyên din ve piştî `open` hatine çêkirin dûr dixe.
- Rêzên ku sîstem bi awayekî bixweber ji bo naverokên rûberê çêdike nayên nûvekirin an jêbirin.
- Rêzên pêşvebirina Windows qada çavkanîya xweşbixêz nîne; `pref_src` tenê di cudaîyên pêşbîrê de beşdar e; metrika li ser rêzên têkişanî nirxa xwestî dide vegerandin.

## Bikaranîn

Ji rêza lêgerîna bingehîn ve dike:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Rêya DLL diyar dike:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Dema rêya tune be an gerokê neyê barkirin, LibLoad vedigerîne.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Wergirtin û şandin bi paşveka din ve wekhev in:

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

## Destûr û Rêxistin

Çêkirin an vebûna adaptîvekî Wintun, sazkkirina rûberê û naverok/rêyên Alîkara IP hemûyan destûra serdestê dixwazin.

`wintun.dll` divê bi bername ve were rêxistin; şaxilbûna barkirinê `Error::LibLoad` vedigerîne, wendabûna xalên vebûnê `Error::Symbol` vedigerîne. Kêmasiya destûran rewşa Win32 veguherîne `TunError::PermissionDenied`.

Crate ji xwe destûran nabilind dike û pakeya derivandinê nakuçîne: derivandina Wintun çavkaniyekî hevpar a asta makîneyê ye ku ji hêla rêxistinê ve tê birêvebirin.

## Rûber

### `itun_win::open`

Wintun ji rêza lêgerîna bingehîn bar dike, adaptîvê vedike an çêdike, seyonê dest pê dike û `(WinTunCtl, Vec<WinTunQueue>)` vedigerîne. Dema sazkirinê neastbe, cografî di blokanên havzê de nayê daxwîn, barkirina gerokê neçat, an banga Win32 neçat, şaxil vedigerîne.

### `itun_win::open_with_dll`

Wekî `open` e lê DLL ji rêyekî diyarkirî bar dike; dema rêyê nehebe `LibLoad` vedigerîne.

### `DLL_ENV`

Navê guherîna hawîrdorê ji bo guherandina rêya DLL, nirx wê `ITUN_WINTUN_DLL` e.

### `WinTunQueue`

`TunQueue<Batch = PktBatch>` dihewîne, `queue_idx` her dem 0 e. Wergirtin ber pakeya havzê kopî dike, şandin pakeyên parçe dike paşê li gergeha hevpar dinivîse.

### `WinTunCtl`

`TunCtl` dihewîne, `name`, `if_idx`, `mtu`, `set_mtu`, zêdekirin/jêbirina naverokan û rêyan û xwendina-dubare pêşkêş dike. MTU nikare zêdetir ji nirxa vekirinê be; jêbirina naverok an rêyekê ku tune ye wekî serkeftî tê hesibandin.

## Girêdanyan

- [itun_trait](https://crates.io/crates/itun_trait): rêzan, rûbera kontrolê û cureyên naverokan.
- [itun_pkt](https://crates.io/crates/itun_pkt): havzê, şirovekirina IPv6 û parçekirina `wire_ready`.
- [hio](https://atomgit.com/net3/hio): taybetmendiya `watch` pirê pakeya çavdêriya IOCP pêşkêş dike.
- [windows-sys](https://crates.io/crates/windows-sys): barkirina Wintun û bangên Alîkara IP.

## Hûrguliyên Nirxandina Pêşketinê

${ ./bench/detail.md }
