# itun_win

Windows Wintun komuna-memoria ringo kaj IP Helpera kontrol-dorsobordo.

Dineŭze ŝarĝi `wintun.dll`, aligi leg-eventojn al la IOCP-paketa atendomodelo de `hio`, kaj efektivigi unu necesan kopion inter la komuna ringo kaj la pul-paketoj.

La kontrol-plano voki IP Helper-on laŭ interfaca LUID, agordi MTU-n, malŝalti duoblan adresan detektadon, kaj administri IPv6-ajn adresojn kaj vojojn.

## Performeco-valorto

${ ./bench.md }

## Kerno-kapabloj

### Dineŭza ligado de Wintun

`Wintun` ŝargas la bibliotekon kaj solvas ĉiujn enirejojn dum la unua uzo; la varma vojo nur voki funkciajn arojn.

Defalta ŝarĝordo:

1. Vojo specita per la ĉirkaŭa variablo `ITUN_WINTUN_DLL`.
2. `wintun.dll` en la sama dosierujo kiel la plenumenda dosiero.
3. Sistemo-defalta serĉordo.

La unuaj du paŝoj ekzemas unue por eviti ke malica `PATH`-ero forpuŝu la DLL-on per nuda dosiernomo; por tute eviti la defaltan serĉon, la enmeto devas meti la ĉirkaŭan variablon aŭ meti la DLL-on apude de la plenumenda dosiero.

Se adaptoro kun sama nomo jam ekzistas, malfermi ĝin rekte; alie krei ĝin. La adaptora GUID deriviĝas de la nomo, tiel ke la identeco restas stabila post restarigo.

Wintun havas nur unu paron da komunaj ringoj por ĉiu adaptoro, do senrigarde de la `queue_cnt`-agordo, nur unu vico malfermiĝas; multkerneco disbranĉiĝas per flu-hasho en supraĵaj niveloj. Unu adaptoro permesas nur unu sesion; se adaptoro kun sama nomo malfermiĝas de alia procezo, oni ricevas `AlreadyExists`.

### Pako-ricevo

`WinTunQueue` prenas paketojn el la ricev-ringo, analizas kaj filtru IPv6-n, poste kopias al pul-paketoj kaj tuj liberigas la ringan fosejon.

Kiam la ringo estas malplena, oni transdonas la leg-atendan eventon de la sesio al la IOCP-paketa atenda ponto de `hio`, okupante nenian enketan fadenon. Sinkronaj eventoj ne raportas malkonekton aŭ eraron, do la atendado havas unusekundan limon; la sekva pako-ricevo transformos foririntan adaptoron en `ERROR_HANDLE_EOF`, ne senfine pendante.

Unuopa pako-ricevo procezas maksimume 64 rondoĵojn por eviti filtrajn turojn okupi tutan kernon; atendado okazas nur se en tiu rondo ne riceviĝis pako; se jam riceviĝis, tuj reveni al la vokanto.

### Pako-sendo

Wintun ne havas segmentigon nek kontrolsuman malŝarĝon; antaŭ sendado, uzi `wire_ready` por dividi GSO-superpaketojn al normalaj segmentoj kaj kompleti kontrolsumojn.

Poste por ĉiu pako rezervi send-ringan fosejon, kopii la ŝarĝon kaj submeti:

- Kiam la ringo estas plena, unue cedi ekzemon kelkfoje, donante al la adaptora fadenon tempon por malplenigi.
- Se ankoraŭ plena, konservi la restantajn paketojn por la sekva rondo kaj reveni la senditan kvanton.
- Malplena-ŝarĝa pako tuj konsideriĝas konsumita.

Ĉe malsukceso, jam submetitaj antaŭaj paketoj restas ekster la loto; la vokanto forigu tiujn enirojn por eviti duoblajon pro ripetoj.

### Kontrola plano

`WinTunCtl` adresas laŭ interfaca LUID; renomado de adaptoro ne redirektos komandojn al alia interfaco.

Dum malfermo, meti la interfacan linion al:

- `DadTransmits = 0`, novaj adresoj ne bezonas atendadi duoblan adresan detektadon.
- Malŝalti vojoan anoncon kaj administratan/estadan agordon, por eviti ke la sistemo enmetu tunelajn adresojn kiuj poste estu forigitaj.
- `NlMtu` uzas la agorditan valoron.

Adresaj kaj vojaĵaj fotoj semas el la kerno dum malfermo, do re-malfermo de la aparato restas idempotenta:

- Ĉe aldonado de adreso, se ĝi jam ekzistas sed kun alia prefikso, legi la ekzistantan linion kaj ĝisdatigi ĝin al la nova prefikso.
- Forigo de ne-ekzistanta adreso konsideriĝas sukceso.
- Vojoj adresas laŭ interfaco, celo-prefikso kaj sekva salto; nur instali kaj forigi la on-link-liniojn de `MIB_IPPROTO_NETMGMT`.
- Voja forigo nur sendas celo-prefiksojn registritajn en la foto, evitante neintencan forigon de linioj establitaj de aliaj procezoj post `open`.
- Liniojn, kiujn la sistemo aŭtomate establis por interfaco-adresoj, ne superŝribi ne forigi.
- Windows-antaŭen-metaj linioj ne havas preferatan fontan kampon; `pref_src` nur partoprenas en kaŝ-diferencoj; metrikon sur konflikantaj linioj re-superŝribi la petitan valoron.

## Uzo

Malfermi el la defalta serĉordo:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Specifis la DLL-vojon:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Revenas LibLoad kiam la vojo ne ekzistas aŭ la biblioteko ne ŝarĝeblas.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Pako-ricevo kaj -sendo estas konformaj al aliaj dorsobordoj:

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

## Permesoj kaj enplaco

Kreo aŭ malfermo de Wintun-adaptoro, agordo de interfaco kaj IP Helper-aj adresoj/vojoj ĉiuj bezonas adminstrajn permesojn.

`wintun.dll` devas enmetiĝi kun la programo; ŝarĝ-malsukceso revenas `Error::LibLoad`, mankantaj enirejoj revenas `Error::Symbol`. Ne-sufiĉaj permesoj mapas Win32-staton al `TunError::PermissionDenied`.

La paketo ne mem altigas permesojn, ne demetas ŝofaĵ-pakaĵojn: Wintun-ŝofaĵoj estas maŝin-nivela komuna rimedo, administrata de la enmetanto.

## Interfaco

### `itun_win::open`

Ŝarĝi Wintun-on el la defalta serĉordo, malfermi aŭ krei adaptoron, ekigi sesion kaj reveni `(WinTunCtl, Vec<WinTunQueue>)`. Reveni eraron ĉe malvalida agordo, geometrio kiu ne eniras pul-blokojn, bibliotek-ŝarĝ-malsukceso aŭ Win32-voko-malsukceso.

### `itun_win::open_with_dll`

Simila al `open` sed ŝarĝas DLL-on el eksplicita vojo; revenas `LibLoad` se la vojo ne disponeblas.

### `DLL_ENV`

Ĉirkaŭa variabla nomo kiu superas la DLL-vojon, valoro estas `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Realigas `TunQueue<Batch = PktBatch>`, `queue_idx` ĉiam estas 0. Pako-ricevo kopias en pul-paketojn; pako-sendo dividas kaj skribas en la komunan ringon.

### `WinTunCtl`

Realigas `TunCtl`, provante `name`, `if_idx`, `mtu`, `set_mtu`, adresan kaj vojan aldonon/forigon/re-ledon. MTU ne povas superi la malfermitan valoron; forigo de ne-ekzistanta adreso aŭ vojo konsideriĝas sukceso.

## Dependecoj

- [itun_trait](https://crates.io/crates/itun_trait): vicoj, kontrola plano kaj adres-tipoj.
- [itun_pkt](https://crates.io/crates/itun_pkt): pulo, IPv6-analizo kaj `wire_ready`-segmentigo.
- [hio](https://atomgit.com/net3/hio): IOCP-paketa atenda ponto provata de la `watch`-eco.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun-ŝarĝado kaj IP Helper-vokoj.

## Detaloj de performeco-valorto

${ ./bench/detail.md }
