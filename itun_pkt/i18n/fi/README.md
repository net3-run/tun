# itun_pkt

Paketinpuhdistus, otsikon jäsennys, melun suodatus, summaus ja GRO/GSO-moottori puhtaalle IPv6-virtuaaliverkonliittymälle.

Alustan backendit käyttävät sitä lähettämisen ja vastaanoton kantamiseen; virtuaaliset verkot käyttävät sitä kapselointi- ja segmentointitoiminnon toteuttamiseen. Molemmat puolet jakavat saman puferin geometrian, välttäen kuorman siirtämisen tai nollauksen kuumalla polulla.

[hio_buf](https://crates.io/crates/hio_buf) -pohjainen yksiydinmuistipooli, joka jakaa muistia sivutasaamattomina lohkoina kohti.

## Suorituskykytestaus

${ ./bench.md }

## Ydintoiminnot

### Nollauksettomat puferit

`PktPool` kaventaa `hio_buf::BufPoolin` neljään kokoarvoon, joita paketti vaatii, ja suorittaa varauksen yhdellä `alloc_one`-kutsulla。

`PktBuf` kirjaa kuorman alun, pituuden ja alustetun välimerkin `init_lo..init_hi`. Uusia lohkia ei nollata; vastaavat rajat täytetään vain silloin, kun API:n on paljastamattomat tavut `&[u8]` -muodossa, jotta vastaanotuspolku ei tuota lainkaan nollaamisliikennettä.

Otsikon ja hännän varaus on osoitimen siirto: muokkaukset `push_head` / `pull_head` ja `push_tail` / `pull_tail` eivät siirrä kuormaa; `spare_head_mut` ja `spare_tail_mut` kirjoittavat varattuun alueeseen suoraan ennen siirtoa。

Oletusarvona otsikon varaus on 128 tavua, hännän varaus 32 tavua, ja erässä varataan 64 paikkaa ennakkoon. `block_byte` palauttaa annetun geometrian putoavan poolilohkon koon; `block_cap` palauttaa saman lohkon kuorkapacityn vähennetyn otsikoiden ja häntien varauksen jälkeen; `cfg_fits_block` tarkistaa, mahtuuko vastaanotusgeometria suurimpaan poolilohkoon (mukaan lukien kiinteäpituinen IPv6-otsikko); `max_block_byte` antaa poolilohkon ylärajaa.

### Jäsennys ja suodatus

`Ipv6View::parse` suorittaa yhden rajatarkistuksen kiinteäpituiselle IPv6-otsikolle ja leikkaa näkymän otsikossa ilmoitetun kuorman pituuden mukaan; palauttaa `None`, jos versio ei ole 6 tai ilmoitettu pituus ylittää puferin.

`flow_hash` hajauttaa vain kenttiä, jotka eivät muutu yksittäisen paketin myötä: virtatunniste, lähde-/kohdeosoite, seuraava otsikko sekä kiinteän otsikon perässä olevat TCP/UDP/SCTP-portit. Kuorman pituus, liikennelaji ja Hop-limiteet eivät mukana, joten saman virtan eri kokoiset paketit joutuvat samaan jonoon.

Portien luku edellyttää, että siirtoalustan otsikko seuraa kiinteää otsikkoa heti; laajennusotsikoiden ollessa läsnä `src_port` ja `dst_port` palauttavat `None`n ilman otsikkokävelystä.

`should_keep` suodattaa vain kohteen osoitteen perusteella, koska se määrää, toimitaanko paketti tälle laitteelle. `FilterCfg::strict` hylkää sekä `fe80::/10`- että `ff00::/8`-osoitteet; ei-IPv6-paketit hylätään aina.

### Virran tunnistus

`FlowKey` on GRO:n ja muxin jakama virtatunnus. `FlowKey::new(src, dst)` rakentaa avaimen, joka sisältää vain osoiteparin kahdesta `u128`-osoitteesta; `addr_hash` palauttaa osoiteparin hajautuksen, jota muxin virtavälimuisti käyttää ryhmien valintaa varten. Kentät ovat sisäistä toteutusta eivätkä kuulu julkiseen rajapintaan.

### Summaus

Summauksen toteutus laskee 32-bittiset sanat natiivisessa loppujärjestyksessä kahdeksalle rinnakkaiselle `u64`-kumulointikanavalle RFC 1071:n mukaisesti ja lasketaan 16 bittiin, välttämällä pitkät riippuvuussarjat ja helpottaen automaattista vektoriointia.

- `inet_csum` kumuloi taulun kutsujan antamaan alkusummaan.
- `ipv6_pseudo_sum` kumuloi IPv6:n pseudo-otsikon; `compute_partial_csum` palauttaa osasumman, josta offload-laitteet voivat jatkaa laskua suoraan.
- `fill_l4_csum` hyväksyy TCP/UDP-paketit, joiden IPv6-otsikko on kiinteän mittainen, nollaa summaus kentän paikan päällä ja kirjoittaa kokoarvon; jos otsikko on katkaistu, pituuskentät ovat ristiriidassa tai protokollaa ei tueta, palauttaa `false`n ja jättää paketin muuttumattomaksi.
- Kun tulos on 0, kirjoitetaan `0xffff`, jotta vastapuoli ei tulkisi nollaa kenttänä "summaus käytössä ei".

### Vastaanoton aggregointi

`GroTable::coalesce` yhdistää saman virtan segmentit lineaarisesti erässä kuusitupleen (sisältäen `NetId`n), säilyttäen säilyneiden pakettien alkuperäisen järjestyksen, ja palauttaa yhdistettyjen segmenttien määrän.

Yhdistetään vain TCP-ACK-segmentit, jotka sisältävät dataa; käsiliitännäydet, ketjun jakaminen ja muut lippuperäiset segmentit eivät mukana. UDP:tä ei yhdistetä oletuksena; `coalesce_with(batch, true)` aktivoi sen lähetyspolulle, joka on neuvottanut UDP-segmentoinnin offloadin.

Aggregointi noudattaa IPv6:n 16-bittisen kuorman pituuden rajaa ja poolilohkon rajaa: ylityksestä käytetyn rajan jälkeen nykyinen aggregointi päättyy, ja myöhemmät segmentit muodostavat uuden aggregointipään. Jokainen muokattu aggregointi laskee siirtoalustan summauksen uudelleen vain erän lopussa; muuttamattomat paketit säilyttävät alkuperäisen summauksen.

`UDP_GSO_SEG_MAX` on ytimen hyväksymien segmenttien enimmäismäärä yhdessä UDP GSO -superpaketissa (vanhemmissa ytimissä 64); lähetyspuolen aggregointi ei saa ylittää tätä.

### Lähetyssegmentointi

`gso_split` jaksaa TCP/UDP-superpaketin `PktMeta::gso_size` -mukaan ja lisää osat tulosteeseen; viimeinen osa käyttää jäljelle jääneet tavut. Jokainen osa perii lähtepaketin `net_id`:n ja `flow_hash`in ja poistaa GSO-deskriptorin. `gso_split_with` sallii osanottosikojen ja hännän varauksen määrämisen, jotta jono voi täyttää omat geometriavastuunsa.

`GSO_SEG_MAX` rajoittaa yhdessä kutsussa avattujen segmenttien määrää, estämällä hyvin pienen `gso_size`-arvon laajentamasta yhtä pakettia kymmeniätuhansiin varauksiin. Nollakuorman superpaketti tuottaa silti yhden tavallisen paketin. TCP-segmentit lisäävät järjestysnumeron ja säilyttävät `FIN`/`PSH` vain viimeisessä osassa; alkuosa säilyttää `CWR`-lipun.

Jos segmentointi epäonnistuu, jo tulosteeseen lisätyt alkusegmentit ovat edelleen läsnä; kutsujan on peruutettava tai hylkättävä koko erä eikä voi laittaa puolivalmista tuotetta linjalle。

`wire_ready` kirjoittaa koko erän muotoon, jota laitteet ilman offloadia voivat lähettää suoraan: superpaketit korvataan segmenteillä alkuperäisessä järjestyksessä ja odottavat summaukset täytetään paikan päällä. Paketteja, joita ei voi muokata, poistetaan erästä eikä koko kierrosta epäonnistuta, koska jokainen jäljellä oleva paketti on pystyttävä lähetettäväksi sellaisenaan. Kun erässä ei ole offload-pakettia, suoritetaan vain yksi deskriptoritarkistus dataa koskematta。

### Testityökalut

`test-util`-ominaisuus tarjoaa summauksin oikeat `udp6`, `udp6_flow` ja `tcp6` -pakettirakentajat sekä `echo_swap`, joka vaihtaa osoitteet ja portit ja laskee summauksen uudelleen, jaettavaksi testien, esimerkkien ja vertailujulkaisujen välillä.

## Käyttö

Seuraava toimintapolku vastaa tiedostoa `examples/pkt_pool.rs`: varataan paketti poolista, kirjoitetaan IPv6/UDP-kuorma, jäsennetään otsikko ja täytetään summaus.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("Ei IPv6-pakettia")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Summauskenttä on alun perin nolla; fill_l4_csum täydentää sen paikan päällä.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Summauksen laskeminen epäonnistui".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Rajapinta

### `PktPool::alloc_one`

Valitaan pienin käytettävissä oleva kokoarvo `headroom + tailroom + cap` -perusteella ja varataan tyhjä paketti. Jos kaikki kolme on nolla, liitos ylivuotaa tai kukaan kokoarvo ei mahdu, palautetaan `NoSpace`. Kokoarvo voi olla suurempi kuin pyydetty; ylimäärä suljetaan hännän varaukseen.

### `PktBuf::rx_buf_mut`

Palauttaa kirjoitettavan ikkunan alusta `head - prefix` lohkoon loppuun; tavut pysyvät "mahdollisesti alustamattomassa" tilassa. Backend sijoittaa ytimen lukukohdisteen suoraan tähän ikkuna ilman ennakkonollauksia.

### `PktBuf::commit_rx`

Kun vastaanotus­kutsu palautuu, todelliset kirjoitetut `total` tavua siirretään kuormaksi ja alkupiste etenee `prefix`-sijoitusta. Tämä on `unsafe`-menetelmä: kun se palauttaa `true`:n, ytimen on jo alustettava ikkunan ensimmäiset `total` tavua.

### `PktBuf::put_payload`

Lisää taulun kuorman perään, kirjoittaa suoraan kohdalle ilman ennakonollauksia. Palauttaa `false`n tilavuuden puutteessa; pakettia ei muutteta.

### `PktBatch`

`new` varaa ennakkoon erän paikkoja; `with_capacity` asettaa custom capacityn. `drain` ja `drain_prefix` pitävät alimman vektorin ja tyhjentävät alukset; `retain` säilyttävät kelpaavat paketit paikan päällä. Erä toteuttaa myös `TunBatch`n, joten `alloc_one` voi varata suoraan omistavaa poolia.

### `Ipv6View::parse`

Jäsennä kiinteäpituinen IPv6-otsikko ja tarkista ilmoitettu kuorman pituus. Palautettu näkymä lainaa paketin etuliitteen; myöhempien lukujen ja kirjoitusten tulisi päättää lainan mahdollisimman pian。

### `Ipv6View::should_keep`

Määritetään säilytys kohteen osoitteen perusteella. Vastaava itsenäiseen `should_keep(pkt, cfg)`-funktioon, joka on vain jäsennyksen ja tarkistuksen yhdistelmä.

### `Ipv6View::flow_hash`

Palauttaa virtahajautuksen, jota käytetään jonon valintaa ja virran affiniteetin ylläpitoa varten. Laajennusotsikot eivät aiheuta virhettä; porttien osa käsittelen lukukelvottomana.

### `FlowKey`

GRO:n ja muxin jakama virtatunnus. `FlowKey::new(src, dst)` rakentaa avaimen, joka sisältää vain osoiteparin kahdesta `u128`-osoitteesta; `addr_hash` palauttaa osoiteparin hajautuksen, jota muxin virtavälimuisti käyttää suodatuslaatikoihin. Kentät ovat sisäistä toteutusta eivätkä kuulu julkiseen rajapintaan.

### `fill_l4_csum`

Täytä summaus kiinteäpituiseen IPv6-pakettiin TCP/UDP-paketteille. Hyväksytään vain siirtoalustan otsikot, jotka tämä krate voi koodata täydellisesti; muut protokolot tai virheelliset paketit palauttavat `false`n.

### `GroTable::coalesce`

Aggregera paikan päällä ja palauta yhdistettyjen määrä. `coalesce_with(batch, udp)` hallitsee, yhdistetäänkö UDP:tä; lähetyspoluille, jotka eivät ole neuvotelleet UDP-segmentoinnin offloadia, tulisi välittää `false`.

### `gso_split` / `gso_split_with`

Jakaa superpaketin deskriptorin mukaisesti ja lisää tulosteeseen. Oletusarvona 128/32 tavua varaa; käytä `gso_split_with`, jos jono on sitoutunut toiseen geometriaan.

### `GSO_SEG_MAX`

Enimmäismäärä segmenttejä, jotka avataan yhdessä `gso_split`-kutsussa, kiinteästi 2048.

### `wire_ready`

Kirjoita uudelleen kaikki erän paketit, joissa on GSO tai odottava summaus, tavallisiksi paketeiksi, jotka voidaan lähettää suoraan linjalle. Kun offload-paketteja ei ole, kustannus on vain yksi deskriptoritarkistus pakettia kohti.

### Summauksen apufunktiot

- `inet_csum(data, initial)`: Kumuloi tavutaulun kutsujan 64-bittiseen alkusummaan RFC 1071:n mukaisesti.
- `csum_fold(acc)`: Lasketaan 64-bittinen akkulaattori 16-bittiseen yhden komplementin summaan.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: IPv6-pseudo-otsikon osasumma.
- `compute_partial_csum(...)`: Palauttaa summauksen siemenen, josta offload-laitteet voivat jatkaa laskua suoraan.

### Protokollavakiot

`IPV6_HDR_LEN` on 40; `PROTO_TCP`, `PROTO_UDP` ja `PROTO_ICMPV6` ovat vastaavasti 6, 17 ja 58, ja niitä käytetään pakettien rakentamiseen ja jäsennys­päätöksiin.

### Geometrian ja suodatuksen apufunktiot

- `block_byte(headroom, tailroom, mtu)`: Palauttaa annetun geometrian putoavan poolilohkon tavumäärän; palauttaa `None`, jos se ei mahdu.
- `block_cap(headroom, tailroom, mtu)`: Palauttaa poolilohkon kuorman kapasiteetin vähennetyn otsikon ja hännän varauksen jälkeen; palauttaa `None`, jos se ei mahdu.
- `cfg_fits_block(headroom, tailroom, mtu)`: Tarkistaa, mahtuuko vastaanotusgeometria suurimpaan poolilohkoon, kiinteäpituinen IPv6-otsikko mukaan lukien.
- `max_block_byte()`: Poolilohkon yläraja.
- `should_keep(pkt, cfg)`: Jäsennä ja määritä, tuliko paketin säilyttää; `FilterCfg::strict()` hylkää linkkikohtaiset ja multicast-kohteenosoitteet.

### Testipakettien rakentajat

`test-util`-ominaisuus vie `udp6`, `udp6_flow`, `tcp6` ja `echo_swap`. Ne tuottavat summauksin oikeat paketit, jaettavaksi testien, esimerkkien ja vertailujulkaisujen välillä; ne eivät sisälly julkaisurakennukseen.

## Riippuvuudet

- [itun_trait](https://crates.io/crates/itun_trait): Paketin ja erän sopimus, `PktMeta` ja `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): Sivutasaamaton lohkopooli ja kokojaksotus.
- [ihash](https://crates.io/crates/ihash): Virtahajautus.

## Suorituskykytestauksen yksityiskohdat

${ ./bench/detail.md }
