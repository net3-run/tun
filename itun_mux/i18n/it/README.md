# itun_mux

Consente a più reti virtuali indipendenti di condividere lo stesso dispositivo TUN.

Il piano di controllo dimostra innanzitutto che i prefissi di indirizzo e di routing delle varie reti non si sovrappongono a vicenda, poi comprime ogni modifica nel minimo incremento; il piano dati instrada per corrispondenza del prefisso più lungo sull'indirizzo di destinazione e fissa i flussi verificati alla rete corrispondente tramite una cache di flussi a capacità limitata.

Adatto a scenari in cui si eseguono più reti overlay sullo stesso host e si desidera che tutto il traffico condivida una singola scheda di rete virtuale e un set di cicli di ricezione e invio ancorati a core dedicati.

## Valutazione delle prestazioni

${ ./bench.md }

## Funzionalità principali

### Dichiarazioni mutualmente esclusive

`MuxClaim` descrive gli indirizzi locali, le rotte e l'MTU che una rete deve occupare. Entrambi gli elenchi vengono trattati come insiemi: ordinati, deduplicati e poi confrontati; l'ordine fornito dal chiamante non influisce sull'incremento.

All'interno della stessa dichiarazione, per lo stesso indirizzo si conserva solo il prefisso più ampio e per lo stesso prefisso di destinazione solo la metrica minima; ciò è coerente con le voci che il kernel conserva in ultima istanza.

`ClaimTable::upsert` esegue prima tutte le convalide, poi commette in un'unica operazione:

- Gli indirizzi devono essere dichiarabili; indirizzi link-local, multicast, loopback e non specificati restituiscono `NotSupported`.
- Il preferred source della rotta deve appartenere agli indirizzi della presente rete, altrimenti restituisce `Conflict`. Il kernel scorpora il preferred source della rotta quando l'indirizzo scompare; la rimozione di tale indirizzo da un'altra rete lascerebbe questa dichiarazione permanentemente in anticipo rispetto al dispositivo, e nessun incremento successivo potrebbe ripararla.
- La nuova dichiarazione non deve sovrapporsi né agli indirizzi né ai prefissi di routing delle altre reti, altrimenti restituisce `Conflict`; una dichiarazione respinta non viene applicata parzialmente.

La sostituzione del prefisso di un indirizzo comporta la riscrittura delle rotte a esso ancorate, in modo che il preferred source venga ripristinato dopo la reinstallazione dell'indirizzo; quando un indirizzo viene rimosso permanentemente, le rotte della rete ad esso ancorate vengono private del preferred source.

### Minimo incremento e riparazione da errore

`MuxDelta` trasporta solo le voci realmente modificate: aggiunta/rimozione di indirizzi, aggiunta/rimozione di rotte, nuovo MTU minimo, oppure il marcatore "l'ultima rete che dichiarava un MTU è uscita".

`ClaimTable::sync_ctl` riapplica l'incremento sul handle del dispositivo sincrono; il terzo parametro è l'MTU al momento dell'apertura del dispositivo: viene usato per il ripristino quando l'ultima rete che dichiarava un MTU esce.

- Prima della riapplicazione si verifica che l'incremento corrisponda ancora alla tabella corrente, inclusi gli MTU condivisi. Se nel frattempo una nuova dichiarazione ha prodotto un incremento, quello vecchio restituisce `Superseded` e non riporta il dispositivo a uno stato obsoleto.
- Indirizzi e rotte vengono applicati per primi, l'MTU viene inviato per ultimo; se il dispositivo rifiuta un certo MTU, non blocca anche gli indirizzi e le rotte dello stesso incremento.
- Le rimozioni precedono le aggiunte, così un indirizzo non appare due volte nemmeno per un istante; le voci già presenti nel dispositivo vengono saltate, pertanto la riapplicazione dello stesso incremento è idempotente.
- La rimozione di un indirizzo cancella il preferred source delle rotte ad esso ancorate; per questo la snapshot delle rotte viene letta dopo la fase indirizzi, così le successive aggiunte possono riscrivere la riga.

