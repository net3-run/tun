# itun_trait

Livello di contratto del piano dati e del piano di controllo per una NIC virtuale puramente IPv6.

I backend di piattaforma, il motore di elaborazione dei pacchetti e le reti virtuali di livello superiore dipendono solo dai tipi e dai trait definiti qui, quindi ogni livello va implementato una sola volta e non deve sapere se sotto c'è Linux TUN, `utun` di macOS, Wintun o un dispositivo simulato in memoria.

Questo crate non possiede dispositivi, buffer o runtime, né stabilisce come una rete virtuale debba indirizzare i peer.

Tutti i metodi asincroni restituiscono `impl Future` grezzi, con liste di cattura `use<..>` esplicite, senza `dyn`, future boxed o vincoli `Send`: il runtime assegna core dedicati per thread, quindi una future può detenere per l'intera durata prestiti `!Send`.

## Capacità principali

### Pacchetti e batch a copia zero

`TunPkt` riserva uno spazio scrivibile prima e dopo il payload: l'intestazione di incapsulamento, il nonce AEAD e il tag di autenticazione vengono letti e scritti sul posto, senza spostare i byte del payload.

`TunBatch` trasporta i pacchetti nell'ordine di arrivo e riutilizza il vettore sottostante; il percorso di invio chiama direttamente `alloc_one` per allocare dal pool a cui appartiene il batch, senza accedere al pool stesso.

### Coda asincrona

`TunQueue` offre ricezione e invio in batch. La ricezione accoda al batch passato dal chiamante e restituisce il numero di elementi aggiunti in questa chiamata; `Ok(0)` indica che al momento non ci sono pacchetti; annullare la future di ricezione deve lasciare il batch invariato, perché il runtime la mette in competizione con il segnale di arresto.

L'invio restituisce il numero di voci iniziali effettivamente consumate dal dispositivo; le voci rimanenti restano per il turno successivo. Il backend può fondere pacchetti dello stesso flusso, quindi tale numero può essere inferiore a quello dei pacchetti passati. Un invio fallito può aver già consumato in parte il batch: il chiamante può solo scartare l'intero batch, non ritentare, per evitare duplicati in trasmissione.

### Piano di controllo

`TunCtl` è un handle sincrono sul core del dispositivo, `CtlSink` è un'interfaccia di invio asincrona che può essere detenuta su qualsiasi core, e `CtlCmd` è l'insieme di comandi condiviso dai due: aggiunta/rimozione di indirizzi, aggiunta/rimozione di route, sincronizzazione dell'intera tabella e regolazione dell'MTU.

- Per un indirizzo viene mantenuta una sola forma di prefisso; l'eliminazione agisce per identità dell'indirizzo e un elemento già assente è considerato un successo.
- Per un prefisso di destinazione gestito viene mantenuta una sola route; l'eliminazione agisce per identità e un elemento già assente è anch'esso considerato un successo.
- Le righe create dal sistema non vengono rimosse dalle eliminazioni derivate dallo snapshot; anche le normali aggiunte ed eliminazioni non riscrivono le righe di sistema.
- `sync_addr_li` e `sync_route_li` eseguono la riconciliazione dell'intera macchina: confrontano per indirizzo o prefisso di destinazione e inviano solo le differenze. Se lo stesso indirizzo compare più volte, vince l'ultima forma scritta; cambiare prefisso equivale a un'eliminazione più un'aggiunta.
- Entrambi i lati del confronto delle route passano per `norm_route`. L'implementazione predefinita maschera il prefisso di destinazione all'indirizzo di rete e riduce una sorgente preferita non specificata a `None`; Linux in più riduce il metric `0` alla priorità predefinita del kernel `1024`, quindi su Linux `metric: 0` indica la priorità predefinita, non un carattere jolly. L'implementazione deve essere idempotente e far sì che `add_route`, `del_route` e `route_li` usino la stessa forma.

### Snapshot del piano di controllo

`CtlCache` conserva gli indirizzi e le route installati su un dispositivo, così `TunCtl::addr_li` e `TunCtl::route_li` non devono leggere il kernel ogni volta.

