# itun_win

Windows Wintun sameiginlegrar minnhringar og IP Helper stjórnviðbót.

Hleðir `wintun.dll` dynamískt, tengir lestrarátburði við IOCP-biðpakka móttöku í `hio` og framkvæmir nauðsynlega afritun á milli sameiginlegrings og pólspakka.

Stjórnborðið skallar upp IP Helper með LUID tengils, stillir MTU, slökkir á endurtekna heimilisstaðaathug og stýrir IPv6-heimilisstöðum og leiðum.

## Aflmæling

${ ./bench.md }

## Grundvænar hæfni

### Dynamískt tengja Wintun

`Wintun` hleð borðunum við fyrstu notkun og greinir alla inngangspunkta; heita leiðin kallar aðeins fallapunkta.

Gagnsær hleðsloðröð:

1. Slóð sem umhverfisbreytan `ITUN_WINTUN_DLL` tilgreinir.
2. `wintun.dll` í sömu eyðinni og framkvæmbótin.
3. Gagnsær leit röð kerfis.

Fyrstu tvær skrefin eru framkvæmd til að forðast að illvíg `PATH` liður náði gripum um DLL með berum skráarnafni; til að forðast sjálfgreidda leit alveg skal útfærsla setja umhverfisbreytlu eða skilgreina DLL við hlið framkvæmbótar.

Ef tengill með sömu nafni er nú til er hann opnaður beint, annars er hann búinn til; GUID tengilsins er leitt af nafninu og auðkennið helst stöðugt eftir endurræsingu.

Wintun hefur aðeins eina pöru af sameiginlegum hringjum á hverjum tengli, óháð `queue_cnt` stillingu er því aðeins ein qerð opnuð; margkernun er framkvæmd efri lagi með straumhaski. Tengill leyfir aðeins eina seðil, ef tengill með sömu nafni er opnaður af öðru ferli skilar það `AlreadyExists`.

### Pakkamóttöka

`WinTunQueue` tekur pakka úr móttökuhringnum, greinir og sigrar IPv6 og afritar í pólspakka og losar síðan strax hringpláss.

Þegar hringurinn er tómur er lestrarbiod atburður seðilsins skilinn yfir í IOCP-biðpakka þjónu `hio`, án þess að nýta leiðarræðir. Samtímagreidd atburðir skila ekki afmálinum eða villu, þess vegna er bið takmörkuð í eina sekúndu; næsta móttöka breytir horfnum tengili í `ERROR_HANDLE_EOF` og verður ekki fast í eilífri bið.

Ein móttöka þjónar hámarki 64 umferðum til að forðast að sigringarspyrja tæmi heilan kerna; aðeins þegar enginn pakkur er fenginn í þessari umferð er bíðað, annars er stráa beint aftur til kallar.

### Pakkasending

Wintun hefur engin sundurdeiling né gagnauppgjörsofn, fyrir sendið er `wire_ready` notuð til að skilja GSO meginpakka í venjulega liði og fylla gagnauppgjör.

Svo er sendihringpláss gert undir fyrir hvern pakk, hleðsla afrituð og skilaboð send:

- Þegar hringurinn er fullur er framkvæmd rétt örfáir sinnum til að gefa tengilráð tíma að tæma.
- Ef enn fullt eru afgangspakkar geymdir í næstu umferð og fjöldi senda pakka skilað.
- Tómhleðslu pakkur telst beint notuð.

Við villu eru sendu fyrstu pakkar haldnir utan hóps; kallar úthelgar þessar liður til að forðast endurtekningar sem valda tvíburðum.

### Stjórnborð

`WinTunCtl` skilgreinir með LUID tengila, ef tengill er endurnefndur er skipun ekki endurskráin til annars tengils.

Við opnun er tengilisliður stilltur í:

- `DadTransmits = 0`, nýir heimilisstaðir þurfa ekki að bíða eftir endurtekna heimilisstaðaathug.
- Leiðaverðandi boð og stýrð/stöðugr stilling lokuð, til að forðast að kerfið skoti inn túnnelheimilisstaði sem síðar verða eyddir.
- `NlMtu` notar stillingargildið.

Heimilisstaða- og leiðasögur eru sáðar úr kjarnanum við opnun, svo enduropnun gæti gildisföstu:

- Við því að bæta við heimilisstað sem nú er til en með öðru undirlagi, er núverandi liður lesinn og uppfærður til nýja undirlags.
- Afturfærð ótæknirar heimilisstaða telst árangur.
- Leiðir skilgreindar með tengil, markmiðslags og næstkomu; aðeins `MIB_IPPROTO_NETMGMT` on-link liðir settir og eyttir.
- Leið eyðsla sendir aðeins markmiðslags sem sögnin skráði, til að forðast að eyða liðum sem önnur ferli búu við eftir `open`.
- Liór sem kerfið gerir sjálft fyrir tengilisheimilisstaði eru ekki endurskráin né eyttir.
- Windows framskipt liðir hafa ekki fyrirvalinsheimilisstað svið, `pref_src` þegar í sögnmismun; mælikvarði á samstöðuliðum skilað yfir í beiðna gildi.

## Notkun

Opna úr sjálfgreiddri leit:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Tilgreina DLL slóð:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Skilar LibLoad þegar slóð finnst ekki eða borðun er ekki hlaðin.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Móttöka og senda eins og aðrar viðbótar:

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

## Réttindi og útfærsla

Að búa til eða opna Wintun tengili, stilla tengili og IP Helper heimilisstaði/leiðir krefst stjóraheimila.

`wintun.dll` skal fylgja forritinu; hleðsluvilla skilar `Error::LibLoad`, vantar inngangspunkt skilar `Error::Symbol`. Við skort á heimildum er Win32 ástand skilið sem `TunError::PermissionDenied`.

crate skilar ekki sjálft upphæfðri heimildum, hvorki hleð út stýriborð: Wintun stýriborð er vélasamskiptauðlægi stjórnað af útfærslu.

## Grenir

### `itun_win::open`

Hleða Wintun úr sjálfgreiddri leit, opna eða búa til tengili, hefja seðil og skila `(WinTunCtl, Vec<WinTunQueue>)`. Villur skilaðar við ólögilega stillingu, geometría ræðst ekki í pólblokk, hleðsluvilla eða Win32 villu.

### `itun_win::open_with_dll`

Eins og `open` en hleð DLL úr tilgreindri slóð; óný slóð skilar `LibLoad`.

### `DLL_ENV`

Umgreip umhverfisbreytlu fyrir DLL slóð, gildið er `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Gerir `TunQueue<Batch = PktBatch>`, `queue_idx` alltaf 0. Móttöka afritar í pólspakka, senda skilar hring í sameiginlega hring.

### `WinTunCtl`

Gerir `TunCtl`, veitir `name`, `if_idx`, `mtu`, `set_mtu`, bæta við/eita heimilisstaði og leiðir og afturlestur. MTU getur ekki verið hærra en opnað gildi; eyðsla ótæknirar heimilisstaða eða leiðar telst árangur.

## Áhættir

- [itun_trait](https://crates.io/crates/itun_trait): qerðir, stjórnborð og heimilisstaða gerðir.
- [itun_pkt](https://crates.io/crates/itun_pkt): pól, IPv6 greining og `wire_ready` sundurdeiling.
- [hio](https://atomgit.com/net3/hio): `watch` eiginleiki veitir IOCP-biðpakka þjónu.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun hleðsla og IP Helper skörunir.

## Aflmælingarmiðlun

${ ./bench/detail.md }
