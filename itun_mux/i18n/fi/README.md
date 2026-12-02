# itun_mux

Mahdollistaa useiden itsenäisten virtuaaliverkkojen samassa TUN-laitteessa jakamisen.

Ohjaustaso osoittaa ensin, ettei verkkojen osoitteiden ja reititysalkuehtojen välillä ole päällekkäisyyksiä, ja tiivistää jokaisen muutoksen minimimuutokseksi; datataso ohjaa liikenneä kohdeosoitteen pisimmällä alkuehdolla ja kiinnittää vahvistetut suuntaukset vastaavaan verkkoon rajatussa suuntavarmennoksessa.

Sopii tilanteisiin, joissa samalla isännällä ajetaan useita päällystysverkkoja ja kaiken liikenteen halutaan jakavan yhden virtuaaliverkkokortin sekä ydin sitomalla lähetys-vastauskierrosyhteys.

## Suorituskyvyn arviointi

${ ./bench.md }

## Ydinkapasiteetit

### Vastakohtaiset väitteet

`MuxClaim` kuvaa verkon käyttämät paikalliset osoitteet, reitit ja MTU. Molempien listat käsitellään joukkoina: ne järjestetään ja dedusoituvat ennen vertailua, joten kutsujan antama järjestys ei vaikuta muutoksiin.

Samassa väitteessä saman osoitteen osalta säilytetään vain laajin alkuehto ja saman kohde-alkuehdon osalta vain pienin metriikka; tämä vastaa ydinkoodin lopullisesti säilyttämiä kirjoituksia.

`ClaimTable::upsert` tekee kaiken validoinnin ensin ja lähettää sen sitten yhdellä kertaa:

- Osoitteen on oltava ilmoitettavissa; linkkikeskeiset, monisilmäisyys-, loopback- ja määrittämättömät osoitteet palauttavat `NotSupported`.
- Reitin ensisijaisen lähteeseen on oltava tämän verkon osoitteissa, muuten palautetaan `Conflict`. Ydin kytkee reitin ensisijaisen lähteen irti, kun osoite katoaa; toisen verkon poistaman osoitteen vuoksi tämä väite jää pysyvästi erilleen laitteesta, eikä mikään myöhempi muutos voi korjata tilannetta.
- Uuden väitteen osoitteiden ja reititysalkuehtojen ei saa päällekkäistyä muiden verkkojen vastaavien kanssa, muuten palautetaan `Conflict`; hylätty väite ei osittain sovellu.

Osoitteen alkuehdon vaihto kirjoittaa uudelleen myös siihen kiinni reitit, jotta ensisijainen lähteestä palautuu, kun osoite asennetaan uudelleen; kun osoite poistetaan pysyvästi, verkon siihen kiinni reitit tyhjennetään ensisijaisen lähteen osalta.

### Minimimuutokset ja virheiden korjaus

`MuxDelta` sisältää vain todella muuttuneet kirjat: osoitteiden lisäys/poisto, reittien lisäys/poisto, uusi pienin MTU tai merkki siitä, että ”viimeinen MTU:ta ilmoittava verkko on poistunut”.

`ClaimTable::sync_ctl` toistaa muutokset synkroni laitteen kätijä; kolmas parametri on laitteen avauksessa käytetty MTU, jota käytetään palautukseen, kun viimeinen MTU:ta ilmoittava verkko poistuu.

- Ennen toistoa muutos validoidaan vastaamaan nykypöytää, mukaan lukien jaettu MTU. Jos välissä uusi väite on tuottanut muutoksen, vanha muutos palauttaa `Superseded` eikä laitetta ajella takaisin vanhaan tilaan.
- Osoitteet ja reitit sovelletaan ensin ja MTU viimeisenä; jos laite hylkää jonkin MTU:n, se ei estä saman muutoksen osoitteiden ja reittien soveltamista.
- Poistot suoritetaan ennen lisäyksiä, jolloin osoite ei hetkellisesti ilmesty kahdesti; laitteen jo vastaavat kirjat jätetään väliin, joten saman muutoksen toisto on idempotentti.
- Osoitteen poisto tyhjentää siihen kiinni reittien ensisijaisen lähteen, joten reitityksen snapshotti luetaan osoitteiden vaiheen jälkeen, jotta seuraavat lisäykset voivat kirjoittaa sen uudelleen.

