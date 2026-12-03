# itun_trait

Ciseal conartha phlána sonraí agus phlána rialaithe NIC fhíorúil IPv6.

Ní bhraitheann cúlscoire an ardáin, inneall próiseála na bpacáistí agus an líonra fíorúil uachtarach ach amháin ar na cineálacha agus na tréithe a shainmhínítear anseo, mar sin ní gá do gach ciseal ach a chur i bhfeidhm uair amháin, gan gá a bheith ar eolas acu an é Linux TUN, macOS `utun`, Wintun nó gléas ionsamhlaithe cuimhne atá sa bhunús.

Ní choinníonn an crate seo gléas, maolán ná am rite, agus ní shonraíonn sé conas a dhíríonn an líonra fíorúil ar a phiaraí.

Filleann gach modh async `impl Future` lom, le liosta gabhála `use<..>` follasach, gan `dyn`, future bosctha ná srian `Send`: coinníonn an t-am rite croí go heisiach de réir snáithe, agus is féidir leis an future iasachtaí `!Send` a choinneáil ar feadh na tréimhse iomláine.

## Príomhchumais

### Pacáistí agus baiscí gan chóipeáil

Coinníonn `TunPkt` spás inscríofa roimh agus i ndiaidh an phálasta: déantar an ceanntásc ionchapsúcháin, an nonce AEAD agus an chlib fhíordheimhnithe a léamh agus a scríobh in situ, agus ní aistrítear bearta an phálasta.

Iompraíonn `TunBatch` pacáistí in ord teachta agus athúsáideann sé an veicteoir bunúsach; glaonn an cosán seolta go díreach ar `alloc_one` chun leithdháileadh ón linn lena mbaineann an bhaisc, gan teagmháil leis an linn féin.

### Scuainí async

Soláthraíonn `TunQueue` seoladh agus fáil ina mbaiscí. Cuireann fáil le baisc a sheoltar isteach ón nglaoiteoir agus filleann sé líon na gcinn a cuireadh leis an uair seo; ciallaíonn `Ok(0)` nach bhfuil aon phacáistí ann faoi láthair; má chuirtear future fála ar ceal, caithfidh an bhaisc fanacht mar atá, mar go gcuireann an t-am rite in iomaíocht í le comhartha múchta.

Filleann seoladh líon na n-iontrálacha tosaigh a d'ídigh an gléas i ndáiríre; fágtar na cinn atá fágtha don chéad bhabhta eile. Is féidir leis an gcúlscoire pacáistí den sruth céanna a chónascadh, mar sin d'fhéadfadh an líon a bheith níos lú ná an líon a seoladh isteach. D'fhéadfadh go n-ídítear go páirteach i dteip seolta; ní féidir leis an nglaoiteoir ach an bhaisc iomlán a thréigean, ní féidir iarracht a dhéanamh arís, chun seoladh dúblach a sheachaint.

### Plána rialaithe

Is láimhseáil shioncronach ar chroí an ghléis é `TunCtl`; is calafort aighneachta async é `CtlSink` is féidir le haon chroí a choinneáil; is tacar treoracha comhroinnte é `CtlCmd`: cuir leo/ bain de sheoltaí, cuir leo/ bain de bhealaí, sioncronú tábla iomlán agus coigeartú MTU.

