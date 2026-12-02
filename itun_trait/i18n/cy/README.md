# itun_trait

Haen contract plân data a phlân rheoli cerdyn rhwydwaith rhithrol IPv6 pur.

Nid mae cefnffurflun y platfform, peiriant prosesu pethau na rhwydweithiau rhithrol uchaf yn dibynnu ond ar y mathem a throed a ddiffinnir yma; felly dim ond unwaith mae angen gweithredu pob haen, heb orfod gwybod a yw'r haen isaf yn Linux TUN, `utun` macOS, Wintun neu ddyfais efelychu mewn cof.

Nid yw'r crate hwn yn dal dyfais, buffr na rhedfwr, ac nid yw'n rhoi ar gyfer sut mae rhwydweithiau rhithrol yn cyfeirio cyfddyddion.

Mae pob dull anghyson yn dychwelyd `impl Future` ffawr, gyda rhestr dal `use<..>` esboniadol, heb `dyn`, ffwytur pacsiedig na chyfyngiad `Send`: mae'r rhedfwr yn dal craidd ar gyfer pob ffwn yn unigol, ac mae ffwytur yn gallu dal borchym `!Send` am ei holl hyd.

## Galluo craidd

### Pethau a llotiau dim copïo

Mae `TunPkt` yn cadw cyrch ysgrifennadwy o flaen ac o fewn y llwyth: mae penodi cyrch, nonce AEAD a label dilysu i gyd yn cael eu darllen a'u ysgrifennu ar y lle, heb symud eiliyd yr llwyth.

Mae `TunBatch` yn cario pethau mewn trefn cyrraedd, ac yn aildefnyddio'r gwektor is; mae'r llwybr anfon yn galw `alloc_one` yn uniongyrchol i gynyddu o'r pyll sydd wrth gefn i'r lot, heb gyffwrdd â'r pyll ei hun.

### Cilin anghyson

Mae `TunQueue` yn darparu anfon a derbyn mewn lotiau. Mae derbyn yn ychwanegu at y llot a roddwyd gan y cyfwelwr ac yn dychwelyd nifer y newidiadau ar gyfer y sesiwn hon; mae `Ok(0)` yn golygu nad oes pac presennol; rhaid i ganslo'r ffwytur derbyn adael y llot fel yr oedd, gan fod y rhedfwr yn ei bwygo gyda signal difetha.

Mae anfon yn dychwelyd nifer yr eitemoedd rhwym a ddefnyddiwyd go iawn gan y ddyfais; mae'r eitemoedd ar ôl yn aros hyd nes y gylch nesaf. Gall cefnffurf gyfuno pethau o'r un naid, felly gall y nifer hwnny fod yn llai na nifer y pethau a roddwyd. Gall anfon methus fod wedi cynnyddu'n rhannol; dim ond gwahardd y llot gyfan gall y cyfwelwr wneud, heb ailgyrchu, i atal ail anfon.

### Plân rheoli

Mae `TunCtl` yn darpar syncron ar graidd y ddyfais; mae `CtlSink` yn fynedfa gyflwyno anghyson y gall unrhyw graidd ei dal; mae `CtlCmd` yn set o orchymion cyffredin i'r ddau: ychwanegu/neidio cyfeiriadau, ychwanegu/neidio llwybrau, cydbwyso llawn y tabl a dargyfrad MTU.

