# itun_linux

Backend TUN nativo di Linux con multi-coda e accelerazione di offload.

Tramite `IFF_MULTI_QUEUE` associa a ogni core un descrittore di coda indipendente; tramite `IFF_VNET_HDR` legge e scrive in loco l'header virtio di offload nell'area riservata dell'header del pacchetto; e tramite `AF_NETLINK` nativo gestisce indirizzi e rotte IPv6.

Adatto per costruire su Linux overlay network o programmi di inoltro con una coda dedicata per core, che richiedono offload GSO/GRO e basso overhead delle chiamate di sistema.

## Valutazione delle prestazioni

${ ./bench.md }

## Capacità principali

### Dispositivo e code

`LinuxTun::open` crea un'interfaccia TUN e restituisce un handle di controllo e le code aperte nel numero configurato. La prima coda crea l'interfaccia e ne fa assegnare il nome dal kernel; le altre code si agganciano alla stessa interfaccia; il numero massimo di code è 256.

Quando `vnet_hdr` è abilitato, ogni coda legge e scrive una `virtio_net_hdr` di 10 byte nell'area riservata dell'header del pacchetto; lo spazio riservato per l'header deve essere almeno 10 byte.

All'apertura del dispositivo vengono negoziate le capacità di offload:

- Vengono richiesti `TUN_F_CSUM`, `TUN_F_TSO6` e `TUN_F_USO6`.
- Se un kernel meno recente rifiuta `TUN_F_USO6`, si ripiega sul solo offload TCP e il dispositivo può comunque essere aperto correttamente; `LinuxTunCtl::udp_gso` riporta se l'offload di segmentazione UDP è disponibile.
- Quando `vnet_hdr` viene disabilitato, la maschera di offload a livello di dispositivo viene azzerata, per evitare che un'interfaccia persistente erediti la configurazione di un processo precedente.

All'apertura, `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` riducono il limite di aggregazione del dispositivo a “blocco del pool − headroom − tailroom”, per evitare che un'aggregazione prossima a 64 KiB non trovi un buffer dopo la lettura. Se un kernel meno recente non accetta questo attributo, lo si salta: si perde solo un'aggregazione molto vicina al limite, senza compromettere l'apertura.

### Ricezione dei pacchetti

I descrittori di coda vengono aperti con `O_NONBLOCK`. A ogni ricezione si tenta una lettura non bloccante; se la coda è vuota, il descrittore viene passato a `wait_raw_fd` di `hio` e si rilegge dopo che è pronto, senza polling a vuoto.

Quando `vnet_hdr` è abilitato si usa `readv` a due segmenti: il primo legge direttamente nell'area riservata dell'header del pacchetto, il secondo prosegue in un buffer di overflow riutilizzabile da 64 KiB. I superpacchetti GSO oltre il primo iovec vengono copiati una sola volta in un blocco del pool abbastanza capiente da contenerli, poi inviati normalmente.

Dopo aver ricevuto un pacchetto:

- Decodifica l'header virtio e rimuove il frame di 10 byte; i frame non analizzabili vengono scartati direttamente.
- I pacchetti con descrittore GSO vengono suddivisi in segmenti normali secondo la geometria della coda; se la suddivisione fallisce, i segmenti già aggiunti vengono rimossi.
- I pacchetti con `needs_csum` completano il checksum sul posto e cancellano il flag.
- Applicano il filtro link-local/multicast in base all'indirizzo di destinazione, poi calcolano l'hash del flusso.

Le code che hanno appena ricevuto pacchetti eseguono alcuni tentativi immediati aggiuntivi, poi si sospendono in attesa, per ridurre il round-trip di scheduling per batch; le code inattive si sospendono dopo la prima lettura vuota.

Senza il runtime `hio`, le code restituiscono `NotSupported` e non vanno in panic.

### Invio dei pacchetti

Quando `vnet_hdr` non è abilitato, i pacchetti GSO e quelli con checksum da completare vengono prima riscritti tramite `wire_ready` in normali pacchetti pronti per la trasmissione.

Quando `vnet_hdr` è abilitato:

- Prima vengono eliminati i descrittori non validi che il kernel rifiuterebbe, per evitare che un solo pacchetto faccia fallire l'intero round di scrittura.
- Quando un batch contiene almeno due pacchetti, si uniscono i pacchetti dello stesso flusso: i segmenti piccoli vengono combinati in un superpacchetto e il kernel li segmenta in una sola volta.
- L'unione UDP viene abilitata solo dopo che `TUN_F_USO6` è stato negoziato con successo.
- Per ogni pacchetto si usa un header scratch persistente di 10 byte per `writev`, senza modificare il pacchetto originale.

