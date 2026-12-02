# itun_mac

MacOS `utun` bakkar sem senda og móta pökkur í stóra vektorum með upprunalegum BSD-stýribakka.

Með einum kerfiskalli `recvmsg_x` / `sendmsg_x` úr XNU flytjast allt að 64 pakkagögn, og með tveimur `iovec` er 4-bita samskiptaviðfanga höfuð og IPv6-hlutur aðskildir; móttakaleiðin flykkir ekki og nullar ekki hlaðann.

Stýrisherðin notar beint BSD `ioctl` og `PF_ROUTE` leiðsluskilaboð, án þess að ræsa `ifconfig` eða `route` ferli.

## Framgæðamælingar

${ ./bench.md }

## Grunngetur

### Pökkusending og móttöka

Eitt `utun` stýri-socket er eitt biðrað, óháð því hversu margir biðrarðir eru stilltir; þegar fleiri kjarnar eru ómissandi, gerir efri lag streymshöskunarútvíkingu yfir eina biðrað.

`MacTunQueue` skoðar lokuðu táknin `recvmsg_x` og `sendmsg_x` þegar það er opnað:

- Þegar tákin eru tiltæk flytur eitt kall allt að 64 pökk.
- Þegar sandoxsel fjarlægir tákin, snýtur sjálfkraft yfir í eitt `recvmsg` / `sendmsg` per pökk.

Móttökusætur fyrirfæra pökk úr pöls; annar iovec bendir beint á pökkhlaða, fyrri á 4-bita samskiptaviðfanga skráðsvæði. Kjarinn skráir aðeins raunverulega lengd eftir skrif, koppar ekki og nullar ekki.

Við sending er IPv6-fylgismerkt endurheimt í hverju sæti, og tveimur iovec er send; móttökurunn yfirskrifar skráðsvæðin, þannig að hver sending ritar aftur.

Tómur biðrað hvílir í kqueue-kerfi `hio` þar til aðgæslan er til; biðrað sem nýlega móttók pökk prófar nokkrum sinnum strax áður en hann hvílir. Án `hio` viðvörunar er `NotSupported` skilað.

Stærð ramma sem móttökusætur getur tekið á móti skilgreinist með pölsblokk minnum að haus- og álfsvæðum, þannig að `mtu_bound` getur verið minna en blokkstærð; ræmmar yfir mörkin verða ekki teknir á móti.

### Stýrisherðin

`MacTunCtl` stýrir sniðgerð, MTU, IPv6-heimilisnöfnum og leiðum:

- Sniðmerki og MTU ganga í gegnum `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Heimilisnöfnum ganga í gegnum `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, við bætingu með `IN6_IFF_NODAD`.
- Leiðir ganga í gegnum `PF_ROUTE` socket með `RTM_ADD` / `RTM_DELETE`.

Þegar heimilisnúmeri er skipt um forgang er gamalt form fyrst fjarlægt og nýtt bætt, því Darwin tekur aðeins á við einum alias og geymir eldri masku. Afskipti af heimilisnöfnum endurritar ekki leiðslusetningu kjarna, heldur hreinsar aðeins fastan kjarnaleiðsluheimilis í snapshott: kjarinn geymir setninguna og gerir kerfinu kleift að velja annað heimilisnúmer, en endurrítur getur hins vegar eytt leið.

Þegar heimilisnúmeri er skipt um forgang, er leiðslusetning sem er fast í það fyrst gripen, og endurgreint eftir að heimilisnúmeri er endurheimt:

- Fjarlægni mistókst: snapshott er breytt í án-kjarna form.
- Fjarlægni tókst en endurbæting með kjarna mistókst: reynir að bæta án-kjarna leið til að forðast svávar í markmið; aðeins ef þessi afturkall mistókst fjarlægist færsla úr snapshott.

Leiðsnapshott geymir aðeins eina færslu fyrir hvert markmiðforstofu, því leiðsocket passa við markmið með masku. Bæting sem stendst á `EEXIST` þýðir að leið á þá forstöfu er þegar til, en ekki gert grein fyrir að hún sé í þessu socketi, þannig að hún er ekki skráð í snapshott; fjarlægnir senda aðeins markmið sem eru skráð í snapshott, til að forðast að eyða leiðum vélinnar sjálfrar.

## Notkun

`utun` einingarnöfnum er úthlúð af kjarna, svo biðrað er fyrst opnað til að fá nafnið, og síðan nafn, MTU og hámark biðraðs er sent á stýrisherð:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Stýrisherðin beitir fyrst MTU og ræsnir sniðgerð.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Senda og móta pökk er eins og aðrir bakkar:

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

## Ræður

Ásetning `utun` stýri-socket, breyting á sniðmerkjum og MTU, viðbót og fjarlægni af heimilisnöfnum og leiðum krefst root rætta.

Þegar ráður eru ekki nægandi eru villur sýndar sem `TunError::PermissionDenied`. Crate breytir sér ekki; ef þarf að keyra sem kerfisþjónusta eða auka ræður, má nýta `hot` eiginleika `itun` með [elev](https://crates.io/crates/elev).

## Sniðgerð

### `MacTunQueue::open`

Opna `utun` biðrað með `TunCfg`. Tömt eða `utun` leyfir kjarna að úthluta einingu, `utun<N>` krefst tiltekinnar einingar. Villur komast fram ef stilling er ógild, pökkstærð passar ekki í pölsblokk, eða socket-stilling mistókst; villur í hnitabúnaðarstillingu hafa áhrif á opnun.

### `MacTunQueue::name`

Skilar sniðgerðnafni sem kjarinn úthlutaði.

### `MacTunQueue::mtu_bound`

Skilar hámarks MTU sem núverandi pölsblokk og fyrirvara rúmmál getur tekið á móti. Stýrisherðin notar þetta til að hætta við MTU sem myndi skertast við móttöku.

### `MacTunCtl::open`

Opna stýrisherð, beita MTU og ræsa sniðgerð. `max_mtu` venjulega sendið `queue.mtu_bound()`; MTU undir IPv6 lágmarki skilar `InvalidMtu`, yfir hámarki skilar `NoSpace`.

### `TunCtl` framkvæmd `MacTunCtl`

Gerir `name`, `if_idx`, `mtu`, `set_mtu`, viðbót og fjarlægni af heimilisnöfnum og leiðum og endurlesun. Fjarlægni af heimilisnöfnum og leiðum er aflausandi; leiðir passa við markmið.

## Háðir

- [itun_trait](https://crates.io/crates/itun_trait): biðrarðir, stýrisherð og heimilisnýfnategundir.
- [itun_pkt](https://crates.io/crates/itun_pkt): pöls, IPv6-greining, staðfestingarsumma og sundrun.
- [hio](https://atomgit.com/net3/hio): kqueue bíð eftir aðgæslu með `watch` eiginleika.
- [libc](https://crates.io/crates/libc): Darwin stýri-socket, ioctl og leiðsluskilaboð.

## Framgæðamælingar í smáatriðum

${ ./bench/detail.md }
