# itun_trait

Milito ya mandhari ya data na mandhari ya udhibadibu ya kadi ya kufikirika ya IPv6 safi.

Vifaa vya nyuma vya jukwaa, injini za usindikaji wa paketini na mitandao ya kufikirika ya kiwango cha juu vyote vinategemea tu aina na sifa zilizoelezwa hapa, hivyo kila tabaka linahitaji kutekelezwa mara moja tu, bila kuhitaji kujua kwamba chini ni Linux TUN, macOS `utun`, Wintun au kifaa cha kufikirika cha kumbukumbu.

Crate hii haina kifaa, hifadhi au mzunguko; haiamri pia jinsi mtandao wa kufikirika unavyotafuta rando.

Majaribio yote ya kisasa yanarudisha `impl Future` safi, yenye orodha ya kukamata `use<..>` ya wazi, pasina `dyn`, future iliyopakwa au vigezo vya `Send`: mzunguko unamwonesha kiini kwa mtiririko wa kazi, future inaweza kubeba mkopo wa `!Send` kwa muda wake wote.

## Uwezo muhimu

### Paketini na vikundi bila kunukuu

`TunPkt` inabaki na nafasi ya kuandika mbele na nyuma ya mzigo: vichwa vya upako, AEAD nonce na lebo ya uthibitisho vinandikwa na kusomwa mahali pamoja; baibiti za mzigo hazisogeshwi.

`TunBatch` hubeba paketini kwa mpangilio wa kufika, na kurejea kutumia vektari ya chini; njia ya kutuma inaita `alloc_one` moja kwa moja kutoka kwenye kundi linaloitokania, bila kugusa kundi hilo wenyewe.

### Mizunguko ya kisasa

`TunQueue` inatoa kutuma na kupokea kwa vikundi. Kupokea linongeza kwenye kikundi kilichopatiwa na aliyeita na kurudisha idadi ya mipya; `Ok(0)` inamaanisha hakuna paketini kwa sasa; kufulia future ya kupokea lazimalinda kikundi kushoto kamili, kwa sababu mzunguko unawasiliana nalo na ishara ya kuzimika.

Kutuma hurudisha idadi ya sehemu za awali ambazo kifaa kimezipoteza kweli; sehemu zilizobaki zinaachwa kwa zama ijayo. Vifaa vya nyuma vinaweza kuunganisha paketini za mto mmoja, hivyo idadi hiyo inaweza kuwa ndogo kuliko idadi ya paketini zilizopatiwa. Kutuma linaliloshindwa linaweza kuwa tayari limelipa sehemu, aliyeita anakusanya kikundi chote, hawezi jaribu tena, ili kuepusha mtoja wa upindi.

### Mandhari ya udhibadibu

`TunCtl` ni kiungo cha usawa cha kiini cha kifaa, `CtlSink` ni lango la kisasa la kutuma ambacho kiini chochote kinaweza kubeba, `CtlCmd` ni seti ya maagizo inayoshirikiwa na wote wawili: kuongeza na kufuta anwani, kuongeza na kufuta njia, usawa wa tafti nzima na ushughulikiaji wa MTU.

- Anwani moja inabaki na awamu moja tu; kufuta hufanya kazi kwa utambulisho wa anwani, kama sehemu tayari haipo inachukuliwa mafanikio.
- Maenezi ya lengo lililodhibiti linabaki na njia moja tu; kufuta hufanya kazi kwa utambulisho, kama tayari haipo inachukuliwa mafanikio pia.
- Mistari iliyoundwa na mfumo wenyewe haianzishwi na usukumo wa picha; kuongeza na kufuta za kawaida pia haziandishi mistari ya mfumo.
- `sync_addr_li` na `sync_route_li` ni usawa wa mfumo mzima: kulinganisha kwa anwani au awamu ya lengo, kutuma tofauti tu. Anwani moja inapoonekana mara kwa mara, maandishi ya mwisho yanashinda; kubadilisha awamu ni kufuta mara moja kuongeza mara moja.
- Ulinganisho wa njia pande zote zinaelekezwa kupitia `norm_route`. Utekelezi wa chaguo-msingi unamficha awamu ya lengo kuwa anwani ya mtandao, na kufyatua chaguo-msingi cha awamu ambacho halijawekwa hadi `None`; Linux pia inafyatua metric `0` kuwa utendaji wa kawaida wa kiini `1024`, hivyo `metric: 0` kwenye Linux inamaanisha utendaji wa kawaida, si kashifeli. Utekelezi lazima uwe idempotent, na `add_route`, `del_route`, `route_li` ziliitumia umbo moja.

### Picha ya mandhari ya udhibadibu

