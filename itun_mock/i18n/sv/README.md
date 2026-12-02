# itun_mock

Privileg fri bidirektionell virtuell nätverksadapter-simulator.

Kopplar samman två virtuella länkar i minnet. Kräver ingen administratörbehörighet, kärnmoduler eller fysiska enheter för att köra kompletta flöden för mottagning, filtrering, lastfördelning, backpressure och kontrollplan.

Lämpad för enhetstester, exempel och referenstränar, kan också köras under Miri.

## Grundläggande funktioner

### Parade ändpunkter

`MockTunPair::new` skapar två ändar enligt `TunCfg`. Varje ände har en egen kontrollplan och `queue_cnt` köer; vid tomt namn döps ändarna `mock0` respektive `mock1`, vid konfigurerat namn delar båda ändarna samma namn, eftersom de beskriver samma virtuella länk.

Köerna bygger på `Rc<RefCell<..>>`, hela objektet är `!Send`, i linje med den entrådade runtime det ersätter – det måste förbliva på den tråd som skapade det.

### Dataplan

Paket skickade till en ände passerar först den åtsidens egen brus- och MTU-filtrering, hanteras sedan med IPv6-pentupel-hashing till en kö på motsatsändan, vilket efterlikrar RSS-beteendet hos riktiga flerköers-nätverkskort.

Poolblock överförs direkt mellan ändarna; en rundresa flyttar bara en pekare utan att kopiera lastbyte; när den sista ägaren av blocket släpper det återgår det till sin ursprungliga pool.

Varje kö lagrar högst `QUEUE_CAP` (64) paket:

- `send_batch` accepterar endast prefix som ryms och är korrekt ruttade i ordning; om det första paketet inte ens ryms returneras 0 och övriga förblir i batchen.
- `recv_batch` blockeras på en tom kö, tills motsatsändan skriver och väcker den. Kan användas för att verifiera backpressure och avbrottssäkerhet.

Både sänd- och mottagsläget filtrerar brus och MTU-överskridande paket; riktiga bakändar filtrerar endast på mottagssidan, dubbeln är mer strikt.

Mottagna paket återanvänder direkt avsändarens `PktMeta`, inklusive `net_id` och GSO-deskriptorer, utan att efterlikra hur riktiga enheter bygger om deskriptorer. Tester som beror på metadata mellan enheter gäller endast för dubbeln.

Antal köer per sida är exakt `queue_cnt`, så flerköerslastfördelningstester representerar endast Linux; macOS och Windows riktiga bakändar öppnar bara en kö.

### Kontrollplan

`MockTunCtl` underhåller MTU, virtuella IPv6-adresser och ruttabell i minnet, med möjlighet till realtidsläsning för att verifiera dynamisk kontroll. Semantik är linjerad med riktiga bakändar:

- En adress ett prefix, ett destinationsprefix en rutt, borttagning verkar efter identitet.
- Länkalokala, multicast, loopback och ospecificerade adresser returnerar `NotSupported`.
- Borttagning av en adress rensar föredragen källa för fastnådda rutter.
- `add_route` ersätter endast raden när metric skiljer sig, i linje med Linux och Windows; macOS behåller den gamla raden, att ändra metric kräver en borttagning och ett tillägg via `sync_route_li`.
- `del_route` tar bort efter destinationsprefix, i linje med macOS och Windows; Linux tar bort efter destination plus metric och raderar endast snapprader.
- Att ändra prefix rensar inte föredragen källa, i linje med macOS och Windows; Linux rensar.
- `norm_route` vikar metric `0` till `1024` enligt Linux.

Dubbeln använder Linuxs metric-vikningsregel, så att samma deklaration är jämförbart konsistent över de tre bakändarna; `del_addr` rensar föredragen källa för fastnådda rutter, i linje med Linux och macOS. För strikt Linux-ruttborttagningssemantik, använd enhetsdubbeln i mux-testen.

Vid öppning verifieras `vnet_hdr`-headerreservering på 10 byte och köantalsgräns 256, i linje med Linux. `set_mtu` avvisar värden under IPv6-minimum eller över MTU vid öppning: mottagningsfönstret är redan fastställt vid öppning, och likt riktiga enheter kan det endast utvidgas genom nyöppning.

## Användning

Flödet nedan stämmer överens med `examples/pair_echo.rs`: lägg till en adress på en ände, skicka ett IPv6/UDP-paket från den andra, ta emot på motsatsändan och läs tillbaka kontrollplanen.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Bygger ett IPv6/UDP-paket; simulerad enhet filtrerar och fördelar enbart efter IPv6-huvud.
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

    // Motsatsändan hasher med IPv6-pentupel, vid enkolkö hamnar det nödvändigtvis i just denna kö.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Skickade {sent} paket, mottog {got} paket, första lasten {} byte",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adress={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Gränssnitt

### `MockTunPair::new`

Skapar båda ändarna enligt konfigurationen. Returnerar fel vid ogiltig konfiguration, mottagningsgeometri som inte ryms i poolblock, `vnet_hdr`-headerreservering under 10 byte, eller köantal 0 eller över 256 – lämnar inga halvbyggda objekt.

### `MockSide`

Två publika fält per ände: `ctl` är kontrollplanen, `queue_li` är köer ordnade efter `queue_idx`.

### `MockTunQueue::rx_len`

Returnerar antalet paket som förväntas i denna kö. Tester kan verifiera att köen inte är tom innan `recv_batch` blockeras.

### `QUEUE_CAP`

Kapacitet för en mottagskö, fastställd till 64.

### `MockTunCtl`

Implementerar `TunCtl`, tillhandahåller `name`, `if_idx`, `mtu`, `set_mtu`, tillägg/borttagning och återläsning av adresser och rutter, samt `norm_route`. Tillägg och borttagning är idempotenta, `sync_addr_li` och `sync_route_li` konvergerar utan specialfall.

## Beroenden

- [itun_trait](https://crates.io/crates/itun_trait): kontrakt för enheter, köer, kontrollplan och virtuella nätverk.
- [itun_pkt](https://crates.io/crates/itun_pkt): poolblock, IPv6-parsning och brusfiltrering.
- [hio](https://atomgit.com/net3/hio): entrådade väckningsprimitiver via `sync`-egenskapen.
