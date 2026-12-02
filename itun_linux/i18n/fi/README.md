# itun_linux

Linuxin natiivi monijono- ja offload-kiihdytetty TUN-taustajärjestelmä.

`IFF_MULTI_QUEUE`-lippua käyttämällä kullekin ytimelle sidotaan oma jonokuvauksensa; `IFF_VNET_HDR`-lipun avulla virtio-offload-otsake luetaan ja kirjoitetaan paikan päällä paketin otsakkeen varausalueella; ja natiivin `AF_NETLINK`-rajapinnan kautta hallitaan IPv6-osoitteita ja -reittejä.

Sopii Linuxilla rakennettaviin overlay-verkkoihin tai edelleenlähetyssohjelmiin, joissa jokaisella ytimellä on oma jono ja jotka vaativat GSO/GRO-offloadin ja alhaiset järjestelmäkutsukustannukset.

## Suorituskyvyn arviointi

${ ./bench.md }

## Keskeiset ominaisuudet

### Laite ja jonot

`LinuxTun::open` luo yhden TUN-rajapinnan ja palauttaa ohjauskahvan sekä määrityksen mukaisen määrän avattuja jonoja. Ensimmäinen jono vastaa rajapinnan luomisesta, ja ydin antaa sille nimen; muut jonot liitetään samaan rajapintaan. Jonojen enimmäismäärä on 256.

Kun `vnet_hdr` on käytössä, kukin jono lukee ja kirjoittaa 10 tavun `virtio_net_hdr`-rakenteen paketin otsikon varausalueella; otsikon varauksen on oltava vähintään 10 tavua.

Laitetta avattaessa neuvotellaan offload-ominaisuudet:

- Pyydetään `TUN_F_CSUM`, `TUN_F_TSO6` ja `TUN_F_USO6`.
- Jos vanha ydin hylkää `TUN_F_USO6`-arvon, palataan pelkkään TCP-offloadiin, ja laite voidaan silti avata normaalisti; `LinuxTunCtl::udp_gso` kertoo, onko UDP:n segmentointioffload käytettävissä.
- Kun `vnet_hdr` poistetaan käytöstä, laitetason offload-maski asetetaan nollaan, jotta pysyvä rajapinta ei jatkaisi edellisen prosessin asetuksilla.

Avattaessa laitteen aggregoinnin yläraja asetetaan `RTM_NEWLINK`- ja `IFLA_GSO_MAX_SIZE`-määritteillä arvoon ”poolilohko − otsikkovaraus − häntävaraus”, jotta lähes 64 KiB:n aggregaattia ei luettaisi ilman sitä vastaanottavaa poolilohkoa. Jos vanha ydin ei hyväksy kyseistä attribuuttia, se ohitetaan; tällöin menetetään vain yksi aivan ylärajan tuntumassa oleva aggregaatti, eikä se vaikuta avaamiseen.

### Pakettien vastaanotto

Jonokuvaukset avataan `O_NONBLOCK`-tilassa. Jokaisella vastaanottokerralla yritetään yhtä ei-blokeeraavaa lukua; tyhjä jono antaa kuvauksensa `hio`:n `wait_raw_fd`:lle, lukee vasta kun se on valmis, eikä pollaa tyhjäkäynnillä.

Kun `vnet_hdr` on käytössä, käytetään kaksiosaista `readv`-kutsua: ensimmäinen osa luetaan suoraan paketin otsikon varausalueelle ja toinen osa liitetään uudelleenkäytettävään 64 KiB:n ylivuotopuskuriin. GSO-superpaketit, jotka ylittävät ensimmäisen iovecin, kopioidaan vain kerran poolilohkoon, joka pystyy ottamaan ne vastaan, minkä jälkeen ne toimitetaan normaalisti eteenpäin.

Paketin vastaanottamisen jälkeen:

- Dekoodataan virtio-otsake ja poistetaan 10 tavun kehys; kehykset, joita ei voida jäsentää, hylätään suoraan.
- GSO-kuvauksen sisältävät paketit jaetaan jonon geometrian mukaan tavallisiksi segmenteiksi; jos jako epäonnistuu, jo lisätyt segmentit peruutetaan.
- `needs_csum`-paketeille tarkistussumma täydennetään paikan päällä ja merkintä poistetaan.
- Kohdeosoitteen perusteella tehdään linkkipaikallinen/monilähetyssuodatus ja lasketaan sen jälkeen virran hajautusarvo.

Jonot, jotka ovat juuri vastaanottaneet paketteja, tekevät muutaman ylimääräisen välittömän uudelleenyrityksen ja siirtyvät sitten odottamaan, jotta jokaista erää kohden vältettäisiin yksi ajoituksen edestakainen kierros; tyhjät jonot siirtyvät odottamaan heti ensimmäisen tyhjän luvun jälkeen.

Kun `hio`-ajonaikaa ei ole, jono palauttaa `NotSupported` eikä panikoi.

### Pakettien lähetys

Kun `vnet_hdr` ei ole käytössä, GSO- ja tarkistussumman täydennystä vaativat paketit muunnetaan ensin `wire_ready`-funktiolla suoraan verkkoon kelpaaviksi tavallisiksi paketeiksi.

Kun `vnet_hdr` on käytössä:

- Suodatetaan ensin pois virheelliset kuvaukset, jotka ydin hylkäisi, jotta yksi paketti ei aiheuta koko kirjoituskierron epäonnistumista.
- Kun erässä on vähintään kaksi pakettia, tehdään saman virran yhdistäminen: pienet segmentit yhdistetään superpaketiksi, jonka ydin segmentoi yhdellä kertaa.
- UDP-yhdistäminen otetaan käyttöön vain, kun `TUN_F_USO6`-neuvottelu onnistuu.
- Jokainen paketti kirjoitetaan `writev`-kutsulla pysyvän 10 tavun scratch-otsikon kautta, eikä alkuperäistä pakettia muuteta.