Il fallimento di qualsiasi passaggio segna la tabella come da riparare. Il successivo cambiamento di dichiarazione ri-dichiara tutte le voci correnti e completa le rimozioni non finite dall'incremento fallito; altrimenti gli indirizzi o le rotte della rete rimossa resterebbero permanentemente sul dispositivo.

`ClaimTable::submit` commette tramite `CtlSink` asincrono, riutilizzando la stessa verifica di freschezza e il contabile dei fallimenti. `MuxDelta::submit` è un punto di committenza a nudo senza tabella disponibile: non può confrontare la snapshot del dispositivo né verificare che l'incremento sia ancora l'attuale; è adatto solo a contesti in cui non si ha accesso a `ClaimTable`.

### Instradamento a zero lock

`MuxRouter` costruisce bucket di hash per lunghezza del prefisso, consultando dal prefisso più lungo al più corto; se l'indirizzo sorgente di una fluss non appartiene al prefisso di destinazione, deve comunque appartenere alla rete corrispondente.

I percorsi di ricezione e invio non acquisiscono lock, non toccano variabili atomiche, non fanno allocazioni sul heap per pacchetto e non attraversano batch di stoccaggio intermedio:

- `dispatch_rx` seleziona la rete in base all'indirizzo di destinazione, verifica l'appartenenza dell'indirizzo sorgente, scrive in `PktMeta::net_id` e passa al callback nell'ordine originale.
- `collect_tx` verifica solo che l'indirizzo di destinazione appartenga alla rete mittente. Le reti virtuali sono codice nello stesso processo che detiene il handle del dispositivo; la frode dell'indirizzo sorgente non è un confine che questo livello possa presidiare; controllare solo la destinazione consente inoltre alle reti di usare legittimamente indirizzi sorgente link-local.

`FlowCache` usa la coppia di indirizzi di `itun_pkt::FlowKey` come chiave, seleziona il set con `addr_hash`, adotta un'associatività a 4 vie, con limite fisso `FLOW_CACHE_LIMIT` (4096 voci); le voci scadono dopo `FLOW_TTL_SEC` (180 secondi) senza utilizzo. Il tipo è definito in `itun_pkt`; `itun_mux` non esporta più un tipo omonimo. La cancellazione dell'intera tabella avviene in tempo costante tramite un numero di generazione, senza toccare il heap.

Un aggiornamento a caldo in cui l'elenco dei prefissi non è cambiato (ad esempio solo un aggiustamento dell'MTU) conserva la cache di flussi; qualsiasi modifica ai prefissi svuota la cache, perché la rete in cache potrebbe non possedere più l'indirizzo di destinazione a cui era ancorato.

### Facciata

`Mux` detiene simultaneamente `ClaimTable` e `MuxRouter`. Un cambiamento di dichiarazione aggiorna contemporaneamente la tabella di controllo, i prefissi di routing e l'incremento, evitando di aggiornare solo la tabella e dimenticare il routing, il che farebbe continuare a indirizzare il traffico verso una rete già rimossa.

I due oggetti restano utilizzabili in modo indipendente: quando è necessario pilotare il piano di controllo e il piano dati da core diversi, basta combinare direttamente `ClaimTable` e `MuxRouter`.

## Utilizzo