- Dim ond un rhagosod sydd gan gyfeiriad; mae dileu yn gweithredu ar haen hunaniaeth cyfeiriad, ac mae eitem sydd wedi'i ddileu'n cael ei ystyried yn llwyddiannus.
- Dim ond un llwybr sydd gan rhagosod nodwedd rheoledig; mae dileu yn gweithredu ar haen hunaniaeth, ac mae eitem sydd wedi'i ddileu hefyd yn cael ei ystyried yn llwyddiannus.
- Ni chaffa gerddoriaeth a godir gan y system ei hun ei chrynhoi gan ddileadau sy'n deillio o'r snapshot; ni chaiff ychwanegiadau neu ddileadau arferol ailysgrifennu gerddoriaeth y system.
- Mae `sync_addr_li` a `sync_route_li` yn gyfrif llawn i'r cyfansaith: cymharu yn ôl cyfeiriad neu rhagosod nodwedd, ac dim ond gwahaniaethau yn cael eu cyflenwi. Pan fo'r un cyfeiriad yn ymddangos fwy nag unwaith, mae'r fersiwn olaf yn ennill; newid rhagosod yw dileu unwaith a ychwanegu unwaith.
- Mae cymhariaeth llwybr yn mynd trwy `norm_route` ar y ddwy ochr. Mae'r gweithrediant rhagosodol yn masgu'r rhagosod nodwedd i gyfeiriad y rhwydwaith ac yn plygu ffynhonnell rhagosodol heb ei nodi yn `None`; ar Linux, mae `metric` `0` hefyd yn cael ei blygu yn breswyddiannol rhagosodol y craidd `1024`, felly ar Linux mae `metric: 0` yn golygu preswyddiannol rhagosodol, nid gwenwastr. Rhaid i'r gweithrediant fod yn bwerus ac yn sicrhau bod `add_route`, `del_route`, `route_li` yn defnyddio'r un siâp.

### Snapshot y plân rheoli

Mae `CtlCache` yn cadw cyfeiriadau a llwybrau a osodir ar ddyfais, fel na fydd `TunCtl::addr_li` na `TunCtl::route_li` angen darllen y craidd bob tro.

Mae'n cynnal y snapshot a rheolau hunaniaeth yn unig; mae galwadau system, pwerusrwydd errno a siâp rhagosodol y platfformau yn aros yn y cefnffurf:

- Dim ond un rhagosod sydd gan gyfeiriad; mae dileu yn gweithredu ar haen hunaniaeth cyfeiriad, ac yn glanhau pob siâp rhagosod y cyfeiriad hwnnw.
- Ar rhagosod, dim ond un llwybr sydd gan rhagosod nodwedd; ar Linux mae llwybrau rheoledig yn cael eu gwahaniaethu yn ôl rhagosod nodwedd ynghyd â metric, ar macOS, Windows a dyfais efelychu mae deduplication yn ôl rhagosod nodwedd.
- Pan ddefnyddir y tabl llawn y craidd i'w orchuddio, dim ond eitemau ailadroddus yn union yn cael eu tynnu, felly mae llwybrau â metric niferus ar yr un nodwedd yn y craidd yn dal i'w gweld, nes i'r cefnffurf ddileu'r gerddoriaeth hynaf.
- Ar ôl dileu cyfeiriad, mae llwybrau a lînir ato yn unig yn clanhau'r ffynhonnell rhagosodol; mae'r gerddoriaeth ei hun yn aros.

### Cylch oes rhwydwaith rhithrol

Mae `Vnet` yn pennu pedair cam: ymgyrchu, derbyn pethau, cylchdroi anfon pethau, a dad-ymgyrchu. Mae darpar rheoli yn cael eu pasio fesul galwad yn hytrach na'u cadw yn y rhwydwaith, felly ni all y rhwydwaith dal darpar sydd yn byw hirach na'r ddyfais.

Mae'r cyrch pen a gylch gweithredol a MTU a ddatgelir gan `VnetSpec` yn rhagosod bod yn llai na neu yn hafal i werthoedd y golygydd `TunCfg`. Mae geometreg y buffr derbyn yn cael ei pennu gan y ddyfais; bydd `run_pinned` yn gwrthod datgelyddion eangach cyn agor y ddyfais; nid oes `TunCfg` i `serve_local` gyfrannu at, felly mae'r cyfwelwr yn gyfrifol.

### Disgrifiadau pethau a mathem cyfeiriad

Mae `PktMeta` wedi'i sefydlu'n llai na 16 eiliyd ar y mwyaf, yn cario hash naid, `NetId`, maint segment GSO, safle swm dilysu a chyflwr. Mae pethau GSO mewn tair cyflwr: dim gwthio allan a swm dilysu cyflawn, dim gwthio allan ond swm dilysu yn aros i'w lenwi, gyda gwthio segment; pan fo gwthio allan, mae slot swm dilysu yn cael ei ddeillio o fath y gwthio, ac nid yw `needs_csum` yn awdurdodaeth mwyach.

