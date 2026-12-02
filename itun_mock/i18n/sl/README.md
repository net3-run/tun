# itun_mock

Emulator dvosmerne virtualne mrežne kartice brez privilegijev.

V spominu poveže dva virtualna veza in omogoča izvajanje celotnega poteka sprejema, filtriranja, usmerjanja, povratnega pritiska in nadzorske ravni – brez upraviteljskih privilegijev, jedrnih gonilnikov ali pravih naprav.

Ustreza enotnim testom, primerom in merilnim naborom; deluje tudi pod Miri.

## Glavne zmožnosti

### V parih konci

`MockTunPair::new` ustvari oba konca po `TunCfg`. Vsak konec ima neodvisno nadzorsko raven in `queue_cnt` vrst; ob praznem imenu se konca poimenujeta `mock0` in `mock1`, ob konfiguriranem imenu pa si delita isto ime, ker opisujeta isti virtualni vez.

Vrsti temeljita na `Rc<RefCell<..>>`; celoten objekt je `!Send`, skladno z enonitnojskim poganjalom, ki ga nadomešča, in mora ostati na nitki, ki ga je ustvarila.

### Podatkovna raven

Paketi, poslani na en konec, najprej preidejo lastno filtriranje šuma in MTU na tem koncu, nato pa se po IPv6 petorici (5-tuple) z ključem razporedijo po vrsti na drugem koncu, kar posnema obnašanje RSS prave večvrstne mrežne kartice.

Bloki bazena se med koncema neposredno izmenjujejo; ob povratku se premakne le en kazalnik, brez kopiranja bajtov koristnega obsega. Ko se sprosti zadnji imetnik bloka, se blok vrne v izvirni bazen.

Vsaka vrsta shrani največ `QUEUE_CAP` (64) paketov:

- `send_batch` sprejme le predpono, ki se usede in je usmerjena po vrsti; če se niti prvi paket ne usede, vrne 0, ostali pa ostanejo v partiji.
- `recv_batch` na prazni vrsti čaka, dokler na drugem koncu ne piše in ne prebudi; primerno za preverjanje povratnega pritiska in varnosti prekinjanja.

Oba konca (pošiljanje in sprejem) izvajata filtriranje šuma in presežka MTU; pravi backend filtrira le na strani sprejema, nadomestek pa je strožji.

Sprejem neposredno uporabi `PktMeta` pošiljalca, vključno z `net_id` in GSO deskriptorji; ne posnema ponovnega zgrajanja deskriptorjev na pravi napravi. Testi, ki temeljijo na mednapravih metapodatkih, veljajo le za nadomestek.

Število vrst na vsakem koncu je natančno enako `queue_cnt`, zato primeri večvrstnega usmerjanja predstavljajo samo Linux; pravi backend na macOS in Windows odpre le eno vrsto.

### Nadzorska raven

`MockTunCtl` v spominu vzdržuje MTU, virtualne IPv6 naslove in tabelo smerni ter omogoča neposredno branje za preverjanje dinamičnega nadzora. Semantika je skladna s pravim backendom:

- En naslov na predpono, ena smer na ciljno predpono; brisanje deluje po identiteti.
- Naslovi povezava-lokalno, razširjanje, zanka in nespecifični vrnejo `NotSupported`.
- Brisanje naslova izbriše prednostni vir pritrjenih smerni.
- `add_route` vrstico zamenja le, ko se metrika razlikuje, skladno z Linuxom in Windowsom; macOS hrani staro vrstico, zato sprememba metrike zahteva eno brisanje in eno dodajanje prek `sync_route_li`.
- `del_route` briše po ciljni predponi, skladno z macOS in Windowsom; Linux briše po cilju in metriki ter odstrani samo vrstice posnetka.
- Sprememba predpone ne izbriše prednostnega vira, skladno z macOS in Windowsom; Linux ga izbriše.
- `norm_route` po Linuxu zloži metriko `0` v `1024`.

Nadomestek upošteva Linuxovo pravilo ločevanja metrik, da je ena in ista deklaracija primerljiva na treh backendih; `del_addr` izbriše prednostni vir pritrjenih smerni, skladno z Linuxom in macOS. Ko potrebujete strogo Linux semantiko brisanja smerni, uporabite napravni nadomestek v mux testih.

Ob odprtju preveri 10-bajtno rezervacijo glave `vnet_hdr` in zgornjo mejo števila vrst 256, skladno z Linuxom. `set_mtu` zavrne vrednosti pod IPv6 najmanjšo ali nad MTU ob odprtju: okno sprejema je določeno ob odprtju in se, enako kot pri pravi napravi, lahko razširi le z novim odpiranjem.

## Uporaba

Spodnji postopek je skladen z `examples/pair_echo.rs`: na enem koncu dodate naslov, na drugem pošljete IPv6/UDP paket, nato na nasprotnem koncu sprejmete in preberete nadzorsko raven.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Ustvari IPv6/UDP paket; simulirana naprava filtrira in usmerja samo po IPv6 glavi.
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

    // Nasprotni konec usmeri po IPv6 petorici (5-tuple) z ključem; ob eni vrsti nujno pade v to vrsto.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Poslanih {sent} paketov, prejetih {got} paketov, prvo plašilo {} bajtov",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, naslov={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Vmesnik

### `MockTunPair::new`

Po konfiguraciji ustvari oba konca. Vrne napako, ko je konfiguracija neveljavna, geometrija sprejema ne ustreza bloku bazena, rezervacija glave `vnet_hdr` ni vsaj 10 bajtov ali število vrst ni 0 ali presega 256; ne pušča delno zgrajenega objekta.

### `MockSide`

Dva javna polja na konec: `ctl` je nadzorska raven, `queue_li` so vrste razporejene po `queue_idx`.

### `MockTunQueue::rx_len`

Vrne število paketov, ki trenutno čakajo v tej vrsti. Testi lahko pred zaustavitvijo `recv_batch` preverijo, da vrsta ni prazna.

### `QUEUE_CAP`

Kapaciteta ene sprejemne vrste, fiksno 64.

### `MockTunCtl`

Implementira `TunCtl`, ponuja `name`, `if_idx`, `mtu`, `set_mtu`, dodajanje/brisanje naslovov in smerni ter branje nazaj, in `norm_route`. Dodajanje in brisanje sta idempotentna; `sync_addr_li` in `sync_route_li` se brez posebnih primerov konvergirata.

## Odvisnosti

- [itun_trait](https://crates.io/crates/itun_trait): pogodbe za napravo, vrste, nadzorsko raven in virtualno omrežje.
- [itun_pkt](https://crates.io/crates/itun_pkt): bloki bazena, IPv6 razčlanjanje in filtriranje šuma.
- [hio](https://atomgit.com/net3/hio): enonitjni prebujalni primitiv, ki ga zagotavlja lastnost `sync`.
