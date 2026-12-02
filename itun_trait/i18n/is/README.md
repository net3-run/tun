# itun_trait

Samningalag fyrir gögnaborð og stjórnunarborð hreifs IPv6-samgervirðisnetkorts.

Platfómsbakhlið, pakkavinnuöflun og efri samgervirðisnet gilda aðeins við slóðina og eiginleikana sem skilgreindir eru hér, þannig að hver lagþáttur þarf aðeins að uppfyllast einu sinni, án þess að þurfa að vita hvort undirlagið sé Linux TUN, macOS `utun`, Wintun eða minnisgervirðiskerfi.

Þetta crate haldar né tækjum, bústöðum né ríkjum, og skilgreinir ekki hvernig samgervirðisnet leitar að móttökuendinum.

Allir ósamhverfi aðgerðir skila reynsluskrif `impl Future` með skýrri `use<..>` gripilista, án `dyn`, pakkaðra framtíða eða `Send` takmarkana: ríkið uppfyllist á þráðum sem hafa eigin kjörni, og framtíðir geta haldið `!Send` lán í heild.

## Kjarnagetur

### Pöklar og lotur án smíðar

`TunPkt` varðveitir skrífanlegt rými fram undir áhliðum og aftur á bak við: innpakkanir, AEAD nonce og auðkenningarmerkir eru lesin og rituð á staðnum, áhliðbyrtir flytjast ekki.

`TunBatch` ber pöklunum í komu röð og endurnýtir grunnvígna; sendisporið kallar beint `alloc_one` til að skipta úr pottinum sem lotan tilheyrir, án þess að snerta pottinn sjálfan.

### Ósamhverf rað

`TunQueue` býður upp á lotaí upptöku og sendingu. Upptaka bætir við lotuna sem kallari ber inn og skilar fjölda nýrra í þessari umburð; `Ok(0)` þýðir að engir pöklar séu til staðar; til að afsala upptökuframtíð þarf lotan að vera óbreytt, því ríkið keppir um hana við stöðvunarskipti.

Sending skilar fjölda fyrstu annálmynda sem tækið neytt í raun, afgangurinn skilast til næstu umferðar. Bakhlið geta sameinað pakkarn í sama straumi, þannig að fjöldinn getur verið minni en fjöldi pakkanna sem sendir. Ákæra sending getur þegar hlutnefnt, kallari getur einungis skildið alla lotuna, ekki endurkallað, til að forðast tvíkönnun.

### Stjórnunarborð

`TunCtl` er samhverft handfang á tækjakjörni, `CtlSink` er ósamhverf skiptimynd sem hvaða kjörni sem er getur haldið, og `CtlCmd` er skipunarsetið sem báðir deila: bæta og eyða stöðum, bæta og eyða leiðum, samræma allari töflur og stilla MTU.

- Einungis einn forskeyti varðveiturst fyrir hverja stað; eyðing virkar eftir sjálfsstaðlíkindi stóðar, og ef liður er ekki til telst þetta árangur.
- Einungis ein leið varðveiturst fyrir hverja stjórnskipta móttökuforskeyti; eyðing virkar eftir sjálfsstaðlíkindi, og ef liður er ekki til telst þetta líka árangur.
- Línur sem kerfið sjálft stofnar eru ekki fjarlægðar af skotmyndarskildri eyðingu; venjuleg bæting og eyðing breyta ekki kerfislínum.
- `sync_addr_li` og `sync_route_li` eru heildarsamningur heilsins: samanburður eftir stað eða móttökuforskeyti, aðeins munurinn er sendur. Þegar sami staður kemur fram aftur og aftur, sigra síðasta frásagnin; að skipta um forskeyti er ein eyðing og ein bæting.
- Leiðarsamanburður á báðum megin fer gegnum `norm_route`. Sjálfgefin uppfylling dölir móttökuforskeytinu yfir netstað og beygir ótilgreindar fyrstu uppruna í `None`; Linux beygir metrik `0` yfir í kjarnasjálfgefinn forgangur `1024`, svo `metric: 0` á Linux þýðir sjálfgefinn forgang, ekki villikort. Uppfylgingin verður að vera óvirk og láta `add_route`, `del_route`, `route_li` nota sömu lögun.

### Stjórnunarborðskotmynd

