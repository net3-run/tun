# itun_win

Cefndirol rheoli cylch cof a rennir Wintun Windows ac IP Helper.

Llwytho `wintun.dll` yn ddeinamig, cysylltu'r digwyddiadau darllen â mecanwaith pecynnau aros IOCP `hio`, a chwblhau un copi angenrheidiol rhwng y cylch a rennir a phecynnau'r gronfa.

Mae'r awyren reoli yn galw IP Helper yn ôl LUID y rhyngwyneb, yn ffurfweddu MTU, yn diffodd canfod cyfeiriad dyblyg, ac yn rheoli cyfeiriadau a llwybrau IPv6.

## Meincnodi perfformiad

${ ./bench.md }

## Galluoedd craidd

### Rhwymo Wintun yn ddeinamig

Mae `Wintun` yn llwytho'r llyfrgell ac yn datrys pob pwynt mynediad ar y defnydd cyntaf, ac nid yw'r llwybr poeth ond yn galw pwyntyddion swyddogaethau.

Trefn llwytho ddiofyn:

1. Y llwybr a nodir gan y newidyn amgylchedd `ITUN_WINTUN_DLL`.
2. `wintun.dll` yn yr un cyfeiriadur â'r ffeil weithredadwy.
3. Trefn chwilio ddiofyn y system.

Caiff y ddau gam cyntaf eu gweithredu yn gyntaf er mwyn atal eitem `PATH` faleisus rhag herwgipio'r DLL drwy enw ffeil noeth; pan fo angen osgoi'r chwiliad diofyn yn llwyr, dylid gosod y newidyn amgylchedd neu roi'r DLL wrth ymyl y ffeil weithredadwy.

Os oes addasydd o'r un enw eisoes yn bodoli, fe'i hagorir yn uniongyrchol, fel arall fe'i crëir; deillir GUID yr addasydd o'r enw, felly mae ei hunaniaeth yn aros yn sefydlog ar ôl ailgychwyn.

Dim ond un pâr o gylchau a rennir sydd gan bob addasydd Wintun, felly ni waeth faint y gosodir `queue_cnt`, dim ond un ciw a agorir, a chaiff gwaith aml-graidd ei wasgaru gan yr haen uchaf yn ôl hash llif. Dim ond un sesiwn a ganiateir i bob addasydd; pan agorir addasydd o'r un enw gan broses arall, dychwelir `AlreadyExists`.

### Derbyn pecynnau

Mae `WinTunQueue` yn tynnu pecynnau o'r cylch derbyn, yn eu dosrannu a'u hidlo ar gyfer IPv6 ac yna'n eu copïo i becynnau'r gronfa, cyn rhyddhau slot y cylch ar unwaith.

Pan fo'r cylch yn wag, rhoddir digwyddiad read-wait y sesiwn i bontio pecynnau aros IOCP `hio`, heb ddefnyddio edau boelio. Ni fydd digwyddiadau cydamserol yn adrodd am ddatgysylltu na gwallau, felly mae terfyn o 1 eiliad ar yr aros; bydd y tro nesaf o dderbyn pecynnau yn troi'r addasydd sydd wedi diflannu yn `ERROR_HANDLE_EOF`, ac ni fydd yn hongian am byth.

Mae un galwad dderbyn yn prosesu 64 cylch ar y mwyaf, er mwyn atal storm hidlo rhag meddiannu craidd cyfan; dim ond os nad oes pecyn wedi'i gael yn y cylch hwn y mae'n aros, ac os oes pecyn wedi'i gael mae'n dychwelyd i'r galwr ar unwaith.

### Anfon pecynnau

Nid yw Wintun yn cynnig segmentu na dadlwytho symiau gwirio, felly cyn anfon, defnyddir `wire_ready` i hollti uwchbecynnau GSO yn segmentau cyffredin a chwblhau'r symiau gwirio.

Yna neilltuir slot yn y cylch anfon ar gyfer pob pecyn, copïir y llwyth, a chyflwynir y pecyn:

- Pan fo'r cylch yn llawn, ildir y rheolaeth weithredu ychydig o weithiau yn gyntaf, i roi amser i edau'r addasydd ei ddraenio.
- Os yw'n dal yn llawn, cadwir y pecynnau sy'n weddill ar gyfer y rownd nesaf, a dychwelir y nifer a anfonwyd.
- Ystyrir bod pecynnau â llwyth gwag wedi'u defnyddio'n uniongyrchol.

Ar fethiant, mae'r pecynnau blaenllaw sydd eisoes wedi'u cyflwyno yn aros y tu allan i'r swp; mae'r galwr yn taflu'r cofnodion hyn er mwyn osgoi dyblygu wrth ailgeisio.

### Awyren reoli

Mae `WinTunCtl` yn cyfeirio yn ôl LUID y rhyngwyneb, felly ni fydd ailenwi'r addasydd yn ailgyfeirio gorchmynion at ryngwyneb arall.

Wrth agor, gosodir rhes y rhyngwyneb fel hyn:

