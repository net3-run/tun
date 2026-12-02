# itun_mac

Gwasanaeth anfon a derbyn phecynnau `utun` a gweithdrefnydd rheoli BSD gennynol ar macOS.

Trwy alw system sengl `recvmsg_x` / `sendmsg_x` XNU, symudir hyd at 64 phecyn, ac defnyddir dwy adran `iovec` i wahanu pen 4 byth teulu protocol o dal IPv6; nid yw'r llwybr derbyn yn symud na'n sero'r dal.

Defnyddir y plân rheoli yn uniongyrchol `ioctl` BSD a negesau llwybr `PF_ROUTE`, heb greu prosesau `ifconfig` na `route`.

## Mesur perfformiad

${ ./bench.md }

## Galluoedd craidd

### Anfon a derbyn phecynnau

Mae un sôcét rheoli `utun` yn un ciw, waeth faint o gieuoedd sydd wedi'u gosod; pan fo angen llawer craidd, mae'r haen uchod yn sgwedo trwy hash llif ar un ciw.

Mae `MacTunQueue` yn archwilio symbolau preifat `recvmsg_x` a `sendmsg_x` ar agor:

- Pan fo'r symbolau ar gollwng, mae un galwad yn symud hyd at 64 phecyn.
- Pan fo'r megwyn yn cuddio'r symbolau, mae'n troi'n ôl yn awtomatig i un `recvmsg` / `sendmsg` fesul phecyn.

Mae slotiau derbyn yn rhoi phecynnau pool yn rhagosod; mae'r ail iovec yn pwyntio'n union at dal y phecyn, yr cyntaf yn pwyntio ar ardal sgratsg 4 byth teulu protocol. Ar ôl i'r craidd ysgrifennu, dim ond y hyd go iawn sy'n cael ei gymeradwyo; dim copïo, dim sero.

Mae anfon pob slot yn adfer tag teulu IPv6, yna'n anfon â dwy adran iovec; mae cylch derbyn yn rhoi ar y slotiau sgratsg hyn, felly mae pob anfon yn ail-ysgrifennu.

Mae cieoedd gwag yn atio drwy aros parhad kqueue `hio`; mae cieoedd a dderbyniodd phecynnau yn gwneud sawl ailbrawf uniongyrchol cyn atio. Heb `hio`, dychwelyd `NotSupported` ar weithrediad.

Mae hyd y ffrâm a all slot derbyn ei chymharu yn cael ei bennu gan bloc pool wedi'i dynnu pen a thail rhagosodol, felly gall `mtu_bound` fod yn llai na maint y bloc; ni chawn fframiau dros y ffin yn cael eu derbyn.

### Plân rheoli

Mae `MacTunCtl` yn rheoli codi a tharo'r rhyngwyneb, MTU, cyfeiriadau IPv6 a llwybrau:

- Mae bandir y rhyngwyneb a MTU yn mynd trwy `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Mae cyfeiriadau yn mynd trwy `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, gyda `IN6_IFF_NODAD` ar ychwanegu.
- Mae llwybrau yn mynd trwy `RTM_ADD` / `RTM_DELETE` ar sôcét `PF_ROUTE`.

Mae newid rhagosod cyfeirnod yn ddisodde'r hen ffurf cyn ychwanegu, gan fod Darwin yn derbyn alias eilrif ond yn cadw'r hen fasg. Nid yw dileu cyfeirnod yn ail-ysgrifennu'r linell llwybr craidd, dim ond yn glirio'r ffynhonnell ddewis wedi'i phin yn y sŵn: mae'r craidd yn cadw'r linell honno ac yn gadael i'r system ddewis ffynhonnell arall; gallai ail-ysgrifennu'n gwirioneddau ddisoddi'r llwybr.

Pan newidiad rhagosod cyfeirnod, caiff y llwybr sy'n ei bin ei chaptio'n gyntaf, yna'i ailosod ar ôl i'r cyfeirnod gael ei roi'n ôl:

- Methu dileu: newid y sŵn i ffurf dim ffynhonnell.
- Llwyddiant dileu ond methu ail-ychwanegu gyda ffynhonnell: ymdrech orau i ail-ychwanegu llwybr dim ffynhonnell i osgoi duwch dyfu; dim ond os metha'r trosglwyddiad hwn hefyd caiff y cofnod ei dynnu o'r sŵn.

Mae sŵn llwybr yn cadw dim ond un cofnod fesul rhagosod dyfu, oherwydd mae sôcét llwybr yn cyfateb yn ôl dyfu a mask. Pan ychwanegu'n gwrthyb `EEXIST`, mae hynny'n golygu bod llwybr eisoes yn berchen ar y rhagosod hwnnw, ond nid yw'n sicr mai'r sŵn hwn sydd wedi'i osod, felly nid yw'n cael ei nodi yn y sŵn; dim ond dyfusau a nodir yn y sŵn a ddarperir ar ddileu, i osgoi dileu llwybrau gŵn ei hun.

## Defnydd

Mae enwau uned `utun` yn cael eu rhannu gan y craidd, felly agorir y ciw yn gyntaf i gael yr enw, yna pasir yr enw, MTU a'r ffin uchaf y gall y ciw ei chymharu i'r plân rheoli:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Mae'r plân rheoli yn gweithredu MTU ac yn codi'r rhyngwyneb yn gyntaf.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Mae anfon a derbyn phecynnau yn gyson â backend eraill:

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

## Hawddol

Mae creu sôcét rheoli `utun`, newid bandir a MTU'r rhyngwyneb, ychwanegu a dileu cyfeiriadau a llwybrau i gyd yn gofyn am hawddol root.

Pan fo hawddol yn anaddas, mapirir gwallau i `TunError::PermissionDenied`. Nid yw'r crate yn codi hawddol ei hun; pan fo angen gweithredu fel gwasanaeth system neu godi hawddol, defnyddiwch [elev](https://crates.io/crates/elev) gyda nodwedd `hot` `itun`.

## Rhyngwyneb

### `MacTunQueue::open`

Agor ciw `utun` yn ôl `TunCfg`. Enw gwag neu `utun` yn gadael i'r craidd rannu'r uned; `utun<N>` yn gofyn am uned benodol. Os yw'r gosodiad annilys, nid yw geometreg derbyn yn ffitio mewn blociau pool, neu mae osod sôcét yn methu, dychwelyd gwall; nid yw methu tunio pŵdr yn effeithio ar agor.

### `MacTunQueue::name`

Dychwelyd enw'r rhyngwyneb a rannwyd gan y craidd.

### `MacTunQueue::mtu_bound`

Dychwelyd y MTU mwyaf y gellir ei dderbyn gan y bloc pool a rhagosodiad presennol. Mae'r plân rheoli yn defnyddio hyn i wrthod MTU a fyddai'n cael ei torri ar dderbyn.

### `MacTunCtl::open`

Agor y plân rheoli, gweithredu MTU ac codi'r rhyngwyneb. Defnyddir `queue.mtu_bound()` ar gyfer `max_mtu` fel arfer; dychwylir `InvalidMtu` os yw MTU islaw'r isafswm IPv6, a `NoSpace` os yw uwch na'r ffin uchaf.

### Gweithredu `TunCtl` o `MacTunCtl`

Darperir `name`, `if_idx`, `mtu`, `set_mtu`, ychwanegu a dileu cyfeiriadau a llwybrau a darllen yn ôl. Mae dileu cyfeiriadau a llwybrau yn bwerfrennol; mae llwybrau yn cyfateb yn ôl dyfu.

## Dibyniaethau

- [itun_trait](https://crates.io/crates/itun_trait): ciw, plân rheoli a mathau cyfeirnod.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, dadansoddiad IPv6, swm gwirio a rhannu.
- [hio](https://atomgit.com/net3/hio): aros parhad kqueue a ddarperir gan nodwedd `watch`.
- [libc](https://crates.io/crates/libc): sôcét rheoli Darwin, ioctl a negesau llwybr.

## Manylion mesur perfformiad

${ ./bench/detail.md }
