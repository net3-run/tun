# itun_mock

Unprivilegert, to-retninga emulering av virtuelt nettverkskort.

Koplar saman to virtuelle lenkjer i minnet og kan kjøre heile pakkemottak, filtrering, spredding, backpressure og kontrollflate utan administratortilgang, kjernedriftar eller ekte utrusting.

Eigna for einhetstesting, døme og benchmark-suar; kan òg kjøres i Miri.

## Kjernefunksjonar

### Parvise endepunkt

`MockTunPair::new` etablerer begge endane i samsvar med `TunCfg`. Kvar ende har eiga kontrollflate og `queue_cnt` køar; ved tomt namn blir endane høvesvis kalla `mock0` og `mock1`, medan eit konfigurert namn blir delt av begge endane, sidan dei beskriv same virtuelle lenkje.

Koar er baserte på `Rc<RefCell<..>>`; heile objektet er `!Send`, i samsvar med den enkelttråda runtime-det erstattar, og må halde seg på tråden som oppretta det.

### Dataflate

Pakkar sendt til den eine enden blir først filtrerte for støy og MTU på sjølve enden, før dei vert leverte til éin kø på den motleggjande enden basert på IPv6-femtuple-hasj, noko som emulerer RSS-oppførselen til ekte fleir-kø-nettverkskort.

Pulebløkk vert hende direkte mellom endane; éin rundeberøring flyttar berre ein peikar og kopierer ikkje lastbyte; når den siste eier av blokken sluttar, går han tilbake til den opphavlege pulen.

Kvar kø kan opptil `QUEUE_CAP` (64) pakkar:

- `send_batch` accepterer berre det fortauket som går inn og er rekkjebutande rutet; returnerer 0 når den fyrste pakken ikkje går inn, medan resten vert att i partiet.
- `recv_batch` heng på ein tom kø inntil den motleggjande enden skriv og vekjar; kan brukast til å validere backpressure og avbrotstrykk.

Støy- og overskytande-MTU-filtrering skjer på begge sider, sending og mottak; ekte bakendar filtrerer berre på mottaksida, testdubbelten er strengare.

Mottak gjenbrukar sendar si `PktMeta` direkte, inkludert `net_id` og GSO-deskriptorar, utan å simulere oppbygging av deskriptorar på ekte utrusting. Testar som byggjer på tvers av utrusting metadata gjeld berre for testdubbelten.

Talet på køar på kvar side er nøyaktig `queue_cnt`, derfor representerer fleir-kø-spreddingsbrukstilfelle berre Linux; ekte macOS- og Windows-bakendar opnar berre éin kø.

### Kontrollflate

`MockTunCtl` vedhelder MTU, virtuelt IPv6-adresse og rutetabell i minnet, og tillèt sanntids-lesing for å validere dynamiske kontroleffektar. Semantikk samsvarar med ekte bakendar:

- Eitt adresse eitt prefix, éin destinasjonprefix éin rute; sletting virkar etter identitet.
- Lenkje-lokale, multicast, loopback og udefinerte adressar returnerer `NotSupported`.
- Sletting av adresse fjernar den prioriterte kjelda for festaruter.
- `add_route` byt berre ut rada når metric skil seg, i samsvar med Linux og Windows; macOS halde den gamle rada, og endring av metric krev éin sletting pluss éin tilføyging via `sync_route_li`.
- `del_route` slettar etter destinasjonprefix, i samsvar med macOS og Windows; Linux slettar etter destinasjon pluss metric og berre snoppradar.
- Endring av prefix fjernar ikkje den prioriterte kjelda, i samsvar med macOS og Windows; Linux gjer det.
- `norm_route` folder metric `0` ned til `1024` etter Linux.

Testdubbelten tek med Linux sine metric-foldereglar for å gjere same deklarasjon konsistent på alle tre bakendar; `del_addr` fjernar den prioriterte kjelda for festaruter, i samsvar med Linux og macOS. Viss streng Linux-rutesletting er nødvendig, bruk utrustingstestdubbelten i mux-testane.

Ved opning vert den 10 bytes store hodeforbeholdinga til `vnet_hdr` og øvre grensen på 256 køar validera, i samsvar med Linux. `set_mtu` avvísar verdiar under IPv6-minimum eller over MTU ved opning: mottaksvindauget er allereie fastsett ved opning og kan berre auke ved nyopning, som med ekte utrusting.

## Bruk

Prosessen nedanfor samsvarar med `examples/pair_echo.rs`: legg til adresse på éin ende, send ein IPv6/UDP-pakke frå den andre, mottak på motlegen og les kontrollflata att.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Bygg ein IPv6/UDP-pakke; emuleringsutrustinga filtrerer og spreier berre etter IPv6-hode.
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

    // Den motleggjande enden distribuerar etter IPv6-femtuple-hasj; med éin kø vil pakka alltid lande i denne køa.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Sendt {sent} pakkar, mottatt {got} pakkar, første last {} byte",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adresse={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Grensflate

### `MockTunPair::new`

Etablerer begge endane basert på konfigurasjon. Returnerer feil ved ulovleg konfigurasjon, mottaksgeometri som ikkje passar i puleblokk, `vnet_hdr`-hode forbeleggje mindre enn 10 byte, køtartal 0 eller over 256, utan å etterlate halvgjetne objekt.

### `MockSide`

To opne felt for kvar ende: `ctl` er kontrollflata, `queue_li` er køane sorterte etter `queue_idx`.

### `MockTunQueue::rx_len`

Returnerer talet på pakkar som for tida ventar i denne køa. Testar kan stadfeste at køa ikkje er tom før `recv_batch` heng.

### `QUEUE_CAP`

Kapasiteten til éin mottakskø, fastsett til 64.

### `MockTunCtl`

Implementerer `TunCtl` og gir `name`, `if_idx`, `mtu`, `set_mtu`, tilføyging og sletting av adressar og ruter samt lesing att, i tillegg til `norm_route`. Tilføyging og sletting er idempotente; `sync_addr_li` og `sync_route_li` konvergerer utan spesialtilfelle.

## Avhengigheiter

- [itun_trait](https://crates.io/crates/itun_trait): utrusting, køar, kontrollflate og virtuel nettverkskontrakt.
- [itun_pkt](https://crates.io/crates/itun_pkt): pulebløkk, IPv6-parsing og støyfiltrering.
- [hio](https://atomgit.com/net3/hio): enkelttråda vekjarprimitivar frå `sync`-eigenskapen.
