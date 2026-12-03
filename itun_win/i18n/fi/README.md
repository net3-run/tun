# itun_win

Windows Wintun -jakoismuistorenkaat ja IP Helper -ohjauksen taustatoteutus.

Lataa `wintun.dll` dynaamisesti, kytke lukutapahtuma `hio`:n IOCP-odotuspakettimekanismiin ja tee yksi välttämätön kopio jaetun renkaan ja poolipaketin välillä.

Ohjaustaso kutsuu IP Helperiä käyttöliittymän LUID:n perusteella, määrittää MTU:n, poistaa käytöstä osoitteen kaksoiskappaleiden tunnistuksen ja hallinnoi IPv6-osoitteita ja -reittejä.

## Suorituskykyarviointi

${ ./bench.md }

## Ydinominaisuudet

### Wintunin dynaaminen sidonta

`Wintun` lataa kirjaston ja selvittää kaikki sisääntulopisteet ensimmäisellä käyttökerralla; kuuma polku kutsuu vain funktio-osoittimia.

Oletuslatausjärjestys:

1. Ympäristömuuttujan `ITUN_WINTUN_DLL` määrittämä polku.
2. Suoritettavan tiedoston kanssa samassa hakemistossa oleva `wintun.dll`.
3. Järjestelmän oletushakujärjestys.

Kaksi ensimmäistä vaihetta suoritetaan ensin, jotta haitalliset `PATH`-merkinnät eivät voi kaapata DLL:ää pelkällä tiedostonimellä; jos oletushaku on vältettävä kokonaan, käyttöönotossa on asetettava ympäristömuuttuja tai sijoitettava DLL suoritettavan tiedoston viereen.

Jos samanniminen sovitin on jo olemassa, avaa se suoraan, muussa tapauksessa luo se; sovittimen GUID johdetaan nimestä, joten identiteetti pysyy vakaana uudelleenkäynnistyksen jälkeen.

Wintunilla on kutakin sovitinta kohden vain yksi jaettu rengaspari, joten riippumatta `queue_cnt`-asetuksesta avataan vain yksi jono; moniytimien kuormanjako tehdään ylemmällä tasolla flow hash -arvon perusteella. Yksi sovitin sallii vain yhden istunnon; jos toinen prosessi avaa samannimisen sovittimen, palautetaan `AlreadyExists`.

### Vastaanotto

`WinTunQueue` ottaa paketit vastaanottorenkaasta, jäsentää ja suodattaa IPv6:n sekä kopioi ne poolipakettiin ja vapauttaa sitten rengaspaikan välittömästi.

Kun rengas on tyhjä, istunnon read-wait-tapahtuma annetaan `hio`:n IOCP-odotuspakettisillalle, eikä pollausäiettä varata. Synkroninen tapahtuma ei ilmoita katkeamisesta tai virheestä, joten odotuksella on 1 sekunnin yläraja; seuraava vastaanotto muuttaa kadonneen sovittimen tilaksi `ERROR_HANDLE_EOF`, eikä jää ikuisesti jumiin.

Yksi vastaanotto käsittelee enintään 64 kierrosta, jotta suodatusmyrsky ei valtaa koko ydintä; odotetaan vain, jos tällä kierroksella ei saatu pakettia, ja jos paketti saatiin, palautetaan heti kutsujalle.

### Lähetys

Wintunissa ei ole segmentointi- tai tarkistussumman offloadia; ennen lähetystä GSO-superpaketti jaetaan `wire_ready`-toiminnolla tavallisiksi segmenteiksi ja tarkistussummat täydennetään.

Sen jälkeen varataan jokaiselle paketille lähetysrengaspaikka, kopioidaan hyötykuorma ja toimitetaan:

- Kun rengas on täynnä, luovutetaan suoritusvuorosta ensin useita kertoja, jotta sovittimen säie ehtii tyhjentää sitä.
- Jos rengas on edelleen täynnä, loput paketit säilytetään seuraavalle kierrokselle ja palautetaan lähetettyjen määrä.
- Tyhjän hyötykuorman paketit katsotaan suoraan kulutetuiksi.

Virhetilanteessa jo lähetetyt edeltävät paketit jäävät erän ulkopuolelle; kutsuja hylkää nämä merkinnät, jotta uudelleenyritys ei aiheuta duplikaatteja.

### Ohjaustaso

`WinTunCtl` osoitetaan käyttöliittymän LUID:n perusteella; sovittimen uudelleennimeäminen ei ohjaa komentoja toiselle käyttöliittymälle.

Avattaessa käyttöliittymän rivi asetetaan muotoon:

- `DadTransmits = 0`: uusi osoite ei vaadi osoitteen kaksoiskappaleiden tunnistuksen odottamista.
- Poista käytöstä reitittimen ilmoitukset sekä hallittu/tilallinen määritys, jotta järjestelmä ei lisää osoitteita, jotka tunneli poistaa myöhemmin.
- `NlMtu` käyttää asetettua arvoa.

Osoite- ja reittitilannekuva alustetaan ytimestä avattaessa, joten laitteen uudelleenavaaminen pysyy idempotenttina:

- Kun lisätään osoite, joka on jo olemassa mutta eri etuliitteellä, luetaan nykyinen rivi ja päivitetään se uuteen etuliitteeseen.
- Olemattoman osoitteen poistaminen katsotaan onnistuneeksi.
- Reitit osoitetaan käyttöliittymän, kohde-etuliitteen ja seuraavan hypyn perusteella; vain `MIB_IPPROTO_NETMGMT`-protokollan on-link-rivit asennetaan ja poistetaan.
- Reitin poisto välittää vain tilannekuvaan tallennetut kohde-etuliitteet, jotta ei poisteta vahingossa rivejä, jotka toiset prosessit ovat luoneet `open`-kutsun jälkeen.
- Rivejä, jotka järjestelmä luo automaattisesti käyttöliittymän osoitteille, ei muuteta eikä poisteta.
- Windowsin edelleenlähetysriveillä ei ole ensisijaisen lähteen kenttää; `pref_src` osallistuu vain välimuistin eroihin; ristiriitaisilla riveillä metric kirjoitetaan takaisin pyydettyyn arvoon.

## Käyttö

Avaa oletushakujärjestyksestä:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Määritä DLL-polku:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Palauttaa LibLoad, jos polkua ei ole tai kirjastoa ei voi ladata.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Pakettien vastaanotto ja lähetys toimivat samoin kuin muissa taustatoteutuksissa:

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

## Oikeudet ja käyttöönotto

Wintun-sovittimen luominen tai avaaminen sekä käyttöliittymän ja IP Helper -osoitteiden/reittien määrittäminen vaativat järjestelmänvalvojan oikeudet.

`wintun.dll` on otettava käyttöön ohjelman mukana; latauksen epäonnistuminen palauttaa `Error::LibLoad`, puuttuva sisääntulopiste palauttaa `Error::Symbol`. Riittämättömien oikeuksien Win32-tila muunnetaan arvoksi `TunError::PermissionDenied`.

crate ei nosta oikeuksia itse eikä poista ajuripakettia: Wintun-ajuri on konekohtainen jaettu resurssi, jota käyttöönotosta vastaava taho hallinnoi.

## Rajapinta

### `itun_win::open`

Lataa Wintun oletushakujärjestyksestä, avaa tai luo sovitin, käynnistä istunto ja palauta `(WinTunCtl, Vec<WinTunQueue>)`. Virhe palautetaan, jos määritys on virheellinen, geometria ei mahdu poolilohkoon, kirjaston lataus epäonnistuu tai Win32-kutsu epäonnistuu.

### `itun_win::open_with_dll`

Sama kuin `open`, mutta DLL ladataan eksplisiittisestä polusta; jos polku ei ole käytettävissä, palautetaan `LibLoad`.

### `DLL_ENV`

DLL-polun ohittavan ympäristömuuttujan nimi; arvo on `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Toteuttaa rajapinnan `TunQueue<Batch = PktBatch>`; `queue_idx` on aina 0. Vastaanotossa kopioidaan poolipakettiin, lähetyksessä paketti jaetaan ja kirjoitetaan jaettuun renkaaseen.

### `WinTunCtl`

Toteuttaa rajapinnan `TunCtl` ja tarjoaa toiminnot `name`, `if_idx`, `mtu`, `set_mtu` sekä osoitteiden ja reittien lisäyksen, poiston ja takaisinluvun. MTU ei voi olla suurempi kuin avaushetken arvo; olemattoman osoitteen tai reitin poistaminen katsotaan onnistuneeksi.

## Riippuvuudet

- [itun_trait](https://crates.io/crates/itun_trait): jonot, ohjaustaso ja osoitetyypit.
- [itun_pkt](https://crates.io/crates/itun_pkt): pooli, IPv6-jäsennys ja `wire_ready`-segmentointi.
- [hio](https://atomgit.com/net3/hio): `watch`-ominaisuuden tarjoama IOCP-odotuspakettisilta.
- [windows-sys](https://crates.io/crates/windows-sys): Wintunin lataus ja IP Helper -kutsut.

## Suorituskykyarvioinnin erittely

${ ./bench/detail.md }
