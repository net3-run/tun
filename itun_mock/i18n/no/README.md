# itun_mock

Uprivilegert simulator for toveis virtuelt nettkort.

Kobler sammen to virtuelle lenker i minnet og kjører fullstendig mottak, filtrering, distribusjon, backpressure og kontrollflate uten å kreve administratorrettigheter, kjernedriver eller sanne enheter.

Egnet for enhetstester, eksempler og referansesetter, og kan kjøre i Miri.

## Kjernefunksjoner

### Parvise endepunkter

`MockTunPair::new` etablerer begge endene etter `TunCfg`. Hver ende har egen kontrollflate og `queue_cnt` koder; ved tomt navn navngis endene `mock0` og `mock1` hver for seg, mens ved konfigurert navn deler endene samme navn, siden de beskriver den samme virtuelle lenken.

Kodene baseres på `Rc<RefCell<..>>`, hele objektet er `!Send`, konsistent med det enkelttrådede kjøringssystemet det erstatter, og må forbli på tråden som dannet det.

### Dataflate

Pakker sendt til en ende går først gjennom endens egen støy- og MTU-filtrering, deretter distribueres de via IPv6-femtuple-hash til en kode på motparten, og simulerer RSS-adferd hos sanne kodebaserte nettkort.

Pobblokker overføres direkte mellom endene; en rundtur flytter bare én peker uten å kopiere last-bytter; når den siste eieren av en blokk frigir den, returnerer den til originalpuljen.

Hver kode kan inneholde opp til `QUEUE_CAP` (64) pakker:

- `send_batch` aksepterer kun det prefikset som rommes og er korrekt ruter; når selv den første pakken ikke rommes, returneres 0, og resten forblir i partiet.
- `recv_batch` suspenderes på tom kode inntil motparten skriver og vekker, og kan brukes til å verifisere backpressure og kanselleringstrygghet.

Både sender og mottaker utfører støy- og MTU-overskridelsesfiltrering; sanne bakender filtrerer kun på mottaksiden, mens dummyen er strengere.

Mottak gjenbruker senderens `PktMeta` direkte, inkludert `net_id` og GSO-beskriver, og simulerer ikke sanne enheters gjenbygging av beskriver. Tester som avhenger av tverrgående enhetsmetadata holder kun for dummyen.

Antall koder per side er nøyaktig `queue_cnt`, slik at kodebaserte distribusjonstilfeller kun representerer Linux; sanne bakender for macOS og Windows åpner bare én kode.

### Kontrollflate

`MockTunCtl` vedlikeholder MTU, virtuelt IPv6-adresse og rutetabell i minnet, med mulighet til sanntidslesing for å verifisere dynamiske kontroleffekter. Semantikken er i tråd med sanne bakender:

- Én adresse per prefiks, én rute per destinasjonsprefiks, sletting virker etter identitet.
- Lenke-lokale, multicast, loopback og udefinit adresser returnerer `NotSupported`.
- Sletting av en adresse fjerner den fastlåste rutens foretrukne kilde.
- `add_route` bytter kun ut raden når metricen skiller seg, i samsvar med Linux og Windows; macOS beholder den gamle raden, og endring av metric krever én sletting og én tilføyelse via `sync_route_li`.
- `del_route` sletter etter destinasjonsprefiks, i samsvar med macOS og Windows; Linux sletter etter destinasjon pluss metric og fjerner kun snapshot-radene.
- Endring av prefiks fjerner ikke den foretrukne kilde, i samsvar med macOS og Windows; Linux fjerner den.
- `norm_route` folder metric `0` til `1024` etter Linux.

Dummyen bruker Linux' metric-folderegel, slik at samme deklarasjon sammenlignes konsistent på de tre backendene; `del_addr` fjerner den fastlåste rutens foretrukne kilde, i samsvar med Linux og macOS. Ved behov for streng Linux-ruteslettingsssemantikk, bruk enhetsdummyen i mux-testen.

Ved åpning valideres `vnet_hdr`-s 10 bytes hodeforbehold og øvre grense på 256 koder, i samsvar med Linux. `set_mtu` nekter verdier under IPv6-minimum eller over MTU-verdien ved åpning: mottaksvinduet er fast ved åpning og kan bare utvides ved ny åpning, som for sanne enheter.

## Bruk

Følgende flyt er i samsvar med `examples/pair_echo.rs`: legg til en adresse på en ende, send en IPv6/UDP-pakke fra den andre enden, motta på motparten og les kontrollflaten tilbake.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Bygger en IPv6/UDP-pakke; den simuerte enheten filtrerer og distribuerer kun etter IPv6-hode.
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

    // Motparten distribuerer via IPv6-femtuple-hash; med én kode vil det nødvendigvis lande i denne koden.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Sendte {sent} pakker, mottok {got} pakker, første last {} byter",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adresse={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Grensesnitt

### `MockTunPair::new`

Etablerer begge endene etter konfigureringen. Returnerer feil ved ugyldig konfigurasjon, mottaksgeometri som ikke passer i en pobblokk, `vnet_hdr`-hodeforbehold under 10 bytes, eller antall koder lik 0 eller over 256; etterlater ikke halvferdige objekter.

### `MockSide`

To åpne felt per ende: `ctl` er kontrollflaten, `queue_li` er kodene ordnet etter `queue_idx`.

### `MockTunQueue::rx_len`

Returnerer antall pakker som for øyeblikket venter i denne koden. Tester kan bekrefte at koden ikke er tom før `recv_batch` suspenderes.

### `QUEUE_CAP`

Kapasiteten til en enkelt mottaksqueue, fastsatt til 64.

### `MockTunCtl`

Implementerer `TunCtl`, og tilbyr `name`, `if_idx`, `mtu`, `set_mtu`, tillegg/sletting og tilbakelesing av adresser og ruter, samt `norm_route`. Tillegg og sletting er idempotente, og `sync_addr_li` og `sync_route_li` konvergerer uten spesialtilfeller.

## Avhengigheter

- [itun_trait](https://crates.io/crates/itun_trait): kontrakter for enheter, koder, kontrollflate og virtuell netting.
- [itun_pkt](https://crates.io/crates/itun_pkt): pobblokker, IPv6-pars og støyfiltrering.
- [hio](https://atomgit.com/net3/hio): enkelttrådede vekkeoperasjoner via `sync`-egenskapen.
