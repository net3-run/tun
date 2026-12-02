# itun_mock

Etuvapaa kaksisuuntainen virtuaalinen verkkokorttisimulaattori.

Yhdistää kaksi virtuaalista linkkiä muistissa, joten kokonaisten pakettien vastaanoton, suodatuksen, jakelun, takaiskiten ja ohjaustason prosessien suorittaminen on mahdollista ilman ylläpitooikeuksia, ydinajureita eikä todellisia laitteita.

Sopii yksikkötesteihin, esimerkkeihin ja benchmark-aineistoihin; toimii myös Mirin alla.

## Ydintoiminnot

### Päriloppupisteet

`MockTunPair::new` luo molemmat päätepisteet `TunCfg`:n mukaan. Jokaisella päätepisteellä on oma ohjaustaso ja `queue_cnt` jonoa; kun nimi on tyhjä, päätepisteet nimetään `mock0` ja `mock1` erikseen, kun nimi on määritetty, molemmat päätepisteet jakavat saman nimen, koska ne kuvaavat samaa virtuaalista linkkiä.

Jonot perustuvat `Rc<RefCell<..>>`-rakenteeseen, koko olio on `!Send`, mikä vastaa sen korvaamaa yksilankaisea runtime-aytöympäristöä; se täytyy säilyttää luomislanallaan.

### Datataso

Yhden päätepisteen lähettämät paketit kulkevat ensin sen oman kohina- ja MTU-suodatuksen läpi, jolloin ne toimitetaan IPv6-viisotupletähälytyksen perusteella vastapäisen päätepisteen jonoon, simuloimassa todellisten monijonoisten verkkokorttien RSS-toimintaa.

Poolilohkot siirretään suoraan päätepisteiden välillä; menopaluu siirtää vain yhden osoittimen eikä kuorman tavuja kopioida; kun lohkon viimeinen haltija vapauttaa sen, se palaa alkuperäiseen pooliin.

Jokainen jono sisältää enintään `QUEUE_CAP` (64) pakettia:

- `send_batch` hyväksyy vain etujaksot, jotka mahtuvat ja jotka on ohjattu järjestyksessä; jos edes ensimmäinen paketti ei mahdu, palautetaan 0 ja loput jäävät erään sisään.
- `recv_batch` pysähtyy tyhjälle jonolle, kunnes vastapuoli kirjoittaa ja herättää sen; sitä voidaan käyttää takaiskiten ja peruutusturvallisuuden varmennukseen.

Sekä lähetyssä että vastaanotossa suodatetaan kohinaa ja MTU-ylimitystä; todelliset backendit suodattavat vain vastaanottopuolella, simulaattori on ankarampi.

Vastauksen paketti käyttää suoraan lähettäjän `PktMeta`-metatietoja, mukaan lukien `net_id` ja GSO-deskriptorit, ilman todellisen laitteen deskriptorien uudelleenrakentamista. Testit, jotka riippuvat laitteiden välisestä metatiedosta, pätevät vain simulaattorissa.

Jonot kukin puoli on täsmälleen `queue_cnt`:n suuruinen, joten monijonoinen jakelu edustaa vain Linuxia; macOSin ja Windowsin todelliset backendit avaavat vain yhden jonon.

### Ohjaustaso

`MockTunCtl` ylläpitää muistissa MTU:n, virtuaaliset IPv6-osoitteet ja reititystaulun; niitä voi lukea takaisin reaaliajassa dynaamisten ohjauksen vaikutusten varmennukseen. Semantiikka on yhdenmukainen todellisten backendien kanssa:

- Yksi osoite yhtä etunimeä kohti, yksi kohde-etunimi yhtä reittiä kohti, poisto tapahtuu identiteetin mukaan.
- Linkkilokaali, multicast, loopback ja määrittämättömät osoitteet palauttavat `NotSupported`.
- Osoitteen poisto tyhjääsi kiinnitetyn reitin ensisijaisen lähdeosoitteen.
- `add_route` korvaa rivin vain kun metric poikkeaa, yhdenmukaisesti Linuxin ja Windowsin kanssa; macOS säilyttää vanhan rivin, metricin vaihto vaatii `sync_route_li`:sta yhden poiston ja yhden lisäyksen.
- `del_route` poistaa kohde-etunimen mukaan, yhdenmukaisesti macOSin ja Windowsin kanssa; Linux poistaa kohteen ja metricin perusteella ja poistaa vain snapshottirivit.
- Etunimen muuttaminen ei tyhjennä ensisijaista lähdettä, yhdenmukaisesti macOSin ja Windowsin kanssa; Linux tyhjentää sen.
- `norm_route` muuntaa metric-arvon `0` arvoksi `1024` Linuxin mukaisesti.

