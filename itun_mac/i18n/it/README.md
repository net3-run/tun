# itun_mac

Backend di controllo BSD nativo con I/O vettoriale batch su `utun` per macOS.

Tramite una singola chiamata di sistema `recvmsg_x` / `sendmsg_x` di XNU si trasferiscono fino a 64 pacchetti, usando due segmenti `iovec` per separare l'header di 4 byte della famiglia di protocollo dal payload IPv6; il percorso di ricezione non sposta né azzera il payload.

Il piano di controllo usa direttamente `ioctl` BSD e i messaggi di routing `PF_ROUTE`, senza avviare processi `ifconfig` o `route`.

## Benchmark delle prestazioni

${ ./bench.md }

## Funzionalità principali

### Trasmissione batch

Un socket di controllo `utun` equivale a una coda, indipendentemente dal numero di code configurate; per lo sfruttamento multi-core è lo strato superiore a effettuare il fan-out per hash di flusso sulla singola coda.

`MacTunQueue` all'apertura cerca i simboli privati `recvmsg_x` e `sendmsg_x`:

- Se i simboli sono disponibili, una singola chiamata sposta fino a 64 pacchetti.
- Se la sandbox nasconde i simboli, si esegue un fallback automatico a `recvmsg` / `sendmsg` per singolo pacchetto.

I slot di ricezione preallocano pacchetti dalla pool; il secondo iovec punta direttamente al payload del pacchetto, il primo a un'area scratch di 4 byte per la famiglia di protocollo. Dopo la scrittura del kernel viene sottoposta solo la lunghezza effettiva, senza copia né azzeramento.

All'invio di ogni slot viene ripristinato il marcatore di famiglia IPv6, poi si invia con due segmenti iovec; un giro di ricezione sovrascrive questi slot scratch, quindi ogni invio riscrive.

Una coda vuota va in sospeso tramite l'attesa di readiness kqueue di `hio`; una coda che ha appena ricevuto pacchetti effettua alcune retry immediate prima di sospendersi. In assenza di `hio` al runtime restituisce `NotSupported`.

La lunghezza massima del frame che uno slot di ricezione può contenere è determinata dal block della pool meno le riserve di header e trailer, quindi `mtu_bound` può essere inferiore alla dimensione del block; i frame oltre il limite non vengono ricevuti.

### Piano di controllo

`MacTunCtl` gestisce attivazione/disattivazione dell'interfaccia, MTU, indirizzi IPv6 e route:

- Le flag di interfaccia e il MTU passano attraverso `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Gli indirizzi passano attraverso `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, con `IN6_IFF_NODAD` all'aggiunta.
- Le route passano attraverso `RTM_ADD` / `RTM_DELETE` sul socket `PF_ROUTE`.

Il cambio di prefisso dell'indirizzo rimuove prima la vecchia forma e poi aggiunge, perché Darwin accetta un alias secondario ma mantiene la vecchia maschera. La rimozione dell'indirizzo non riscrive le righe di routing del kernel, ma nella snapshot elimina solo la sorgente preferita che lo vincola: il kernel mantiene la riga e lascia al sistema la scelta di un altro indirizzo sorgente; riscrivere potrebbe persino cancellare la route.

Al cambio di prefisso dell'indirizzo, la route che lo vincola viene prima catturata, poi reinstallata dopo il ripristino dell'indirizzo:

- Fallimento della rimozione: la snapshot viene convertita nella forma senza sorgente.
- Rimozione riuscita ma reinstallazione con sorgente fallita: si tenta di reinstallare una route senza sorgente per evitare un blackhole sulla destinazione; solo se anche questo fallback fallisce la voce viene rimossa dalla snapshot.

La snapshot di routing conserva una sola voce per ciascun prefisso di destinazione, poiché il socket di routing effettua il matching per destinazione più maschera. Un `EEXIST` all'aggiunta indica che una route esistente possiede già quel prefisso, ma non è garantito che sia stata installata da questo handle, quindi non viene registrata nella snapshot; la rimozione invia solo le destinazioni registrate nella snapshot, per evitare di cancellare le route del sistema host.

## Utilizzo

Il kernel assegna il nome dell'unità a `utun`, quindi si apre prima la coda per ottenere il nome, poi si passa al piano di controllo il nome, il MTU e il limite massimo gestibile dalla coda:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Il piano di controllo applica prima il MTU e porta su l'interfaccia.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Ricezione e invio sono coerenti con gli altri backend:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Permessi

La creazione del socket di controllo `utun`, la modifica delle flag di interfaccia e del MTU, e l'aggiunta/rimozione di indirizzi e route richiedono tutti privilegi root.

In caso di privilegi insufficienti, l'errore viene mappato su `TunError::PermissionDenied`. Il crate non effettua il privilege escalation in autonomia; per eseguire come servizio di sistema o con privilegi elevati si può usare la feature `hot` di `itun` in combinazione con [elev](https://crates.io/crates/elev).

## Interfaccia

### `MacTunQueue::open`

Apre una coda `utun` secondo `TunCfg`. Un nome vuoto o `utun` lascia al kernel l'assegnazione dell'unità; `utun<N>` richiede un'unità specifica. Restituisce errore in caso di configurazione non valida, geometria di ricezione non contenibile in un block della pool, o fallimento della configurazione del socket; il fallimento del tuning del buffer non impedisce l'apertura.

### `MacTunQueue::name`

Restituisce il nome dell'interfaccia assegnato dal kernel.

### `MacTunQueue::mtu_bound`

Restituisce il massimo MTU ricevibile dato l'attuale block della pool e le riserve. Il piano di controllo lo usa per rifiutare MTU che verrebbero troncati in ricezione.

### `MacTunCtl::open`

Apre il piano di controllo, applica il MTU e porta su l'interfaccia. `max_mtu` normalmente si passa come `queue.mtu_bound()`; un MTU inferiore al minimo IPv6 restituisce `InvalidMtu`, superiore al limite restituisce `NoSpace`.

### Implementazione di `TunCtl` per `MacTunCtl`

Fornisce `name`, `if_idx`, `mtu`, `set_mtu`, aggiunta/rimozione e lettura di indirizzi e route. La rimozione di indirizzi e route è idempotente; le route sono matching per destinazione.

## Dipendenze

- [itun_trait](https://crates.io/crates/itun_trait): tipi per code, piano di controllo e indirizzi.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, parsing IPv6, checksum e frammentazione.
- [hio](https://atomgit.com/net3/hio): attesa di readiness kqueue fornita dalla feature `watch`.
- [libc](https://crates.io/crates/libc): socket di controllo Darwin, ioctl e messaggi di routing.

## Dettagli del benchmark delle prestazioni

${ ./bench/detail.md }
