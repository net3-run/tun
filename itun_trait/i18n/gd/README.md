# itun_trait

Cèad-rèiteachadh slèibhte dàta is slèibhte smachd do chard-àicheilean fhiosaig IPv6 glan.

Tha dorsaichean-platafoim, innleadairean pròiseasaidh-pacaid is lìonraidhean fhiosaig àrd-ìre a' còmhdach seòrsaichean is mearainnean a tha air an mìneachadh an seo a-mhàin; mar sin chan fheum gach slèibhte ach aon uair a chur an gnìomh, gun a bhith a' fios aig a bheil an t-ìomhaigheas aig làr Linux TUN, macOS `utun`, Wintun no uidheim sgeulachd ann an cuimhne.

Chan eil a' chrate seo a' cumail uidheaman, bùfar no cruinne-cè, agus chan eil e a' mìneachd mar a nì lìonraidhean fhiosaig seòladh nan còmhlaichean.

Tha gach dòigh asinkronach a' tilleadh `impl Future` bàrr, le liosta ghabhail `use<..>` soilleir, gun `dyn`, gun fhutirean bogsaichte no gun chumhaichean `Send`: tha an cruinne-cè a' gabhail smachd eadar-ghnèitheach air a' phrìomhaichean gach snàithlean, agus faodas futures iomlan a chumail air iarrtasan `!Send`.

## Comasachd cridhe

### Pacaidean gun chòpachd is batchan

Aig `TunPkt`, tha e a' glèidheadh spàs-sgrìobhaidh mus tèid is an dèidh an luchd: tha cinn-fasgaidh, AEAD nonce is taga-aontachaidh uile air an leughadh 's air an sgrìobhadh ann an àite, chan eil bitichean an luchd air an gluasad.

Aig `TunBatch`, tha e a' toirt pacaidean ann an òrdugh ruith, agus a' cur a' bheactar fo-sheòrsa ri cleachdadh a-rìrist; tha slighe-cur a' gairm `alloc_one` gu dìreach gus àite a roinn bho phòla ris an robh an batch ceangailte, gun a bhith a' bualadh a' phòla fhèin.

### Sreathan asinkronach

Aig `TunQueue`, tha e a' toirt seachad cur is faighinn batch. Cuiridh faighinn pacaidean ris a' bhat a dh'fheuch an gràmar-daoir agus tilleidh e àireamh nan nòran ùra airson an turas seo; `Ok(0)` a' ciallachadh nach eil pacaide sam bith an-dràsta; ma chuireas tu fine do fhuture faighinn, feumaidh an batch a bhith air a chumail mar a bha e, oir ruithidh an cruinne-cè e an aghaidh comharra-stad.

Tilleidh cur àireamh nan artaigilean-a' bheulaigh a chleachd an uidheim fìor; chuirear nan artaigilean a thosaig an dàrna turas. Faodaidh dorsan aonachd phacadan den aon shruth, mar sin 's dòcha gu bheil an àireamh nas lugha na an àireamh phacadan a chaidh a chur a-steach. Ma dh'fhaillig an cur, dh'fhaodadh pàirt a bhith air a chleachdadh thu; chan urrainn don gràmar-daoir ach an batch slàn a chall, chan urrainn ath-thòiseachadh a dhèanamh, gus pàirt-dhà dhualchas a sheachnadh.

### Slèibhte smachd

Is e làimh-sgrìobh sioncronach air a' phrìomhaichean-uidheim a th' ann an `TunCtl`; is e port cur asinkronach a ghabhas aon phrìomhaiche sam bith a chumail a th' ann an `CtlSink`; is e seata-òrdugh a roinneas eadar an dà a th' ann an `CtlCmd`: seòladhan a chur ris no a thoirt air falbh, slighean a chur ris no a thoirt air falbh, cothromachadh iomlan-tàbhailt, is gine MTU.