Mantiene solo lo snapshot e le regole di identità; le chiamate di sistema, l'idempotenza degli errno e le forme normalizzate delle varie piattaforme restano nel backend:

- Per un indirizzo viene mantenuta una sola forma di prefisso; l'eliminazione agisce per identità dell'indirizzo e cancella tutte le forme di prefisso di quell'indirizzo.
- Per impostazione predefinita, per un prefisso di destinazione viene mantenuta una sola route; su Linux le route gestite si distinguono per prefisso di destinazione più metric, mentre macOS, Windows e i dispositivi simulati deduplicano per prefisso di destinazione.
- Quando si sovrascrive con l'intera tabella del kernel si rimuovono solo i duplicati esatti, quindi restano visibili le route del kernel con più metric per la stessa destinazione finché il backend non elimina le vecchie righe.
- Dopo l'eliminazione di un indirizzo, le route ancorate ad esso vedono svuotata solo la sorgente preferita, mentre la riga stessa resta.

### Ciclo di vita della rete virtuale

`Vnet` definisce quattro fasi: montaggio, ricezione, polling dell'invio e smontaggio. Gli handle di controllo vengono passati a ogni chiamata anziché essere conservati nella rete, quindi la rete non può detenere handle che sopravvivano al dispositivo.

La prenotazione di testa, la prenotazione di coda e l'MTU dichiarati da `VnetSpec` possono solo essere minori o uguali ai valori configurati in `TunCfg`. La geometria del buffer di ricezione è decisa dal dispositivo; `run_pinned` rifiuta dichiarazioni più ampie prima di aprire il dispositivo, mentre `serve_local` non ha un `TunCfg` con cui confrontarsi e la responsabilità è del chiamante.

### Descrizione dei pacchetti e tipi di indirizzo

`PktMeta` ha dimensione fissa non superiore a 16 byte e trasporta hash di flusso, `NetId`, dimensione del segmento GSO, posizione e stato del checksum. I pacchetti GSO hanno tre stati: senza offload e con checksum completo, senza offload ma con checksum da completare, con offload di segmentazione; con l'offload, lo slot del checksum è derivato dal tipo di offload e `needs_csum` non è più autorevole.

`Ipv6Cidr` conserva i bit host al momento della costruzione, perché la dichiarazione dell'indirizzo deve arrivare al kernel così com'è; solo `network` e `Ipv6Route::masked` considerano la rete mascherata come identità. `is_claimable` controlla solo l'indirizzo e rifiuta indirizzi link-local, multicast, loopback e non specificati; la lunghezza del prefisso è giudicata dal chiamante e il backend restituisce uniformemente `NotSupported` per queste dichiarazioni.

Il `pref_src` di `Ipv6Route` ha effetto su Linux e macOS; le righe di inoltro di Windows non hanno questo campo e partecipano solo alle differenze di cache; il `metric` ha effetto su Linux e Windows; i messaggi di routing di macOS non hanno questo campo e anch'esso partecipa solo alle differenze di cache.

I valori predefiniti di `TunCfg` permettono già di aprire direttamente una NIC IPv6 a coda singola: MTU 1500, prenotazione di testa di 128 byte, prenotazione di coda di 32 byte, filtro del rumore link-local e multicast, e `vnet_hdr` abilitato. Il nome è limitato a lettere, cifre, `_`, `-`, `.` entro 15 byte e non può terminare con un punto o uno spazio.

## Implementazione minima