`CtlCache` inahifadhi anwani na njia zilizowekwa kwenye kifaa, ili `TunCtl::addr_li` na `TunCtl::route_li` visitahitaji kusoma kiini kila mara.

Inahakikisha picha na kanuni za utambulisho tu; viito vya mfumo, idempotency ya errno na umbo la kanuni kwa kila jukwaa vinasili kwenye vifaa vya nyuma:

- Anwani moja inabaki na awamu moja tu; kufuta hufanya kazi kwa utambulisho wa anwani, kufuta awamu zote za anwani hiyo.
- Chaguo-msingi maenezi ya lengo linabaki na njia moja tu; njia zilizodhibitiwa za Linux zinatambuliwa kwa awamu ya lengo pamoja na metric, macOS, Windows na vifaa vya kufikirika zinakataa kurudia kwa awamu ya lengo.
- Unaposhuka tafti ya kiini nzima, tofauti sawa tu zinaondolewa, hivyo njia za metric nyingi za lengo moja kwenye kiini bado zinaweza kuona, hadi kifaa cha nyuma kufuta mstari wa zamani.
- Baada ya kufuta anwani, njia zilizoguswa nayo zinaondolewa tu chaguo-msingi cha awamu, mstari wenyewe unabaki.

### Mzunguko wa maisha wa mtandao wa kufikirika

`Vnet` inaamri awamu nne: kuunganisha, kupokea, kutuma-kusaka, na kukabidhi. Kiungo cha udhibadibu hupatiwa kwa kila kito, si kuhifadhiwa kwenye mtandao, hivyo mtandao hauwezi kubeba kiungo kilichozidi maisha ya kifaa.

Chombo cha awamu ya chombo, chombo cha mwisho na MTU zilizoelezwa na `VnetSpec` zinaweza tu kuwa chini ya au sawa na thamani zilizowekwa za `TunCfg`. Uchoraji wa hifadhi ya kupokea unatoka kwa kifaa; `run_pinned` inakataa elezi panene zaidi kabla ya kufungua kifaa, `serve_local` haina `TunCfg` ya kulinganisha, ni ajabu ya aliyeita.

### Maelezo ya paketini na aina za anwani

`PktMeta` imelengwa kuwa chini ya 16 baibiti, inabeba hash ya mto, `NetId`, ukubwa wa GSO, nafasi ya jumla ya uthibitisho na hali. Paketini za GSO zina hali tatu: ushikavu hakuna na jumla ya uthibitisho kamili, ushikavu hakuna lakini jumla ya uthibitisho inasubiriweka, na ushikavu wa sehemu; ushikavu ukipo, nafasi ya jumla ya uthibitisho inatolewa na aina ya ushikavu, `needs_csum` si msingi tena.

`Ipv6Cidr` inabaki na biti za mwenendo wakati wa kuundwa, kwa sababu utangazo wa anwani unapaswa kufikishwa kwenye kiini kama ilivyo; ni `network` na `Ipv6Route::masked` tu zinazotaka mtandao uliofungwa kama utambulisho. `is_claimable` inachunguza anwani tu, inakataa anwani za mfululizo wa mahali pa, mtoaji, mwangaza na usiofafanuliwa; urefu wa awamu anafanywa na aliyeita, vifaa vya nyuma vinarudisha `NotSupported` kwa utangazo huu.

`pref_src` ya `Ipv6Route` inafanya kazi kwenye Linux, macOS; mstari wa mbele wa Windows huna uga huo, anashiriki tofauti za kumbukumbu tu; `metric` inafanya kazi kwenye Linux, Windows, arifa ya njia ya macOS huna uga huo, pia anashiriki tofauti za kumbukumbu tu.

Thamani za chaguo-msingi za `TunCfg` tayari zinaweza kufungua kadi ya mtandao ya IPv6 ya mstari mmoja: MTU 1500, awamu ya chombo 128 baibiti, awamu ya mwisho 32 baibiti, kuchuja kelevari ya mfululizo wa mahali pa na mtoaji, kuwashya `vnet_hdr`. Jina linakabiliwa na herufi, namba, `_`, `-`, `.` ndani ya 15 baibiti, na halikamilishi kwa nukta au nafasi.

## Utekelezi wa chini kabisa

