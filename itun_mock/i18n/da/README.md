# itun_mock

Uprivilegeret tovejs virtuel NIC-emulator.

Kobler to virtuelle links sammen i hukommelsen og kan køre den fulde proces med pakkeoptagelse, filtrering, fordeling, backpressure og kontrolflade — uden administrativ rettighed, kernedriver eller ægte hardware.

Egnet til enhedstests, eksempler og benchmark-suite, kan også køres under Miri.

## Kernefunktioner

### Pærede endpoints

`MockTunPair::new` opretter begge ender ud fra `TunCfg`. Hver ende har en uafhængig kontrolflade og `queue_cnt` køer; ved tomt navn får enderne navnene `mock0` og `mock1` henholdsvis, og når et navn er angivet, deler begge ender det samme navn, da de beskriver samme virtuelle link.

Køerne baserer sig på `Rc<RefCell<..>>`, og hele objektet er `!Send` — konsistent med den single-threadede runtime, det erstatter — og må kun forblive på den tråd, der oprettede det.

### Dataflade

Pakker sendt til den ene ende filtreres først for støj og MTU på enden selv, hvorefter de leveres til en kø på modtagerenden via hash af IPv6-fempletten, hvilket efterligner RSS-adfærden hos ægte multi-kø netkort.

Puljeblokke overdrages direkte mellem enderne; en runde flytter kun én pege, uden at kopiere lastbyte; når blokkens sidste ejerskab frigives, vender den tilbage til den oprindelige pulje.

Hver kø kan indeholde op til `QUEUE_CAP` (64) pakker:

- `send_batch` accepterer kun det prefix, der rummer pakkerne og er korrekt ruteret i rækkefølge; kan den første pakke ikke plades, returneres 0, og resten forbliver i batchen.
- `recv_batch` suspenderer på en tom kø, indtil modtageren skriver og vækker, hvilket kan bruges til at verificere backpressure og cancel-sikkerhed.

Både sender og modtager udfører støj- og over-MTU-filtrering; ægte backends filtrerer kun på modtagesiden, mens mocken er strengere.

Modtagelse genbruger senders `PktMeta` direkte, inklusive `net_id` og GSO-deskriptorer, uden at emulere ægte enheder, der genopbygger deskriptorer. Tests, der er afhængige af metadata på tværs af enheder, gælder kun for mocken.

Antal køer per ende er strengt lig med `queue_cnt`, så multi-kø-fordelingscases repræsenterer kun Linux; ægte backends på macOS og Windows åbner kun én kø.

### Kontrolflade

`MockTunCtl` vedligeholder MTU, virtuelle IPv6-adresser og rutetabeller i hukommelsen og kan læses i realtid for at verificere dynamiske kontrolforanstaltninger. Semantikken er i træk med ægte backends:

- Én adresse pr. prefix, én rute pr. destinationsprefix; sletning virker efter identitet.
- Link-locale, multicast, loopback og ubestemte adresser returnerer `NotSupported`.
- Sletning af en adresse fjerner den fastnålede routes foretrukne kilde.
- `add_route` udskifter kun rækker, når metric adskillig — i overensstemmelse med Linux og Windows; macOS bevarer den gamle række, og skift af metric kræver én sletning og én tilføjelse via `sync_route_li`.
- `del_route` sletter efter destinationsprefix, i overensstemmelse med macOS og Windows; Linux sletter efter destination plus metric og kun snapshot-rækker.
- Ændring af prefix fjerner ikke den foretrukne kilde, i overensstemmelse med macOS og Windows; Linux gør det.
- `norm_route` konverterer metric `0` til `1024` ifølge Linux-konventionen.

Mocken følger Linux' metric-foldningsregel, så samme deklaration er sammenligneligt konsistent på alle tre backends; `del_addr` fjerner fastnålede routes foretrukne kilde, i overensstemmelse med Linux og macOS. Kræves streng Linux-rute-sletningsssemantik, bruges enhedsmock'en i mux-tests.

Ved åbning valideres `vnet_hdr`s 10-bytes header-reservation og køantalsgrænsen 256, i overensstemmelse med Linux. `set_mtu` afviser værdier under IPv6-minimum eller over den ved åbning angivne MTU: modtagevinduet er fastlagt ved åbning og kan, som med ægte enheder, kun udvides ved genåbning.

## Brug

Den følgende workflow følger `examples/pair_echo.rs`: tilføj en adresse til den ene ende, send en IPv6/UDP-pakke fra den anden, modtag derefter på modtagerenden og læs kontrolfladen tilbage.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Opretter en IPv6/UDP-pakke; den virtuelle enhed filtrerer og fordeler kun baseret på IPv6-header.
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

    // Modtagerenden leverer via hash af IPv6-fempletten; med én kø falder pakken nødvendigvis i netop denne kø.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Sendt {sent} pakker, modtaget {got} pakker, første last {} bytes",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adresse={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Grænseflade

### `MockTunPair::new`

Opretter begge ender ud fra konfigurationen. Returnerer fejl, hvis konfigurationen er ugyldig, modtagegeometrien ikke passer i et puljeblok, `vnet_hdr`s header-reservation er under 10 bytes, eller køantallet er 0 eller over 256 — uden at efterlade halvoprettede objekter.

### `MockSide`

De to offentlige felter på en ende: `ctl` er kontrolfladen, og `queue_li` er køerne sorteret efter `queue_idx`.

### `MockTunQueue::rx_len`

Returnerer antallet af pakker, der i øjeblikket venter i denne kø. Tests kan bekræfte, at køen ikke er tom, før `recv_batch` suspenderer.

### `QUEUE_CAP`

Kapaciteten for en enkelt modtagekø, fastsat til 64.

### `MockTunCtl`

Implementerer `TunCtl` og udbyder `name`, `if_idx`, `mtu`, `set_mtu`, til- og fjernelse af adresser og ruter samt læsning tilbage, og `norm_route`. Til- og fjernelse er idempotente, og `sync_addr_li` og `sync_route_li` konvergerer uden specialtilfælde.

## Afhængigheder

- [itun_trait](https://crates.io/crates/itun_trait): kontrakter for enheder, køer, kontrolflade og virtuel netværk.
- [itun_pkt](https://crates.io/crates/itun_pkt): puljeblokke, IPv6-parsing og støjfiltrering.
- [hio](https://atomgit.com/net3/hio): single-trådede wake-up-primitiver leveret af `sync`-egenskaben.
