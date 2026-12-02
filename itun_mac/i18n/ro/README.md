# itun_mac

I/O vectorial în lot și backend de control BSD nativ pentru `utun` macOS.

Prin `recvmsg_x` / `sendmsg_x` din XNU, se transportă până la 64 de pachete într-un singur apel de sistem, utilizând două segmente `iovec` pentru separarea antetului de 4 octeți al familiei de protocoale de încărcătura IPv6; calea de primire nu mută și nu pune la zero încărcătura.

Planul de control folosește direct `ioctl` BSD și mesaje de rutare `PF_ROUTE`, fără a lansa procesele `ifconfig` sau `route`.

## Evaluare de performanță

${ ./bench.md }

## Capacități esențiale

### Transmitere/primire în lot

Un singur socket de control `utun` echivalează cu o singură coadă, indiferent de numărul de cozi configurate; pentru multinuclar, stratul superior face fan-out pe coada unică pe baza unui hash de flux.

`MacTunQueue` detectează la deschidere simbolurile private `recvmsg_x` și `sendmsg_x`:

- Când simbolurile sunt disponibile, un singur apel transportă până la 64 de pachete.
- Când sandbox-ul ascunde simbolurile, se face o revenire automată la un `recvmsg` / `sendmsg` per pachet.

Sloturile de primire pre-alocă pachete din pool; al doilea segment iovec indică direct încărcătura pachetului, iar primul indică zona scratch de 4 octeți pentru familia de protocoale. După scrierea din kernel, se transmite doar lungimea reală, fără copiere și fără punere la zero.

La trimitere, fiecare slot își restaurează marca de familie IPv6, apoi transmite prin două segmente iovec; un ciclu de primire suprascrie aceste sloturi scratch, deci fiecare trimitere rescrie valorile.

Coada vidă se suspendă printr-o așteptare de gata-ță kqueue prin `hio`; coada care tocmai a primit pachete face câteva reîncercări imediate înainte de suspendare. Fără runtime-ul `hio`, se returnează `NotSupported`.

Lungimea cadrului pe care o poate găzdui un slot de primire este determinată de blocul din pool minus rezervările de antet și coadă, astfel încât `mtu_bound` poate fi mai mic decât dimensiunea blocului; cadrele care depășesc limita nu sunt primite.

### Plan de control

`MacTunCtl` gestionează pornirea/oprirea interfeței, MTU, adresele IPv6 și rutele:

- Flag-urile interfeței și MTU se transmit prin `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adresele se transmit prin `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, la adăugare cu `IN6_IFF_NODAD`.
- Rutele se transmit prin `RTM_ADD` / `RTM_DELETE` pe socket-ul `PF_ROUTE`.

Schimbarea prefixului adresei implică mai întâi ștergerea vechii forme, apoi adăugarea noii, deoarece Darwin acceptă alias-ul secundar, dar păstrează masca veche. Ștergerea adresei nu rescrie linia de rutare din kernel, ci doar curăță sursa preferată care o ancorează din snapshot: kernelul păstrează linia și lasă sistemul să aleagă altă adresă sursă; rescrierea ar putea, de fapt, să elimine ruta.

La schimbarea prefixului adresei, ruta care o ancorează este capturat mai întâi, iar după reinstalarea adresei, se reinstalează:

- Eșec la ștergere: snapshotul este trecut la forma fără sursă.
- Ștergere reușită, dar reinstalarea cu sursă eșuează: se încearcă reinstalarea unei rute fără sursă, pentru a evita un punct orb la destinație; doar dacă și această revenire eșuează, intrarea este eliminată din snapshot.

Snapshotul de rute păstrează o singură intrare per prefix de destinație, deoarece socket-ul de rutare face potrivire pe destinație plus mască. Adăugarea care întâlnește `EEXIST` indică faptul că o rută existentă deține prefixul, dar nu garantează că a fost instalată de acest handle, deci nu se înregistrează în snapshot; ștergerea trimite doar destinațiile înregistrate în snapshot, pentru a evita ștergerea accidentală a rutelor proprii ale gazdei.

## Utilizare

Numele unității `utun` este atribuit de kernel, deci mai întâi se deschide coada pentru a obține numele, apoi numele, MTU și limita superioară pe care coada o poate suporta sunt pasate planului de control:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Planul de control aplică mai întâi MTU și pornește interfața.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Transmiterea/primirea pachetelor este similară cu celelalte backend-uri:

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

## Permise

Crearea socket-ului de control `utun`, modificarea flag-urilor și MTU al interfeței, adăugarea/ștergerea adreselor și a rutelor necesită permise root.

La lipsa de permise, eroarea este mapată la `TunError::PermissionDenied`. Crate-ul nu se auto-elevează; dacă este necesar rularea ca serviciu de sistem sau elevarea, poate fi utilizat împreună cu caracteristica `hot` a `itun`, folosind [elev](https://crates.io/crates/elev).

## Interfață

### `MacTunQueue::open`

Deschide o coadă `utun` în funcție de `TunCfg`. Numele gol sau `utun` lasă kernelul să aloce unitatea, `utun<N>` solicită unitatea specifică. Se returnează eroare la configurare invalidă, la geometria de primire care nu se încape într-un bloc din pool sau la eșecul setării socket-ului; eșecul optimizării bufferelor nu afectează deschiderea.

### `MacTunQueue::name`

Returnează numele interfeței alocat de kernel.

### `MacTunQueue::mtu_bound`

Returnează MTU-ul maxim care poate fi primit având în vedere blocul curent din pool și rezervările. Planul de control îl folosește pentru a respinge un MTU care ar fi trunchiat la primire.

### `MacTunCtl::open`

Deschide planul de control, aplică MTU și pornește interfața. `max_mtu` de obicei primește `queue.mtu_bound()`; MTU sub minimul IPv6 returnează `InvalidMtu`, peste limita superioară returnează `NoSpace`.

### Implementarea `TunCtl` pentru `MacTunCtl`

Oferă `name`, `if_idx`, `mtu`, `set_mtu`, adăugare/ștergere de adrese și rute și citire înapoi. Ștergerea adreselor și a rutelor este idempotentă; rutele se potrasc pe destinație.

## Dependențe

- [itun_trait](https://crates.io/crates/itun_trait): cozi, plan de control și tipuri de adresă.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, parsare IPv6, sume de control și fragmentare.
- [hio](https://atomgit.com/net3/hio): așteptare de gata-ță kqueue oferită de caracteristica `watch`.
- [libc](https://crates.io/crates/libc): socket de control Darwin, ioctl și mesaje de rutare.

## Detalii evaluare de performanță

${ ./bench/detail.md }
