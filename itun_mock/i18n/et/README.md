# itun_mock

Erivõimeta kaussuunaline virtuaalse võrgukaardi simulaator.

Ühendab memoorias kaks virtuaalset linki; täieliku paketite vastuvõtu, filtreerimise, liikluse jaotamise, tagusurve ja juhtimistasandi protsesside käitamiseks pole vaja administraatori õigusi, tuumadraivereid ega füüsilisi seadmeid.

Sobib ühiktestideks, näidete ja bencšmarkide komplektideks; töötab ka Miri all.

## Põhivõimad

### Paarisendpunktid

`MockTunPair::new` loob kahe lõpu ühendid vastavalt `TunCfg`-ile. Igal lõpul on sõltumatu juhtimistasand ja `queue_cnt` järjestust; kui nimi on tühi, nimetatakse kaks lõppu vastavalt `mock0` ja `mock1`; kui nimi on määratud, jagavad kaks lõppu sama nime, kuna need kirjeldavad sama virtuaalset linki.

Järjestused põhinevad `Rc<RefCell<..>>`-l; kogu objekt on `!Send`, vastavalt asendatavale ühelõngalistele ajurakendustele; see peab jääma lõngale, millel see loodi.

### Andmetasand

Ühele lõpule saadetud paketid läbivad esmalt selle enda müra- ja MTU-filtreerimise, seejärel jagatakse need IPv6 viiekordse hashi põhjal teise lõpu järjestusse, simuleerides tõelise mitmejärjestusega võrgukaardi RSS käitumist.

Pooliplokke edastatakse otse kahe lõpu vahel; ringteekond liigutab ainult ühe näitaja, laengubaite ei kopeerita; kui ploki viimane omanik vabaneb, naaseb see esialgsesse poodi.

Iga järjestus hoiab maksimaalselt `QUEUE_CAP` (64) paketti:

- `send_batch` aktsepteerib ainult eel-osa, mis mahtub ja on järjest ruuterdatud; kui esimene pakketti ei mahu, tagastatakse 0, ülejäänud jäävad partiisse.
- `recv_batch` peatub tühja järjestuse juures, kuni vastaspool kirjutab ja äratab; seda kasutatakse tagusurve ja tühistamise turvalisuse kinnitamiseks.

Ka saate- kui ka vastuvõtupoolsel teostatakse müra- ja üle-MTU filtreerimine; tõelised taustad filtreerivad ainult vastuvõtupoolsel; simulaator on rangem.

Vastuvõtt kasutab otse saatja `PktMeta`-d, sealhulgas `net_id` ja GSO kirjeldajad; ei simuleeri tõelise seadme kirjeldajate uuesti loomist. Testid, mis sõltuvad seadmetevahelisest metaandmest, kehtivad ainult simulaatori puhul.

Iga poole järjestuste arv on rangelt võrdne `queue_cnt`-ga, seega mitmejärjestuse jaotamise testid esindavad ainult Linuxi; macOS-i ja Windowsi tõelised taustad avavad ainult ühe järjestuse.

### Juhtimistasand

`MockTunCtl` hoobib mälus MTU, virtuaalset IPv6 aadressi ja marsruuti; reaalajas lugemata tagasi saab kontrollida dünaamilise juhtimise mõju. Semantika on tõeliste taustadega kooskõlas:

- Üks aadress ühe eesliidena, üks marsruut ühe sihteesliidena, kustmine kehtestatakse identiteedi põhjal.
- Linkilokaalne, leviv, lüli ja määramata aadressid tagastavad `NotSupported`-i.
- Aadressi kustmine eemaldab kinnitatud marsruudi eelistatud allika.
- `add_route` asendab rea ainult siis, kui meeter erineb, kooskõlas Linuxi ja Windowsiga; macOS hoiab vana rea, meetri muutmine nõuab `sync_route_li`-ga ühte kustmist ja ühte lisamist.
- `del_route` kustmib sihteeslase põhjal, kooskõlas macOS-i ja Windowsiga; Linux kustmib sihteeslase ja meetri põhjal ning eemaldab ainult salvereaid.
- Eeslase muutmine ei eemalda eelistatud allikat, kooskõlas macOS-i ja Windowsiga; Linux eemaldab.
- `norm_route` ümardab Linuxi viisil meetri `0` väärtuseks `1024`.

Simulaator võtab Linuxi meetri ümardamisreegli, et sama deklaratsioon oleks kolme tausta pealt suhteliselt kooskõlas; `del_addr` eemaldab kinnitatud marsruudi eelistatud allika, kooskõlas Linuxi ja macOS-iga. Rangese Linuxi marsruudi kustmismänguse korral kasuta muki testis seadme simulaatorit.

Avamisel valideeritakse `vnet_hdr` 10-baidi päise reserv ja järjestuste arv piir 256, kooskõlas Linuxiga. `set_mtu` keelab väärtused, mis on alla IPv6 miinimumi või üle avamismomendi MTU: vastuvõtulahter on avamisel juba määratud, nagu tõelistel seadmetel, laiendada saab ainult uuesti avamisel.

## Kasutamine

Järgnev vool on kooskõlas `examples/pair_echo.rs`-ga: lisa ühele lõpule aadress, saada teiselt IPv6/UDP pakketti, seejärel vastuvõta vastaspoolel ja loe juhtimistasand tagasi.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Koostab IPv6/UDP pakkidi; simuleeritud seade filtreerib ja jagab ainult IPv6 päise põhjal.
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

    // Vastaspool jagab IPv6 viiekordse hashi põhjal; ühe järjestuse puhul langeb see vääjamatult sellele järjestusele.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Saadeti {sent} paketti, vastuvõeti {got} paketti, esimene laeng {} baiti",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, aadress={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Liides

### `MockTunPair::new`

Loob mõlemad lõpu vastavalt seadistusele. Tagastab vea, kui seadistus on vigane, vastuvõtugeomeetria ei mahu pooliplokki, `vnet_hdr` päise reserv on väiksem kui 10 baiti, järjestuste arv on 0 või ületab 256; ei jäta poolikku objekti.

### `MockSide`

Ühe lõpu kaks avalikku väljal: `ctl` on juhtimistasand, `queue_li` on järjestus, mis on paigutatud `queue_idx` järgi.

### `MockTunQueue::rx_len`

Tagastab selles järjestuses praegu ootavate pakettide arvu. Testid võivad enne `recv_batch` peatumist kinnitada, et järjestus ei ole tühi.

### `QUEUE_CAP`

Ühe vastuvõtujärjestuse mahtuvus, fikseeritud 64.

### `MockTunCtl`

Rakendab `TunCtl`-i, pakkudes `name`-i, `if_idx`-i, `mtu`-i, `set_mtu`-i, aadresside ja marsruutide lisamist, kustmist ja lugemist, ning `norm_route`-i. Lisamine ja kustmine on idempotentsed; `sync_addr_li` ja `sync_route_li` koonduvad ilma erijuhuteta.

## Sõltuvused

- [itun_trait](https://crates.io/crates/itun_trait): seadme, järjestuse, juhtimistasandi ja virtuaalse võrgu leping.
- [itun_pkt](https://crates.io/crates/itun_pkt): pooliplokid, IPv6 jagamine ja müra filtreerimine.
- [hio](https://atomgit.com/net3/hio): `sync` funktsiooni pakkumine ühelõngaliste äratsuse primaivid.