Jos kiellet vaihe epäonnistuu, taulu merkitään korjauskuntoon. Seuraava väitemuutos ilmoittaa uudestaan kaikki nykyiset kirjat ja täydentää epäonnistuneen muutoksen loputtomat poistot; muuten poistetun verkon osoitteet tai reitit jäisivät laitteelle pysyvästi.

`ClaimTable::submit` lähettää asynkronisesti `CtlSink`-välityksellä ja käyttää samaa tuoreusvalidointia ja virhekirjanpitoa. `MuxDelta::submit` on karkea lähetysväylä ilman taulua: se ei voi vertailla laitteen snapshottiia eikä validoida, onko muutos edelleen ajantasalla, joten se soveltuu vain tilanteissa, joissa `ClaimTable` ei ole saatavilla.

### Jakaminen ilman lukkoja

`MuxRouter` rakentaa peiteastiat alkuehdon pituuden mukaan ja hakee pisimmästä lyhyimpään; jos virtauksen lähdeosoite ei ole kohde-alkuehdossa, sen on myös oltava matched verkossa.

Lähetys- ja vastaanotusreitit eivät ota lukkoja, koske atomimuuttujia, tee pakettikohtaisia kuormanalloituksia tai mene välilevyttämiskerros:

- `dispatch_rx` valitsee verkon kohdeosoitteen perusteella, validoi lähdeosoitteen kuuluvuuden, kirjoittaa `PktMeta::net_id` ja välittää takaisin kutsun alkuperäisessä järjestyksessä.
- `collect_tx` validoi vain, että kohdeosoite kuuluu lähettävään verkkoon. Virtuaaliverkot ovat samaa prosessia, joka pitää laitteen käden; lähdeosoitteen harhautus ei ole rajaa, joka tätä kerrosta suojaa; vain kohdeosoitteen tarkistus sallii verkkojen laillisesti käyttää linkkikeskeisiä lähdeosoitteita.

`FlowCache` käyttää `itun_pkt::FlowKey` osoitteen paria avaimena, `addr_hash` ryhmän valintaan, 4-vuorottelua, kiinteä yläraja `FLOW_CACHE_LIMIT` (4096 kirjaa); kirjat vanhenevat `FLOW_TTL_SEC` (180 s) käyttämättömyyden jälkeen. Tyyppi määritellään `itun_pkt`-kirjastossa, `itun_mux` ei enää vie samaa tyyppiä. Taulun tyhjennys tapahtuu sukupolvunumerolla vakioajassa ilman kuorman käyttöä.

Alkuehtojen listan muuttumatta tapahtuva kuumamuutos (esim. vain MTU:n säätö) säilyttää suuntavarmennoksen; mikä tahansa alkuehdon muutos tyhjentää varmennoksen, koska varmuksessa oleva verkko ei välttämättä enää omista siihen kiinni kohdetta.

### Liittymä

`Mux` pitää yhtä aikaa `ClaimTable`n ja `MuxRouter`n. Yksi väitemuutos päivittää ohjaustaulun, reititysalkuehdot ja muutokset yhtä aikaa, välttäen tilanteen, jossa taulu päivitetään mutta reititys unohtuu, jolloin liikenne suunnataan poistettuun verkkoon.

Kaksi kohdetta voi käyttää itsenäisesti: kun ohjaus- ja datatasoa halutaan ajaa eri ytimillä, `ClaimTable` ja `MuxRouter` yhdistetään suoraan.

## Käyttö