`CtlCache` geymir stöð og leiðir sem eru settar upp á tæki, svo `TunCtl::addr_li` og `TunCtl::route_li` þurfi ekki að lesa kjörnið í hverri umburð.

Það uppfyllir aðeins kotmynd og sjálfsstaðlíkindareglur; kerfiskall, errno óvirk og sjálfgefin lögun á hverjum plötunum skilast hjá bakhlið:

- Einungis einn forskeyti varðveiturst fyrir hverja stað; eyðing virkar eftir sjálfsstaðlíkindi og fjarlægir alla forskeytalögun stóðarinnar.
- Sjálfgefinn, einungis ein leið varðveiturst fyrir hverja móttökuforskeyti; stjórnskipta leiðir Linux greinast eftir móttökuforskeyti plús metrik, macOS, Windows og gervirðiskerfi greinast eftir móttökuforskeyti.
- Þegar heildarkotmynd kjarnans er notuð, eru aðeins nákvæm endurteknir fjarlægðar, þannig að leiðir með sömu móttöku en mismunandi metrik í kjarnanum verða sýnilegar, þar til bakhlið eyðir gömlu línunum.
- Eftir eyðingu stóðar, leiðir sem eru festar við hana hafa einungis fyrstu uppruna þrengjan, línan sjálf verður eftir.

### Líftími samgervirðisnets

`Vnet` skilgreinir fjóra fasa: uppsetning, upptaka, sendihringur og aðfærsla. Stjórnunarhandfangur er sendur við hvern kall, ekki geymdur í netinu, svo netið getur ekki haldið handfangi lengri líftíma en tækið.

Höfuðvarðveistur, enda varðveistur og MTU sem lýst er í `VnetSpec` má aðeins vera minni eða jafnt og gjörð `TunCfg`. Bústøðugröfn á upptöku ákvarðar tækið; `run_pinned` hrektir víðari yfirlýsingar áður en tækið er opnað, `serve_local` hefur engin `TunCfg` til samanburðar, kallari berr ábyrgð.

### Pakkaskýringar og stóðslutípa

`PktMeta` er fastur í 16 byltum eða færri, ber straumhálsk, `NetId`, GSO hlutastærð, samræmisstæðisstaðsetning og ástand. GSO pöklar skiptast í þrjú ástæð: án fráhliðar með fullkomnu samræmisstæði, án fráhliðar en samræmisstæði eftirvænt, með hlutflytting; þegar fráhliður eru, samræmisstæðislóðin er leiðrétt af fráhliðartípa, `needs_csum` er ekki lengur myndar.

`Ipv6Cidr` varðveitir gervíkkubit á stofnun, því staðskýring þarf að fara óbreytt í kjörnið; aðeins `network` og `Ipv6Route::masked` telja dálkað nettinn í sjálfsstaðlíkindi. `is_claimable` athvarðar aðeins staðinn, hrektir tengi staðbundin, hópsending, endurgang og ótilgreinda stöð; forskeytislengd er ákvarðað af kallar, bakhlið skila samstillt `NotSupported` fyrir þessar skýringar.

`pref_src` í `Ipv6Route` virkar á Linux og macOS, Windows framtökur línur hafa ekki þetta svið, þau ganga aðeins fram í mynds af móttöku; `metric` virkar á Linux og Windows, macOS leiðarskipti hafa ekki þetta svið, ganga líka aðeins fram í mynds af móttöku.

Sjálfgefnar `TunCfg` skipta beint upp fyrir einri röð IPv6-samgervirðisnetkort: MTU 1500, höfuðvarðveistur 128 byltir, enda varðveistur 32 byltir, sigta tengi staðbundna og hópstraumska, virkja `vnet_hdr`. Nafnið er takmarkað við 15 byltir af störfum, tölum, `_`, `-`, `.`, og má ekki enda á punkt eða bíl.

## Lágmarksuppfylling

