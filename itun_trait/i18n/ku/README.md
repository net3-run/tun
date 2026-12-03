# itun_trait

Qata peymanê ya rûyê daneyê û rûyê kontrolê yê karta torê ya virtual a IPv6-ya saf.

Backenda platformê, motora pêvajoyê ya pakêtan û tora virtual a qata jorîn tenê bi cure û traitên li vir hatine diyarkirin ve girêdayî ne, ji ber vê yekê her qat tenê carekê were bicihkirin, û ne hewce ye ku zanibe binî Linux TUN, macOS `utun`, Wintun an amûra simülasyona bîrê ye.

Ev crate ne xwediyê amûr, tampon an runtime e, û ne jî diyar dike ka tora virtual çawa aliyê din navnîşan dike.

Hemû metodên asînkron `impl Future`-ya tazî vedigerînin, bi lîsteya girtinê ya eşkere `use<..>`, bê `dyn`, future-ya boxkirî an sînora `Send`: runtime core bi awayekî taybet ji bo her threadê digire, future dikare bi tevahî deynên `!Send` bigire.

## Şiyanên bingehîn

### Pakêt û koma bê kopî

`TunPkt` li berî û piştî bargirê qadeke nivîsbar vedihewîne: serê pêçanê, AEAD nonce û nîşana rastandinê hemû li cihê xwe tên xwendin û nivîsandin, byteyên bargirê nayên guhastin.

`TunBatch` pakêtan li gorî rêza hatina wan digire û vektora binî ji nû ve bi kar tîne; rêya şandinê rasterast `alloc_one` ji hewza ku kom jê ye bikar tîne, bi hewzê bi xwe re têkilî nake.

### Rêza asînkron

`TunQueue` wergirtin û şandina bi kom pêşkêş dike. Wergirtin li koma ku ji aliyê banger ve hatî şandin zêde dike û hejmara nû ya vê carê vedigerîne; `Ok(0)` tê wateya ku niha pakêt tune; betalkirina future-ya wergirtinê divê kom wek xwe bihêle, ji ber ku runtime wê bi sînyala rawestandinê re dike pêşbaziyê.

Şandin hejmara tomarên pêşiyê yên ku amûr bi rastî xerckiriye vedigerîne, tomarên mayî ji bo gerra din dimînin. Backend dikare pakêtên heman herikê bike yek, ji ber vê yekê ev jimare dikare ji jimara pakêtên hatine şandin kêmtir be. Têkçûna şandinê dibe ku berê hin tiştan xerckiribe; banger tenê dikare tevahiya komê bavêje, nikare dîsa biceribîne, ji bo ku dubare nekeve ser xetê.

### Rûyê kontrolê

`TunCtl` destika hevdem li ser navika amûrê ye, `CtlSink` devê şandina asînkron e ku dikare li her navikê were girtin, `CtlCmd` koma fermanan e ku her du jî bi kar tînin: zêdekirin û rakirina navnîşanan, zêdekirin û rakirina rêçikan, hevdemkirina tevahî tabloyê û guheztina MTU.

- Ji bo navnîşanekê tenê yek pêşgir tê girtin; rakirin li gorî nasnameya navnîşanê dixebite, û heke tomar tune be wek serkeftî tê hesibandin.
- Ji bo pêşgirek armancê ya birêvebirî tenê yek rêçik tê girtin; rakirin li gorî nasnameyê dixebite, û ya nema heye jî wek serkeftî tê hesibandin.
- Rêzên ku pergalê bi xwe ava kiriye bi jêbirinên ji snapshotê derketî nayên rakirin; zêdekirin û jêbirina normal jî rêzên pergalê naguherînin.
- `sync_addr_li` û `sync_route_li` lihevkirina tevahiya makîneyê ne: li gorî navnîşan an pêşgira armancê berawird dikin û tenê cudahiyan dişînin. Dema heman navnîşan dubare xuya bibe, nivîsîna dawî serkeftî ye; guheztina pêşgirê yek rakirin û yek zêdekirin e.
- Berawirdkirina rêçikan her du alî jî di `norm_route` re derbas dibin. Pêkanîna xwerû pêşgira armancê bi maskê vediguhêze navnîşana torê û çavkaniya bijarte ya nediyarkirî dike `None`; Linux wekî din metric `0` dike pêşîniya xwerû ya kernelê `1024`, ji ber vê yekê `metric: 0` li ser Linuxê pêşîniya xwerû nîşan dide, ne wildcard. Pêkanî divê îdempotent be û bihêle `add_route`, `del_route`, `route_li` heman formê bi kar bînin.

### Snapshot a rûyê kontrolê

