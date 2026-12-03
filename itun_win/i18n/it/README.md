# itun_win

Backend di controllo IP Helper e anello di memoria condivisa di Wintun su Windows.

Carica dinamicamente `wintun.dll`, collega l'evento di lettura al meccanismo dei pacchetti in attesa IOCP di `hio` ed esegue una copia necessaria tra l'anello condiviso e i pacchetti del pool.

Il piano di controllo chiama IP Helper in base al LUID dell'interfaccia, configura l'MTU, disattiva il rilevamento degli indirizzi duplicati e gestisce indirizzi e route IPv6.

## Valutazione delle prestazioni

${ ./bench.md }

## Capacità principali

### Binding dinamico a Wintun

`Wintun` carica la libreria e risolve tutti i punti di ingresso al primo utilizzo; il percorso caldo chiama solo puntatori a funzione.

Ordine di caricamento predefinito:

1. Il percorso specificato dalla variabile d'ambiente `ITUN_WINTUN_DLL`.
2. Il `wintun.dll` nella stessa directory dell'eseguibile.
3. L'ordine di ricerca predefinito del sistema.

I primi due passaggi vengono eseguiti per primi per evitare che voci `PATH` malevole possano dirottare la DLL tramite un nome file senza percorso; quando è necessario evitare del tutto la ricerca predefinita, la distribuzione deve impostare la variabile d'ambiente o collocare la DLL accanto all'eseguibile.

Se esiste già un adattatore con lo stesso nome, lo apre direttamente; altrimenti lo crea. Il GUID dell'adattatore deriva dal nome, quindi l'identità resta stabile dopo un riavvio.

Wintun ha una sola coppia di anelli condivisi per adattatore; pertanto, indipendentemente da quanto sia configurato `queue_cnt`, viene aperta una sola coda, mentre il fan-out multicore è gestito dal livello superiore in base all'hash del flusso. È consentita una sola sessione per adattatore; se un adattatore con lo stesso nome è aperto da un altro processo, viene restituito `AlreadyExists`.

### Ricezione dei pacchetti

`WinTunQueue` preleva i pacchetti dall'anello di ricezione, li analizza e filtra per IPv6, li copia nei pacchetti del pool e libera immediatamente lo slot dell'anello.

Quando l'anello è vuoto, l'evento read-wait della sessione viene passato al bridging dei pacchetti in attesa IOCP di `hio`, senza occupare un thread di polling. Gli eventi sincroni non segnalano disconnessioni o errori, quindi l'attesa ha un limite di 1 secondo; alla ricezione successiva, un adattatore scomparso viene convertito in `ERROR_HANDLE_EOF`, evitando blocchi permanenti.

Una singola ricezione elabora al massimo 64 cicli, per evitare che una tempesta di filtraggio occupi un intero core; si attende solo se in questo ciclo non è ancora stato ricevuto alcun pacchetto, mentre se sono già stati ottenuti dei pacchetti si restituisce subito al chiamante.

### Invio dei pacchetti

Wintun non dispone di offload per segmentazione o checksum; prima dell'invio, `wire_ready` suddivide i superpacchetti GSO in segmenti normali e completa i checksum.

Successivamente, per ogni pacchetto prenota uno slot nell'anello di invio, copia il payload ed esegue il commit:

- Se l'anello è pieno, cede l'esecuzione alcune volte per dare al thread dell'adattatore il tempo di svuotarlo.
- Se è ancora pieno, conserva i pacchetti rimanenti per il ciclo successivo e restituisce il numero di pacchetti inviati.
- I pacchetti con payload vuoto sono considerati immediatamente consumati.

In caso di errore, i pacchetti iniziali già sottoposti a commit restano fuori dal batch; il chiamante scarta queste voci per evitare duplicati causati da retry.

### Piano di controllo

`WinTunCtl` indirizza tramite il LUID dell'interfaccia; rinominare l'adattatore non reindirizza i comandi a un'altra interfaccia.

All'apertura imposta la riga dell'interfaccia su:

