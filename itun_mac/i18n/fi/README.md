# itun_mac

macOS `utun`-erävektorin lähettämisen ja vastaanottamisen natiivi BSD-ohjaustason backend.

Yksittäinen järjestelmänsarjapuhelu XNU:n `recvmsg_x` / `sendmsg_x` -rajapinnassa siirtää enintään 64 pakettoa kerralla. Kaksi `iovec`-osaa erottavat 4 tavun protokollaperheen otsikon IPv6-payloadista; vastaanotustie ei siirrä eikä nollaa payloadia.

Ohjaustaso käyttää suoraan BSD-`ioctl`-kutsuja ja `PF_ROUTE`-reitityssanomia eikä käynnistä `ifconfig`- tai `route`-prosesseja.

## Suorituskykimitoitus

${ ./bench.md }

## Keskeiset ominaisuudet

### Erälähetys ja -vastaanotto

Yksi `utun`-ohjausputki on yksi jono, riippumatta konfiguroitujen jonoiden määrästä; moniydissä ylemmän tason suoritusympäristö levittää liikennettä virta-hashin perusteella yhteen jonoon.

`MacTunQueue` tutkii avatessaan yksityiset symbolit `recvmsg_x` ja `sendmsg_x`:

- Kun symbolit ovat käytettävissä, yksittäinen kutsu siirtää enintään 64 pakettia.
- Kun sandbox piilottaa symbolit, palautetaan automaattisesti perusmuotoon: yksi `recvmsg` / `sendmsg` -kutsu pakettilta.

Vastaanottosäveleet esivarataan poolin paketeista; toinen iovec osoittaa suoraan paketin payloadiin, ensimmäinen 4 tavun protokollaperheen scratch-alueelle. Ydinjärjestelmä toimittaa kirjoittamisen jälkeen vain todellisen pituuden, ei kopioi eikä nollaa.

Lähetettäessä jokainen sävel palauttaa IPv6-protokollamerkin, ja lähetys tapahtuu kahdella iovec-segmentillä. Yksi vastaanotuskierros yllittää nämä scratch-säveleet, joten jokaisella lähetyksellä ne kirjoitetaan uudelleen.

Tyhjä jono keskeytetään `hio`:n kqueue-valmiusodotukseen; jono, joka on juuri vastaanottanut paketin, tekee ensin muutamia välittömiä uudelleenyrityksiä ennen keskeytystä. Ilman `hio`-ajonaikaa palautetaan `NotSupported`.

Vastaanottosävelen mahtava pakkopituus määräytyy poolin lohkon kokoista vähentämällä otsikon ja jalan varaukset; näin `mtu_bound` voi olla pienempi kuin lohkon koko. Rajoitusta ylittävät pakkot eivät vastaanoteta.

### Ohjaustaso

`MacTunCtl` hallitsee liitännäisen käynnistämisen ja sammuttamisen, MTU:n, IPv6-osoitteet ja reitityksen:

- Liitännäisen liput ja MTU käsitellään `SIOCGIFFLAGS` / `SIOCSIFMTU` -ioctl-kutsuilla.
- Osoitteet käsitellään `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` -ioctl-kutsuilla; lisättäessä käytetään `IN6_IFF_NODAD`-lippua.
- Reititys käsitellään `PF_ROUTE`-putken `RTM_ADD` / `RTM_DELETE` -viesteillä.

Etuliitteen vaihdossa vanha muoto poistetaan ensin ja uusi lisätään, koska Darwin hyväksyy toisen aliasin mutta pitää vanhan maskin. Osoitteen poisto ei muuta ydinjärjestelmän reititysrivien muotoa, vaan poistaa vain otteessa kiinnitetyn ensisijaisen lähteen viittauksen: ydinjärjestelmä säilyttää sen rivin ja antaa järjestelmän valita toisen lähdeosoitteen; uudelleenkirjoittaminen saattaisi päinvastoin poistaa reitityksen.

Etuliitteen vaihdon yhteydessä siihen kiinnitetty reititys otetaan ensin talteen, ja osoitteen asennettaessa reititys asennetaan uudelleen:

- Poiston epäonnistuessa: otetta muutetaan lähteettömäksi muodoksi.
- Poisto onnistui mutta lähteellisen uudelleenlisäys epäonnistui: pyritään lisäämään lähteetön reititys välttämään kohteen musta aukko; otteesta poistetaan vasta jos myös tämä vararatkaisus epäonnistuu.

Reititysotteeseen säilytetään vain yksi reititys kohdeetuliitettä kohden, koska reititysputki vastaa kohteen ja maskin perusteella. `EEXIST` -virhe lisättäessä osoittaa, että etuliitteen reititys on jo olemassa, mutta ei takaa sen asettaneen tämän putken, joten sitä ei kirjata otteeseen. Poistossa lähetetään vain otteessa kirjatut kohteet, jotta emme vahingossa poista isäntäjärjestelmän omia reitityksiä.

## Käyttö

`utun`-yksikön nimen määrää ydinjärjestelmä, joten jono avataan ensin nimen saamiseksi, ja sitten nimi, MTU sekä jonon suoraan tukeva yläraja annetaan ohjaustasolle:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Ohjaustaso soveltaa ensin MTU:n ja käynnistää liitännäisen.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Paketin lähettäminen ja vastaanottaminen on sama kuin muiden backendien kanssa:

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

## Oikeudet

`utun`-ohjausputken luonti, liitännäislippujen ja MTU:n muuttaminen sekä osoitteiden ja reititysten lisääminen ja poistaminen vaativat root-oikeudet.

Kun oikeudet eivät riitä, virhe käännetään `TunError::PermissionDenied`:ksi. Crate ei nosta oikeuksia itse; jos ohjelmiston on ajettava järjestelmäpalveluna tai nostettava oikeuksia, käytä `itun`:n `hot`-ominaisuutta yhdessä [elev](https://crates.io/crates/elev):n kanssa.

## Liittymä

### `MacTunQueue::open`

Avaa `utun`-jono `TunCfg`-määrittelyn mukaisesti. Tyhjä nimi tai `utun` antaa ydinjärjestelmän määrätä yksikön; `utun<N>` vaatii tiettyä yksikköä. Virhe palautetaan jos määrittely on virheellinen, vastaanotusgeometria ei mahdu poolin lohkoon tai putken asennukset epäonnistuvat; buferin hienosäädön epäonnistuminen ei vaikuta avaukseen.

### `MacTunQueue::name`

Palauttaa ydinjärjestelmän määrämän liitännäisen nimen.

### `MacTunQueue::mtu_bound`

Palauttaa nykyisen poolin lohkon ja varausten jälkeen saatavilla olevan suurimman vastaanotettavan MTU:n. Ohjaustaso käyttää tätä hylkäämään MTU:n, joka leikkautuisi vastaanotettaessa.

### `MacTunCtl::open`

Avaa ohjaustaso, sovelta MTU ja käynnistä liitännäinen. `max_mtu`-arvo on yleensä `queue.mtu_bound()`; MTU, joka on pienempi kuin IPv6:n minimi, palauttaa `InvalidMtu`, ja ylärajan ylittävä arvo palauttaa `NoSpace`.

### `MacTunCtl`:n `TunCtl`-toteutus

Tarjoaa `name`, `if_idx`, `mtu`, `set_mtu`, osoitteiden ja reititysten lisäämisen ja poiston sekä lukemisen. Osoitteiden ja reititysten poisto on idempotentti; reititys vastaa kohteen perusteella.

## Riippuvuudet

- [itun_trait](https://crates.io/crates/itun_trait): jonot, ohjaustaso ja osoitetyypit.
- [itun_pkt](https://crates.io/crates/itun_pkt): pooli, IPv6-tulkinta, tarkistussummat ja segmentointi.
- [hio](https://atomgit.com/net3/hio): `watch`-ominaisuuden tarjoama kqueue-valmiusodotus.
- [libc](https://crates.io/crates/libc): Darwin-ohjausputket, ioctl-kutsut ja reitityssanomia.

## Suorituskykimitoitus yksityiskohtaisesti

${ ./bench/detail.md }