Lähetyksessä `EAGAIN`-virheen kohdalla siirrytään odottamaan, kunnes kirjoitus on valmis. Lyhyt kirjoitus tarkoittaa, että osa tavuista on jo lähtenyt verkkoon; kyseinen paketti hylätään virheen yhteydessä eikä sitä yritetä uudelleen.

### Ohjaustaso

`LinuxTunCtl` lisää ja poistaa IPv6-osoitteita ja staattisia reittejä natiivin `AF_NETLINK`-rajapinnan kautta eikä kutsu `ip`- tai `ifconfig`-komentoja.

- Osoitteita lisättäessä otetaan käyttöön `IFA_F_NODAD`, jolloin ohitetaan duplikaattiosoitteen tunnistuksen viive.
- Osoitteiden ja reittien tilannevedokset päivitetään avattaessa, rajapinnan käynnistyessä/pysähtyessä ja etuliitekonfliktin yhteydessä; tavallinen lisäys kirjataan ytimen vahvistuksen mukaan, ja osoitteen poiston jälkeen reittien tilannevedos luetaan uudelleen, koska ydin irrottaa samalla kiinnitettyjen reittien ensisijaisen lähteen.
- Yhdellä osoitteella pidetään vain yhtä etuliitettä; saman osoitteen toinen etuliite poistetaan ensin ja lisätään sitten, ja poisto nollaa kiinnitettyjen reittien ensisijaisen lähteen.
- Metric-arvo `0` normalisoidaan ytimen oletusprioriteetiksi `1024`.
- Vain tilannevedokseen tallennetut reitit poistetaan; järjestelmän tai muiden prosessien samaan kohteeseen luomia reittejä ei poisteta vahingossa.
- Kun offload poistetaan käytöstä, laitteen maski nollataan.

## Käyttö

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Osoitteet ja reitit tulevat voimaan vasta, kun rajapinta on up-tilassa.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Jos ydin ei ole neuvotellut UDP-segmentointioffloadia, lähetyspuoli ei yhdistä UDP-datagrammeja.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Kukin jono tulee sitoa omaan ytimeensä; tässä näytetään vain yhden jonon vastaanottokutsu.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

Ohjaustason osoitteiden ja reittien lisäys ja poisto:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Ensisijaisen lähteen on oltava osoite, joka on jo ilmoitettu tällä rajapinnalla.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Oikeudet

`/dev/net/tun`-tiedoston avaaminen, `TUNSETIFF`, rajapinnan MTU:n ja lippujen muuttaminen sekä osoitteiden ja reittien lisääminen ja poistaminen netlinkin kautta vaativat kaikki `CAP_NET_ADMIN`-oikeuden, ja ohjelmaa ajetaan yleensä root-käyttäjänä.

Kun oikeudet eivät riitä, käyttöjärjestelmän virhe muunnetaan virheeksi `TunError::PermissionDenied`. Crate ei korota oikeuksiaan itsestään; jos oikeuksien korottaminen tai palveluksi muuttaminen on tarpeen, `itun`-craten `hot`-ominaisuuden kanssa voi käyttää [elev](https://crates.io/crates/elev)-cratea.

## Rajapinta

### `LinuxTun::open`

Luodaan laite ja palautetaan `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Virhe palautetaan, jos määritys on virheellinen, jos jonojen määrä ylittää 256, jos otsikon varaus ei riitä virtio-otsakkeelle, jos geometria ylittää poolilohkon tai jos käyttöjärjestelmäkutsu epäonnistuu.

### `LinuxTunQueue`

Toteuttaa `TunQueue<Batch = PktBatch>`, ja tarjoaa `queue_idx`, `recv_batch` ja `send_batch`. Kukin jono tulee sitoa erilliseen ytimeen.

### `LinuxTunCtl::set_up`

Käytetään `SIOCGIFFLAGS` / `SIOCSIFFLAGS`-kutsuja vain `IFF_UP`-lipun vaihtamiseen, muut liput säilytetään, ja osoitteiden sekä reittien tilannevedokset päivitetään.

### `LinuxTunCtl::udp_gso`

Ilmoitetaan, hyväksyykö laite `TUN_F_USO6`-arvon. Vain jos arvo on tosi, lähetyspuoli yhdistää UDP-segmentit.

### `LinuxTunCtl`:n `TunCtl`-toteutus

Tarjoaa `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li` ja `norm_route`. MTU ei saa ylittää avattaessa annettua arvoa; osoitteiden ja reittien poisto sovitetaan laitteen identiteetin perusteella, ja jo olemattoman kohteen poisto katsotaan onnistuneeksi.

## Riippuvuudet

- [itun_trait](https://crates.io/crates/itun_trait): jonojen, ohjaustason ja osoitteiden tyypit.
- [itun_pkt](https://crates.io/crates/itun_pkt): pooli, IPv6-jäsennys, tarkistussummat ja GRO/GSO.
- [hio](https://atomgit.com/net3/hio): tiedostokuvauksen valmiuden odotus, jonka `watch`-ominaisuus tarjoaa.
- [libc](https://crates.io/crates/libc): TUN-ioctl- ja netlink-järjestelmäkutsut.

## Suorituskyvyn arvioinnin yksityiskohdat

${ ./bench/detail.md }