- `DadTransmits = 0`, felly nid oes angen i gyfeiriadau newydd aros am ganfod cyfeiriad dyblyg.
- Diffodd hysbysebu llwybrau a ffurfweddiad rheoledig/â chyflwr, er mwyn atal y system rhag mewngosod cyfeiriadau y bydd y twnnel yn eu dileu'n ddiweddarach.
- Mae `NlMtu` yn defnyddio'r gwerth ffurfweddiad.

Caiff y cipluniau cyfeiriadau a llwybrau eu hadu o'r cnewyllyn wrth agor, felly mae ailagor y ddyfais yn parhau'n idempotent:

- Wrth ychwanegu cyfeiriad, os yw eisoes yn bodoli ond â rhagddodiad gwahanol, darllenir y rhes bresennol fel y caiff ei diweddaru i'r rhagddodiad newydd.
- Ystyrir bod dileu cyfeiriad nad yw'n bodoli yn llwyddiant.
- Cyfeirir llwybrau yn ôl y rhyngwyneb, rhagddodiad y cyrchfan a'r hop nesaf; dim ond rhesi on-link `MIB_IPPROTO_NETMGMT` a osodir ac a ddileir.
- Wrth ddileu llwybr, dim ond rhagddodiadau cyrchfan a gofnodwyd yn y ciplun a anfonir i lawr, er mwyn osgoi dileu rhesi a sefydlwyd gan brosesau eraill ar ôl `open` ar ddamwain.
- Ni chaiff rhesi y mae'r system yn eu sefydlu'n awtomatig ar gyfer cyfeiriadau rhyngwyneb eu hailysgrifennu na'u dileu.
- Does dim maes ffynhonnell ffefrir ar resi anfon ymlaen Windows; dim ond wrth gymharu'r storfa y mae `pref_src` yn cyfrif; ar res sy'n gwrthdaro, caiff y metric ei ysgrifennu'n ôl i werth y cais.

## Defnydd

Agor drwy ddefnyddio'r drefn chwilio ddiofyn:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Nodi llwybr y DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Dychwelir LibLoad pan nad yw'r llwybr yn bodoli neu na ellir llwytho'r llyfrgell.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Mae derbyn ac anfon pecynnau'n gyson â chefndiroedd eraill:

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

## Caniatadau a gosod

Mae angen caniatadau gweinyddwr i greu neu agor addasydd Wintun, ac i ffurfweddu rhyngwyneb a chyfeiriadau/llwybrau IP Helper.

Rhaid gosod `wintun.dll` gyda'r rhaglen; dychwelir `Error::LibLoad` os bydd y llwytho'n methu, a `Error::Symbol` os oes pwynt mynediad ar goll. Pan nad oes digon o ganiatadau, caiff statws Win32 ei fapio i `TunError::PermissionDenied`.

Ni fydd y crate yn codi ei freintiau ei hun, ac ni fydd yn dadlwytho'r pecyn gyrrwr chwaith: mae gyrrwr Wintun yn adnodd a rennir ar lefel y peiriant, ac mae'r gosodwr yn ei reoli.

## Rhyngwyneb

### `itun_win::open`

Llwytho Wintun yn ôl y drefn chwilio ddiofyn, agor neu greu addasydd, cychwyn sesiwn a dychwelyd `(WinTunCtl, Vec<WinTunQueue>)`. Dychwelir gwall os yw'r ffurfweddiad yn annilys, os na fydd y geometreg yn ffitio i mewn i floc y gronfa, os bydd llwytho'r llyfrgell yn methu, neu os bydd galwad Win32 yn methu.

### `itun_win::open_with_dll`

Yr un peth â `open`, ond mae'n llwytho'r DLL o llwybr penodol; dychwelir `LibLoad` pan nad yw'r llwybr ar gael.

### `DLL_ENV`

Enw'r newidyn amgylchedd sy'n diystyru llwybr y DLL, a'i werth yw `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Gweithredu `TunQueue<Batch = PktBatch>`, ac mae `queue_idx` bob amser yn 0. Wrth dderbyn, copïir pecynnau i becynnau'r gronfa; wrth anfon, holltir y pecynnau ac yna'u hysgrifennu i'r cylch a rennir.

### `WinTunCtl`

Gweithredu `TunCtl`, gan ddarparu `name`, `if_idx`, `mtu`, `set_mtu`, ychwanegu a dileu cyfeiriadau a llwybrau a'u darllen yn ôl. Ni all MTU fod yn uwch na gwerth yr agoriad; ystyrir bod dileu cyfeiriad neu lwybr sydd bellach ddim yn bodoli yn llwyddiant.

## Dibyniaethau

- [itun_trait](https://crates.io/crates/itun_trait): ciwiau, yr awyren reoli a mathau cyfeiriadau.
- [itun_pkt](https://crates.io/crates/itun_pkt): y gronfa, dosrannu IPv6 a segmentu `wire_ready`.
- [hio](https://atomgit.com/net3/hio): pontio pecynnau aros IOCP a ddarperir gan y nodwedd `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): llwytho Wintun a galwadau IP Helper.

## Manylion meincnodi perfformiad

${ ./bench/detail.md }