- Ní choinnítear ach réimír amháin in aghaidh seolta; bíonn éifeacht ag scriosadh de réir aitheantais seolta, agus measfar rath é mura bhfuil an iontráil ann cheana.
- Ní choinnítear ach bealach amháin in aghaidh réimíre chinn scríbe faoi bhainistiú; bíonn éifeacht ag scriosadh de réir aitheantais, agus measfar rath é freisin mura bhfuil sé ann cheana.
- Ní thugtar na rónta a chruthaíonn an córas é féin leo i scriosadh díorthaithe ó léargas; ní athscríobhann gnáthchur leis agus gnáthbhaint de rónta an chórais ach an oiread.
- Is réiteach ar an ngléas iomlán iad `sync_addr_li` agus `sync_route_li`: déantar comparáid de réir seolta nó réimíre chinn scríbe, agus ní sheoltar ach na difríochtaí. Má thagann an seoladh céanna chun cinn arís, buaigh an litriú deireanach; is é athrú réimíre scriosadh amháin móide cur leis amháin.
- Téann an dá thaobh de chomparáid na mbealaí trí `norm_route`. Mascann an cur i bhfeidhm réamhshocraithe an réimír chinn scríbe go dtí an seoladh líonra, agus filltear foinse thosaíochta neamhshonraithe go `None`; ar Linux, filltear méadrach `0` freisin go dtí tosaíocht réamhshocraithe an eithne `1024`, mar sin ciallaíonn `metric: 0` ar Linux an tosaíocht réamhshocraithe, ní saoróg. Caithfidh an cur i bhfeidhm a bheith idempotent, agus caithfidh `add_route`, `del_route` agus `route_li` an fhoirm chéanna a úsáid.

### Léargas ar an bplána rialaithe

Coinníonn `CtlCache` seoltaí agus bealaí suiteáilte gléis amháin, ionas nach gá do `TunCtl::addr_li` agus `TunCtl::route_li` an eithne a léamh gach uair.

Ní choinníonn sé ach an léargas agus na rialacha aitheantais; fág tarraingt an chórais, idempotentacht errno agus foirm normalaithe gach ardáin ag an gcúlscoire:

- Ní choinnítear ach réimír amháin in aghaidh seolta; bíonn éifeacht ag scriosadh de réir aitheantais seolta, agus glantar gach foirm réimíre den seoladh sin.
- De réir réamhshocraithe, coinnítear bealach amháin in aghaidh gach réimíre chinn scríbe; déantar idirdhealú idir bealaí faoi bhainistiú Linux de réir réimír chinn scríbe móide méadrach; déantar bealaí macOS, Windows agus gléasanna ionsamhlaithe a dhíbhe de réir réimír chinn scríbe.
- Nuair a fhorluítear le tábla iomlán an eithne, ní bhaintear ach na míreanna atá dúbláilte go hiomlán, mar sin tá bealaí a bhfuil an ceann scríbe céanna acu agus méadrach éagsúil fós le feiceáil san eithne go dtí go scriosann an cúlscoire na seanrónta.
- Tar éis seoladh a scriosadh, ní ghlantar ach an fhoinse thosaíochta sna bealaí a bhí greamaithe de; fanann an ró féin.

### Timthriall saoil an líonra fhíorúil

Sainmhíníonn `Vnet` ceithre chéim: ceangal, fáil, vótaíocht seolta agus dícheangal. Seoltar an láimhseáil rialaithe isteach de réir an ghlao seachas í a stóráil sa líonra, mar sin ní féidir leis an líonra láimhseáil a choinneáil níos faide ná saolré an ghléis.

Ní féidir le ceanntásc roimhe, eireaball roimhe agus MTU a dhearbhaíonn `VnetSpec` a bheith ach níos lú ná nó cothrom le luachanna cumraíochta `TunCfg`. Cinneann an gléas céimseata an mhaoláin fála; diúltaíonn `run_pinned` do dhearbhuithe níos leithne sula n-osclaítear an gléas; níl aon `TunCfg` ag `serve_local` le comparáid a dhéanamh, agus is faoin nglaoiteoir atá sé.

### Cur síos ar phacáistí agus cineálacha seoltaí

Tá `PktMeta` socraithe ag 16 beart ar a mhéad, agus iompraíonn sé hais srutha, `NetId`, méid mhíre GSO, suíomh agus stádas an tsuimeála. Tá trí stádas ag pacáistí GSO: gan uaslódáil agus suimeáil iomlán, gan uaslódáil ach suimeáil ar feitheamh, agus le huaslódáil deighilte; nuair a bhíonn uaslódáil ann, díorthaítear sliotán na suimeála ón gcineál uaslódála, agus ní bhíonn `needs_csum` údarásach a thuilleadh.