Implementare una rete che si limiti a svuotare il batch di ricezione e dichiari un indirizzo al momento del montaggio:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Scrive l'indirizzo IPv6 virtuale al momento del montaggio; un errore termina questa esecuzione.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Il batch viene riutilizzato; se la rete vuole conservare i pacchetti deve copiarli fuori.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Restituisce 0 quando non ci sono pacchetti da inviare; il percorso di invio attende il prossimo evento del dispositivo prima di eseguire il polling.
    Ok(0)
  }
}
```

## Interfaccia

### `Vnet`

Unico punto d'ingresso del ciclo di vita della rete. `on_attach` e `on_detach` riescono per impostazione predefinita; `on_tun_rx` e `poll_tun_tx` devono essere implementati. Il runtime esegue il polling concorrente della ricezione e di `poll_tun_tx`; se la ricezione termina prima, la future di invio viene scartata, quindi la rete può inserire pacchetti nel batch in anticipo, ma ogni pacchetto già inserito deve poter essere inviato singolarmente.

### `VnetSpec`

Dichiara la prenotazione di testa, la prenotazione di coda e la lunghezza massima dei pacchetti richieste dalla rete. I valori predefiniti coincidono con quelli di `TunCfg`.

### `TunQueue`

Coda del dispositivo. `recv_batch` può essere annullato solo durante l'attesa di pacchetti; `send_batch` non garantisce la sicurezza all'annullamento e viene scartato solo durante lo smontaggio del dispositivo.

### `TunCtl`

Handle di controllo sincrono. `apply_cmd` distribuisce `CtlCmd` ai metodi concreti; `sync_addr_li` e `sync_route_li` forniscono la riconciliazione delle differenze minime; `norm_route` definisce la forma con cui il dispositivo conserva le route.

### `CtlSink`

Interfaccia asincrona di invio dei comandi di controllo. `submit` invia un comando e si completa dopo che il dispositivo lo ha applicato; gli altri metodi sono scorciatoie verso le operazioni omonime di `TunCtl`. La sincronizzazione dell'intera tabella è anch'essa una riconciliazione dell'intero dispositivo; quando più reti condividono un dispositivo, gli elementi vanno aggiunti e rimossi uno per uno.

### `CtlCache`

Snapshot di indirizzi e route condiviso dai backend. `addr_li` / `route_li` restituiscono liste di sola lettura ordinate e deduplicate; `replace_addr_li` / `replace_route_li` sovrascrivono con l'intera tabella del kernel; `record_addr` / `forget_addr` mantengono una forma di prefisso per identità dell'indirizzo, `addr` prende la prima forma di quell'indirizzo e `contains_addr` verifica se esiste la forma esatta; `record_route` / `forget_route` mantengono una route per prefisso di destinazione, `record_route_at` / `forget_route_at` servono a Linux per la manutenzione per prefisso di destinazione più metric; `route_other_metric` cerca vecchie righe con la stessa destinazione e un altro metric; `clear_pref_src` svuota la sorgente preferita delle route ancorate dopo l'eliminazione di un indirizzo. Le chiamate di sistema e la gestione degli errno non rientrano in questo tipo.

### `CtlCmd`

Enumerazione dei comandi di controllo: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Interfaccia di modifica sul posto di testa e coda di un singolo pacchetto. Ogni operazione o riesce o lascia il pacchetto invariato: se la prenotazione è insufficiente restituisce `false` o `None` e non tronca il payload.

### `TunBatch`

Contenitore ordinato di batch: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` serve a rimuovere i pacchetti iniziali già ricevuti dal dispositivo.

### `TunCfg`

Configurazione del dispositivo. `validate` controlla prima dell'apertura l'MTU minimo, il numero di code non nullo e la validità del nome dell'interfaccia; la piattaforma può comunque rifiutare valori accettati da questo tipo, e sarà il backend concreto a segnalarlo.

### `Ipv6Cidr`

Indirizzo più lunghezza del prefisso. Supporta `FromStr`: un indirizzo senza prefisso viene interpretato come `/128`, `addr/prefix` viene interpretato con il prefisso corrispondente; un prefisso maggiore di 128 restituisce `InvalidCidr`. `is_claimable` stabilisce se l'indirizzo è dichiarabile.

### `Ipv6Route`

Prefisso di destinazione, sorgente preferita e metric. `masked` maschera la destinazione all'indirizzo di rete e riduce una sorgente preferita non specificata a `None`.

### `NetId`

Identificatore di rete virtuale, che entra in `PktMeta` insieme al pacchetto, per consentire al dispatcher di distinguere le reti senza analizzare ripetutamente il payload.

### `TunError`

Errore unificato del contratto. Il backend mappa i fallimenti del sistema operativo sulle varianti semantiche `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` e simili; gli errori non classificabili restano come `Io`.