- Chan urrainn ach aon ro-mhìneachadh a ghabhail aig seòladh; bidh toirt air falbh a' gabhail buaidh a rèir aonad seòlada; ma tha an artagal chan ann an eadhon ann tuilleadh, thathar ga mheas mar bhuaidh.
- Chan urrainn ach aon sheòladh a ghabhail aig aon ro-mhìneachadh-sìthe sinneachd; bidh toirt air falbh a' gabhail buaidh a rèir aonad; ma chan eil ann tuilleadh, thathar ga mheas mar bhuaidh cuideachd.
- Cha tèid loidhnichean a chruthaich an siostam gu faoinneach a thoirt air falbh le toirt air falbh bho bheachd; chan sgrìobh àrdachadh no toirt air falbh àbhaisteach loidhnichean-siostam.
- Tha `sync_addr_li` agus `sync_route_li` a' dèanamh cothromachadh air a' mhacn gu lèir: nì coimeas a rèir seòladh no ro-mhìneachadh-sìthe, chan eil ach eadar-dhealachaidhean a' ghabhail. Ma bheir an aon sheòladh air an aon uair, bhuannaicheas an sgrìobhadh mu dheireadh; atharrachadh ro-mhìneachaidh aon toirt air falbh is aon àrdachadh.
- Bidh coimeas slighe air an dà thaobh a' dol tro `norm_route`. Tha an cur an gnìomh àbhaisteach a' cur ro-mhìneachadh-sìthe a-steach don seòladh-lìonra, is a' cur phrìomh-chuspa neo-shònraichte gu `None`; cuiridh Linux cuideachd metric `0` gu prìomhachas àbhaisteach an tiùca `1024`, mar sin `metric: 0` air Linux a' ciallachadh prìomhachas àbhaisteach, chan e wildcard. Feumaidh an cur an gnìomh a bhith co-ionann, is `add_route`, `del_route`, `route_li` a' cleachdadh an aon chruth.

### Beachd slèibhte smachd

Glèidhidh `CtlCache` seòladhan is slighean stàlaichte aig uidheim, gus nach eil feum air `TunCtl::addr_li` is `TunCtl::route_li` an tiùc a leughadh gach uair.

Chan eil e a' cumail ach am beachd is riaghailtean aonaid; tha gairmean-siostam, co-ionannachd errno is cumann cothromachadh gach platafoim aig dorsan:

- Chan urrainn ach aon ro-mhìneachadh a ghabhail aig seòladh; bidh toirt air falbh a' gabhail buaidh a rèir aonad seòlada, a' falamhachadh gach cruth-ro-mhìneachaidh aig an seòladh sin.
- Mar as trice chan urrainn ach aon sheòladh a ghabhail aig aon ro-mhìneachadh-sìthe; tha slighean sinneachd Linux air an toirt air falbh le ro-mhìneachadh-sìthe is metric, macOS, Windows is uidheaman sgeulachd a' toirt air falbh le ro-mhìneachadh-sìthe.
- Nuair a nì tu sgrìobhadh os cionn a' chùis slàn an tiùca, thèid aonachdan aon-uair a-mhàin a thoirt air falbh; mar sin tha slighean le aon cheangal ach metric eadar-dhealaichte sa thiùc fhathast ri fhaicinn, gus am bi dorsan a' toirt air falbh loidhnichean-a' bheulaigh.
- Aith toirt air falbh seòladh, nì slighean a tha ceangailte ris ach an prìomh-chuspa a fhalamhachadh, ach glèidhear an loidhne fhèin.

### Beatha-lùb lìonra fhiosaig

Mìnichidh `Vnet` ceithir ìomhaighean: ceangal, pacaid-fhaighinn, pacaid-cur roghainn, is dhiollachd. Thèid làimh-sgrìobhan smachd a phasgadh gach gairm seach an glèidheadh san lìonra; mar sin chan urrainn don lìonra làimh-sgrìobh a chumail nas fhaide na beatha an uidheim.

Cha urrainn stòras-cean, stòras-fionn is MTU a mhìnich `VnetSpec` a bhith nas motha na luachan-cumail `TunCfg`. Bidh an uidheim a' deachdadh geòmetraidean bùfar-fhaighinn; faighinn `run_pinned` air mìn-eagras nas leòine mus tèid an uidheim a dh'fhosgail, chan eil `TunCfg` aig `serve_local` airson coimeas, tha an gràmar-daoir a' gabhail freagairt.

### Mìneachadh-pacaid is seòrsaichean-seòladh