`CtlCache` navnîşan û rêçikên sazkirî yên amûrekê tomar dike, da ku `TunCtl::addr_li` û `TunCtl::route_li` ne hewce bike her carê kernelê bixwînin.

Ew tenê snapshot û qaîdeyên nasnameyê diparêze; bangekên pergalê, îdempotensiya errno û formên normalîzekirî yên her platformê li backendê dimînin:

- Ji bo navnîşanekê tenê yek pêşgir tê girtin; rakirin li gorî nasnameya navnîşanê dixebite û hemû formên pêşgirê yên wê navnîşanê paqij dike.
- Bi xwerû ji bo pêşgirek armancê tenê yek rêçik tê girtin; rêçikên birêvebirî yên Linuxê bi pêşgira armancê û metric tên cudakirin, macOS, Windows û amûrên simülasyonê li gorî pêşgira armancê dubareyan radikin.
- Dema bi tevahiya tabloya kernelê were nixûmandin, tenê tiştên bi temamî dubare tên rakirin; ji ber vê yekê rêçikên bi heman armancê û çend metric di kernelê de hîn jî xuya dibin, heta backend rêzên kevn jêbibe.
- Piştî rakirina navnîşanê, rêçikên ku pê ve girêdayî ne tenê çavkaniya bijarte paqij dikin, rêz bi xwe dimîne.

### Çerxa jiyanê ya tora virtual

`Vnet` çar qonaxan diyar dike: daliqandin, wergirtina pakêtan, pêlkirina şandina pakêtan û rakirin. Destika kontrolê di her bangekê de tê şandin û di torê de nayê parastin; ji ber vê yekê tor nikare destikekê ji temenê amûrê dirêjtir bigire.

Rezerva serî, rezerva paşiyê û MTU yên ku `VnetSpec` radigihîne divê tenê ji nirxên sazkirina `TunCfg` kêmtir an wekhev bin. Geometriya tampona wergirtinê ji aliyê amûrê ve tê diyarkirin; `run_pinned` berî vekirina amûrê daxuyaniyên firehtir red dike, `serve_local` ti `TunCfg` ji bo berawirdkirinê tune ye û berpirsiyarî li ser banger e.

### Danasîna pakêtê û cureyên navnîşanê

`PktMeta` bi sabitî ji 16 byteyan zêdetir nabe û hash a herikê, `NetId`, mezinahiya beşa GSO, cih û rewşa checksumê digire. Pakêtên GSO sê rewşan hene: bê offload û checksum temam, bê offload lê checksum li bendê, û bi offloada beşkirinê; dema offload hebe, cihê checksumê ji cureya offloadê tê derxistin, `needs_csum` êdî desthilatdar nîne.

`Ipv6Cidr` bitên hostê yên dema avakirinê diparêze, ji ber ku daxuyaniya navnîşanê divê wek xwe biçe kernelê; tenê `network` û `Ipv6Route::masked` tora maskekirî wek nasname digirin. `is_claimable` tenê navnîşanê kontrol dike û navnîşanên link-local, multicast, loopback û nediyarkirî red dike; dirêjahiya pêşgirê ji aliyê banger ve tê dadmendin, backend ji bo van daxuyaniyan bi yekdengî `NotSupported` vedigerîne.

`pref_src` a `Ipv6Route` li ser Linux û macOSê dixebite; rêza pêşvebirina Windowsê ev qad tune ye û tenê di cudahiya cacheyê de beşdar dibe; `metric` li ser Linux û Windowsê dixebite; peyama rêçikê ya macOSê ev qad tune ye û bi heman awayî tenê di cudahiya cacheyê de beşdar dibe.

Nirxên xwerû yên `TunCfg` jixwe dikarin rasterast karta torê ya IPv6-ya yek dorê vekin: MTU 1500, rezerva serî 128 byte, rezerva paşiyê 32 byte, fîlterkirina dengê link-local û multicast, û çalakkirina `vnet_hdr`. Nav bi tîp, hejmar, `_`, `-`, `.` û di nav 15 byteyan de sînordar e, û nikare bi xal an valahiyê biqede.

## Pêkanîna herî kêm

