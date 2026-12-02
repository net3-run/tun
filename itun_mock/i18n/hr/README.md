# itun_mock

Neprivilegirani dvosmjerni simulator virtualne mrežne kartice.

Spaja dva virtualna kanala u memoriji; bez administratorskih privilegija, upravitelja jezgre ili stvarnih uređaja omogućuje izvršavanje cijelog tijeka primanja paketa, filtriranja, distribucije, protivtlaka i kontrolne ravnine.

Prikladno za jednostavne testove, primjere i skupove mjerenja; može se izvesti i pod Miri.

## Ključne mogućnosti

### Upareni krajevi

`MockTunPair::new` stvara oba kraja prema `TunCfg`. Svaki kraj ima nezavisnu kontrolnu ravninu i `queue_cnt` redova; pri praznom imenu krajovi se imenuju `mock0` i `mock1`, a pri postavljenom imenu oba kraja dijele isto ime jer opisuju isti virtualni kanal.

Redovi se temelje na `Rc<RefCell<..>>`, cijeli objekt je `!Send`, u skladu s jednogredištom izvršnom okolinom koju zamjenjuje; mora ostati na niti koja ga je stvorila.

### Podatkovna ravnina

Paketi slani prema jednom kraju prvo prolaze kroz vlastito filtriranje šuma i MTU-a tog kraja, zatim se pomoću heša IPv6 petorke isporučuju u jedan od redova na suprotnom kraju, simulirajući ponašanje RSS-a stvarne višeredovne mrežne kartice.

Blokovi spremišta prenose se izravno između krajeva; jedan smjer kretanja pomjera samo jedan pokazivač, bez kopiranja bajtova opterećenja; kad posljednji posjednik bloka otpusti vlasništvo, blok se vraća u izvorno spremište.

Svaki red prima najviše `QUEUE_CAP` (64) paketa:

- `send_batch` prihvaća samo prefiks koji se stane i već je usmjeren po redoslijedu; ako ni prvi paket ne stane, vraća 0, a ostali ostaju u skupini.
- `recv_batch` suspendira se na praznom redu dok suprotni kraj ne upiše i ne probudi ga; služi za provjeru protivtlaka i sigurnosti opoziva.

Oba smjera, slanje i primanje, izvode filtriranje šuma i MTU prekoraka; stvarni pozadinski sustav filtrira samo na strani primanja, a zamjena je stroga.

Primanje izravno ponovno koristi `PktMeta` pošiljatelja, uključujući `net_id` i GSO deskriptore, bez simulacije ponovne izgradnje deskriptora na stvarnom uredu. Testovi ovisni o metapodacima između uređaju vrijede samo za zamjenu.

Broj redova na svakom kraju točno je jednak `queue_cnt`, pa višeredovni slučajevi distribucije predstavljaju samo Linux; stvarni pozadinski sustavi za macOS i Windows otvaraju samo jedan red.

### Kontrolna ravnina

`MockTunCtl` u memoriji održava MTU, virtualne IPv6 adrese i tablicu ruta, omogućujući čitanje u stvarnom vremenu za provjeru dinamičkih kontrolnih učinaka. Semantika je uskladena sa stvarnim pozadinskim sustavom:

- Jedna adresa jedan prefiks, jedan destinacijski prefiks jedna ruta, brisanje se primjenjuje po identitetu.
- Link-local, grupne, petlji i nedefinirane adrese vraćaju `NotSupported`.
- Brisanje adrese briše preferirani izvor zakačene rute.
- `add_route` zamjenjuje red samo kad se metrika razlikuje, u skladu s Linuxom i Windowsom; macOS zadržava stari red, promjena metrike zahtijeva jedno brisanje i jedno dodavanje putem `sync_route_li`.
- `del_route` briše po destinacijskom prefiksu, u skladu s macOS-om i Windowsom; Linux briše po destinaciji plus metrika i uklanja samo redove snimke.
- Promjena prefiksa ne briše preferirani izvor, u skladu s macOS-om i Windowsom; Linux ga briše.
- `norm_route` prema Linuxu preslikava metriku `0` u `1024`.

Zamjena usvaja Linuxovo pravilo preslikavanja metrike, čime ista deklaracija postaje relativno uskladena na triju pozadinskih sustava; `del_addr` briše preferirani izvor zakačenih ruta, u skladu s Linuxom i macOS-om. Kada su potrebne stroge semantike brisanja ruta Linuxa, koristite zamjenu uredu u mux testovima.

Pri otvaranju provjerava se 10-bajtne rezerve zaglavlja `vnet_hdr` i gornja granica broja redova od 256, u skladu s Linuxom. `set_mtu` odbacuje vrijednosti ispod IPv6 minimuma ili iznad MTU-a pri otvaranju: prozor za primanje određen je pri otvaranju i, kao kod stvarnih uredu, može se proširiti samo ponovnim otvaranjem.

## Korištenje

Sljedeći tijek odgovara `examples/pair_echo.rs`: dodaje se adresa na jedan kraj, s drugog se šalje IPv6/UDP paket, zatim se na suprotnom kraju primaje i čita kontrolna ravnina.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

//// Izgradnja IPv6/UDP paketa; zamjena uredu filtrira i usmjerava samo prema IPv6 zaglavlju.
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

    // Suprotorni kraj isporučuje po hešu IPv6 petorke; kod jednog reda nužno pada u ovaj red.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Poslano {sent} paketa, primljeno {got} paketa, prvo opterećenje {} bajtova",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adresa={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Sučelje

### `MockTunPair::new`

Stvara oba kraja prema konfiguraciji. Vraća pogrešku ako je konfiguracija nevaljana, geometrija primanja ne stane u blok spremišta, rezerva zaglavlja `vnet_hdr` manja je od 10 bajtova ili je broj redova 0 ili veći od 256; ne ostavlja poluizgrađeni objekt.

### `MockSide`

Dva javna polja jednog kraja: `ctl` je kontrolna ravnina, `queue_li` redovi poredani po `queue_idx`.

### `MockTunQueue::rx_len`

Vraća broj paketa koji se trenutačno čekaju u ovom redu. Testovi mogu potvrditi da red nije prazan prije suspenzije `recv_batch`.

### `QUEUE_CAP`

Kapacitet jednog primaćeg reda, fiksno 64.

### `MockTunCtl`

Implementira `TunCtl`, pruža `name`, `if_idx`, `mtu`, `set_mtu`, dodavanje/brisanje i povratno čitanje adresa i ruta te `norm_route`. Dodavanje i brisanje su idempotentni; `sync_addr_li` i `sync_route_li` konvergiraju bez posebnih slučajeva.

## Ovisnosti

- [itun_trait](https://crates.io/crates/itun_trait): ugovori za urede, redove, kontrolnu ravninu i virtualnu mrežu.
- [itun_pkt](https://crates.io/crates/itun_pkt): blokovi spremišta, analiza IPv6 i filtriranje šuma.
- [hio](https://atomgit.com/net3/hio): jednogredišta probudna primitiva koju pruža svojstvo `sync`.