Coinníonn `Ipv6Cidr` na bearta óstacha a bhí ann nuair a cruthaíodh é, mar caithfear an dearbhú seolta a sheoladh chuig an eithne mar atá; ní dhéanann ach `network` agus `Ipv6Route::masked` an líonra maisc a mheas mar aitheantas. Ní sheiceálann `is_claimable` ach an seoladh, agus diúltaíonn sé do sheoltaí nasc-áitiúla, ilchraolta, lúbthacha agus neamhshonraithe; is faoin nglaoiteoir fad an réimír a mheas, agus filleann an cúlscoire `NotSupported` go haonfhoirmeach do na dearbhuithe seo.

Bíonn éifeacht ag `pref_src` i `Ipv6Route` ar Linux agus macOS; níl an réimse sin ag rónta cur ar aghaidh Windows, agus ní ghlacann sé páirt ach i ndifríocht an taisce; bíonn éifeacht ag `metric` ar Linux agus Windows; níl an réimse sin i dteachtaireachtaí bealaigh macOS, agus mar an gcéanna ní ghlacann sé páirt ach i ndifríocht an taisce.

Is féidir le réamhshocruithe `TunCfg` cárta líonra IPv6 aon scuaine a oscailt go díreach: MTU 1500, ceanntásc roimhe 128 beart, eireaball roimhe 32 beart, nasc-áitiúil agus torann ilchraolta a scagadh, agus `vnet_hdr` a chumasú. Tá an t-ainm teoranta do litreacha, digití, `_`, `-` agus `.` faoi 15 bheart, agus ní féidir leis críochnú le ponc ná le spás.

## Cur i bhfeidhm íosta

