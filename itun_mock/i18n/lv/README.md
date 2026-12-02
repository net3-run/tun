# itun_mock

Unprivileģēts divvirzienu virtuālās tīkla kartes emulators.

Savieno divus virtuālos kanālus atmiņā; pilnu pakšu saņemšanas, filtrēšanas, slodzes sadalīšanas, atpakaļspiediena un vadības plāna plūsmu iespējams palaist bez administratora tiesībām, kodola vadītājiem un reālas ierīces.

Piemērots vienības testiem, piemēriem un benchmarka kopumiem; strādā arī Miri vidē.

## Pamata spējas

### Pāra galspunkti

`MockTunPair::new` pēc `TunCfg` izveido abas puses. Katrai pusei ir sava vadības plāns un `queue_cnt` rindas; tukšs nosaukums — abas puses nosauktas par `mock0` un `mock1`, bet iestatījis nosaukumu — abas puses dalās ar vienu nosaukumu, jo aprakstīts ir viens un tas pats virtuālais kanāls.

Rindas balstās uz `Rc<RefCell<..>>`, viss objekts ir `!Send`, kas atbilst viena vīta izpildlaicībai, ko tas aizstāj, — tam ir jāpaliek uz tā vīta, kurā tas tika izveidots.

### Datu plāns

Pakses, kas sūtītas uz vienu pusi, vispirms iziet caur šīs puses pašu trokšņa un MTU filtru, pēc tam pēc IPv6 piecu elementu hash tiek izsūtītas uz kādu no otrās puses rindām, imitējot reālas daudzzaru tīkla kartes RSS uzvedību.

Pools bloki starp abām pusēm tiek tieši pārtēsti; turp un atpakaļ pārvietojas tikai viens rādotājs, slodzes bajti netiek kopēti; kad bloks pēdējais turētājs tiek atlaists, tas atgriežas sākotnējā pools.

Katrā rindā var glabāt maksimāli `QUEUE_CAP` (64) pakses:

- `send_batch` pieņem tikai prefiksu, kas ietilpst un ir jau sekas kārtā maršrutēts; ja pat pirmā pakse netilpst, atgriež 0, pārējās paliek partijā.
- `recv_batch` apturas tukšā rindā, līdz otrā puse rakstī un pamodina; piemērojams, lai pārliecinātos par atpakaļspiedienu un atcelšanas drošumu.

Abās pusēs — gan sūtīšanas, gan saņemšanas — veic trokšņa un pārsniegta MTU filtru; reālais backend filtrē tikai saņemšanas pusē, mock ir stingrāks.

Saņemšana tieši lieto sūtītāja `PktMeta`, ieskaitot `net_id` un GSO deskriptorus, neimitē reālas ierīces deskriptoru pārzveidošanu. Testi, kas atkarīgi no krāso ierīču metadatiem, der tikai mock.

Katras puses rindu skaits ir stingri vienāds ar `queue_cnt`, tāpēc daudzzaru sadalīšanas gadījumi attēlo tikai Linux; macOS un Windows reālais backend atver tikai vienu rindu.

### Vadības plāns

`MockTunCtl` atmiņā uztur MTU, virtuālo IPv6 adresi un maršrutu tabulu; ar reāllaika atlasi var pārliecināties par dinamisko vadības efektu. Semantika atbilst reālam backend:

- Viens adrese — viens prefikss, viens mērķa prefikss — viena maršruta ieraksts, dzēšana darbojas pēc identitātes.
- Savienojuma lokālās, grupas, loopback un nenoformētas adreses atgriež `NotSupported`.
- Adreses dzēšana notīr piestiprināto maršruta primāro avotu.
- `add_route` aizstāj rindu tikai tad, ja metrika atšķiras, saskaņā ar Linux un Windows; macOS saglabā veco rindu, metrikas maiņai ar `sync_route_li` jāizdzēš un jāpievieno.
- `del_route` dzēš pēc mērķa prefiksa, saskaņā ar macOS un Windows; Linux dzēš pēc mērķa un metrikas, un tikai momentuzņēmuma rindu.
- Prefiksa maiņa neizdzēš primāro avotu, saskaņā ar macOS un Windows; Linux to izdzēš.
- `norm_route` pēc Linux noteikumiem saliek metriku `0` par `1024`.

Mock ņem Linux metrikas salikšanas noteikumus, lai viena un tā paša deklarācija trīs backend būtu salīdzinoši saskaņota; `del_addr` notīr piestiprināto maršruta primāro avotu, saskaņā ar Linux un macOS. Ja nepieciešama stingra Linux maršruta dzēšanas semantika, izmantojiet ierīces mock mux testēs.

Atverot pārbauda `vnet_hdr` 10 bajtu galvības rezervi un rindu skaita augšējo robežu 256, saskaņā ar Linux. `set_mtu` noraidī vērtības, kas ir zemāk par IPv6 minimumu vai augstāk par MTU atvēršanas brīdī: saņemšanas logu atvēršanas brīdī jau ir noteikts un, kā reālā ierīcē, var tikai atvērt ar lielāku vērtību.

## Lietošana

Turpmākā plūsma atbilst `examples/pair_echo.rs`: vienai pusei pievieno adresi, no otras puses sūta vienu IPv6/UDP pakšu, pēc tam otrajā pusē saņem un nolasī vadības plānu.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Izveido IPv6/UDP pakšu; simulētā ierīce filtrē un sadala tikai pēc IPv6 galviņas.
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

    // Otrā puse pēc IPv6 piecu elementu hash izsūta; vienas rindas gadījumā pakse noteikti nokrīt šajā rindā.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Nosūtītas {sent} pakses, saņemtas {got} pakses, pirmā slodze {} bajti",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adrese={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interfeiss

### `MockTunPair::new`

Pēc konfigurācijas izveido abas puses. Kļūda tiek atgriezta, ja konfigurācija ir nederīga, saņemšanas ģeometrija neietilpst pools blokā, `vnet_hdr` galvības rezerve ir mazāka par 10 bajtiem, rindu skaits ir 0 vai pārsniedz 256; pusizveidots objekts netiek atstāts.

### `MockSide`

Vienas puses divi publiski lauki: `ctl` ir vadības plāns, `queue_li` ir rindas sakārtotas pēc `queue_idx`.

### `MockTunQueue::rx_len`

Atgriež šīs rindas pašreizējo gaidāmo pakšu skaitu. Testā pirms `recv_batch` apturēšanas var pārbaudīt, ka rinda nav tukša.

### `QUEUE_CAP`

Vienas saņemšanas rindas kapacitāte, fiksēta uz 64.

### `MockTunCtl`

Reāla `TunCtl`, piedāvājot `name`, `if_idx`, `mtu`, `set_mtu`, adreses un maršruta pievienošana/dzēšana un atlase, kā arī `norm_route`. Pievienošana un dzēšana ir idempotenti, `sync_addr_li` un `sync_route_li` konverģē bez izņēmumiem.

## Atkarības

- [itun_trait](https://crates.io/crates/itun_trait): ierīces, rindas, vadības plāns un virtuālā tīkla līgumi.
- [itun_pkt](https://crates.io/crates/itun_pkt): pools bloki, IPv6 izpēde un trokšņa filtru.
- [hio](https://atomgit.com/net3/hio): viena vīta pamodināšanas primitīvi, ko sniedz `sync` īpašība.
