# itun_mock

Stjórnlaus tvíhliða samsíðileg netkortssígill.

Tengir tvo samsíðilega leiða í minni og keyrir fulla mótóku, sían, skiptingu, baktrýst og stjórnborðsferli án stjórnarvalda, kjarnadrifa eða raunverulegra tækja.

Hentar fyrir einingartilraunir, dæmi og miðpunktaætlanir; keyrir einnig undir Miri.

## Kjarnuhæfni

### Pörunnir endar

`MockTunPair::new` setur tvo enda upp samkvæmt `TunCfg`. Hver endi hefur eigið stjórnborð og `queue_cnt` biðráðir; ef nafn er auðt eru endarnir nefndir `mock0` og `mock1` hvort um sig, en ef nafn er skilgreint deila endarnir sama nafni því þau lýsa sama samsíðilega leið.

Biðráðir eru byggðar á `Rc<RefCell<..>>`, allir hlutir eru `!Send`, í samræmi við einþráða keyrslu umhverfið sem þau skipta út; hlutirnir skulu haldast á þræðinum sem skapaði þá.

### Gagnaafla

Pakkur sem sendir til hins eina endans fara fyrst í gegnum eigin hávaða- og MTU-sían á þeim enda, síðan eru þeir skilaðir í annaðhvort biðráð endans samkvæmt IPv6-fimmliða-hash, sem endurgerir atferli RSS raunverulegs margbiðráða netkorts.

Pöðklukkar skiptast beint á milli enda, þvert ferð hreyfir aðeins eina vísi, án afritunargagna; þegar síðasti eigandi losar klukkuna færist hún aftur til frumlegu pöðs.

Hver biðráð getur geymt að mestu `QUEUE_CAP` (64) pakkanna:

- `send_batch` tekur aðeins á móti forskeyti sem ræðst og er raðað réttemt; ef fyrsti pakki ræðst ekki er 0 skilað, aðrir pakkar haldast í hópnum.
- `recv_batch` hallast óvirkt á tómum biðráðum þar til andstæðir endar skrifa og vakka; má nota til að sanngreiða baktrýst og hleðsluöryggi.

Hávaða- og yfir-MTU-sían er gerð á báðum hliðum; raunveruleg bakendi síma aðeins á móttökuhlið, en leystill er strægari.

Mótóka endurnýtar beint `PktMeta` sendanda, m.t.t. `net_id` og GSO-lýsingar, án þess að endurgera raunverulega tæki endurgera lýsinga. Tilraunir sem byggjast á fjartækjagögn gilda eingangvaranum við leystilli.

Fjöldi biðráða á hverri hlið er nákvæmlega `queue_cnt`, þannig að margbiðráðaskiptingu gæta eingangvaranum við Linux; macOS og Windows raunverulegir bakendar opna aðeina biðráð.

### Stjórnborð

`MockTunCtl` viðheldur MTU, samsíðilegum IPv6-sektórum og leiðatöflum í minni og mælir staðbundnar breytingar á stjórnun í rauntíma. Merking er í samræmi við raunverulega bakenda:

- Einn sektór, einn forskeyti; eitt skilyrðisforskeyti, einn leið; eyðingin virkar eftir auðkenndi.
- Kópurvæðir, malfyrirgeðslu, endurgreiningar og óskilgreindir sektór skila `NotSupported`.
- Að eyða sektór hreinsar aðalheimild kóporuðu leiðarinnar.
- `add_route` skiptir út línunni aðeins ef mælskilyrði er ólíkt, samkvæmt Linux, Windows; macOS heldur gömlu línunni, skipting mælskilyrði krefst `sync_route_li` með eyðing og bæting.
- `del_route` eyðir samkvæmt skilyrðisforskeyti, samkvæmt macOS, Windows; Linux eyðir eftir skilyrði og mælskilyrði og hleður aðeins brotfallslinu.
- Að breyta forskeyti eyðir ekki aðalheimild, samkvæmt macOS, Windows; Linux hreinsar.
- `norm_route` fjarlægir Linux mælskilyrði `0` og gerir það `1024`.

Lystill tekur Linux mælskilyrðisskipun til að tryggja að sama skipun séu samkvæmur á þremur bakendum; `del_addr` hreinsar aðalheimild kóporuðu leiðarinnar, samkvæmt Linux, macOS. Þegar strikt Linux leiðaeyðing er nauðsynleg, notið tækjaleystill í mux tilraunum.

Við opnun er gætt `vnet_hdr` 10-bita haus og hámarks fjöldi biðráða 256, í samræmi við Linux. `set_mtu` hafnar tölum sem eru neðan IPv6 lágmark eða yfir opnun MTU: móttöku gluggi var skilgreindur við opnun og, líkt og raunveruleg tæki, má aðeins endurgera til að breikka.

## Notkun

Fylgandi ferli samsvarar `examples/pair_echo.rs`: bæta sektór við einn enda, senda einn IPv6/UDP pakk frá hinum, móttaka á móttökuendinum og lesa stjórnborð.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Uppbyggingar IPv6/UDP pakki; samsíðilegt tæki símar og skiptir aðeins samkvæmt IPv6 haus.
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

    // Andstæðir endar skila samkvæmt IPv6-fimmliða-hash, eitt biðráð verður alltaf á þessari biðráð.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Senti {sent} pakka, móttók {got} pakka, fyrsta gagna {} bíta",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={} ,sektór ={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Raðfræði

### `MockTunPair::new`

Setur tvo enda upp samkvæmt stillingum. Ef stilling er ólögleg, móttöku geometrí ræðst ekki í pöðklukku, `vnet_hdr` haus er ekki nógir 10 bitar, biðráðafjöldi er 0 eða yfir 256, skilast villur og engir hálfbygðir hlutir skiljast.

### `MockSide`

Tveir alfarðir hlið: `ctl` er stjórnborðið og `queue_li` er biðráðir raðaðar eftir `queue_idx`.

### `MockTunQueue::rx_len`

Skilar fjölda pakkanna sem bíða í þessari biðráð. Tilraunir geta staðfest að biðráð sé ekki tóm áður en `recv_batch` hallast óvirkt.

### `QUEUE_CAP`

Kapasitet ein móttöku biðráð, fastur 64.

### `MockTunCtl`

Gerðir `TunCtl`, bjóða upp á `name`, `if_idx`, `mtu`, `set_mtu`, bæta og eyða sektórum og leiðum með endurlesun, og `norm_route`. Bæta og eyða eru idempotent, `sync_addr_li` og `sync_route_li` númera án sérstakra tilvita.

## Ábyrgðir

- [itun_trait](https://crates.io/crates/itun_trait): Tæki, biðráðir, stjórnborð og samsíðilega net samningur.
- [itun_pkt](https://crates.io/crates/itun_pkt): Pöðklukkar, IPv6 greining og hávaðasían.
- [hio](https://atomgit.com/net3/hio): `sync` eiginleiki veitir einþræðar vakna upphafsatriðir.
