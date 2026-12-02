# itun_mac

macOS `utun` batch-vektor-u/O en inheemse BSD-kontrole-agterblad.

Deur XNU se `recvmsg_x` / `sendmsg_x` word tot 64 datapakke in 'n enkele stemaansoepeling oordra, en twee `iovec`-segmente skei die 4-biet protocolfamilie-kop van die IPv6-las; die ontvangspad skuif die las nie en nul nie uit.

Die kontrolevlak gebruik BSD `ioctl` en `PF_ROUTE`-roetinepakte direk, sonder om `ifconfig` of `route`-prosesse te start.

## Presteringsmeting

${ ./bench.md }

## Kernvermoëns

### Batch-u/O

Een `utun`-kontrolesok is een wagtog, ongeag die ingestelde wagtognommer; vir multikern-gebruik waaier die hoëre laag per stroom uit op die enkele wagtog.

`MacTunQueue` soek by oopmaak na die privaat simbole `recvmsg_x` en `sendmsg_x`:

- As die simbole beskikbaar is, verplaas een oproep tot 64 pakkies.
- As die sandbox die simbole versteek, word outomaties teruggevallen na een `recvmsg` / `sendmsg` per pakkie.

Ontvangstogge word vooraf met poel-pakkies versien; die tweede iovec wys direk na die pakkie-las, die eerste na 'n 4-biet protocolfamilie-skras-gebied. Nadat die kern geskryf het, word slegs die werklike lengte opgelewer — geen kopieëring of nulaanset nie.

By verstuur word die IPv6-familiemarkering op elke tog herstel en met twee iovec-segmente verstuur; 'n ontvangsrotasie skryf oor hierdie skrastogge, dus word hulle by elke verstuur weer geskryf.

'n Leë wagtog word opgespoor via `hio` se kqueue-gereedheidswag; 'n wagtog wat net 'n pakkie ontvang het, doen eers 'n paar onmiddellike herproewagte voordat dit opspoork. Sonder 'n `hio`-runtime word `NotSupported` teruggegee.

Die maksimum raamgrootte wat 'n ontvangstog kan akkommodeer word bepaal deur die poelblok minus kop- en stertvoorskottinge, dus kan `mtu_bound` kleiner wees as die bloksgrootte; rame wat die grens oorskry word nie ontvang nie.

### Kontrolevlak

`MacTunCtl` bestuur koppelvlak-akteivering/uitskakeling, MTU, IPv6-adresse en roetes:

- Koppelvlakvlagte en MTU word hanteer deur `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adresse word hanteer deur `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, met `IN6_IFF_NODAD` by voeging.
- Roetes word hanteer deur `RTM_ADD` / `RTM_DELETE` op die `PF_ROUTE`-sok.

'n Prefix-wisseling verwyder eers die ou vorm en voeg dan die nuwe by, omdat Darwin 'n tweede alias aanvaar maar die ou masker behou. Adresverwydering herskryf nie kernroeterye nie; dit skrap slegs die vasgepenne bronne in die momentopname: die kern behou die ry en laat die stelsel 'n ander bronne-adres kies — herskryf kan die roete eintlik verwyder.

By 'n prefix-wisseling word die roete wat dit vaspen eers gevang en hergeïnstalleer nadat die adres teruggeplaas is:

- Verwydering misluk: momentopname word na 'n bronlose vorm gewiseld.
- Verwydering slaag maar herbidding met bronne misluk: probeer 'n bronlose roete herbied om 'n bestemmings-holte te voorkom; slegs as hierdie terugval ook misluk, word die item uit die momentopname verwyder.

Die roetemomentopname hou slegs een item per bestemmingsprefix, aangesien die roetesok per bestemming plus masker toets. 'n `EEXIST` by voeging beteken 'n bestaande roete besit die prefix, maar dit is nie verseker dat hierdie handvat dit geïnstalleer het nie, dus word dit nie in die momentopname opgeteken nie; verwydering stuur slegs bestemmings uit die momentopname, om per ongeluk die gasheer se eie roetes te verwyder te vermy.

## Gebruik

`utun` word deur die kern 'n eenheidnaam gegee, dus word eers die wagtog oopgemaak om die naam te kry, dan word die naam, MTU en die wagtog se boonste grens aan die kontrolevlak oorhandig:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Die kontrolevlak pas eers MTU toe en skakel die koppelvlak aan.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Verstuur en ontvang is dieselfde as by ander agterblae:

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

## Bevoegdhede

Die skepping van `utun`-kontrolesokke, die aanpassing van koppelvlakvlagte en MTU, en adres- en roetebyvoeging/-verwydering vereis root-bevoegdhede.

Onvoldoende bevoegdhede word as `TunError::PermissionDenied` gemeld. Die crate eskaleer nie self nie; as dit as 'n stelseldiens of met eskalasie geloods moet word, kan dit saam met `itun` se `hot`-kenmerk [elev](https://crates.io/crates/elev) gebruik word.

## Koppelvlak

### `MacTunQueue::open`

Maak 'n `utun`-wagtog oop volgens `TunCfg`. 'n Leë naam of `utun` laat die kern 'n eenheid toeken; `utun<N>` vra 'n spesifieke eenheid. 'n Ongeldige konfigurasie, ontvangsgeometrie wat nie in 'n poelblok pas nie, of sok-instellingsfoute gee 'n fout terug; buffertuningfoute beïnvloed nie die oopmaak nie.

### `MacTunQueue::name`

Gee die kern-toegeweende koppelvlaknaam terug.

### `MacTunQueue::mtu_bound`

Gee die maksimum MTU terug wat onder die huidige poelblok en voorskottinge ontvang kan word. Die kontrolevlak gebruik dit om MTU's te verwerp wat by ontvang gekap sal word.

### `MacTunCtl::open`

Maak die kontrolevlak oop, pas MTU toe en skakel die koppelvlak aan. `max_mtu` word gewoonlik as `queue.mtu_bound()` oorhandig; MTU onder die IPv6-minimum gee `InvalidMtu`, bo die boonste grens gee `NoSpace`.

### `MacTunCtl` se `TunCtl`-implementasie

Bied `name`, `if_idx`, `mtu`, `set_mtu`, adres- en roetebyvoeging/-verwydering en teruglees. Adres- en roeteverwydering is albei idempotent; roetes word per bestemming getoets.

## Afhanklikhede

- [itun_trait](https://crates.io/crates/itun_trait): wagtogge, kontrolevlak en addrestipes.
- [itun_pkt](https://crates.io/crates/itun_pkt): poel, IPv6-ontleding, sommetoetse en segmentasie.
- [hio](https://atomgit.com/net3/hio): kqueue-gereedheidswag via die `watch`-kenmerk.
- [libc](https://crates.io/crates/libc): Darwin-kontrolesokke, ioctl en roetinepakte.

## Presteringsmetings besonderhede

${ ./bench/detail.md }
