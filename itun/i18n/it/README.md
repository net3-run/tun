# itun

Una libreria di facciata per schede di rete virtuali IPv6 cross-platform, basata su [hio](https://atomgit.com/net3/hio).

Maschera le differenze delle interfacce di kernel tra Linux, macOS e Windows per il codice business, fornendo cicli di I/O vincolati alla core, pool di pacchetti a singola core, controllo di indirizzi e routing a runtime, e la capacità di una singola scheda virtuale di ospitare più reti virtuali.

Le implementazioni di protocolli di rete, tunnel e trasporto dipendono solo da questo crate, senza dover selezionare direttamente un backend di piattaforma.

## Benchmark delle prestazioni

${ ./bench.md }

## Struttura dei moduli

- [itun_trait](https://crates.io/crates/itun_trait): controllo dispositivo IPv6, modifiche dinamiche di indirizzi/routing, contratti asincroni `TunQueue` e `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` a singola core senza azzeramento (default: 128 byte di reserved header e 32 byte di reserved tail), parsing e filtraggio IPv6, checksum RFC 1071 e motori GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): code indipendenti per core tramite `IFF_MULTI_QUEUE`, offload TCP/UDP GSO/GRO tramite `IFF_VNET_HDR`, controllo `AF_NETLINK` e `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` con `recvmsg_x` / `sendmsg_x` per I/O vettorizzato in batch e `ioctl` / `PF_ROUTE` BSD.
- [itun_win](https://crates.io/crates/itun_win): anello di memoria condivisa Wintun con integrazione IOCP per l'attesa dei pacchetti, IP Helper con `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): scheda di rete simulata bidirezionale deterministica senza privilegi.
- [itun_mux](https://crates.io/crates/itun_mux): tabella di verifica sovrapposizione prefissi, incrementi minimi di controllo e smistatore a cache di flussi su singola core (abilitato di default con la feature `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): elevazione dei privilegi e servizi di sistema cross-platform, supervisione dell'hot upgrade di librerie dinamiche ed eseguibili e recupero asincrono delle vecchie versioni (abilitato con la feature `hot`).

I backend di piattaforma sono selezionati tramite alias a tempo di compilazione `PlatCtl`, `PlatQueue`, `open_plat`; né le code dei pacchetti né le code di controllo utilizzano dispatch `dyn`.

## Relazione con hio

Runtime, canali e gestione dei segnali sono stati unificati in [hio](https://atomgit.com/net3/hio); l'allocazione dei blocchi di pacchetti è unificata in [hio_buf](https://crates.io/crates/hio_buf).

Questo crate abilita le feature `chan` e `signal` di hio:

- `CtlHandle` utilizza il canale MPMC lock-free di `hio::chan` e una cella di risposta one-shot per instradare i comandi di controllo da qualsiasi core al core del dispositivo.
- `stop::ctrl_c` utilizza l'osservazione one-shot di arresto di `hio::signal`, condividendo la stessa latch con il backend dei segnali di processo.

I backend di piattaforma abilitano ciascuno la feature `watch`, usando `hio::watch::wait_raw_fd` per attendere la readiness di descriptor TUN, socket di controllo o eventi Wintun, senza busy-polling.

Il codice business dipende solo da `itun`, senza dover selezionare o configurare direttamente i driver di piattaforma di hio.

## Modalità di esecuzione

`run_pinned` accetta `&TunCfg` e una closure che crea una rete virtuale per indice; `serve_local` accetta code già aperte, piano di controllo, pool di pacchetti e una rete virtuale.

### `serve_local`

Il thread corrente possiede in esclusiva una coda; ricezione e trasmissione si alternano nello stesso turno, adatto a forwarding su singola core, test o scenari in cui il chiamante gestisce i thread in autonomia.

Il canale di controllo è pilotato in modo concorrente sullo stesso core, quindi i comandi di controllo locali o inter-core svegliano il core di controllo senza polling periodico.

### `run_pinned`

Esecuzione pin per core secondo `queue_cnt`. La rete virtuale di ciascun core è creata dalla closure per indice; la closure viene chiamata due volte: prima dell'apertura del dispositivo legge solo `Vnet::spec` per rifiutare geometrie non compatibili, poi crea l'istanza operativa su quel core. Il costruttore non può acquisire risorse in esclusiva, poiché l'istanza di probing viene immediatamente scartata.

Corrispondenza tra numero di code e numero di core:

- Quando il numero di code restituite dal backend è pari al numero di core, ciascun core possiede in esclusiva una coda e guida direttamente il dispositivo.
- Quando il backend espone una sola coda (`utun`, Wintun), il core 0 detiene il dispositivo e distribuisce i pacchetti agli altri core in base all'hash del flusso.
- Un numero di code che non è né pari al numero di core né uguale a 1 (0, o maggiore di 1 ma diverso dal numero di core) è considerato non supportato dal backend e restituisce direttamente un errore, anziché forzare la suddivisione delle code residue su più core.

La chiave di routing del fan-out è un hash del 5-tupla unidirezionale; i due direzioni della stessa connessione cadono su core diversi, quindi lo stato per flusso va mantenuto separatamente per direzione.

Quando il canale del percorso di fan-out è pieno, si gestisce come drop a livello NIC, senza bloccare il core di controllo. Ogni batch di risposte in uplink occupa al massimo circa `64 - 64/(n_core+1)`, lasciando spazio all'uscita di questo stesso core.

Le uscite di collegamento diretto, owner del fan-out e core di lavoro sono pollate in modo concorrente con ricezione/downstream: anche quando `poll_tun_tx` resta `Pending` a lungo, si continua a ricevere pacchetti e a rispondere all'arresto; deve essere cancellabile. Dopo `Ok(0)`, il ri-polling avviene al prossimo evento di ricezione, risposta o downstream.

### Verifica geometrica

La geometria dei buffer di ricezione è determinata da `TunCfg`; `Vnet::spec` può richiedere solo valori inferiori. Se reserved header, reserved tail o MTU superano i valori configurati, `run_pinned` rifiuta la rete prima dell'apertura del dispositivo, senza mai consegnare blocchi più stretti del promesso.

`serve_local` non ha accesso a `TunCfg`; il confronto è responsabilità del chiamante.

### Arresto ed errori

La terminazione di qualsiasi core (errore o stop) propaga l'arresto agli altri core, con comportamento identico per collegamento diretto e fan-out.

A termine di tutti, restituisce l'errore del core fallito con l'indice più piccolo, non quello cronologicamente primo; `Closed` è solo un fallback: se esiste un errore reale, viene restituito quello.

`run_pinned` non accetta un parametro di arresto: la fonte stop non può mai completarsi, quindi la terminazione avviene solo per errore. Per uno stop pulito usare `run_pinned_with_stop`, al termine del quale ciascun core esegue `on_detach` normale e restituisce `Ok(())`.

## Arresto elegante

`run_pinned_with_stop` accetta un factory di arresto. Il factory viene chiamato una volta per core; appena **un qualsiasi** future si completa, il runner propaga l'evento di stop agli altri core; la permissiva storage di `Notify::notify_one` è sufficiente a coprire la finestra "non ancora pollato", mentre `notify_waiters` perde l'evento in assenza di waiter.

`itun::stop::ctrl_c` si completa al primo Ctrl+C; su Unix risponde anche a `SIGTERM`. Va armato al primo poll all'interno del runtime hio; i backend che non possono armare i segnali lasciano il future pendente in perpetuo, mantenendo il dispositivo operativo, anziché trasformare l'assenza di infrastrutture di segnali in uno stop silenzioso.

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // Il factory viene chiamato una volta per core; appena un future si completa, tutti i core vengono arrestati.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Il piano di controllo esiste solo sul core che detiene il handle di controllo. Quel core continua a elaborare comandi finché `on_detach` degli altri core non termina; l'attesa della chiusura del port ha un timeout di 5 secondi, consentendo a ciascun core di liberare indirizzi e routing nel detach. Tuttavia il ritorno della chiamata dipende dal completamento dei future di ciascun core; se la rete non torna mai, non viene cancellata forzatamente.

`serve_local` accetta allo stesso modo un future `stop`. Un esempio completo di arresto locale simulato è in `examples/ctrl_c.rs`.

Se è necessario fare polling in un loop di rendering senza attendere un future, usare la latch `CtrlC` di [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Arma Ctrl+C e SIGTERM Unix all'interno del runtime hio.
  if !sig.watch_shutdown() {
    // Il thread corrente non è all'interno del runtime hio; il segnale non è armato.
    return;
  }
  loop {
    // Renderizza un frame; un solo read atomico per frame, senza creare future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` e `hio_ctrl_c` condividono lo stesso backend di segnali. Finché non si chiamano `watch` / `watch_shutdown`, il possesso della latch non installa handler di processo né produce effetti collaterali globali.

## Controllo dinamico

Ogni entry point passa alla rete virtuale un `CtlHandle` clonabile. I task a valle possono aggiungere o rimuovere indirizzi IPv6 virtuali e route durante il funzionamento del dispositivo, oppure modificare il MTU.

Il handle invia un comando e attende l'applicazione da parte del core di controllo: l'intero flusso è lock-free, il comando viene mosso (non clonato) e la coda alloca solo in caso di espansione.

- I handle creati per un'esecuzione già terminata restituiscono immediatamente `Closed`.
- I handle creati quando nessun runner detiene il servizio di controllo attendono la prossima esecuzione, poiché è solo allora che il core di controllo esiste ed elabora comandi.
- Il servizio di controllo, al termine dell'esecuzione, chiude la generazione corrente e ne apre una nuova vuota: le sottoposizioni in ritardo in condizione di race ricevono `Closed` anziché restare senza risposta in perpetuo.

## Demo d'uso

### Rete virtuale personalizzata e controllo dinamico

Implementare `Vnet` per elaborare i pacchetti IPv6 dal kernel, e usare `CtlSink` per aggiungere/rimuovere indirizzi e route o regolare il MTU a runtime:

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // Scrive l'indirizzo IPv6 virtuale iniziale al momento del mount.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Aggiunge in-place il marker di encapsulation nel reserved tail, senza spostare i dati payload.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Al primo batch aggiunge in un'unica chiamata gli indirizzi, le route e regola il MTU; i batch successivi non ripetono le system call.
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

Un esempio completo eseguibile è in `examples/echo_mock.rs`.

### Esecuzione locale

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` si trova in `itun::mock` e non è riesportato alla radice del crate; `CtlServer`, `serve_local`, `run_pinned_with_stop` si importano direttamente dalla radice `itun`.

### Smistamento di più reti virtuali su singola NIC

Il modulo `mux` (abilitato di default) usa `ClaimTable` per verificare le sovrapposizioni di prefisso e emettere incrementi minimi di controllo, distribuendo i flussi alla rete virtuale corrispondente tramite `MuxRouter`:

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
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

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // Il terzo parametro è il MTU del dispositivo stesso: viene usato per ripristinare quando l'ultima rete che lo aveva dichiarato se ne va.
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

Un esempio completo è in `examples/mux_demo.rs`.

## Interfacce

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

Guida una coda e una rete virtuale sul core corrente. Verifica prima che `Vnet::spec` sia sostenibile dai blocchi del pool, poi monta la rete, alterna ricezione e trasmissione, ed esegue `on_detach` in caso di stop o errore. La priorità è segnalare il fallimento del loop; in alternativa si segnala il fallimento del detach.

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

Esecuzione pin per core secondo `queue_cnt`, una rete virtuale per core. `Placement` seleziona le CPU, con preferenza di default per i core performance fisici. In assenza di fonte di stop, il ritorno avviene solo per errore del dispositivo o terminazione del core di lavoro del fan-out.

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

Identico a `run_pinned`, ma ogni core riceve un future di stop; appena uno si completa viene propagato l'arresto e si termina con `Ok(())`. Numero di core, topologia e geometria vengono verificati prima dell'apertura del dispositivo.

### `CtlServer::new`

Incapsula un handle di controllo sincrono del dispositivo già aperto. Ciascun core di dispositivo deve avere un solo istanza di servizio.

### `CtlServer::handle`

Crea un `CtlHandle` che punta alla generazione di controllo corrente. Dopo la fine dell'esecuzione, il handle invia comandi e riceve `Closed`; i handle creati prima dell'inizio dell'esecuzione aspettano il prossimo run.

### `CtlServer::ctl`

Presta in borrow il handle di dispositivo sincrono detenuto dal servizio, utilizzabile per configurazione pre-run o lettura post-run.

### `CtlHandle`

Implementa `CtlSink` con `'static + Send + Sync + Clone`. `submit` sposta un `CtlCmd` nella coda lock-free e si completa dopo l'applicazione sul core di controllo; i metodi shortcut per indirizzi, route e MTU sono forniti da `CtlSink`.

### `stop::ctrl_c`

Aspetta il primo Ctrl+C; su Unix attende anche `SIGTERM`. Da usare come factory di `run_pinned_with_stop` o come future stop di `serve_local`. In assenza di un backend di segnali disponibile, resta pendente in perpetuo.

### `open_plat`

Apre il dispositivo per la piattaforma target e restituisce `(PlatCtl, Vec<PlatQueue>)`. Su Linux l'interfaccia viene alzata; su macOS si aprono prima le code e poi si costruisce il piano di controllo dal loro nome; su Windows si apre o si crea un adattatore e una sessione Wintun.

### `PlatCtl` / `PlatQueue`

Tipi di handle di controllo e code di piattaforma selezionati a tempo di compilazione: su Linux `LinuxTunCtl` / `LinuxTunQueue`, su macOS `MacTunCtl` / `MacTunQueue`, su Windows `WinTunCtl` / `WinTunQueue`. I primi implementano `TunCtl`, i secondi `TunQueue<Batch = PktBatch>`.

### `Error`

Errori dello strato di facciata: `Tun(TunError)` propaga fallimenti del contratto, `Io(std::io::Error)` propaga fallimenti OS del runtime o del dispositivo.

### `Result`

`Result<T>` è un alias di `std::result::Result<T, Error>`, utilizzato da `serve_local`, `run_pinned` e `run_pinned_with_stop`.

## Feature opzionali

- `mux` (default): riesporta `itun_mux` come `itun::mux`, per ospitare più reti virtuali su una singola NIC.
- `mock`: riesporta `itun_mock` come `itun::mock`, fornendo un dispositivo di test senza privilegi. `MockTunPair` si importa solo da qui.
- `hot`: riesporta `elev` invariato; riesporta `hotup` come `itun::hot` e `hotup::abi` come `itun::abi`, per elevazione dei privilegi, servizi di sistema, hot upgrade di librerie dinamiche ed eseguibili.
- `full`: abilita contemporaneamente `mux`, `hot` e `mock`.

## Dettagli benchmark delle prestazioni

${ ./bench/detail.md }