Il flusso seguente è coerente con `examples/claim_router.rs`: si dichiarano due prefissi non sovrapposti, si verifica che le dichiarazioni in conflitto vengano respinte, poi i pacchetti vengono passati alla rete corrispondente in base al prefisso di destinazione.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Costruisce un pacchetto IPv6/UDP; l'instradamento legge solo gli indirizzi, non verifica i checksum a livello di trasporto.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} indirizzi +{} rotte; net_b +{} indirizzi +{} rotte; MTU effettivo={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Un indirizzo o una rotta può appartenere solo a una rete; le dichiarazioni sovrapposte vengono respinte prima dell'applicazione.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("Instradato a {net:?}, payload di {} byte", pkt.payload().len());
  });
  Ok(())
}
```

Per applicare l'incremento al dispositivo, si usa il handle sincrono:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Il terzo parametro è l'MTU al momento dell'apertura del dispositivo; viene usato per il ripristino quando l'ultima dichiarazione MTU esce.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interfaccia

### `ClaimTable::upsert`

Sostituisce la dichiarazione completa di una rete e restituisce il minimo incremento. In caso di fallimento della convalida, né la tabella né il dispositivo vengono modificati.

### `ClaimTable::add_addr` / `del_addr`

Aggiunge o rimuove un indirizzo dalla dichiarazione esistente e restituisce l'incremento. Se l'indirizzo è già presente nella dichiarazione o non esiste più, restituisce un incremento vuoto senza generare chiamate di sistema.

### `ClaimTable::add_route` / `del_route`

Aggiunge o rimuove una rotta dalla dichiarazione esistente e restituisce l'incremento. La rotta viene prima normalizzata rispetto agli indirizzi della rete, poi partecipa al confronto.

### `ClaimTable::remove`

Rimuove una rete e restituisce tutti gli indirizzi e le rotte che essa libera.

### `ClaimTable::claim` / `effective_mtu`

Legge la dichiarazione corrente di una rete e il minimo MTU tra tutte le reti montate.

### `ClaimTable::sync_ctl`

Riapplica l'incremento su `TunCtl`. Verifica prima la freschezza, in caso di fallimento registra lo stato da riparare; l'MTU viene inviato per ultimo.

### `ClaimTable::submit`

Commette l'incremento in modo asincrono tramite `CtlSink`; la convalida e il contabile dei fallimenti sono gli stessi di `sync_ctl`.

### `MuxDelta::is_empty`

Verifica se l'incremento non contiene operazioni sul dispositivo.

### `MuxDelta::submit`

Commette l'incremento direttamente senza `ClaimTable`: prima rimozione, poi aggiunta, infine MTU. Non è possibile verificare la freschezza; un invio ripetuto converge solo grazie all'idempotenza delle operazioni sul dispositivo.

### `MuxRouter::upsert`

Installa o sostituisce i prefissi di destinazione di una rete. L'elenco dei prefissi viene confrontato dopo la normalizzazione; solo un cambiamento dell'elenco comporta la ricostruzione dei bucket e lo svuotamento della cache di flussi.

### `MuxRouter::remove`

Rimuove la rete e svuota i flussi ad essa ancorati.

### `MuxRouter::dispatch_rx`

Effettua la corrispondenza del prefisso più lungo sull'indirizzo di destinazione, verifica l'appartenenza dell'indirizzo sorgente, scrive `net_id` e passa al callback. I pacchetti non corrispondenti o con sorgente non appartenente alla rete vengono scartati.

### `MuxRouter::collect_tx`

Raggruppa nella batch di output della NIC i pacchetti il cui indirizzo di destinazione appartiene a `net`, scrive `net_id`; gli altri pacchetti vengono scartati.

### `MuxRouter::flow_len`

Restituisce il numero attuale di flussi ancorati, utile per osservare il jitter della cache.

### `FlowCache::get` / `insert`

Interfacce pubbliche di interrogazione e scrittura della cache, con tipo chiave da `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Chiave contenente solo la coppia di indirizzi; gli altri campi sono implementazione interna di itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` non aggiorna il timestamp; `insert`, quando il set è pieno, sovrascrive la voce scaduta o quella più vecchia.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` aggiorna simultaneamente la tabella di dichiarazioni e i prefissi di routing; in caso di rifiuto né l'una né l'altra vengono modificate.

## Dipendenze

- [itun_trait](https://crates.io/crates/itun_trait): indirizzi, rotte, `TunCtl`, `CtlSink` e `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): parsing IPv6, batch di pacchetti e chiave cache di flussi `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash per la tabella dei prefissi e la cache di flussi.
- [coarsetime](https://crates.io/crates/coarsetime): orologio a risoluzione grossolana per la cache di flussi.

## Dettagli della valutazione delle prestazioni

${ ./bench/detail.md }
