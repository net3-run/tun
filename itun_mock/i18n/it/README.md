# itun_mock

Simulatore di scheda di rete virtuale bidirezionale senza privilegi.

Collega due link virtuali in memoria: consente di eseguire l'intero flusso di ricezione pacchetti, filtraggio, smistamento, backpressure e piano di controllo senza privilegi di amministratore, driver del kernel o dispositivi reali.

Adatto a test unitari, esempi e suite di benchmark; eseguibile anche sotto Miri.

## Funzionalità principali

### Endpoint abbinati

`MockTunPair::new` crea entrambi gli endpoint in base a `TunCfg`. Ciascun endpoint dispone di un proprio piano di controllo e di `queue_cnt` code; con nome vuoto i due endpoint vengono denominati `mock0` e `mock1`, con nome presente entrambi gli endpoint condividono lo stesso nome, poiché descrivono lo stesso link virtuale.

Le code sono basate su `Rc<RefCell<..>>`; l'intero oggetto è `!Send`, coerente con il runtime single-thread che sostituisce, e deve rimanere nel thread che lo ha creato.

### Piano dati

I pacchetti inviati a un endpoint subiscono prima il filtraggio di rumore e MTU locale, poi vengono inoltrati a una delle code dell'endpoint opposto tramite hash della 5-tupla IPv6, simulando il comportamento RSS delle schede multicode reali.

I blocchi del pool vengono trasferiti direttamente tra gli endpoint; un round-trip sposta solo un puntatore senza copiare i byte del payload; quando l'ultimo detentore di un blocco lo rilascia, il blocco torna al pool di origine.

Ciascuna coda può contenere al massimo `QUEUE_CAP` (64) pacchetti:

- `send_batch` accetta solo il prefisso che rientra nella coda e che è già stato instradato in ordine; se il primo pacchetto non ci sta, restituisce 0 e gli altri restano nel batch.
- `recv_batch` si sospende su una coda vuota fino a quando l'endpoint opposto scrive e lo risveglia; utile per verificare backpressure e sicurezza delle cancellazioni.

Il filtraggio di rumore e superamento MTU avviene sia lato trasmissione sia lato ricezione; i backend reali filtrano solo lato ricezione, il mock è più rigoroso.

La ricezione riusa direttamente il `PktMeta` del mittente, incluso `net_id` e gli descrittori GSO, senza simulare la ricostruzione dei descrittori come farebbe un dispositivo reale. I test che dipendono da metadati cross-device sono validi solo per il mock.

Il numero di code per lato è strettamente pari a `queue_cnt`; di conseguenza i casi di smistamento multicode rappresentano solo Linux; i backend reali di macOS e Windows aprono una sola coda.

### Piano di controllo

`MockTunCtl` mantiene in memoria MTU, indirizzi IPv6 virtuali e tabella di routing, consentendo la lettura in tempo reale per verificare gli effetti del controllo dinamico. La semantica è allineata ai backend reali:

- Un indirizzo per prefisso, una rotta per prefisso di destinazione; la cancellazione avviene per identità.
- Indirizzi link-local, multicast, loopback e non specificati restituiscono `NotSupported`.
- La cancellazione di un indirizzo rimuove la sorgente preferita delle rotte ancorate.
- `add_route` sostituisce la riga solo se il metric è diverso, coerentemente con Linux e Windows; macOS conserva la riga precedente e per cambiare il metric è necessaria una rimozione e un'aggiunta tramite `sync_route_li`.
- `del_route` elimina per prefisso di destinazione, coerentemente con macOS e Windows; Linux elimina per destinazione e metric e rimuove solo le righe dello snapshot.
- La modifica del prefisso non rimuove la sorgente preferita, coerentemente con macOS e Windows; Linux la rimuove.
- `norm_route`, secondo la convenzione Linux, riduce il metric `0` a `1024`.

Il mock adotta la regola di riduzione del metric di Linux, in modo che la stessa dichiarazione sia coerente sui tre backend; `del_addr` rimuove la sorgente preferita delle rotte ancorate, coerentemente con Linux e macOS. Per la semantica rigorosa di eliminazione rotte di Linux, usare il mock del dispositivo nei test mux.

All'apertura vengono verificati i 10 byte di header riservato di `vnet_hdr` e il limite di 256 code, coerentemente con Linux. `set_mtu` rifiuta valori inferiori al minimo IPv6 o superiori al MTU all'apertura: la finestra di ricezione è determinata all'apertura e, come con un dispositivo reale, è possibile solo riaprire per allargarla.

## Utilizzo

Il flusso seguente è identico a `examples/pair_echo.rs`: si aggiunge un indirizzo a un endpoint, si invia un pacchetto IPv6/UDP dall'altro, si riceve sull'endpoint opposto e si rilegge il piano di controllo.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Costruisce un pacchetto IPv6/UDP; il dispositivo simulato filtra e smista solo in base all'header IPv6.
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

    // L'endpoint opposto instrada tramite hash della 5-tupla IPv6; con una sola coda, il pacchetto finisce necessariamente in questa coda.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Inviati {sent} pacchetti, ricevuti {got} pacchetti, primo payload di {} byte",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, indirizzo={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interfaccia

### `MockTunPair::new`

Crea entrambi gli endpoint in base alla configurazione. Restituisce un errore se la configurazione è illegale, se la geometria di ricezione non rientra in un blocco del pool, se il header riservato di `vnet_hdr` è inferiore a 10 byte, o se il numero di code è 0 o superiore a 256; non lascia oggetti parzialmente costruiti.

### `MockSide`

I due campi pubblici di un endpoint: `ctl` è il piano di controllo, `queue_li` è la sequenza di code ordinata per `queue_idx`.

### `MockTunQueue::rx_len`

Restituisce il numero di pacchetti attualmente in attesa nella coda. I test possono verificare che la coda non sia vuota prima che `recv_batch` si sospenda.

### `QUEUE_CAP`

Capacità di una singola coda di ricezione, fissa a 64.

### `MockTunCtl`

Implementa `TunCtl`, fornendo `name`, `if_idx`, `mtu`, `set_mtu`, aggiunta/rimozione e lettura degli indirizzi e delle rotte, oltre a `norm_route`. Le operazioni di aggiunta e rimozione sono idempotenti; `sync_addr_li` e `sync_route_li` convergono senza casi speciali.

## Dipendenze

- [itun_trait](https://crates.io/crates/itun_trait): contratto per dispositivi, code, piano di controllo e rete virtuale.
- [itun_pkt](https://crates.io/crates/itun_pkt): blocchi del pool, parsing IPv6 e filtraggio del rumore.
- [hio](https://atomgit.com/net3/hio): primitive di risveglio single-thread fornite dalla feature `sync`.
