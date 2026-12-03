# itun_win

Fàinne cuimhne cho-roinnte Wintun Windows agus cùl-chrìochnaich smachd IP Helper.

Bidh e a' luchdadh `wintun.dll` gu dinamigeach, a' ceangal tachartas leughaidh ri drochaid feitheimh pacaidean IOCP aig `hio`, agus a' dèanamh aon leth-bhreac riatanach eadar an fhàinne cho-roinnte agus pacaichean a' chruinneachaidh.

Bidh am plèana smachd a' gairm IP Helper a rèir LUID na h-eadar-aghaidh, a' suidheachadh MTU, a' cur dheth lorg dùbailte sheòlaidhean, agus a' riaghladh sheòlaidhean agus shlighean IPv6.

## Measadh coileanaidh

${ ./bench.md }

## Prìomh-chomasan

### Ceangal dinamigeach ri Wintun

Bidh `Wintun` a' luchdadh an leabharlainn air a' chiad chleachdadh agus a' fuasgladh gach puing inntrigidh; chan eil an t-slighe theth a' gairm ach puingean-gnìomh.

Òrdugh luchdaidh àbhaisteach:

1. An t-slighe a shònraicheas an caochladair àrainneachd `ITUN_WINTUN_DLL`.
2. `wintun.dll` san aon phasgan ris an fhaidhle so-ghnìomhaichte.
3. Òrdugh lorg àbhaisteach an t-siostaim.

Tha a' chiad dà cheum air an cur an gnìomh an toiseach gus nach faigh nichean `PATH` droch-mhiannach grèim air an DLL le ainm lom; nuair a dh'fheumas tu an lorg àbhaisteach a sheachnadh gu tur, bu chòir don chleachdadh an caochladair àrainneachd a shuidheachadh no an DLL a chur ri taobh an fhaidhle so-ghnìomhaichte.

Ma tha inneal-gleusta den aon ainm ann mu thràth, fosglaichidh e e; mur eil, cruthaichidh e e; tha GUID an inneal-gleusta a' tighinn bhon ainm, agus tha an dearbh-aithne a' fuireach seasmhach às deidh ath-thòiseachadh.

Chan eil aig Wintun ach aon phaidhir fhàinne cho-roinnte gach inneal-gleusta, mar sin ge bith dè an `queue_cnt` a thèid a rèiteachadh, cha d'fhosgailear ach aon chiutha; bidh an ioma-chridhe air a sgaoileadh a-mach leis an t-sreath àrd a rèir haisidh srutha. Chan eil cead ach aon seisean gach inneal-gleusta; ma dh'fhosglas pròiseas eile inneal-gleusta den aon ainm, tillidh `AlreadyExists`.

### Gabhail phacaidean

Bidh `WinTunQueue` a' gabhail phacaichean bhon fhàinne ghabhail, a' parsadh agus a' sìoladh IPv6, an uairsin a' dèanamh leth-bhreac gu paca a' chruinneachaidh, agus a' leigeil a-mach sliot an fhàinne sa bhad.

Nuair a tha an fhàinne falamh, thèid tachartas read-wait an t-seisein a thoirt do dhrochaid feitheimh pacaidean IOCP aig `hio`, gun a bhith a' gabhail snàithe cunntais. Chan eil tachartasan sioncronaich ag aithris briseadh no mearachd, mar sin tha crìoch 1 diog air an fheitheamh; tionndaidhidh an ath ghabhail phacaichean an t-inneal-gleusta a dh'fhalbh gu `ERROR_HANDLE_EOF`, agus cha dèan e crochadh gu bràth.

Ann an aon ghabhail phacaichean, thèid suas ri 64 cuairt a phròiseasadh gus nach gabh stoirm sìolaidh seilbh air a' chridhe gu lèir; cha bhith e a' feitheamh ach nuair nach fhaigh e paca sa chuairt seo fhathast, agus ma gheibhear paca tillidh e sa bhad chun an neach-gairm.

### Cur phacaidean

Chan eil Wintun a' dèanamh earrannachadh no dì-luchdadh checksum; mus tèid a chur, cleachd `wire_ready` an toiseach gus am mòr-phaca GSO a roinn ann an earrannan àbhaisteach agus na checksums a choileanadh.

An uairsin, glèidh sliot anns an fhàinne chur airson gach paca, dèan leth-bhreac den eallach agus cuir a-steach e:

- Nuair a tha an fhàinne làn, leig seachad còir an cur an gnìomh beagan thursan, a' toirt ùine do shnàithe an inneal-gleusta fhalamhachadh.
- Ma tha e fhathast làn, cùm na pacaichean a tha air fhàgail chun ath chuairt agus till an àireamh a chaidh a chur.
- Thathar a' meas phacaichean le eallach falamh mar phacaichean air an cur mar-thà.

Nuair a dh'fhàillicheas e, bidh na pacaichean tòiseachaidh a chaidh an cur a-steach a' fuireach taobh a-muigh a' bhaid; bidh an neach-gairm a' tilgeil nan eintrigean sin gus dùblachadh a sheachnadh nuair a thèid feuchainn a-rithist.

### Plèana smachd

Bidh `WinTunCtl` a' dèanamh seòladh a rèir LUID na h-eadar-aghaidh; cha dèan ath-ainmeachadh inneal-gleusta ath-stiùireadh nan òrdughan gu eadar-aghaidh eile.

Nuair a thèid fhosgladh, cuiridh e an loidhne eadar-aghaidh gu:

- `DadTransmits = 0`, chan fheum seòladh ùr feitheamh ri lorg dùbailte sheòlaidhean.
- Cuir dheth sanas ròdaire agus rèiteachadh air a riaghladh/no stàite, gus nach cuir an siostam a-steach seòlaidhean tunail a thèid a sguabadh às nas fhaide air adhart.
- `NlMtu` a' cleachdadh an luach rèitichte.

Tha dealbh-cuimhne nan seòladhean agus nan slighean air a chur bhon kernel nuair a thèid fhosgladh, mar sin bidh ath-fhosgladh an uidhionn fhathast idempotent:

- Nuair a thèid seòladh a chur ris, ma tha e ann mu thràth ach le ro-leasachan eadar-dhealaichte, leugh an loidhne làithreach gus a h-ùrachadh chun an ro-leasachain ùir.
- Thathar a' meas mar shoirbheas seòladh nach eil ann a sguabadh às.
- Tha slighean air an seòladh a rèir eadar-aghaidh, ro-leasachan cinn-uidhe agus an ath-leum; chan eil e a' stàladh agus a' sguabadh às ach loidhnichean on-link de `MIB_IPPROTO_NETMGMT`.
- Nuair a thèid slighe a sguabadh às, cha tèid ach na ro-leasachain cinn-uidhe a chaidh a chlàradh san dealbh-cuimhne a chur a-mach, gus nach tèid loidhnichean a stèidhich pròiseasan eile às deidh `open` a sguabadh às le mearachd.
- Cha tèid na loidhnichean a tha an siostam a' stèidheachadh gu fèin-ghluasadach airson sheòladhean eadar-aghaidh ath-sgrìobhadh no a sguabadh às.
- Chan eil raon prìomh thùs aig loidhnichean cur air adhart Windows; chan eil `pref_src` a' gabhail pàirt ach ann an eadar-dhealachadh a' chache; thèid metric ath-sgrìobhadh chun an luach a chaidh iarraidh air loidhnichean a tha a' strì.

## Cleachdadh

Fosgail bhon òrdugh lorg àbhaisteach:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Sònraich slighe an DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Tillidh LibLoad nuair nach eil an t-slighe ann no nach urrainn an leabharlann luchdachadh.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Tha cur agus gabhail phacaichean co-chòrdail ris na cùl-chrìochnaichean eile:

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

## Ùghdarras agus cur an sàs

Feumaidh cruthachadh no fosgladh inneal-gleusta Wintun, rèiteachadh eadar-aghaidh agus seòlaidhean/slighean IP Helper ùghdarras rianaire.

Feumar `wintun.dll` a chur a-mach còmhla ris a' phrògram; ma dh'fhàillicheas an luchdadh tillidh `Error::LibLoad`, agus ma tha puing inntrigidh a dhìth tillidh `Error::Symbol`. Nuair nach eil ùghdarras gu leòr ann, thèid inbhe Win32 a mhapadh gu `TunError::PermissionDenied`.

Cha dèan an crate àrdachadh ùghdarras dha fhèin, agus cha dèan e dì-luchdadh a' phacaid draibheir: is e goireas co-roinnte aig ìre na h-inneach a th' ann an draibhear Wintun, air a riaghladh leis an neach a chuireas an sàs e.

## Eadar-aghaidh

### `itun_win::open`

Luchdaich Wintun bhon òrdugh lorg àbhaisteach, fosgail no cruthaich inneal-gleusta, tòisich seisean agus till `(WinTunCtl, Vec<WinTunQueue>)`. Tillidh mearachd ma tha an rèiteachadh mì-laghail, nach eil a' gheomaintreach a' dol a-steach do bhloca a' chruinneachaidh, ma dh'fhàillicheas luchdadh an leabharlainn no ma dh'fhàillicheas gairm Win32.

### `itun_win::open_with_dll`

Co-ionann ri `open`, ach a' luchdadh an DLL bho shlighe fhollaiseach; ma tha an t-slighe neo-fhreagarrach tillidh `LibLoad`.

### `DLL_ENV`

Ainm a' chaochladair àrainneachd a tha a' còmhdach slighe an DLL; 's e `ITUN_WINTUN_DLL` an luach.

### `WinTunQueue`

A' buileachadh `TunQueue<Batch = PktBatch>`, tha `queue_idx` daonnan 0. Thèid pacaichean a ghabhas faighinn a leth-bhreacadh a-steach do phacaichean a' chruinneachaidh, agus thèid pacaichean a thèid a chur a sgaradh agus an sgrìobhadh dhan fhàinne cho-roinnte.

### `WinTunCtl`

A' buileachadh `TunCtl`, a' tabhann `name`, `if_idx`, `mtu`, `set_mtu`, cur-ris is sguabadh às sheòlaidhean is shlighean, agus ath-leughadh. Chan urrainn MTU a bhith nas àirde na an luach fhosgailte; thathar a' meas mar shoirbheas seòladh no slighe nach eil ann a sguabadh às.

## Eisimeileachdan

- [itun_trait](https://crates.io/crates/itun_trait): seòrsaichean ciutha, plèana smachd agus seòlaidhean.
- [itun_pkt](https://crates.io/crates/itun_pkt): cruinneachadh, parsadh IPv6 agus earrannachadh `wire_ready`.
- [hio](https://atomgit.com/net3/hio): drochaid feitheimh pacaidean IOCP a bheir am feart `watch` seachad.
- [windows-sys](https://crates.io/crates/windows-sys): luchdadh Wintun agus gairmean IP Helper.

## Mion-fhiosrachadh measadh coileanaidh

${ ./bench/detail.md }
