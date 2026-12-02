# itun_trait

Puhtaan IPv6-virtuaaliverkkokortin datatason ja ohjaustason sopimuskerros.

Alustatapaukset, pakettimoottorit ja ylemmät virtuaaliset verkot riippuvat vain täällä määritellyistä tyypeistä ja traiteista, joten jokainen taso toteutetaan vain kerran – eikä tarvitse tietää, onko alusta Linux TUN, macOS `utun`, Wintun vai muistisimulaatolaite.

Tämä crate ei omista laitteita, puskureita tai runtime-ajoaikaa eikä määrää, miten virtuaaliset verkot osoittavat kumppania.

Kaikki asynkroniset metodit palauttavat paljaan `impl Future`n eksplisiitillä `use<..>`-kapaussuunnalla, ilman `dyn`iä, laatatettuja futureja tai `Send`-rajoituksia: runtime omistaa ydin säieittäin, ja future voi pitää `!Send`-lainauksen koko aikansa ajan.

## Keskeiset kyvyt

### Nollakopiointi ja -erät

`TunPkt` varaa kirjoitettavan tilan kuormituksen molemmin puolin: kapselointi-otsakkeet, AEAD-lenkki ja autentikaatiotunniste lukevat ja kirjoittavat paikan päällä, eikä kuormitusbytesiä siirretä.

`TunBatch` kuljettaa paketteja saapumissarjojen mukaisesti ja hyödyntää alustavektoria; lähetyspolku kutsuu `alloc_one`a suoraan poolista, johon erä kuuluu, ilman poolia koskemista.

### Asynkroniset jonot

`TunQueue` tarjoaa eräkohtaisen lähetyksen ja vastaanoton. Vastaanotto lisätään kutsujan siirtämään erään ja palauttaa tällä kertaa lisätyt määrän; `Ok(0)` tarkoittaa, ettei paketteja ole tällä hetkellä; vastaanottofuturen peruutuksen on säilytettävä erä muuttumattomana, koska runtime kilpailee sitä poistumissignaalin kanssa.

Lähetys palauttaa laitteelle todella kulutettujen eturivien määrän, ja loput jätetään seuraavalle kierrokselle. Backend voi yhdistää saman virtauksen paketteja, joten määrä voi olla pienempi kuin lähetettyjen pakettien määrä. Lähetysvirhe saattaa jo olla osittain kuluttanut, ja kutsuja voi vain hylätä koko erän eikä yrittää uudelleen, jotta paketteja ei lähetetä kaksoiskertaisesti.

### Ohjaustaso

`TunCtl` on synkronoitu käsitelmä laitteen ydintä varten, `CtlSink` on asynkroninen lähetysliittymä, jonka mikä tahansa ydin voi pitää, ja `CtlCmd` on molempien yhteinen komennojoukko: osoitteiden lisääminen ja poistaminen, reitkien lisääminen ja poistaminen, koko taulun synchronointi ja MTU:n säätö.

- Yhdelle osoitteelle säilytetään vain yksi etuliite; poisto tapahtuu osoitteen identiteetin perusteella, ja jos kohde ei ole enää olemassa, sitä pidetään onnistuneena.
- Hallitulle kohde-etuliitteelle säilytetään vain yksi reitti; poisto tapahtuu identiteetin perusteella, ja jos kohde ei ole enää olemassa, sitä pidetään onnistuneena.
- Järjestelmän itsenaisesti luomia rivejä ei poisteta snapshot-johtoisilla poistoilla; tavallinen lisääminen tai poistaminen ei myöskään muuta järjestelmärivejä.
- `sync_addr_li` ja `sync_route_li` ovat koko laitteen taseen tasapainotus: vertailu osoitteen tai kohde-etuliitteen perusteella, ja vain erot lähetetään. Jos sama osoite esiintyy useammin, viimeisin muoto voittaa; etuliitteen vaihto on yksi poisto ja yksi lisäys.
- Reitkien vertailussa molemmat puolet kulkevat `norm_route`n läpi. Oletustoteutus maskaa kohde-etuliitteen verkon osoitteeseen ja muuntaa määrittämättömän ensilähteen `None`ksi; Linux muuntaa lisäksi metricin `0` ydinohjelman oletusprioriteetiksi `1024`, joten Linuxin `metric: 0` tarkoittaa oletusprioriteettia, ei jokaisena. Toteutuksen on oltava idempotentti, ja `add_route`, `del_route`, `route_li` käyttävät samaa muotoa.

### Ohjaustason snapshotit