Mae `Ipv6Cidr` yn cadw bitiau gwestiwr wrth ei adeiladu, gan fod datgelyddion cyfeiriad yn cael eu hanfon at y craidd yn llawn; dim ond `network` a `Ipv6Route::masked` sy'n cymryd y rhwydwaith wedi'i fasgu fel hunaniaeth. Mae `is_claimable` yn gwerthwysu cyfeiriad yn unig, yn gwrthod cyfeiriadau lleol i'r cysylltiad, gwrthdroi, cylch a chyfeiriadau heb eu nodi; mae hyd rhagosod yn cael ei bennu gan y cyfwelwr, ac mae cefnffurflun yn dychwelyd `NotSupported` yn gyson at ddatgelyddion o'r math hwn.

Mae `pref_src` ar `Ipv6Route` yn weithredol ar Linux a macOS; nid oes maes hwnnw ar gerddoriaeth cynsail Windows, mae'n rhannu at wahaniaethau cysgodiad yn unig; mae `metric` yn weithredol ar Linux a Windows, nid oes maes hwnnw ar negeseuon llwybr macOS, yn rhannu at wahaniaethau cysgodiad hefyd.

Mae gwerthoedd rhagosodol `TunCfg` yn ddigonol i agor cerdyn rhwydwaith rhithrol un-gilin IPv6 yn uniongyrchol: MTU 1500, cyrch pen 128 eiliyd, cyrch gylch 32 eiliyd, hidlo sŵn lleol i'r cysylltiad a gwrthdroi, galluogi `vnet_hdr`. Mae enw yn cael ei gyfyngu i lythrennau, rhifau, `_`, `-`, `.` ar hyd 15 eiliyd ar y mwyaf, ac ni chaiff orffen gyda phwynt neu ofod.

## Gweithrediant lleiaf