Cuir líonra i bhfeidhm nach ndéanann ach an bhaisc fála a ghlanadh, agus a dhearbhaíonn seoladh amháin agus é ag ceangal:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Scríobhtar seoladh IPv6 fíorúil agus an gléas á cheangal; cuirfidh teip deireadh leis an rith seo.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Athúsáidfear an bhaisc; má theastaíonn ón líonra pacáistí a choinneáil, caithfidh sé iad a chóipeáil amach é féin.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Filleann 0 nuair nach bhfuil aon phacáistí le seoladh; fanann an cosán seolta go dtí an chéad imeacht eile ón ngléas sula ndéantar vótaíocht arís.
    Ok(0)
  }
}
```

## Comhéadan

### `Vnet`

Is é an t-aon iontráil do thimthriall saoil an líonra é. Éiríonn le `on_attach` agus `on_detach` de réir réamhshocraithe; caithfear `on_tun_rx` agus `poll_tun_tx` a chur i bhfeidhm. Déanann an t-am rite vótaíocht chomhthreomhar ar fháil agus ar `poll_tun_tx`; má chríochnaíonn an fháil ar dtús, caitear an future seolta amach, mar sin is féidir leis an líonra pacáistí a chur sa bhaisc go luath, ach caithfidh gach pacáiste a cuireadh sa bhaisc a bheith in-seolta go leithleach.

### `VnetSpec`

Dearbhaíonn sé an ceanntásc roimhe, an t-eireaball roimhe agus an fad pacáiste is mó a theastaíonn ón líonra. Tá na réamhshocruithe mar an gcéanna le `TunCfg`.

### `TunQueue`

Scuaine an ghléis. Ní cheadaítear `recv_batch` a chur ar ceal ach amháin le linn na céime feithimh do phacáistí; ní ráthaítear go mbeidh `send_batch` sábháilte ó thaobh cealaithe de, agus ní chaithtear é ach nuair a dhéantar an gléas a dhíchóimeáil.

### `TunCtl`

Láimhseáil shioncronach rialaithe. Seolann `apply_cmd` `CtlCmd` chuig na modhanna nithiúla; soláthraíonn `sync_addr_li` agus `sync_route_li` réiteach íosta difríochtaí; sainmhíníonn `norm_route` an fhoirm ina gcoinníonn an gléas bealaí.

### `CtlSink`

Calafort aighneachta rialaithe async. Cuireann `submit` treoir amháin isteach agus críochnaíonn sé tar éis don ghléas í a chur i bhfeidhm; is gearrchumhdaigh iad na modhanna eile ar oibríochtaí den ainm céanna ar `TunCtl`. Is réiteach ar an ngléas iomlán é sioncronú tábla iomlán freisin; nuair a roinneann líonraí iomadúla gléas amháin, ba cheart cur leis agus baint de a dhéanamh treoir ar threoir.

### `CtlCache`

Léargas ar sheoltaí agus ar bhealaí a roinneann na cúlscoirí. Filleann `addr_li` / `route_li` liosta inléite atá sórtáilte agus díbeartha; forluíonn `replace_addr_li` / `replace_route_li` le tábla iomlán an eithne; coinníonn `record_addr` / `forget_addr` réimír amháin de réir aitheantais seolta, tógann `addr` an chéad chruth den seoladh sin, agus seiceálann `contains_addr` an bhfuil an chruth bheacht ann; coinníonn `record_route` / `forget_route` bealach amháin de réir réimír chinn scríbe, agus soláthraítear `record_route_at` / `forget_route_at` do Linux chun bealaí a chothabháil de réir réimír chinn scríbe móide méadrach; aimsíonn `route_other_metric` seanró a bhfuil an ceann scríbe céanna aige agus méadrach eile; glanann `clear_pref_src` foinse thosaíochta na mbealaí greamaithe tar éis seoladh a scriosadh. Níl láimhseáil glao córais ná errno laistigh den chineál seo.

### `CtlCmd`

Áireamh treoracha rialaithe: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Comhéadan in-situ chun ceann agus eireaball pacáiste amháin a chur in eagar. Éiríonn le gach oibríocht nó fanann an pacáiste gan athrú: filleann sé `false` nó `None` nuair nach bhfuil dóthain spáis curtha ar leataobh, agus ní ghearrfar an pálasta.

### `TunBatch`

Coimeádán baiscí ordaithe: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. Úsáidtear `drop_front` chun na pacáistí tosaigh atá fáighte ag an ngléas a bhaint.

### `TunCfg`

Cumraíocht an ghléis. Seiceálann `validate` an MTU íosta, go bhfuil líon na scuainí neamh-nialasach agus go bhfuil ainm an chomhéadain bailí sula n-osclaítear é; d'fhéadfadh an t-ardán luachanna a ghlacann an cineál seo a dhiúltú fós, agus is é an cúlscoire nithiúil a thuairisceoidh é.

### `Ipv6Cidr`

Seoladh móide fad réimíre. Tacaíonn sé le `FromStr`: déantar seoladh lom a pharsáil mar `/128`, agus déantar `addr/prefix` a pharsáil mar an réimír chomhfhreagrach; má sháraíonn an réimír 128, filleann `InvalidCidr`. Cinneann `is_claimable` an féidir an seoladh a dhearbhú.

### `Ipv6Route`

Réimír chinn scríbe, foinse thosaíochta agus `metric`. Mascann `masked` an ceann scríbe go dtí an seoladh líonra, agus filltear foinse thosaíochta neamhshonraithe go `None`.

### `NetId`

Aitheantas líonra fíorúil, a théann isteach in `PktMeta` leis an bpacáiste, ionas gur féidir leis an roinnteoir idirdhealú a dhéanamh idir líonraí gan an pálasta a pharsáil arís.

### `TunError`

Earráid aonaithe an chonartha. Déanann an cúlscoire teipeanna an chórais oibriúcháin a mhapáil go dtí na malairtí séimeantacha `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` srl.; coinnítear earráidí nach féidir a aicmiú mar `Io`.