Tekeleza mtandao unaosafisha kikundi cha kupokea tu, na kutoa anwani wakati wa kuunganisha:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Andika anwani ya IPv6 ya kufikirika wakati wa kuunganisha; shindwa huzima mzunguko huu.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Kikundi kinaongezwa tena, mtandao ukifanya kuhifadhi paketini unapaswa kunukuu nayo wenyewe.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Inarudisha 0 hakuna paketini za kutuma; njia ya kutuma inasubiri tukio la kifaa la kisha kusaka tena.
    Ok(0)
  }
}
```

## Kiolesura

### `Vnet`

Lango la kimsingi la mzunguko wa maisha wa mtandao. `on_attach` na `on_detach` ni kufanikiwa kwa chaguo-msingi; `on_tun_rx` na `poll_tun_tx` lazima zitekelezwe. Mzunguko unasaka kupokea na `poll_tun_tx` kwa pamoja; kupokea lilipokamilika kwanza, future ya kutuma inapotezwa, hivyo mtandao unaweza kuweka paketini kwenye kikundi mapema, lakini kila paketini iliyowekwa kwenye kikundi lazima iweze kutumwa peke yake.

### `VnetSpec`

Elezi awamu ya chombo, awamu ya mwisho na urefu wa juu wa paketini zinazohitajika na mtandao. Thamani za chaguo-msingi zinalingana na `TunCfg`.

### `TunQueue`

Mstari wa kifaa. `recv_batch` inaruhusiwa kufukiwa katika awamu ya kusubiri paketini tu; `send_batch` haina uhakika wa kufukiwa, inapotezwa wakati kifaa linachanganywa tu.

### `TunCtl`

Kiungo cha usawa cha udhibadibu. `apply_cmd` inaweka `CtlCmd` kwenye majaribio maalum; `sync_addr_li` na `sync_route_li` zinatoa usawa wa chini kabisa wa tofauti; `norm_route` inaamri umbo ambalo kifaa linahifadhi njia.

### `CtlSink`

Lango la kisasa la kutuma udhibadibu. `submit` inatuma amri moja na kukamilika baada ya kifaa kulizidisha; majaribio mengine ni mabati ya haraka ya vitendo vinavyolingana na `TunCtl`. Usawa wa tafti nzima pia ni usawa wa kifaa chote; mtandao mingi inakabiliwa na kifaa moja inapaswa kuongeza na kufuta moja kwa moja.

### `CtlCache`

Picha ya anwani na njia inayoshirikiwa na vifaa vya nyuma. `addr_li` / `route_li` zinarudisha orodha isiyoandikika iliyopangwa na kufuta kurudia; `replace_addr_li` / `replace_route_li` zinashuka tafti ya kiini nzima; `record_addr` / `forget_addr` zinahakikisha awamu moja kwa utambulisho wa anwani, `addr` inatoa umbo la kwanza la anwani hiyo, `contains_addr` inajibu umbo sahihi linawepo; `record_route` / `forget_route` zinahakikisha njia moja kwa awamu ya lengo, `record_route_at` / `forget_route_at` ni kwa Linux kuwasilisha kwa awamu ya lengo pamoja na metric; `route_other_metric` inatafuta mstari wa zamani wa lengo moja, metric nyingine; `clear_pref_src` inafuta chaguo-msingi cha awamu cha njia zilizoguswa baada ya kufuta anwani. Viito vya mfumo na usindikaji wa errno haviko ndani ya aina hii.

### `CtlCmd`

Enum ya maagizo ya udhibadibu: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Kiolesura cha marekebisho ya mahali pakati ya chombo na mwisho wa paketini moja. Kila shughuli inafanikiwa au kusha paketini isitoge: awamu isiyonastha inarudisha `false` au `None`, haijawi mzigo.

### `TunBatch`

Kikundi cha mpangilio: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` inatumika kuondoa paketini za awali ambazo kifaa kimezipokea.

### `TunCfg`

Mpangilio wa kifaa. `validate` inachunguza MTU ya chini, idadi ya mistari sifuri na uhalali wa jina la mstari kabla ya kufungua; jukwaa bado linaweza kukataa thamani ambazo aina hii inakubali, inaripotiwa na kifaa cha nyuma maalum.

### `Ipv6Cidr`

Anwani pamoja na urefu wa awamu. Inajibu `FromStr`: anwani safi inasomwa kama `/128`, `anwani/awamu` inasomwa kama awamu inayolingana; awamu inayozidi 128 inarudisha `InvalidCidr`. `is_claimable` inajibu anwani inayotangazika.

### `Ipv6Route`

Awamu ya lengo, chaguo-msingi cha awamu na metric. `masked` inamficha lengo kuwa anwani ya mtandao, na kufyatua chaguo-msingi cha awamu ambacho halijawekwa hadi `None`.

### `NetId`

Kumbukumbu ya mtandao wa kufikirika, inanyooka na paketini kwenye `PktMeta`, inaruhusu kasi ya mgawanyo kutofautisha mitandao bila kusoma mzigo tena.

### `TunError`

Kosa la milito linalounganishwa. Vifaa vya nyuma vinarekebia kushindwa kwa mfumo wa uendeshaji kuwa vigeu vya maana kama `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; makosa isiy
