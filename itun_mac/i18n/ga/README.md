# itun_mac

macOS: glacadh agus seoladh veictearach baileach ar `utun` agus cúlbhualadh rialaithe BSD dúchasach.

Le cabhair `recvmsg_x` / `sendmsg_x` XNU, aistrítear suas le 64 phacáid sonra i nglaoch chórais amháin, agus úsáidtear dhá chodáin `iovec` chun ceann 4 bheite den mhuintse phrotócol agus iarcas IPv6 a scaradh; ní aistrítear ná ní ghlasaítear an t-iarcas ar an bhealach glacadh.

Úsáideann an aghaidh rialaithe `ioctl` BSD agus pacáidí rútaí `PF_ROUTE` go díreach, gan próiseas `ifconfig` ná `route` a thosú.

## Meacánú feabhsaíochta

${ ./bench.md }

## Comharthaí croí

### Glacadh agus seoladh baileach

Is cúile amháin é gach calaí rialaithe `utun`, beag beann ar an líon cúile a shocraítear; nuair a theastaíonn iolraí, déanann an leibhéal uachtarach éifeachtú de réir hailise sreabha ar an gcúile aonair.

Ag tosú, scrúdaíonn `MacTunQueue` comharthaí príváideacha `recvmsg_x` agus `sendmsg_x`:

- Nuair atá na comharthaí ar fáil, aistrítear suas le 64 phacáid i nglaoch amháin.
- Nuair a chealaíonn an ghabhal na comharthaí, éiríonn sé ar bhealach uathoibrithe ar aghaidh le `recvmsg` / `sendmsg` in aghaidh an phacáid.

Arnaithníonn slóite glacadh pacáidí as an mbunachar, léiríonn an dara codáin `iovec` go díreach ar iarcas an phacáid, agus an chéad cheann ar limistéar scratch 4 bheite den mhuintse phrotócol. Tar éis don chroí a bheith scríofa, seachadtar an fhad fíor amháin, gan chóipeáil agus gan glasaíocht.

Ag seoladh, athchuirtear marc muintse IPv6 ar gach slóite, agus ansin a sheoladh le dhá chodáin `iovec`; scríobhann turla glacadh arna slóite scratch seo, mar sin déantar iad a scriobh arís gach uair a sheoltar.

Cuimníonn cúile folamh ar an bhfeachtas kqueue de réir `hio`; déanann cúile a ghlac páicéid go deiridh roinnt iarrachtaí láithreacha sula gcuimníonn. Mura bhfuil `hio` ar siúl, filleann `NotSupported`.

Sainíonn an mhéid a sholáthraíonn an slóite glacadh fad fráma trí bhloic na bunachar a ghearradh le cinn agus lorgan ábhartha; mar sin, d'fhéadfadh `mtu_bound` a bheith níos lú ná méid na bloice; ní ghlacfar frámaí a sháraíonn an teorainn.

### Aghaidh rialaithe

Rialaíonn `MacTunCtl` tosú agus stopáil an aiceir, MTU, seoltaí IPv6 agus rútaí:

- Téann comharthaí an aiceir agus MTU trí `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Téann seoltaí trí `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, agus `IN6_IFF_NODAD` á chur san áireamh ag cur le.
- Téann rútaí trí `RTM_ADD` / `RTM_DELETE` ar an gcalaí `PF_ROUTE`.

Ag athrú réimhré seolta, scriostar an cruth sean ar dtús agus ansin a chur le, mar ghabhann Darwin alias déanach ach coinníonn an mhasc sean. Ní athscríobhann scrios seolta líne rúta an chroí, ach glanann sé an foinse is fearr a dhíreoidh é as an snapshott: coinníonn an chroí an líne sin agus ligfidh don chóras foinse eile a roghnú; d'fhéadfadh athscríobh an rúta féin a scriosadh.

Nuair a athraítear réimhré seolta, gafaítear an rúta a dhíreoidh é ar dtús, agus athchuirtear é tar éis don seol a bheith áitiúil:

- Scriosadh teipthe: athraítear an snapshott go cruth gan foinse.
- Scriosadh rathúil ach athchur le foinse teipthe: déantar iarracht aghaidh ar rúta gan foinse a chur ar ais, chun bolg dhubh táirgthe a sheachaint; ní bhaintear an t-eochair sin as an snapshott ach amháin nuair a theipeann ar an gcothromú seo freisin.

Coinníonn an snapshott rútaí aon eochair amháin in aghaidh réimhré táirgthe, mar ghearrann an calaí rútaí de réir táirgthe agus masc. Ciallaíonn `EEXIST` ag cur le go bhfuil rúta ann cheana leis an réimhré sin, ach ní bhaineann sé leis an nglúin seo amháin, mar sin ní churthaar sa snapshott; scriostar ach na táirgthe a thaifeadtar sa snapshott amháin, chun scriosadh mícheart rútaí an ósta a sheachaint.

## Úsáid

Scaoileann an chroí ainm aonaid do `utun`, mar sin oscailtear an cúile ar dtús chun an t-ainm a fháil, agus ansin tairgtear an t-ainm, MTU agus teorainn uachtarach na cúile don aghaidh rialaithe:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Rialaíonn an aghaidh rialaithe MTU ar dtús agus an t-aiceir a thógáil.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Glacadh agus seoladh páirteach le cúlbhualtaí eile:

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

## Ceadaí

Teastaíonn cead root chun calaí rialaithe `utun` a chruthú, comharthaí an aiceir agus MTU a athrú, agus seoltaí agus rútaí a chur leis nó a scriosadh.

Nuair nach bhfuil cead mór, máipítear an earráid go `TunError::PermissionDenied`. Ní mhéadaíonn an crate cead féin; nuair a theastaíonn rith mar sheirbhís chórais nó cead a mhéadú, is féidir [elev](https://crates.io/crates/elev) a úsáid in éigríomh le carachtar `hot` de `itun`.

## Aiceir

### `MacTunQueue::open`

Oscailtear cúile `utun` de réir `TunCfg`. Ligfidh ainm folamh nó `utun` don chroí aonad a shannadh, agus iarrann `utun<N>` aonad ar leith. Filleadh earráid má shocraíonn an chumraíocht neamhfhilí, mura n-áitíonn geoiméadracht glacadh sa bhloic bunachar, nó má theipeann ar shocruithe an chalaidh; ní chuireann teip chailibríochta buafhair le dochar don oscailt.

### `MacTunQueue::name`

Fillear ainm an aiceir a shann an chroí.

### `MacTunQueue::mtu_bound`

Fillear an MTU is mó a ghlacfá faoi bhloic bhunachar agus ábhartha reatha. Úsáideann an aghaidh rialaithe seo chun MTU a dhiúltú a bhearrfaí ar ghlacadh.

### `MacTunCtl::open`

Oscail an aghaidh rialaithe, cur MTU i bhfeidhm agus an t-aiceir a thógáil. Ginearálta, cuirtear `queue.mtu_bound()` mar `max_mtu`; fillear `InvalidMtu` má tá an MTU níos lú ná íosmhéid IPv6, agus `NoSpace` má tá sé níos airde ná an teorainn.

### Cur i bhfeidhm `TunCtl` do `MacTunCtl`

Soláthraíonn `name`, `if_idx`, `mtu`, `set_mtu`, cur le agus scriosadh seoltaí agus rútaí, agus athléamh. Is cumhachtúil é scriosadh seoltaí agus rútaí; déantar rútaí a chur san áireamh de réir táirgthe.

## Bríomhaí

- [itun_trait](https://crates.io/crates/itun_trait): cúile, aghaidh rialaithe agus cineálacha seoltaí.
- [itun_pkt](https://crates.io/crates/itun_pkt): bunachar, parsáil IPv6, suim sheachadta agus roghnú.
- [hio](https://atomgit.com/net3/hio): feachtas kqueue de réir carachtar `watch`.
- [libc](https://crates.io/crates/libc): calaí rialaithe Darwin, ioctl agus pacáidí rútaí.

## Sonraí meacánaithe feabhsaíochta

${ ./bench/detail.md }
