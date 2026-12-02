# itun_mock

Emulator dydrejtëson i kartave virtuale të rrjetit, pa privilegje.

Lidh dy kanale virtuale në memorie; pa privilegje administratori, driverë bërthame ose pajisje reale, ekzekuton rrjedhën e plotë të pranimit, filtrimit, ndarjes, backpressure dhe planit kontrollues.

I përshtatshëm për testime njësi, shembuj dhe suita referimi; mund të ekzekutohet edhe nën Miri.

## Aftësi kryesore

### Pica çifti

`MockTunPair::new` ndërtet dy pica sipas `TunCfg`. Çdo picë ka plan kontrollues të pavarur dhe `queue_cnt` fusha; kur emri është bosh, pica quhen `mock0` dhe `mock1` përkatësisht, kur emri është i konfiguruar të dyja pica ndajnë të njëjtin emër, sepse përshkrin të njëjtin kanal virtual.

Fushat bazohen në `Rc<RefCell<..>>`, objekti i tërë është `!Send`, në përputhje me kohëzgjatjen e një-fibër që zëvendëson; duhet të mbetet në fibrën që e krijoi.

### Plani i të dhënave

Paketet dërguar nga një picë kalojnë fillimisht përmes filtrimit të zhurmës dhe MTU-së së saj, pastaj transmetohen sipas hash-it të pentagramit IPv6 te një fushe e picës tjetër, duke simuluar sjelljen RSS të kartave reale të shumëfushave.

Bllokat e kolektivit transferohen direkt midis picave; udhëtimi i tepruar lëviz vetëm një tregues, pa kopjuar bajtat e barresë; kur mbajtësi i fundit e liron bllokun, ai kthehet në kolektivin e origjinës.

Çdo fushe ruaj deri në `QUEUE_CAP` (64) paketa:

- `send_batch` pranon vetëm parafikët që zënë vend dhe janë rrugëzuar me radhë; nëse paketa e parë nuk zë vend kthen 0, të tjerat mbeten në grup.
- `recv_batch` pezullon në fushën bosh derisa pica tjetër të shkruajë dhe të zgjojë; mund të përdoret për verifikimin e backpressure dhe sigurisë së anullimit.

Të dyja anët dërgimi-pranimi kryejnë filtrim zhurme dhe mbi MTU; backendet reale filtron vetëm në anën e pranimit, imitata është më e rreptë.

Pranimi ri-përdor direkt `PktMeta` të dërguesit, përfshirë `net_id` dhe përshkruesit GSO, pa simuluar rindërtimin e përshkruesit te pajisjet reale. Testet që varen nga metadatenat ndër-pajisje vlen vetëm për imitatën.

Numri i fushave në çdo anë është i saktësisht i barabartë me `queue_cnt`, prandaj rastet e ndarjes së shumëfushave përfaqësojnë vetëm Linux; backendet reale të macOS dhe Windows hapin vetëm një fushe.

### Plani kontrollues

`MockTunCtl` mbajtin MTU-n, adresat virtuale IPv6 dhe tabelën e rrugëve në memorie, duke lejuar lexim të menjëhershëm për verifikim të efekteve të kontrollit dinamik. Semantika përputhet me backendet reale:

- Një adresë, një prefiks; një prefiks destinacioni, një rrugë; fshirja vepron sipas identitetit.
- Adresat e lidhjes lokale, multicast, loopback dhe të pacaktuara kthejnë `NotSupported`.
- Fshirja e adresës e pastron burimin e preferuar të rrugës së fiksuar.
- `add_route` zëvendëson vetëm rreshtin kur metriku është i ndryshëm, në përputhje me Linux dhe Windows; macOS ruan rreshtin e vjetër, ndërrimi i metriku kërkon një fshirje dhe një shtim te `sync_route_li`.
- `del_route` fshin sipas prefiksit të destinacionit, në përputhje me macOS dhe Windows; Linux fshin sipas destinacionit plus metriku dhe fshin vetëm rreshtat e snapshottit.
- Ndryshimi i prefiksit nuk e pastron burimin e preferuar, në përputhje me macOS dhe Windows; Linux e pastron.
- `norm_route` sipas Linux-it e zgjat metrikun `0` në `1024`.

Imitata përdor rregullat e zgjatjes së metriku të Linux-it, duke bërë që e njëjta deklarim të jetë krahasuesisht e njëjtë te tre backendet; `del_addr` e pastron burimin e preferuar të rrugës së fiksuar, në përputhje me Linux dhe macOS. Kur kërkohet semantika e saktë e fshirjes së rrugëve Linux, përdoret imitata e pajisjes te testet mux.

Gjatë hapjes së, verifikon rezervimin e kokës 10-bajtes të `vnet_hdr` dhe kufirin e sipërm të 256 fushave, në përputhje me Linux-in. `set_mtu` refuzon vlerat më të vogla se minimumi i IPv6 ose më të larta se MTU-ja e hapjes: dritarja e pranimit caktohet në hapje; si te pajisjet reale, mund të zgjerohet vetëm duke e rihapur.

## Përdorim

Rrjedha e mëposhtme përputhet me `examples/pair_echo.rs`: shto një adresë te një picë, dërgo një paketë IPv6/UDP nga pica tjetër, pastaj pranoje te pica tjetër dhe re-lexo planin kontrollues.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Ndërt një paketë IPv6/UDP; pajisja imituese filtron dhe ndan vetëm sipas kokës IPv6.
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

    // Pica tjetër transmeton sipas hash-it të pentagramit IPv6; me një fushe, paketa rradhëson gjithmonë në këtë fushe.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Dërguar {sent} paketa, pranuar {got} paketa, barresa e parë {} bajta",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adresa={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interfasi

### `MockTunPair::new`

Ndërtet dy pica sipas konfigurimit. Kthen gabim kur konfigurimi është i paligjshëm, gjeometria e pranimit nuk zë vend në bllokun e kolektivit, rezerva e kokës së `vnet_hdr` është nën 10 bajta, ose numri i fushave është 0 ose mbi 256, pa lënë objekte gjysmë-ndërtuar.

### `MockSide`

Dy fushat e hapura të një pice: `ctl` është plani kontrollues, `queue_li` është lista e fushave të renditura sipas `queue_idx`.

### `MockTunQueue::rx_len`

Kthen numrin e paketeve që presin aktualisht në këtë fushe. Testet mund të verifikojnë se fusha nuk është bosh para pezullimit të `recv_batch`.

### `QUEUE_CAP`

Kapaciteti i një fushe pranimi të vetme, i fiksur në 64.

### `MockTunCtl`

Zbaton `TunCtl`; ofron `name`, `if_idx`, `mtu`, `set_mtu`, shtim/fshirje dhe re-lexim të adresave dhe rrugëve, si dhe `norm_route`. Shtimi dhe fshirja janë idempotente; `sync_addr_li` dhe `sync_route_li` konvergjin pa raste të veçanta.

## Varësitë

- [itun_trait](https://crates.io/crates/itun_trait): kontratat e pajisjes, fushave, planit kontrollues dhe rrjetit virtual.
- [itun_pkt](https://crates.io/crates/itun_pkt): bllokat e kolektivit, parimi i IPv6 dhe filtrimi i zhurmës.
- [hio](https://atomgit.com/net3/hio): primitivi i zgjimit me një fibër i ofruar nga veçoria `sync`.
