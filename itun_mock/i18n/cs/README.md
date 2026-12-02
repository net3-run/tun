# itun_mock

Nepřivilegovaný obousměrný simulátor virtuální síťové karty.

Spojí v paměti dvě virtuální odkazy a bez administrátorských oprávnění, jádrových ovladačů ani skutečného hardwaru spustí celý proces přijímání paketů, filtrování, rozdělování, zpětného tlaku a ovládací roviny.

Vhodné pro jednotkové testy, ukázky a referenční sady; lze spustit i pod Miri.

## Klíčové schopnosti

### Sdružené koncové body

`MockTunPair::new` vytvoří oba konce podle `TunCfg`. Každý konec má nezávislou ovládací rovinu a `queue_cnt` front; při prázdném jméně se konce pojmenují `mock0` a `mock1`, při zadaném jméně sdílejí oba stejné jméno, protože popisují stejný virtuální odkaz.

Fronty jsou založeny na `Rc<RefCell<..>>`, celý objekt je `!Send`, v souladu s jednovlákenným runtime, který nahrazuje; musí zůstat na vláknu, které ho vytvořilo.

### Datová rovina

Pakety odeslané na jeden konec nejdříve projdou vlastním filtrem šumu a MTU tohoto konce, poté jsou podle hashe IPv6 pětice směřovány do některé fronty na opačném konci, čímž se napodobuje chování RSS u skutečné vícefrontové karty.

Bloky poolu se mezi konci předávají přímo; tam a zpět se přesune pouze jeden ukazatel, žádná data se nekopírují; když poslední držitel bloku uvolní, vrací se do původního poolu.

Každá fronta pojme maximálně `QUEUE_CAP` (64) paketů:

- `send_batch` přijme pouze předponu, která se vejde a je správně seřazená; pokud se nepodaří umístit ani první paket, vrátí 0 a zbytek zůstane v dánsce.
- `recv_batch` na prázdné frontě suspenduje, dokud opačný konec nezadá a neprobudí; slouží k ověření zpětného tlaku a bezpečnosti zrušení.

Filtraci šumu a překročení MTU provádí obě strany (příjem i odesílání); skutečné backing filtry pouze na straně přijímání – simulace je přísnější.

Přijímání přímo používá `PktMeta` odesílatele včetně `net_id` a GSO deskriptoru, simulace neprotěžuje skutečné zařízení přestavbou deskriptoru. Testy závislé na inter-device metadatách platí pouze pro simulaci.

Počet front na každé straně přesně odpovídá `queue_cnt`, proto případy s více frontami reprezentují pouze Linux; skutečné backing pro macOS a Windows otevírají jen jednu frontu.

### Ovládací rovina

`MockTunCtl` udržuje v paměti MTU, virtuální IPv6 adresy a tabulku tras; umožňuje čtení pro ověření dynamického ovládání v reálném čase. Sémantika odpovídá skutečným backing:

- Jedna adresa – jeden prefix, jeden prefix cíle – jedna trasa, mazání platí podle identity.
- Link-local, multicast, loopback a nespecifikované adresy vrací `NotSupported`.
- Smazání adresy odstraní preferovaný zdroj připevněné trasy.
- `add_route` nahradí řádek jen při odlišném metru, v souladu s Linuxem a Windows; macOS ponechá starý řádek, změna metru vyžaduje jeden smazat a jeden přidat v `sync_route_li`.
- `del_route` smaže podle prefixu cíle, v souladu s macOS a Windows; Linux smaže podle cíle + metru a pouze snapshotový řádek.
- Změna prefixu neodstraní preferovaný zdroj, v souladu s macOS a Windows; Linux ho odstraní.
- `norm_route` podle Linuxu převede metru `0` na `1024`.

Simulace používá pravidlo skládání metry z Linuxu, takže stejné deklarace jsou konzistentní napříč třemi backing; `del_addr` odstraní preferovaný zdroj připevněné trasy, v souladu s Linuxem a macOS. Pro striktní sémantiku mazání tras Linuxu použijte simulaci zařízení v mux testech.

Při otevření se ověří 10bytevé hlavičkové rezervy `vnet_hdr` a horní limit počtu front 256, v souladu s Linuxem. `set_mtu` zamítne hodnoty nižší než minimum IPv6 nebo vyšší než MTU při otevření: okno pro příjem se určí při otevření, stejně jako u skutečného zařízení lze šířku rozšířit pouze novým otevřením.

## Použití

Následující průběh odpovídá `examples/pair_echo.rs`: na jeden konec přidáme adresu, z opačného konce odešleme jeden IPv6/UDP paket, na konci přijímáme a čteme ovládací rovinu.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Sestaví IPv6/UDP paket; simulované zařízení filtruje a rozděluje pouze podle IPv6 hlavičky.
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

    // Opačný konec směřuje podle hashe IPv6 pětice; při jedné frontě se vždy dostane do této fronty.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Odesláno {sent} paketů, přijato {got} paketů, první náklad {} bajtů",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adresa={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Rozhraní

### `MockTunPair::new`

Vytvoří oba konce podle konfigurace. Vrací chybu při neplatné konfiguraci, kdy geometrie příjmu nevyhovuje bloku poolu, hlavičkové rezervě `vnet_hdr` méně než 10 bajtů, počtu front 0 nebo přes 256; nezanechá poloobjekt.

### `MockSide`

Dvě veřejná pole jednoho konce: `ctl` je ovládací rovina, `queue_li` jsou fronty seřazené podle `queue_idx`.

### `MockTunQueue::rx_len`

Vrací aktuální počet paketů čekajících v této frontě. Test může před suspencí `recv_batch` ověřit, že fronta není prázdná.

### `QUEUE_CAP`

Kapacita jedné přijímací fronty, fixní 64.

### `MockTunCtl`

Implementuje `TunCtl`, poskytuje `name`, `if_idx`, `mtu`, `set_mtu`, přidávání a mazání adres a tras i jejich čtení, a `norm_route`. Přidávání i mazání jsou idempotentní, `sync_addr_li` a `sync_route_li` konvergují bez speciálních případů.

## Závislosti

- [itun_trait](https://crates.io/crates/itun_trait): kontrakt zařízení, front, ovládací roviny a virtuální sítě.
- [itun_pkt](https://crates.io/crates/itun_pkt): bloky poolu, parsování IPv6 a filtrace šumu.
- [hio](https://atomgit.com/net3/hio): jednovlákenný budicí primitiv z feature `sync`.