Simulaattori käyttää Linuxin metric-käännössääntöä, jotta sama deklarointi on kohtuullisen yhdenmukainen kaikissa kolmessa backendissa; `del_addr` tyhjääsi kiinnitettyjen reittien ensisijaisen lähteen, yhdenmukaisesti Linuxin ja macOSin kanssa. Kun tarkat Linuxin reittipohjaiset poistosemantit vaaditaan, käytä mux-testien laitteen simulaattoria.

Avauksessa validoidaan `vnet_hdr`:n 10 tavun otsikkovaraus ja jonot 256 ylärajana, yhdenmukaisesti Linuxin kanssa. `set_mtu` hylkää arvot, jotka ovat pienempiä kuin IPv6:n minimi tai suuremmat kuin avauksen MTU: vastaanottoikkuna määritellään avauksessa, ja kuten todellisilla laitteilla, ikkunaa voidaan vain laajentaa uudelleen avaamalla.

## Käyttö

Seuraava virtaus vastaa tiedostoa `examples/pair_echo.rs`: lisätään osoite toiseen päähän, lähetetään IPv6/UDP-paketti toisesta päästä, vastaanotetaan vastapuolen päässä ja luetaan ohjaustaso takaisin.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

//// Luo IPv6/UDP-paketti; simulaattori suodattaa ja jakaa vain IPv6-otsikon perusteella.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(1500);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg)?;
  let local: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  side_a.ctl.add_addr(local)?;

  let mut server = side_a.queue_li.remove(0);
  let mut client = side_b.queue_li.remove(0);
  let peer: Ipv6Addr = "2001:db8:1::2".parse()?;
  let rt = Runtime::new()?;

  rt.block_on(async {
    let raw = udp_packet(peer, local.addr(), b"ping");
    let mut tx = PktBatch::new(PktPool::new());
    let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    tx.push(pkt);
    let sent = client.send_batch(&mut tx).await?;

    // Vastapuoli toimittaa paketin IPv6-viisotupletähälytyksen perusteella; yksijonotilassa paketti osuu aina tähän jonoon.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Lähetetty {sent} pakettia, vastaanotettu {got} pakettia, ensimmäisen kuorman {} tavua",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, osoite={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Rajapinta

### `MockTunPair::new`

Luo molemmat päätepisteet asetuksen mukaan. Palauttaa virheen, jos asetus on virheellinen, vastaanoton geometria ei mahdu poolilohkoon, `vnet_hdr`:n otsikkovaraus on alle 10 tavua, jonot on 0 tai yli 256; ei jätä puolivalmiita olioita.

### `MockSide`

Yhden päätepisteen julkiset kentät: `ctl` on ohjaustaso ja `queue_li` on `queue_idx`:n mukaisessa järjestyksessä olevat jonot.

### `MockTunQueue::rx_len`

Palauttaa tässä jonossa tällä hetkellä odottavien pakettien määrän. Testi voi varmistaa jonon epämetyyden ennen `recv_batch`-pysähdystä.

### `QUEUE_CAP`

Yksittäisen vastaanottojonon kapasiteetti, kiinnitetty arvoksi 64.

### `MockTunCtl`

Toteuttaa `TunCtl`:n, tarjoaa `name`, `if_idx`, `mtu`, `set_mtu`, osoitteiden ja reittien lisäyksen/poiston ja takaisinluettavan sekä `norm_route`:n. Lisäys ja poisto ovat idempotentteja, ja `sync_addr_li` sekä `sync_route_li` konvergoi ilman erityistapoja.

## Riippuvuudet

- [itun_trait](https://crates.io/crates/itun_trait): laitteiden, jonot, ohjaustaso ja virtuaaliverkkosopimukset.
- [itun_pkt](https://crates.io/crates/itun_pkt): poolilohkot, IPv6-jäsennys ja kohinasuodatus.
- [hio](https://atomgit.com/net3/hio): `sync`-ominaisuuden tarjoama yksilankainen herätysprimitiivi.