- `DadTransmits = 0`, così i nuovi indirizzi non devono attendere il rilevamento degli indirizzi duplicati.
- Disattiva gli annunci dei router e la configurazione managed/stateful, per evitare che il sistema inietti indirizzi che il tunnel eliminerà subito dopo.
- `NlMtu` usa il valore configurato.

Gli snapshot di indirizzi e route vengono inizializzati dal kernel all'apertura, quindi riaprire il dispositivo resta idempotente:

- Quando si aggiunge un indirizzo che esiste già ma con prefisso diverso, legge la riga esistente e la aggiorna al nuovo prefisso.
- La rimozione di un indirizzo inesistente è considerata riuscita.
- Le route sono indirizzate per interfaccia, prefisso di destinazione e next hop; vengono installate e rimosse solo le righe on-link con `MIB_IPPROTO_NETMGMT`.
- Per la rimozione delle route viene inviato solo il prefisso di destinazione registrato nello snapshot, per evitare di cancellare per errore righe create da altri processi dopo `open`.
- Le righe create automaticamente dal sistema per gli indirizzi dell'interfaccia non vengono modificate né eliminate.
- Le righe di forwarding di Windows non hanno un campo sorgente preferita; `pref_src` partecipa solo al confronto della cache; sulle righe in conflitto, la metric viene riscritta con il valore richiesto.

## Utilizzo

Apre secondo l'ordine di ricerca predefinito:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Specifica il percorso della DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Restituisce LibLoad se il percorso non esiste o la libreria non può essere caricata.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

La ricezione e l'invio dei pacchetti seguono lo stesso comportamento degli altri backend:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Permessi e distribuzione

La creazione o l'apertura di un adattatore Wintun, la configurazione dell'interfaccia e degli indirizzi/route IP Helper richiedono privilegi di amministratore.

`wintun.dll` deve essere distribuito con il programma; un caricamento fallito restituisce `Error::LibLoad`, mentre un punto di ingresso mancante restituisce `Error::Symbol`. In caso di privilegi insufficienti, lo stato Win32 viene mappato su `TunError::PermissionDenied`.

Il crate non eleva i propri privilegi né disinstalla il pacchetto driver: il driver Wintun è una risorsa condivisa a livello macchina, gestita da chi effettua la distribuzione.

## Interfaccia

### `itun_win::open`

Carica Wintun secondo l'ordine di ricerca predefinito, apre o crea l'adattatore, avvia la sessione e restituisce `(WinTunCtl, Vec<WinTunQueue>)`. Restituisce un errore se la configurazione non è valida, se la geometria non entra nei blocchi del pool, se il caricamento della libreria fallisce o se una chiamata Win32 fallisce.

### `itun_win::open_with_dll`

Come `open`, ma carica la DLL da un percorso esplicito; se il percorso non è disponibile, restituisce `LibLoad`.

### `DLL_ENV`

Nome della variabile d'ambiente che sovrascrive il percorso della DLL; il valore è `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementa `TunQueue<Batch = PktBatch>`; `queue_idx` è sempre 0. La ricezione copia nei pacchetti del pool; l'invio, dopo la segmentazione, scrive nell'anello condiviso.

### `WinTunCtl`

Implementa `TunCtl` e fornisce `name`, `if_idx`, `mtu`, `set_mtu`, aggiunta/rimozione e rilettura di indirizzi e route. L'MTU non può superare il valore impostato all'apertura; la rimozione di un indirizzo o di una route già inesistente è considerata riuscita.

## Dipendenze

- [itun_trait](https://crates.io/crates/itun_trait): tipi per coda, piano di controllo e indirizzi.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, parsing IPv6 e segmentazione con `wire_ready`.
- [hio](https://atomgit.com/net3/hio): bridging dei pacchetti in attesa IOCP fornito dalla feature `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): caricamento di Wintun e chiamate a IP Helper.

## Dettagli della valutazione delle prestazioni

${ ./bench/detail.md }
