# itun_mock

Simulator bidirecțional de card de rețea virtual, fără privilegii.

Conectează două legături virtuale în memorie și permite rularea fluxurilor complete de recepție, filtrare, distribuire, backpressure și plan de control, fără a necesita permisiuni de administrator, drivere de kernel sau dispozitive reale.

Potrivit pentru testare unitară, exemple și suite de benchmark; poate rula și sub Miri.

## Capacități de bază

### Endpointuri în pereche

`MockTunPair::new` creează ambele capete conform `TunCfg`. Fiecare capăt are un plan de control independent și `queue_cnt` cozi; dacă numele este gol, capetele sunt denumite `mock0` și `mock1` respectiv; dacă este configurat un nume, ambele capete împart același nume, deoarece descriu aceeași legătură virtuală.

Cozile se bazează pe `Rc<RefCell<..>>`; obiectul complet este `!Send`, în conformitate cu runtime-urile single-thread pe care le înlocuiește, și trebuie să rămână pe firul care l-a creat.

### Plan de date

Pachetele trimise către un capăt trec întâi prin filtrarea de zgomot și MTU a acelui capăt, apoi sunt distribuite pe baza hash-ului de cinci-tuplu IPv6 într-o coadă a capătului opus, simulând comportamentul RSS al unui card de rețea multi-cadă real.

Blocurile de pool sunt transferate direct între capete; un tur dus-întors mută doar un pointer, fără a copia octeții de payload; când ultimul deținător al blocului îl eliberează, acesta revine în pool-ul original.

Fiecare coadă poate stoca cel mult `QUEUE_CAP` (64) pachete:

- `send_batch` acceptă doar prefixul care încape și a fost rutat în ordine; dacă primul pachet nu încape, se returnează 0, iar restul rămâne în lot.
- `recv_batch` se suspendă pe o coadă goală, până când capătul opus scrie și îl trezește; poate fi utilizat pentru a verifica backpressure-ul și siguranța la anulare.

Ambele părți, transmitere și recepție, aplică filtrarea de zgomot și de depășire MTU; backend-urile reale filtrează doar pe partea de recepție, în timp ce înlocuitorul este mai strict.

Recepția reutilizează direct `PktMeta` de la expeditor, inclusiv `net_id` și descriptorii GSO, fără a simula reconstrucția descriptorilor de către un dispozitiv real. Testele care depind de metadate inter-dispozitive sunt valide doar pentru înlocuitor.

Numărul de cozi de fiecare parte este strict egal cu `queue_cnt`; astfel, cazurile de distribuire multi-cadă reprezintă doar Linux, iar backend-urile reale pentru macOS și Windows deschid o singură coadă.

### Plan de control

`MockTunCtl` menține în memorie MTU, adrese IPv6 virtuale și tabela de rutare, permițând citirea în timp real pentru a verifica efectele controlului dinamic. Semantica este aliniată cu backend-urile reale:

- O adresă, o prefixe; un prefix de destinație, o rută; ștergerea se aplică după identitate.
- Adresele link-local, multicast, loopback și nespecificate returnează `NotSupported`.
- Ștergerea unei adrese elimină sursa preferată a rutelor ancorate.
- `add_route` înlocuiește rândul doar dacă metric-ul diferă, în acord cu Linux și Windows; macOS păstrează rândul vechi, iar schimbarea metric-ului necesită o ștergere plus o adăugare prin `sync_route_li`.
- `del_route` șterge după prefixul de destinație, în acord cu macOS și Windows; Linux șterge după destinație plus metric și doar rândul de snapshot.
- Modificarea prefixului nu golește sursa preferată, în acord cu macOS și Windows; Linux o golește.
- `norm_route` pliază metricul `0` la `1024`, conform Linux.

Înlocuitorul adoptă regula de pliere a metric-ului de la Linux, astfel încât aceeași declarație să fie comparabilă consistent pe cele trei backend-uri; `del_addr` elimină sursa preferată a rutelor ancorate, în acord cu Linux și macOS. Pentru semantica strictă de ștergere a rutelor Linux, folosiți înlocuitorul de dispozitiv din testele mux.

La deschidere se validează rezerva de 10 octeți din antetul `vnet_hdr` și limita de 256 de cozi, în acord cu Linux. `set_mtu` respinge valorile mai mici decât minimul IPv6 sau mai mari decât MTU-ul la deschidere: fereastra de recepție este stabilită la deschidere și, ca la un dispozitiv real, se poate lărge doar redeschizând.

## Utilizare

Fluxul de mai jos este identic cu `examples/pair_echo.rs`: adăugați o adresă la un capăt, trimiteți un pachet IPv6/UDP de la celălalt capăt, apoi recepționați pe partea opusă și citiți planul de control.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Construiește un pachet IPv6/UDP; dispozitul simulat filtrează și distribue doar după antetul IPv6.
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

    // Capătul opus distribue pe baza hash-ului de cinci-tuplu IPv6; cu o singură coadă, pachetul cade neapărat pe aceasta.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "S-au trimis {sent} pachete, s-au recepționat {got} pachete, primul payload {} octeți",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adrese={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interfață

### `MockTunPair::new`

Creează ambele capete conform configurației. Returnează eroare dacă configurația este nevalidă, dacă geometria de recepție nu încape într-un bloc de pool, dacă rezerva de antet `vnet_hdr` este mai mică de 10 octeți, sau dacă numărul de cozi este 0 sau depășește 256; nu lasă obiecte construite parțial.

### `MockSide`

Cele două câmpuri publice ale unui capăt: `ctl` este planul de control, iar `queue_li` este lista de cozi ordonată după `queue_idx`.

### `MockTunQueue::rx_len`

Returnează numărul de pachete aflate în așteptare în această coadă. Testele pot verifica că coada nu este goală înainte ca `recv_batch` să se suspende.

### `QUEUE_CAP`

Capacitatea unei cozi de recepție individuale, fixată la 64.

### `MockTunCtl`

Implementează `TunCtl`, oferind `name`, `if_idx`, `mtu`, `set_mtu`, adăugare/ștergere/citire a adreselor și rutelor, precum și `norm_route`. Adăugarea și ștergerea sunt idempotente; `sync_addr_li` și `sync_route_li` converg fără cazuri speciale.

## Dependențe

- [itun_trait](https://crates.io/crates/itun_trait): contracte pentru dispozitiv, cozi, plan de control și rețea virtuală.
- [itun_pkt](https://crates.io/crates/itun_pkt): blocuri de pool, parsare IPv6 și filtrare de zgomot.
- [hio](https://atomgit.com/net3/hio): primitive de trezire single-thread furnizate de trăsătura `sync`.
