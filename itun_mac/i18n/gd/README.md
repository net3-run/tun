# itun_mac

macOS `utun`: cur is gabhail veactar mòr-àireamh is cùl-ghnèama smachd BSD tùsail.

A' glusaid suas ri 64 phacaid aon uair le gairm siostaim aon tro `recvmsg_x` / `sendmsg_x` XNU, agus dà dhiogh `iovec` a' sgaradh ceann teaghlach 4 bheita bhon bhratan IPv6; chan eil an slighe-gabhail a' glusadh no a' ginteadh na bratana.

Tha an t-aghaidh-smachd a' cleachdadh `ioctl` BSD is pacaid slighe `PF_ROUTE` gu dìreach, gun phròiseas `ifconfig` no `route` a thogail.

## Dearbhadh dàimh

${ ./bench.md }

## Comasan cridhe

### Cur is gabhail mòr-àireamh

Tha soic smachd `utun` aon na ciùban aon, ge b' e dè an àireamh ciùban a chaidh a sheòrsachadh; nuair a tha iomadach niùclas a dhìth, bidh an ìre os a' chiùban aon a' sgaoileadh a rèir ghasa srutha.

Tha `MacTunQueue` a' lorg samhlaidh phrìobhaideach `recvmsg_x` is `sendmsg_x` nuair a thèid a fhosgladh:

- Nuair a tha na samhlaidhean ri fhaighinn, aon ghairm a' glusaid suas ri 64 phacag.
- Nuair a tha bosca-sàbhail a' falach nan samhlaidhean, thillear gu fèin-ghnìomhach gu `recvmsg` / `sendmsg` aon uair gach pacag.

Bidh slòtan-gabail a' ro-mhìneachadh pacaid on stòr, a' toirt an dàrna iovec gu bratan a' phacaid gu dìreach, is a' chiad gu ràimh sguirb teaghlach 4 bheita. Chan eil ach an fhacta-chuid fìor air a chur an cèill às deidh dhan niùclais sgrìobhadh, gun chopiadh, gun ginte.

Air gach slòt-chuir, thèil comharra teaghlach IPv6 a thilleadh, an uair sin cuirtear le dà dhiogh iovec; thig cuairt-gabhail a' còmhdach nan slòtan sguirb sin, mar sin sgrìobhear iad a-rìrigh aig gach cur.

Bidh ciùban falamh a' crathadh tro feitheamh deiseil kqueue `hio`; bidh ciùban a ghabhaidh pacaid o chionn ghoirid a' dèanamh beagan iarrtas dhìreach an toisich, an uair sin crathadh. Gun `hio` a' ruith, thill `NotSupported`.

Tha fad frèam a ghabhas ann an slòt-gabhail air a mhìneachadh le blocaichean an stòir leis na glèidhteasan ceann is deireadh air an toirt air falbh, mar sin 's dòcha gu bheil `mtu_bound` nas lugha na meud a' bhlocaich; chan eil frèaman a shèasas an crìoch air an gabhail.

### Aghaidh-smachd

Bidh `MacTunCtl` a' stiùireadh togail is stad an eadar-aghaidh, MTU, seòladairean IPv6 is slighean:

- Tha comharran an eadar-aghaidh is MTU a' dol tro `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Tha seòladairean a' dol tro `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, le `IN6_IFF_NODAD` nuair a thèid a chur ris.
- Tha slighean a' dol tro `RTM_ADD` / `RTM_DELETE` air soic `PF_ROUTE`.

Nuair a thèil ro-iomradh a thaghadh air seòladh, sguirtear an cumadh seann a' chiad agus cuirtear ris an nò, oir ghabhas Darwin alias dàrna ach glèidheas e an masc seann. Chan eil sguabadh seòla a' sgrìobhadh slat slighe an niùclais, ach a' glanadh an tùis roimhe a bha pinnte anns an snap: glèidheas an niùclais an slat sin agus leigidh e an siostam tùs-sheòla eile a thaghadh; 's e sgrìobhadh a-rìrigh a b' àirede a bhuail a' slat slighe air falbh.

Nuair a thèil ro-iomradh a thaghadh, gheibhear an slat slighe pinnte a' chiad, agus ath-chuirear e às deidh dhan sheòladh a bhith air a chur air ais:

- Ma dh'fhalbh a' chur às: atharraichidh an snap gu cumadh gun tùs.
- Ma dh'fhàg e a' chur às ach dh'fhalbh ath-chur le tùs: bidh e a' feuchainn ri slat slighe gun tùs a chur air ais, gus dubh-bhrog an t-àite a sheachnadh; chan eil ach ma thèid an tilleadh sin a dhìth cuideachd a bhith a' toirt air falbh an iot sin on snap.

Chan eil ach slat aon ri gach ro-iomradh-targaid anns an snap slighe, oir tha soic slighe a' freagairt a rèir targaid is masc. Ma chìtear `EEXIST` aig cur ris, tha sin a' ciallachadh gu bheil slat slighe ann mu thràth aig a bheil an ro-iomradh sin, ach chan eil cinnt gu bheil e air a chur leis an làimhseachan; mar sin chan eil e air a chur san snap. Chan eil ach targaid a chaidh a chur cridhte anns an snap air a chur às, gus sguabadh ceàrr slighean an t-ostair fhèin a sheachnadh.

## Cleachdadh

Bidh an niùclais a' sgaoileadh ainm aonaid air `utun`, mar sin fosglaidh an ciùban a' chiad gus an t-ainm fhaighinn, an uair sin cuirtear an t-ainm, MTU is crìoch-àrd a ghabh an ciùban chun an aghaidh-smachd:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Bidh an t-aghaidh-smachd a' cur an MTU an sàs a' chiad agus a' togail an eadar-aghaidh.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Tha cur is gabhail pacaid co-ionann ri cùl-ghnèama eile:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Ceadan

Tha cead root a dhìth air soic smachd `utun` a chruthachadh, comharran is MTU an eadar-aghaidh atharrachadh, agus seòladairean is slighean a chur ris no a sguabadh.

Nuair nach eil cead gu leòr, thathar a' cur an t-eòrr gu `TunError::PermissionDenied`. Chan eil an crate a' togail cheadaichean fhèin; nuair a dh'fheumas e ruith mar shirbheis siostaim no ceadan a àrdaich, faodaidh e cleachdadh [elev](https://crates.io/crates/elev) a dhèanamh le feart `hot` `itun`.

## Eadar-aghaidh

### `MacTunQueue::open`

Fosgail ciùban `utun` a rèir `TunCfg`. Le ainm falamh no `utun`, leigidh an niùclais aonad a sgaoileadh; le `utun<N>`, iarrar aonad sònraichte. Thillear eòrr ma tha an ro-ràdh mì-laghail, ma ghabhas geoimeadrachd cur ann nach freagair bloca stòir, no ma dh'fhalbh seòrsachadh an t-soic; chan eil eòrr cothlamadh bhafrach a' toirt buaidh air an fhosgladh.

### `MacTunQueue::name`

Till an t-ainm eadar-aghaidh a ghabh an niùclais.

### `MacTunQueue::mtu_bound`

Till an MTU as motha a ghabh an bloca stòir is na glèidhteasan an-dràsta. Bidh an t-aghaidh-smachd a' dhiùthachadh MTU a bhi ann an gèarradh nuair a thèid a ghabhail.

### `MacTunCtl::open`

Fosgail an t-aghaidh-smachd, cuir an MTU an sàs agus tog an t-eadar-aghaidh. Mar as trice cuirtear `queue.mtu_bound()` mar `max_mtu`; thill `InvalidMtu` ma tha an MTU fo as lugha IPv6, `NoSpace` ma tha os a' chrìoch àrd.

### Cur an gnìomh `TunCtl` aig `MacTunCtl`

Seach `name`, `if_idx`, `mtu`, `set_mtu`, cur ris is sguabadh seòladairean is slighean, agus leughadh air ais. Tha sguabadh seòladairean is slighean co-ionann; tha slighean a' freagairt a rèir targaid.

## Buaidhean

- [itun_trait](https://crates.io/crates/itun_trait): ciùban, aghaidh-smachd is seòrsaichean seòla.
- [itun_pkt](https://crates.io/crates/itun_pkt): stòr, mìneachadh IPv6, cumhaighean sealltainn is roinneadh.
- [hio](https://atomgit.com/net3/hio): feitheamh deiseil kqueue a mhìnich feart `watch`.
- [libc](https://crates.io/crates/libc): soican smachd Darwin, ioctl is pacaid slighe.

## Mion-fiosrachadh dhearbhadh dàimh

${ ./bench/detail.md }