Gweithredu rhwydwaith sy'n unig yn glanhau lot derbyn pethau, ac yn datgelu cyfeiriad ar ymgyrchu:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Ysgrifennu cyfeiriad IPv6 rhithrol ar ymgyrchu; mae methu yn gorffennu'r gweithrediad presennol.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Fe aildefnyddir y lot; os yw'r rhwydwaith yn dymuno cadw pethau, rhaid iddo eu copïo allan ei hun.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Dychwelyd 0 pan nad oes pethau i'w anfon; mae'r llwybr anfon yn aros am y digwyddiad ddyfais nesaf cyn cylchdroi eto.
    Ok(0)
  }
}
```

## Rhyngwynebau

### `Vnet`

Y fynedfa unig i gylch oes y rhwydwaith. Mae `on_attach` a `on_detach` yn llwyddo yn rhagosodol; rhaid gweithredu `on_tun_rx` a `poll_tun_tx`. Mae'r rhedfwr yn cylchdroi derbyn pethau a `poll_tun_tx` yn gyfoethredol; pan fo derbyn yn gorffen gyntaf, mae'r ffwytur anfon yn cael ei gael, felly gall y rhwydwaith roi pethau yn y lot yn flaenorol, ond rhaid i bob pac eisoes yn y lot fod yn anfonadwy'n annibynnol.

### `VnetSpec`

Datgelu'r cyrch pen, cyrch gylch a hyd pac uchaf mae'r rhwydwaith eu hangen arnynt. Mae gwerthoedd rhagosodol yn gyfadd â `TunCfg`.

### `TunQueue`

Cilin y ddyfais. Gellir canslo `recv_batch` yn unig yn y cam aros pethau; nid yw `send_batch` yn sicrhau diogelwch canslo, dim ond yn cael ei gael wrth ddiffodd y ddyfais.

### `TunCtl`

Darpar rheoli syncron. Mae `apply_cmd` yn anfon `CtlCmd` at ddull penodol; mae `sync_addr_li` a `sync_route_li` yn darparu cyfrif gwahaniaeth lleiaf; mae `norm_route` yn diffinio siâp y llwybr sydd wedi'i gadwe gan y ddyfais.

### `CtlSink`

Ffynhonnell gyflwyno rheoli anghyson. Mae `submit` yn cyflwyno gorchymyn ac yn gwblhau ar ôl i'r ddyfais ei roi ar waith; mae dulliau eraill yn bacsio cyflym o ddarolennu `TunCtl` gyda'r un enw. Mae cydbwyso tabl llawn hefyd yn cyfrif cyfansaith gyfan, a dylid ychwanegu/neidio un wrth un pan fo nifer o rhywweithiau yn rhannu ddyfais unig.

### `CtlCache`

Snapshot cyfeiriad a llwybr cyffredin i gefnffurflun. Mae `addr_li` / `route_li` yn dychwelyd rhestr dim ond darllen wedi'i threfnu a'i chleantu; mae `replace_addr_li` / `replace_route_li` yn orchuddio gyda'r tabl llawn y craidd; mae `record_addr` / `forget_addr` yn cadw un rhagosod yn ôl hunaniaeth cyfeiriad, mae `addr` yn cymryd y siâp cyntaf o'r cyfeiriad hwnnw, mae `contains_addr` yn gwirio a yw siâp union yn bodoli; mae `record_route` / `forget_route` yn cadw un llwybr yn ôl rhagosod nodwedd, mae `record_route_at` / `forget_route_at` ar gyfer Linux i gadw yn ôl rhagosod nodwedd ynghyd â metric; mae `route_other_metric` yn chwilio am gerddoriaeth hynaf ar yr un nodwedd â metric wahanol; mae `clear_pref_src` yn clanhau ffynhonnell rhagosodol llwybrau a lînir ar ôl dileu cyfeiriad. Nid yw galwadau system a throsglwyddo errno o fewn y math hwn.

### `CtlCmd`

Enum orsodion rheoli: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Rhyngwyneb golygu pen a gylch pac unig yn lleol. Mae pob gweithrediad naill ai'n llwyddo neu'n adael y pac fel yr oedd: pan fo cyrch yn annigonol, dychwela `false` neu `None`, heb drin llwyth.

### `TunBatch`

Cynnwys llot wedi'i drefnu: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. Defnyddir `drop_front` i dynnu pethau rhwym a dderbynnodd y ddyfais.

### `TunCfg`

Golygydd y ddyfais. Mae `validate` yn gwirio'r MTU lleiaf, nifer y cilin yn anwedd a dilysrwydd enw'r rhyngwyneb cyn agor; gall y platfform wrthod gwerthoedd a dderbynnir gan y math hwn, a rhoddir gan y cefnffurf penodol.

### `Ipv6Cidr`

Cyfeiriad gydag hyd rhagosod. Mae'n cefnog `FromStr`: mae cyfeiriad ffawr yn cael ei barsoi fel `/128`, `addr/rhagosod` yn cael ei barsoi i'r rhagosod cyfatebol; mae rhagosod dros 128 yn dychwelyd `InvalidCidr`. Mae `is_claimable` yn penderfynu a yw cyfeiriad yn cael ei datgelu.

### `Ipv6Route`

Rhagosod nodwedd, ffynhonnell rhagosodol a metric. Mae `masked` yn masgu'r nodwedd i gyfeiriad y rhwydwaith, ac yn plygu ffynhonnell rhagosodol heb ei nodi yn `None`.

### `NetId`

Nod rhwydwaith rhithrol, yn cael ei gyfrannu at `PktMeta` gyda phac, i gael ei ddefnyddio gan ddarostwng i wahaniaethu rhwydweithiau heb ailbarsoi'r llwyth.

### `TunError`

Gwall contract unedig. Mae cefnffurflun yn mapio methiant y system weithgaredd at amrywiadau semantig fel `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; mae gwallau nad yw'n bosibl eu dosbarthu yn cael eu cadw fel `Io`.