Alla oleva kulku vastaa `examples/claim_router.rs`:a: ilmoitetaan kaksi alkuehtoa, jotka eivät päällekkäisty, validoidaan ristiriitaisen väitteen hylkäys, ja välitetään paketti vastaavaan verkkoon kohde-alkuehdon perusteella.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Loo IPv6/UDP-paketin; jakaminen lukee vain osoitteita eikä validoi siirto-kerroksen tarkistussummaa.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} osoitetta +{} reittiä; net_b +{} osoitetta +{} reittiä; voimassa oleva MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Yksi osoite tai reitti voi kuulua vain yhteen verkkoon; päällekkäiset väitteet hylätään ennen soveltamista.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("Reititetään verkkoon {net:?}, kuorma {} tavua", pkt.payload().len());
  });
  Ok(())
}
```

Kun muutokset sovelletaan laitteeseen, käytetään synkroni kätijää:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Kolmas parametri on laitteen avauksessa käytetty MTU; viimeisen MTU-väitteen poistuessaan palautetaan tätä kautta.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Liittymät

### `ClaimTable::upsert`

Vaihtaa verkon koko väitteen ja palauttaa minimimuutoksen. Validoinnin epäonnistuessa taulu ja laite eivät muutu.

### `ClaimTable::add_addr` / `del_addr`

Lisää tai poista osoite olemassa olevaan väitteeseen ja palauttaa muutoksen. Jos osoite on jo väitteessä tai sitä ei ole, palautetaan tyhjä muutos ilman järjestelmäsoittoa.

### `ClaimTable::add_route` / `del_route`

Lisää tai poista reitti olemassa olevaan väitteeseen ja palauttaa muutoksen. Reitit normalisoitaa ensin verkon osoitteiden perusteella ennen vertailua.

### `ClaimTable::remove`

Poista verkko ja palauta sen vapauttamamat osoitteet ja reitit.

### `ClaimTable::claim` / `effective_mtu`

Luetaan verkon nykyinen väite sekä kaikkien liitettyjen verkkojen pienin MTU.

### `ClaimTable::sync_ctl`

Toista muutos `TunCtl`:ssä. Ensimmäisenä tarkistetaan tuoreus; epäonnistuessaan merkataan korjauskunto; MTU lähetetään viimeisenä.

### `ClaimTable::submit`

Lähetä muutos asynkronisesti `CtlSink`-välityksellä; validointi ja virhekirjanpito ovat samat kuin `sync_ctl`-kutsussa.

### `MuxDelta::is_empty`

Tarkista, sisältääkö muutos laitetointoja.

### `MuxDelta::submit`

Lähetä muutos suoraan ilman `ClaimTable`-taulua: poistot ensin, sitten lisäykset, lopuksi MTU. Tuoreutta ei voi validoida; toistuvien lähetysten konvergenssi perustuu vain laitetointojen idempotenssiin.

### `MuxRouter::upsert`

Asenna tai vaihda verkon omat kohde-alkuehdot. Alkuehtojen lista normalisoitaa ja vertailaan; vain listan muutos rakentaa peiteastiat uudelleen ja tyhjentää suuntavarmennoksen.

### `MuxRouter::remove`

Poista verkko ja tyhjennä siihen kiinni suuntavarmennoksen kirjat.

### `MuxRouter::dispatch_rx`

Osoittaa kohdeosoitteen pisin-alkuehto -säännöllä, validoi lähdeosoitteen kuuluvuuden, kirjoittaa `net_id` ja välittää takaisin kutsun. Epäsopiva tai verkon ulkopuolelta tuleva paketti hylätään.

### `MuxRouter::collect_tx`

Yhdistää kohdeosoite verkon `net` alle tulevat paketit verkkokortin lähetyspakkaukseen ja kirjoittaa `net_id`; muut paketit hylätään.

### `MuxRouter::flow_len`

Palauttaa nykyisten kiinni suuntavarmennoksen kirjeiden lukumäärän, joka käytetään varmuksen heiluntaa seurantaan.

### `FlowCache::get` / `insert`

Julkiset varmuksen kysely- ja kirjoitusliittymät, avain tyyppi `itun_pkt`-kirjastosta:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Avain sisältää vain osoitteen parin; muut kentät ovat itun_pkt:n sisäisiä.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` ei päivitä aikaleimaa; `insert` korvaa vanhentuneen tai vanhimman kirjeen, kun ryhmä on täynnä.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` päivittää sekä väitetaulun että reititysalkuehdot; hylkäyksessä kumpikaan puoli ei muutu.

## Riippuvuudet

- [itun_trait](https://crates.io/crates/itun_trait): osoitteet, reitit, `TunCtl`, `CtlSink` ja `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6-parsitus, pakettilähetys ja suuntavarmennoksen avain `FlowKey`.
- [ihash](https://crates.io/crates/ihash): alkuehtojen taulun ja suuntavarmennoksen peite.
- [coarsetime](https://crates.io/crates/coarsetime): suuntavarmennoksen hienorakenteinen kello.

## Suorituskyvyn arvioinnin yksityiskohdat

${ ./bench/detail.md }