Uppfylla net sem aðeins þrengir upptökulotu, og lýsa stað við uppsetningu:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Skrefa samgervirðis IPv6 stað við uppsetningu; áhættir stöðvar þessa keyrslu.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Lotan verður endurnýttur, netið þarf aðeins sjálft að smíða pakkarn út ef það vill halda þeim.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Skila 0 ef engir pöklar eru í bið, sendisporið bíður eftir næsta tækisatburð fyrir næsta hring.
    Ok(0)
  }
}
```

## Mynstur

### `Vnet`

Eina inngangur í líftíma nets. `on_attach` og `on_detach` sjálfgefnir árangur; `on_tun_rx` og `poll_tun_tx` þurfa uppfyllingu. Ríkið hringir samsíða um upptöku og `poll_tun_tx`, ef upptaka er fyrst lokið, sendi framtíð er skildið, þannig að netið getur lagt pakkann í lotu á undan, en hver pakkur sem er í lotunni þarf að geta verið sentur einn og sér.

### `VnetSpec`

Yfirlýsa höfuðvarðveistur, enda varðveistur og hámarksstærð sem netið þarfti. Sjálfgefnar verð eru eins og `TunCfg`.

### `TunQueue`

Tækisrað. `recv_batch` má aðeins afsala í pökkunarbiðfasi; `send_batch` gefur ekki afsal öruggu, skilið aðeins við að fjarlægja tækið.

### `TunCtl`

Samhverf stjórnunarhandfangur. `apply_cmd` skilar `CtlCmd` á tiltekna aðgerð; `sync_addr_li` og `sync_route_li` veita lágmarks mismunssamning; `norm_route` skilgreinir lögun sem tækið geymir leiðir.

### `CtlSink`

Ósamhverf stjórnunarskiptimynd. `submit` skilar skipun og lokar eftir að tækið hefur uppfyllt hana; aðrar aðgerðir eru stuttar vefur um samsamningsaðgerðir í `TunCtl`. Samningskotmynd heilsins er einnig að samninga allt tækið, ef fleiri net deila tæki, verður að bæta og eyða línu fyrir línu.

### `CtlCache`

Sjálfstæðar stöð og leiðir sem bakhlið deila. `addr_li` / `route_li` skila raðaðri, óendurtekinni leslisti; `replace_addr_li` / `replace_route_li` notuðu kjarnaheildarkotmynd; `record_addr` / `forget_addr` uppfyllir einn forskeyti eftir sjálfsstaðlíkindi stóðar, `addr` tekur fyrstu lögun stóðar, `contains_addr` athvarðar hvort nákvæm lögun sé til; `record_route` / `forget_route` uppfyllir eina leið eftir móttökuforskeyti, `record_route_at` / `forget_route_at` er fyrir Linux að uppfylla eftir móttökuforskeyti plús metrik; `route_other_metric` leitar gömul línur með sömu móttöku en aðrar metrik; `clear_pref_src` þrengir fyrstu uppruna festu leiðar eftir eyðingu stóðar. Kerfiskall og errno meðferð er ekki í þessum típa.

### `CtlCmd`

Stjórnunar skipanir: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Staðbundin stjórnun á höfuði og endi eins pakka. Hver aðgerð er annaðhvort árangur eða pakki breytist ekki: ef varðveistur eru skort, skila `false` eða `None`, áhliður er ekki skorið.

### `TunBatch`

Raðað lota: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` er notað til að fjarlægja fyrstu pakkana sem tækið hefur tekist.

### `TunCfg`

Tækisstilling. `validate` athvarðar lágmarks MTU, að raðafjöldi sé ekki núll og gildi skiptinöfnar áður en opnað er; plötur geta samt hrekt verð sem þessi típa tekur við, tiltekið bakhlið skilgreinir ákæri.

### `Ipv6Cidr`

Staður með forskeytislengd. Styður `FromStr`: ber staður er túlkaður sem `/128`, `staður/forskeyti` er túlkaður sem samsvarandi forskeyti; forskeyti yfir 128 skila `InvalidCidr`. `is_claimable` ákvarðar hvort staður sé ískiljanlegur.

### `Ipv6Route`

Móttökuforskeyti, fyrsti uppruni og metrik. `masked` dálkar móttöku yfir netstað og beygir ótilgreinda fyrsta uppruna í `None`.

### `NetId`

Samgervirðisnetmerki, fer með pakkana í `PktMeta`, til að streymaskipti geti greint net án endurleitni á áhliðum.

### `TunError`

Samningsviðeigandi villur. Bakhlið skilgreinir stjórnkerfisáætlunir sem `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` o.s.frv.; óskilgreinda villur skilast sem `Io`.