Se l'invio incontra `EAGAIN`, ci si sospende in attesa che la scrittura sia pronta. Una scrittura parziale indica che alcuni byte sono già passati sul filo: il pacchetto viene scartato insieme all'errore e non viene ritentato.

### Piano di controllo

`LinuxTunCtl` aggiunge e rimuove indirizzi IPv6 e rotte statiche tramite `AF_NETLINK` nativo, senza invocare `ip` o `ifconfig`.

- Quando viene iniettato un indirizzo, viene abilitato `IFA_F_NODAD`, saltando il ritardo del rilevamento degli indirizzi duplicati.
- Gli snapshot di indirizzi e rotte vengono aggiornati all'apertura, all'attivazione/disattivazione dell'interfaccia e in caso di conflitto di prefisso; le aggiunte normali vengono contabilizzate in base alla conferma del kernel e, dopo la rimozione di un indirizzo, si rilegge lo snapshot delle rotte, poiché il kernel sblocca contemporaneamente la sorgente preferita delle rotte pinned.
- Per un indirizzo viene mantenuto un solo prefisso; un altro prefisso sullo stesso indirizzo viene prima rimosso e poi aggiunto, e la rimozione cancella la sorgente preferita delle rotte pinned.
- La metrica `0` viene normalizzata alla priorità predefinita del kernel `1024`.
- Vengono rimosse solo le rotte registrate nello snapshot; le rotte con la stessa destinazione create dal sistema o da altri processi non vengono cancellate per errore.
- Quando l'offload viene disattivato, la maschera del dispositivo viene azzerata.

## Uso

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Gli indirizzi e le rotte hanno effetto solo dopo che l'interfaccia è nello stato up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Il kernel non ha negoziato l'offload di segmentazione UDP, il lato di invio non unirà i datagrammi UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Ogni coda dovrebbe essere associata al proprio core; qui viene mostrata solo la chiamata di ricezione di una singola coda.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

Il piano di controllo aggiunge e rimuove indirizzi e rotte:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // La sorgente preferita deve essere un indirizzo già dichiarato su questa interfaccia.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Permessi

Aprire `/dev/net/tun`, eseguire `TUNSETIFF`, modificare l'MTU e i flag dell'interfaccia, aggiungere e rimuovere indirizzi e rotte tramite netlink richiedono `CAP_NET_ADMIN`; di norma si esegue come root.

Quando i permessi sono insufficienti, l'errore del sistema operativo viene mappato su `TunError::PermissionDenied`. Il crate non eleva i privilegi da solo; se serve l'elevazione o l'esecuzione come servizio, è possibile usare [elev](https://crates.io/crates/elev) insieme alla feature `hot` di `itun`.

## Interfaccia

### `LinuxTun::open`

Crea il dispositivo e restituisce `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Restituisce un errore se la configurazione non è valida, se il numero di code supera 256, se lo spazio riservato per l'header non può contenere l'header virtio, se la geometria supera il blocco del pool o se una chiamata al sistema operativo fallisce.

### `LinuxTunQueue`

Implementa `TunQueue<Batch = PktBatch>`, fornendo `queue_idx`, `recv_batch`, `send_batch`. Ogni coda dovrebbe essere associata a un core dedicato.

### `LinuxTunCtl::set_up`

Usa `SIOCGIFFLAGS` / `SIOCSIFFLAGS` per attivare/disattivare solo `IFF_UP`, preservare gli altri flag e aggiornare gli snapshot di indirizzi e rotte.

### `LinuxTunCtl::udp_gso`

Riporta se il dispositivo accetta `TUN_F_USO6`. Solo se è vero, il lato di invio unisce i segmenti UDP.

### Implementazione di `TunCtl` per `LinuxTunCtl`

Fornisce `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. L'MTU non può essere superiore al valore di apertura; la rimozione di indirizzi e rotte avviene in base all'identità del dispositivo, e ciò che non esiste più viene considerato un successo.

## Dipendenze

- [itun_trait](https://crates.io/crates/itun_trait): code, piano di controllo e tipi di indirizzo.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, parsing IPv6, checksum e GRO/GSO.
- [hio](https://atomgit.com/net3/hio): attesa di prontezza dei descrittori di file fornita dalla feature `watch`.
- [libc](https://crates.io/crates/libc): ioctl TUN e chiamate di sistema netlink.

## Dettagli della valutazione delle prestazioni

${ ./bench/detail.md }