`CtlCache` tallentaa laitteelle asennetut osoitteet ja reitit, jotta `TunCtl::addr_li` ja `TunCtl::route_li` ei tarvitse lukea ydinohjelmaa joka kerta.

Se ylläpitää vain snapshot-identiteetin sääntöjä; järjestelmähdut, errno-idempotenssi ja alustakohtaiset normalisoitumiset jäävät backendille:

- Yhdelle osoitteelle säilytetään vain yksi etuliite; poisto tapahtuu osoitteen identiteetin perusteella ja tyhjentää kaikki sen etuliitemuodot.
- Oletuksena yhdelle kohde-etuliitteelle säilytetään vain yksi reitti; Linuxin hallitut reitit eriytetään kohde-etuliitteen ja metricin perusteella, macOS, Windows ja simulaatolaitteet deduplikoivat kohde-etuliitteen perusteella.
- Kun ydinohjelman kokonaista taulua käytetään kattavaan päivittämiseen, poistetaan vain täydelliset duplikaatit, joten ydinohjelmassa useita metric-arvoja samalle kohteelle on yhä näkyvissä, kunnes backend poistaa vanhat rivit.
- Osoitteen poiston jälkeen kiinnitetty reitti tyhjennetään vain ensilähteeltään, ja rivi säilyy.

### Virtuaaliverkon elinkaari

`Vnet` määrittelee neljä vaihetta: asennus, paketin vastaanotto, lähetyksen pollaus ja poisto. Ohjauskäsitelmä siirretään kutsulla eikä tallenneta verkkoon, joten verkko ei voi pitää käsitelmää, joka olisi laitteesta pidempi.

`VnetSpec`n ilmoittamat otsakevaraukset, perävaraukset ja MTU voivat olla enintään `TunCfg`:n asetukset. Vastaanotopuskuriin geometria määritellään laitteessa; `run_pinned` hylkää laajemman ilmoituksen ennen laitteen avaamista, ja `serve_local`-tapauksessa ei ole `TunCfg`:a vertailtava, joten kutsuja on vastuussa.

### Paketin kuvaus ja osoitetyypit

`PktMeta` on rajoitettu 16 byteen ja sisältää virtauksen hashin, `NetId`:n, GSO-segmenttikohtaan, tarkistussumman sijainnin ja tilan. GSO-paketeilla on kolme tilaa: ei offloadia ja täysi tarkistussuma, ei offloadia mutta tarkistussuma odottaa täyttämistä, ja segmentointi offload; offloadin ollessa mukana tarkistussumman sijainti johtuu offload-tyypistä, ja `needs_csum` ei ole enää autoritatiivinen.

`Ipv6Cidr` säilyttää rakennushetken isäntäbitit, koska osoitteiden ilmoitus on siirrettävä ydinohjelmaan sellaisenaan; vain `network` ja `Ipv6Route::masked` käyttävät maskattua verkkoa osoitettuna. `is_claimable` tarkistaa vain osoitteen ja hylkää linkinlokaalit, multicastin, loopbackin ja määrittämättömät osoitteet; etuliitteen pituuden kutsuja arvioi, ja backend palauttaa näille ilmoituksille yksiformaatistesti `NotSupported`in.

`Ipv6Route`:n `pref_src` toimii Linuxilla ja macOSilla, Windowsin eteenpäinohjausrivillä ei ole tätä kenttää, ja se osallistuu vain cache-erojen laskemiseen; `metric` toimii Linuxilla ja Windowsilla, macOSin reittipaketissa ei ole tätä kenttää, ja sekin osallistuu vain cache-erojen laskemiseen.

`TunCfg`:n oletukset riittävät avamaan yksijonoinen IPv6-kortti: MTU 1500, otsakevaraus 128 tavua, perävaraus 32 tavua, linkinlokaalien ja multicastin suodatus, ja `vnet_hdr` käytössä. Nimi rajoitetaan 15 tavuun, sallitaan kirjaimet, luvut, `_`, `-`, `.`, eikä saa päättyä pisteeseen tai välilyöntiin.

## Minimalistinen toteutus

