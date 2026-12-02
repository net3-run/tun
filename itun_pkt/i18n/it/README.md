# itun_pkt

Pool di pacchetti, parsing degli header, filtraggio del rumore, checksum e engine GRO/GSO per NIC virtuali pure IPv6.

I backend di piattaforma lo usano per gestire l'invio e la ricezione dei pacchetti, le reti virtuali lo usano per implementare l'incapsulamento e la segmentazione; entrambi i lati condividono la stessa geometria dei buffer, evitando di spostare o azzerare il payload sui percorsi critici.

Pool di memoria a singolo core basato su [hio_buf](https://crates.io/crates/hio_buf), con allocazione a fasce di blocchi allineati alla pagina.

## Benchmark delle prestazioni

${ ./bench.md }

## Funzionalità core

### Buffer senza azzeramento

`PktPool` riduce `hio_buf::BufPool` alle quattro fasce di dimensioni necessarie ai pacchetti, con un'unica chiamata a `alloc_one` per la richiesta.

`PktBuf` registra l'inizio del payload, la lunghezza e l'intervallo inizializzato `init_lo..init_hi`. I nuovi blocchi non vengono azzerati; solo quando un'API deve esporre byte non inizializzati come `&[u8]` vengono completati i confini corrispondenti, così il percorso di ricezione non genera alcun traffico di azzeramento.

Le riserve di testa e di coda sono entrambe offset di puntatore: le modifiche di `push_head` / `pull_head` e `push_tail` / `pull_tail` non spostano il payload; `spare_head_mut` e `spare_tail_mut` scrivono direttamente nelle aree riservate prima del commit.

Riserva di testa predefinita di 128 byte, riserva di coda di 32 byte, 64 slot preallocati per batch. `block_byte` restituisce la dimensione del blocco del pool in cui rientra la geometria data, `block_cap` restituisce la capacità del payload del medesimo blocco dopo sottrazione delle riserve di testa e coda, `cfg_fits_block` verifica se la geometria di ricezione rientra nel blocco di pool massimo (incluso l'header IPv6 a lunghezza fissa), `max_block_byte` fornisce il limite del blocco di pool.

### Parsing e filtraggio

`Ipv6View::parse` esegue un controllo di confine sull'header IPv6 a lunghezza fissa e ritaglia la vista secondo la lunghezza del payload dichiarata nell'header; restituisce `None` se la versione non è 6 o se la lunghezza dichiarata supera il buffer.

`flow_hash` hashizza solo i campi invariabili per singolo pacchetto: flow label, indirizzi sorgente/destinazione, header successivo e porte TCP/UDP/SCTP immediatamente dopo l'header a lunghezza fissa. Lunghezza del payload, classe di traffico e hop limit non partecipano, quindi pacchetti di dimensioni diverse dello stesso flusso cadono nella medesima coda.

La lettura delle porte richiede che l'header di trasporto segua direttamente l'header a lunghezza fissa; in presenza di header estesi, `src_port` e `dst_port` restituiscono `None`, senza effettuare un percorso tra gli header.

`should_keep` filtra esclusivamente in base all'indirizzo di destinazione, poiché quest'ultimo determina se il pacchetto è rivolto alla macchina locale. `FilterCfg::strict` scarta simultaneamente `fe80::/10` e `ff00::/8`; i pacchetti non IPv6 sono sempre scartati.

### Identità di flusso

`FlowKey` è l'identità di flusso condivisa tra GRO e mux. `FlowKey::new(src, dst)` costruisce una chiave contenente solo la coppia di indirizzi a partire da due indirizzi `u128`; `addr_hash` restituisce l'hash della coppia di indirizzi, usato dalla cache di flussi del mux per la selezione del gruppo. I campi appartengono all'implementazione interna e non fanno parte dell'interfaccia pubblica.

### Checksum

L'implementazione del checksum somma parole da 32 bit in ordine di byte nativo su 8 canali paralleli di accumulo `u64` conformemente a RFC 1071, poi riduce a 16 bit, evitando catene di dipendenza lunghe e facilitando la vettoriazione automatica.

- `inet_csum` accumula un blocco di byte nella somma iniziale a 64 bit fornita dal chiamante.
- `ipv6_pseudo_sum` somma l'header pseudofisso IPv6; `compute_partial_csum` restituisce la somma parziale che un dispositivo di offload può proseguire direttamente.
- `fill_l4_csum` accetta pacchetti TCP/UDP con header IPv6 a lunghezza fissa, azzera in loco il campo checksum e scrive il valore completo; restituisce `false` senza modificare il pacchetto se l'header è troncato, i campi di lunghezza sono autocontraddittori o il protocollo non è supportato.
- Se il risultato del calcolo è 0 si scrive `0xffff`, per evitare che il peer interpreti il campo zero come "checksum non abilitato".

### Aggregazione in ricezione

`GroTable::coalesce` all'interno di un batch fonde linearmente i segmenti dello stesso flusso in base alla tupla estesa (incluso `NetId`), preservando l'ordine originale dei pacchetti sopravvissuti e restituisce il numero di segmenti fusi.

Vengono fusi solo i segmenti TCP ACK con dati; handshakes, segmenti di teardown e segmenti con altri flag non partecipano. UDP non viene fuso di default; l'attivazione avviene tramite `coalesce_with(batch, true)`, destinato ai percorsi di invio con offload della segmentazione UDP già negoziato.

L'aggregazione rispetta il limite di lunghezza del payload a 16 bit di IPv6 e il limite del blocco di pool: al superamento, l'aggregazione corrente termina e i segmenti successivi diventano una nuova testa di aggregazione. Ogni aggregazione modificata ricalcola il checksum di trasporto una sola volta a fine batch; i pacchetti non modificati conservano il checksum originale.

`UDP_GSO_SEG_MAX` è il numero massimo di segmenti che il kernel accetta in un singolo superpacchetto UDP GSO (nei kernel precedenti era 64); l'aggregazione lato invio non deve superarlo.

### Segmentazione in invio

`gso_split` scinde un superpacchetto TCP/UDP secondo `PktMeta::gso_size` e li aggiunge al batch di uscita; l'ultimo segmento prende i byte rimanenti; ogni segmento eredita `net_id` e `flow_hash` dal pacchetto sorgente e azzera il descrittore GSO. `gso_split_with` consente di specificare le riserve di testa e coda per segmento, permettendo alla coda di onorare le proprie promesse geometriche.

`GSO_SEG_MAX` limita il numero di segmenti generati in un'unica espansione, evitando che un `gso_size` estremamente piccolo gonfi un pacchetto a decine di migliaia di allocazioni. Un superpacchetto a payload zero genera comunque un pacchetto normale. I segmenti TCP incrementano il numero di sequenza e conservano `FIN`/`PSH` solo nell'ultimo segmento; il primo segmento conserva `CWR`.

In caso di errore nella segmentazione, i segmenti già aggiunti al batch di uscita permangono; il chiamante deve effettuare il rollback o scartare il batch: non è possibile immettere in produzione un prodotto incompleto.

`wire_ready` riscrive l'intero batch nella forma inviabile senza dispositivo di offload: i superpacchetti vengono sostituiti dai segmenti nell'ordine originale e i checksum in attesa vengono completati in loco. I pacchetti non riscrivibili vengono rimossi dal batch anziché far fallire l'intera operazione, perché ogni pacchetto rimanente deve poter partire così com'è. In assenza di pacchetti con offload nel batch viene eseguita solo una verifica del descrittore senza toccare i dati.

### Strumenti di test

La feature `test-util` fornisce i costruttori di pacchetti `udp6`, `udp6_flow`, `tcp6` con checksum corretti, nonché `echo_swap` che scambia indirizzi e porte e ricalcola il checksum, a disposizione di test, esempi e suite di benchmark.

## Utilizzo

Il flusso seguente è in linea con `examples/pkt_pool.rs`: si alloca un pacchetto dal pool, si scrive il payload IPv6/UDP, si analizza l'header e si completa il checksum.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("non è un pacchetto IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Il campo checksum è originariamente zero; fill_l4_csum lo completa in loco.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("calcolo checksum fallito".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interfaccia

### `PktPool::alloc_one`

Seleziona la fascia di dimensione minima disponibile secondo `headroom + tailroom + cap` e alloca un pacchetto vuoto. Restituisce `NoSpace` se tutti e tre sono zero, se c'è overflow nell'addizione o se nessuna fascia può contenerli. La fascia può essere maggiore della richiesta; l'eventuale eccedente viene assorbito nella riserva di coda.

### `PktBuf::rx_buf_mut`

Restituisce una finestra scrivibile da `head - prefix` alla fine del blocco; i byte rimangono nello stato "potenzialmente non inizializzati". Il backend posiziona direttamente il puntatore di lettura del kernel in questa finestra senza un azzeramento preliminare.

### `PktBuf::commit_rx`

Dopo il ritorno della chiamata di ricezione, impegna gli `total` byte effettivamente scritti come payload e fa avanzare l'inizio di `prefix`. Questo è un metodo `unsafe`: quando restituisce `true`, il kernel deve aver già inizializzato i primi `total` byte della finestra.

### `PktBuf::put_payload`

Aggiunge un blocco di byte alla fine del payload, scrivendo direttamente nell'area di destinazione senza azzeramento preliminare. Se lo spazio è insufficiente restituisce `false` e il pacchetto non viene modificato.

### `PktBatch`

`new` prealloca un batch di slot, `with_capacity` permette di personalizzare la capacità; `drain` e `drain_prefix` conservano il vettore sottostante e svuotano gli elementi; `retain` mantiene in loco i pacchetti che soddisfano il criterio. Il batch implementa anche `TunBatch`, quindi `alloc_one` può allocare direttamente dal pool di appartenenza.

### `Ipv6View::parse`

Analizza l'header IPv6 a lunghezza fissa e valida la lunghezza del payload dichiarata. La vista restituita prende in prestito il prefisso del pacchetto; le successive letture/scritture dovrebbero terminare il prestito il prima possibile.

### `Ipv6View::should_keep`

Determina se il pacchetto deve essere conservato in base all'indirizzo di destinazione. È equivalente al `should_keep(pkt, cfg)` autonomo, quest'ultimo non essendo che la combinazione di parsing e decisione.

### `Ipv6View::flow_hash`

Restituisce l'hash di flusso, usato per la selezione della coda e il mantenimento dell'affinità di flusso. Gli header estesi non provocano errori; la parte relativa alle porte viene semplicemente trattata come non leggibile.

### `FlowKey`

Identità di flusso condivisa tra GRO e mux. `FlowKey::new(src, dst)` costruisce una chiave contenente solo la coppia di indirizzi a partire da due indirizzi `u128`; `addr_hash` restituisce l'hash della coppia di indirizzi, usato dalla cache di flussi del mux per il partizionamento. I campi sono parte dell'implementazione interna e non fanno parte dell'interfaccia pubblica.

### `fill_l4_csum`

Completa il checksum per pacchetti TCP/UDP con header IPv6 a lunghezza fissa. Accetta solo header di trasporto completamente decodificabili da questo crate; protocolli diversi o pacchetti malformati restituiscono `false`.

### `GroTable::coalesce`

Effettua l'aggregazione in loco e restituisce il numero di fusioni. `coalesce_with(batch, udp)` controlla se fondere i pacchetti UDP; i percorsi di invio senza offload della segmentazione UDP negoziato dovrebbero passare `false`.

### `gso_split` / `gso_split_with`

Scinde i superpacchetti secondo il descrittore e li aggiunge al batch di uscita. Per impostazione predefinita usa riserve di 128/32 byte; se la coda si impegna a una geometria diversa, usare `gso_split_with`.

### `GSO_SEG_MAX`

Limite di segmenti per singola espansione di `gso_split`, fisso a 2048.

### `wire_ready`

Riscrive tutti i pacchetti nel batch con GSO o checksum da completare in pacchetti normali pronti all'immissione. In assenza di pacchetti con offload, l'overhead è solo una verifica del descrittore per pacchetto.

### Funzioni ausiliarie per il checksum

- `inet_csum(data, initial)`: accumula un blocco di byte nella somma iniziale a 64 bit del chiamante secondo RFC 1071.
- `csum_fold(acc)`: riduce l'accumulatore a 64 bit nella somma in complemento a uno su 16 bit.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: somma parziale dell'header pseudofisso IPv6.
- `compute_partial_csum(...)`: restituisce il seme del checksum che un dispositivo di offload può proseguire direttamente.

### Costanti di protocollo

`IPV6_HDR_LEN` vale 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` valgono rispettivamente 6, 17, 58, a disposizione per la costruzione e il parsing dei pacchetti.

### Funzioni ausiliarie per geometria e filtraggio

- `block_byte(headroom, tailroom, mtu)`: restituisce il numero di byte del blocco di pool in cui rientra la geometria; `None` se non rientra.
- `block_cap(headroom, tailroom, mtu)`: restituisce la capacità del payload del blocco di pool dopo sottrazione delle riserve di testa e coda; `None` se non rientra.
- `cfg_fits_block(headroom, tailroom, mtu)`: verifica se la geometria di ricezione rientra nel blocco di pool massimo, tenendo conto dell'header IPv6 a lunghezza fissa.
- `max_block_byte()`: limite massimo del blocco di pool.
- `should_keep(pkt, cfg)`: analizza e determina se un pacchetto deve essere conservato; `FilterCfg::strict()` scarta gli indirizzi di destinazione link-local e multicast.

### Costruttori di pacchetti per i test

La feature `test-util` esporta `udp6`, `udp6_flow`, `tcp6` e `echo_swap`. Generano pacchetti con checksum corretti, riutilizzabili da test, esempi e suite di benchmark, e non fanno parte della build di rilascio.

## Dipendenze

- [itun_trait](https://crates.io/crates/itun_trait): contratto per pacchetti e batch, `PktMeta` e `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): pool di blocchi allineati alla pagina con fasce di dimensioni.
- [ihash](https://crates.io/crates/ihash): hash di flusso.

## Dettagli dei benchmark delle prestazioni

${ ./bench/detail.md }