Tha `PktMeta` sèimheadh gun a bhith nas motha na 16 bhithe, a' toirt seachad hasa-sruth, `NetId`, meud-roinn GSO, suidheachadh-aotromachd is staid. Tha trì stàidean aig pacaidean GSO: gun earrachadh le aotromachd shlàn, gun earrachadh ach aotromachd ri lìonadh, le roinn-earrachadh; nuair a tha earrachadh ann, bidh sloc-aotromachd air a dhìon seòrsa earrachaidh, chan eil `needs_csum` na àrd-ùdar tuilleadh.

Glèidhidh `Ipv6Cidr` bitichean-cuspaighe aig ùine-cruthachaidh, oir feumaidh mìneachadh-seòladh a ghlacadh sa mhòd air an tiùc; chan eil ach `network` is `Ipv6Route::masked` a' toirt an lìonra le masc mar aonad. Chan eil `is_claimable` ach a' sgrùdadh an seòladh, a' dhiùltadh seòladhan-ceangail, grùpa-sruth, cearc is neo-shònraichte; bidh an gràmar-daoir a' deachdadh fad an ro-mhìneachaidh, is tilleidh dorsan `NotSupported` a-mhàin airson nan mìneachadh sin.

Bidh `pref_src` de `Ipv6Route` a' gabhail buaidh air Linux, macOS; chan eil an raon seo aig loidhnichean-ath-siubhral Windows, chan eil e a' gabhail pàirt ann an eadar-dhealachaidhean-tairmseach ach a-mhàin; bidh `metric` a' gabhail buaidh air Linux, Windows, chan eil an raon seo aig teachdairean-slèibhte macOS, mar an ceudna chan eil ach a' gabhail pàirt ann an eadar-dhealachaidhean-tairmseach.

Faodas luachan-àbhaisteach `TunCfg` aon chard-àicheil IPv6 le sreath-aon a dh'fhosgail gu dìreach: MTU 1500, stòras-cean 128 bhithe, stòras-fionn 32 bhithe, sùghadh torann-cheangail is grùpa-sruth, `vnet_hdr` a chur ann. Chan urrainn don ainm nas motha na 15 bhithe a bhith ann, le litreachan, àireamhan, `_`, `-`, `.` a-mhàin, is chan urrainn dha deireadh le puing no fànachd.

## Cur an gnìomh as lugha