Toteuta verkko, joka tyhjentää vain vastaanotetun erän ja ilmoittaa osoitteen asennuksen hetkellä:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Kirjoita virtuaalinen IPv6-osoite asennuksen hetkellä; virhe lopettaa tämän ajon.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Erä toistetaan, joten verkon on kopioida paketit pois, jos ne halutaan säilyttää.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Palauttaa 0, kun lähetettäviä paketteja ei ole; lähetyspolku odottaa seuraavaa laitetapahtumaa.
    Ok(0)
  }
}
```

## Liittymä

### `Vnet`

Verkkoon elinkaaren ainoa sisäänkäynti. `on_attach` ja `on_detach` onnistuvat oletuksena; `on_tun_rx` ja `poll_tun_tx` on toteutettava. Runtime pollaa samanaikaisesti vastaanottoa ja `poll_tun_tx`iä, ja kun vastaanotto valmiutuu ensimmäisenä, lähetysfuture hylätään – joten verkko voi lisätä paketteja erään etukäteen, mutta jokainen erään lisätty paketti on oltava yksilähetettävä.

### `VnetSpec`

Ilmoita otsakevaraus, perävaraus ja maksimipakettikoko, joita verkko tarvitsee. Oletukset vastaavat `TunCfg`:iä.

### `TunQueue`

Laitteen jono. `recv_batch` voidaan peruuttaa vain pakettien odotusvaiheessa; `send_batch` ei takaa peruutusturvallisuutta, vaan hylätään vain laitteen purkutilanteessa.

### `TunCtl`

Synkronoitu ohjauskäsitelmä. `apply_cmd` ohjaa `CtlCmd`:n konkreettisiin metodeihin; `sync_addr_li` ja `sync_route_li` tarjoavat minimierotason tasapainotuksen; `norm_route` määrittelee, missä muodossa laite tallentaa reitit.

### `CtlSink`

Asynkroninen ohjauksen lähetysliittymä. `submit` lähettää komenon ja täytyy laitteelle sovellettua; muut metodit ovat `TunCtl`:n samannimisten operaatioiden pika-wrapparit. Koko taulun synchronointi on koko laitteen tasapainotus – usean verkon jakaessa laitetta, käytä yksikohtaisia lisäämisiä tai poistoja.

### `CtlCache`

Backendille yhteinen osoitteiden ja reitkien snapshot. `addr_li` / `route_li` palauttavat järjestetyt ja deduplikoidut luettavat listat; `replace_addr_li` / `replace_route_li` korvaavat ydinohjelman kokonaistaulun; `record_addr` / `forget_addr` ylläpitää osoiteidentiteetin etuliitettä, `addr` hakee osoitteen ensimmäisen muodon, `contains_addr` tarkistaa, onko tismalleen muoto olemassa; `record_route` / `forget_route` ylläpitää kohde-etuliitteen reittiä, `record_route_at` / `forget_route_at` Linuxin kohde-etuliite + metric -ylläpitoon; `route_other_metric` hakee samalle kohteelle muille metric-arvoille vanhan rivin; `clear_pref_src` tyhjentää kiinnitetyn reitin ensilähteen osoitteen poiston jälkeen. Järjestelmähdut ja errno-käsittely eivät ole tässä tyypissä.

### `CtlCmd`

Ohjauskomenot: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Yksipaketin paikanpäällä muokkausliittymä otsakkeelle ja perälle. Jokainen operaatio onnistuu tai jättää paketin muuttumattomaksi: riittämättömällä varauksella palautetaan `false` tai `None`, eikä kuormitusta katkaista.

### `TunBatch`

Järjestetty eräkonteksti: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` poistaa laitteen jo vastaanottamat etupaketit.

### `TunCfg`

Laitteen asetukset. `validate` tarkistaa vähimmäis-MTU:n, jonoluvun ei-olla-nolla ja liitännän nimen laillisuuden ennen avaamista; alusta voi hylätä tämän tyypin hyväksymät arvot, ja backend raportoi.

### `Ipv6Cidr`

Osoite ja etuliitteen pituus. Tukee `FromStr`:ia: paljas osoite tulkitaan `/128`:ksi, `addr/prefix` tulkitaan vastaavaksi etuliitteeksi; etuliite yli 128 palauttaa `InvalidCidr`. `is_claimable` tarkistaa, onko osoite ilmoitettavissa.

### `Ipv6Route`

Kohde-etuliite, ensilähde ja metric. `masked` maskaa kohteen verkon osoitteeseen ja muuntaa määrittämättömän ensilähteen `None`ksi.

### `NetId`

Virtuaaliverkon identiteetti, joka kulkee paketin mukana `PktMeta`:ssa, jotta reitintuottaja voi erottaa verkot ilman kuormituksen uudelleenjaksaa.

### `TunError`

Sopimuksen yhteinen virhe. Backendit kartastoivat OS-virheet `PermissionDenied`ksi, `AlreadyExists`iksi, `NotFound`iksi, `NotSupported`iksi, `Closed`:i jne. semanttisia varianteja; luokitettavat virheet säilytetään `Io`:ksi.