Toreyek pêk bîne ku tenê koma wergirtina pakêtan paqij dike û dema daliqandinê navnîşanekê radigihîne:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Dema daliqandinê navnîşana IPv6-ya virtual binivîse; têkçûn vê cara xebitandinê bi dawî dike.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Kom ji nû ve tê bikar anîn; heke tor bixwaze pakêtan biparêze divê bi xwe wan kopî bike derve.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Dema pakêta li bendê tune be 0 vedigerîne; rêya şandinê heta bûyera din a amûrê disekine û dûv re pêl dike.
    Ok(0)
  }
}
```

## Navrû

### `Vnet`

Yekane deriyê têketinê yê çerxa jiyanê ya torê. `on_attach` û `on_detach` bi xwerû serkeftî ne; `on_tun_rx` û `poll_tun_tx` divê bêne pêkanîn. Runtime wergirtin û `poll_tun_tx` bi hevdemî pêl dike; dema wergirtin pêşî qediya, future-ya şandinê tê avêtin, ji ber vê yekê tor dikare pakêtan berê xe komê, lê divê her pakêta ku ketiye komê bi tenê were şandin.

### `VnetSpec`

Rezerva serî, rezerva paşiyê û dirêjahiya herî zêde ya pakêtê ya ku tor hewce dike radigihîne. Nirxên xwerû bi `TunCfg` re yek in.

### `TunQueue`

Rêza amûrê. `recv_batch` tenê di qonaxa li benda pakêtan de destûr dide betalkirinê; `send_batch` ewlehiya betalkirinê garantî nake û tenê dema amûr were hilweşandin tê avêtin.

### `TunCtl`

Destika kontrola hevdem. `apply_cmd` `CtlCmd` ji bo metodên taybet belav dike; `sync_addr_li` û `sync_route_li` lihevkirina cudahiya herî kêm pêşkêş dikin; `norm_route` forma ku amûr rêçikan tê de diparêze diyar dike.

### `CtlSink`

Devê şandina kontrola asînkron. `submit` fermanekê dişîne û piştî ku amûr wê bicîh anî temam dibe; metodên din pêçanên bilez in ji bo xebatên heman nav ên `TunCtl`. Hevdemkirina tevahiya tabloyê jî lihevkirina tevahiya amûrê ye; dema çend tor amûrekê parve dikin divê yek bi yek zêde û jêbirinê bikin.

### `CtlCache`

Snapshot a navnîşan û rêçikan a hevpar a backendê. `addr_li` / `route_li` lîsteyek tenê-xwendinê ya rêzkirî û bê dubare vedigerînin; `replace_addr_li` / `replace_route_li` bi tevahiya tabloya kernelê deynin şûna wan; `record_addr` / `forget_addr` li gorî nasnameya navnîşanê yek pêşgirê diparêzin, `addr` forma yekem a wê navnîşanê digire, `contains_addr` kontrol dike ka forma tam heye; `record_route` / `forget_route` li gorî pêşgira armancê yek rêçikê diparêzin, `record_route_at` / `forget_route_at` ji bo Linuxê ne ku li gorî pêşgira armancê û metricê biparêzin; `route_other_metric` rêzên kevn ên bi heman armancê û metricê din digere; `clear_pref_src` piştî rakirina navnîşanê çavkaniya bijarte ya rêçikên girêdayî paqij dike. Bangekên pergalê û rêveberiya errno di vê cureyê de nin.

### `CtlCmd`

Enûmera fermanên kontrolê: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Navrûya guherandina ser û paşiyê ya pakêtekê li cihê xwe. Her çalakî an serkeftî ye an jî pakêt wek xwe dimîne: dema rezerva kêm be `false` an `None` vedigerîne û bargir nayê qutkirin.

### `TunBatch`

Kapasîteya komê ya rêzkirî: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` ji bo rakirina pakêtên pêşiyê yên ku amûrê berê wergirtine tê bikar anîn.

### `TunCfg`

Sazkirina amûrê. `validate` berî vekirinê MTU-ya herî kêm, ne-sifirbûna hejmara rêzan û destûrbûna navê navrûyê kontrol dike; dibe ku platform hîn jî nirxên ku ev cureyê qebûl dike red bike û ev ji aliyê backendê taybet ve tê ragihandin.

### `Ipv6Cidr`

Navnîşan û dirêjahiya pêşgirê. `FromStr` piştgirî dike: navnîşana tazî wek `/128` tê parsekirin, `addr/prefix` wek pêşgira têkildar tê parsekirin; heke pêşgir ji 128ê zêdetir be `InvalidCidr` vedigerîne. `is_claimable` dadbar dike ka navnîşan dikare were daxuyandin.

### `Ipv6Route`

Pêşgira armancê, çavkaniya bijarte û metric. `masked` armancê bi maskê vediguhêze navnîşana torê û çavkaniya bijarte ya nediyarkirî dike `None`.

### `NetId`

Nasnameya tora virtual, bi pakêtê re dikeve `PktMeta`, da ku dabeşker bêyî ku bargir dubare parse bike toran cuda bike.

### `TunError`

Çewtiya yekgirtî ya peymanê. Backend têkçûnên pergala xebitandinê nexşe dike bo varyantên wateyî yên wek `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; çewtiyên ku nayên senifandin wek `Io` dimînin.