Cruthaich lìonra nach eil a' falamhachadh ach batch-fhaighinn, is a' mìneachadh aon sheòladh aig ùine-ceangail:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Sgrìobh seòladh IPv6 fhiosaig aig ùine-ceangail; ma dh'fhaillig e, cumaidh e an turas seo.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Bidh an batch a' cur ri cleachdadh a-rìrist; ma tha am mìneachadh a' rabhadh pacaid, feumaidh e iomadh a chopaigeachd a-mach fhèin.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Ma tha pacaid ri cur, tilleidh 0; feuchidh slighe-cur gus an ath-thoradh-uidheim gus ath-rògachadh.
    Ok(0)
  }
}
```

## Eataranachd

### `Vnet`

Am pòrt-ineachd aon-aig a' bheatha-lùb lìonra. Tha `on_attach` is `on_detach` a' ciallachadh soirbheachas mar as àbhaist; feumaidh `on_tun_rx` is `poll_tun_tx` a bhith air an cur an gnìomh. Bidh an cruinne-cè a' roghnachadh faighinn is `poll_tun_tx` gu co-ionann; nuair a dh'fhosglas faighinn an toiseach, thèid future-cur a chall, mar sin faodas am lìonra pacaid a chur a-steach don batch ro-luath, ach feumaidh gach pacaide a tha anns a' bhat a bhith ri chur gu sònraichte.

### `VnetSpec`

Mìnich stòras-cean, stòras-fionn is fad-pacaide as motha a tha feumail don lìonra. Tha luachan-àbhaisteach co-ionann ri `TunCfg`.

### `TunQueue`

Sreath-uidheim. Chan eil `recv_batch` ach a' gabhail fine aig ùine-feitheamh-pacaide; chan eil `send_batch` a' gealltainn sàbhailteachd-fine, chan eil ach ga chall nuair a bhrisear an uidheim.

### `TunCtl`

Làimh-sgrìobh smachd sioncronach. Cuiridh `apply_cmd` `CtlCmd` gu dòighean sònraichte; bheir `sync_addr_li` is `sync_route_li` cothromachadh-eadar-dhealachadh as lugha; mìnichidh `norm_route` cruth far an glèidh an uidheim slighean.

### `CtlSink`

Port cur-smachd asinkronach. Cuiridh `submit` aon òrdugh is crìochnaichidh e an dèidh don uidheim a chur an gnìomh; tha dòighean eile na ghine-goirid airson gnìomhan den aon ainm air `TunCtl`. Tha cothromachadh-iamond-tàbhailt cuideachd a' ciallachadh cothromachadh a' mhacn gu lèir; nuair a tha mòran lìonraidhean a' roinn aon uidheim, bu chòir àrdachadh no toirt air falbh a dhèanamh aon ri aon.

### `CtlCache`

Beachd-seòladh is slighe a roinneas dorsan. Tilleidh `addr_li` / `route_li` liostaichean a' chuinge-gu-leughadh air an òrdachadh is air an toirt air falbh; sgrìobhaidh `replace_addr_li` / `replace_route_li` os cionn le taobh-slàn an tiùca; ghabhaidh `record_addr` / `forget_addr` aon ro-mhìneachadh a rèir aonad-seòlada, bheir `addr` a' chiad chruth aig an seòladh sin, dhearbhaich `contains_addr` a bheil an cruth mìn ann; ghabhaidh `record_route` / `forget_route` aon sheòladh a rèir ro-mhìneachadh-sìthe, bheir `record_route_at` / `forget_route_at` don Linux a' gabhail a rèir ro-mhìneachadh-sìthe is metric; lorgaidh `route_other_metric` loidhnichean-a' bheulaigh den aon cheangal le metric eile; falamhaichidh `clear_pref_src` an prìomh-chuspa aig slighean-ceangailte aith toirt air falbh seòladh. Chan eil gairmean-siostam is làimhseachadh-errno san t-seòrsa seo.

### `CtlCmd`

Enum-òrdugh smachd: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Eataranachd-deasachaidh ann-an-àite air cinn is fionn pacaide-aon. Bidh gach gnìomh soirbheachail no a' fàgail a' phacaide neo-atharrachail: nuair nach eil stòras gu leòr, tilleidh `false` no `None`, chan eil e a' gearradh an luchd.

### `TunBatch`

Aonachd-batch òrdaichte: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. Thèid `drop_front` a chleachdadh gus pacaidean-a' bheulaigh a bh' air an tional leis an uidheim a thoirt air falbh.

### `TunCfg`

Cumail-uidheim. Rianachaidh `validate` MTU-as-lugha, àireamh-sreath neo-nul, is dligheachd-ainm-eataranachd mus tèid a fhosgladh; dh'fhaodadh an platafoim luachan a ghabhas an t-seòrsa seo a dhìleant, air an tuairngseachd le dorsan sònraichte.

### `Ipv6Cidr`

Seòladh is fad-ro-mhìneachaidh. Taic `FromStr`: tha seòladh-bàrr air a phar-sèan gu `/128`, tha `addr/prefix` air a phar-sèan gu ro-mhìneachadh co-fhreagarrach; ma tha an ro-mhìneachadh nas motha na 128, tilleidh `InvalidCidr`. Dearbhaichidh `is_claimable` a bheil seòladh ri ghairm.

### `Ipv6Route`

Ro-mhìneachadh-sìthe, prìomh-chuspa is metric. Cuiridh `masked` an ceangal gu seòladh-lìonra le masc, is cuiridh prìomh-chuspa neo-shònraichte gu `None`.

### `NetId`

Aonad-lìonra fhiosaig, a' tighinn a-steach gu `PktMeta` leis a' phacaide, gus am faigh an roinnidheachd lìonraidhean a' toirt air falbh gun ath-phar-sèan an luchd.

### `TunError`

Mearachd-cèad-rèiteach aon. Cuiridh dorsan mealladh-siostam-obrachaidh gu seòrsaichean-brìogha mar `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; mairidh mearachdan nach eil ri roinn mar `Io`.
