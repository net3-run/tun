# itun_linux

Backend TUN cu cozi multiple și accelerare prin ofload native Linux.

Prin `IFF_MULTI_QUEUE` se leagă descriptori de cozi independenți pentru fiecare nucleu, prin `IFF_VNET_HDR` se citește/scrie pe loc în zona de rezervă a antetului pachetului capul virtio de ofload, iar prin `AF_NETLINK` nativ se gestionează adresele și rutele IPv6.

Potrivit pentru construirea pe Linux a cozilor exclusive pe nucleu, pentru aplicații de rețele overlay sau forwarding care necesită ofload GSO/GRO și un cost scăzut de apeluri de sistem.

## Evaluarea performanței

${ ./bench.md }

## Capabilități de bază

### Dispozitive și cozi

`LinuxTun::open` creează o interfață TUN și returnează un gestionar de control împreună cu coziile deschise conform numărului din configurație. Prima coadă creează interfața, iar nucleul îi alocă numele; celelalte cozi se atașează la aceeași interfață; limita maximă de cozi este 256.

La activarea `vnet_hdr`, fiecare coadă citește/scrie în zona de rezervă a antetului pachetului un `virtio_net_hdr` de 10 octeți; rezerva din antet trebuie să fie de minim 10 octeți.

La deschiderea dispozitivului se negociează capabilitățile de ofload:

- Se solicită `TUN_F_CSUM`, `TUN_F_TSO6` și `TUN_F_USO6`.
- Dacă un nucleu mai vechi respinge `TUN_F_USO6`, se trece la ofload doar TCP, iar dispozitivul se deschide în continuare normal; `LinuxTunCtl::udp_gso` raportează dacă ofload-ul de fragmentare UDP este disponibil.
- La dezactivarea `vnet_hdr`, masca de ofload la nivel de dispozitiv se pune la zero, pentru a evita ca interfața persistentă să păstreze configurația procesului anterior.

La deschidere, cu `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` se reduce limita de agregare a dispozitivului la „bloc din piscină − rezervă antet − rezervă coadă", pentru a evita ca după o citire agregată de aproape 64 KiB să nu existe suport de transport. Dacă un nucleu mai vechi nu acceptă această proprietate, se omite – se pierde doar o singură agregare foarte aproape de limita maximă, fără a afecta deschiderea.

### Recepția pachetelor

Descriptorii de cozi se deschid cu `O_NONBLOCK`. La fiecare încercare de recepție se face o citire non-blocantă; o coadă vidă își încredințează descriptorul funcției `wait_raw_fd` din `hio` și citește când devine gata, fără a face poll în gol.

La activarea `vnet_hdr` se folosește `readv` în două segmente: primul citește direct în zona de rezervă a antetului pachetului, al doilea atașează un buffer de overflow reutilizabil de 64 KiB. Super-pachetele GSO care depășesc primul iovec se copiază o singură dată într-un bloc de piscină care le poate conține, apoi se transmit normal.

După primirea pachetului:

- Se decodifică antetul virtio și se elimină cadrul de 10 octeți; cadrele care nu pot fi analizate se aruncă direct.
- Pachetele cu descriptor GSO se descompun în segmente obișnuite conform geometriei cozii; dacă descompunerea eșuează, segmentele deja adăugate se anulează.
- Pachetele cu `needs_csum` își completează checksum-ul pe loc și se șterge marcajul.
- Se filtrează pe adresa de destinație (local de legătură/multicast), apoi se calculează hash-ul fluxului.

Cozile care abia au primit pachete fac încă câteva reîncercări imediate înainte de a se suspenda, pentru a reduce o singură rundă de programare la fiecare lot; cozile inerte se suspendă după prima citire vidă.

Fără runtime `hio`, coziile returnează `NotSupported`, fără panic.

### Trimiterea pachetelor

Când `vnet_hdr` nu este activat, se folosește mai întâi `wire_ready` pentru a rescrie pachetele GSO și cele care necesită completarea checksum-ului în pachete obișnuite gata de transmitere pe cablu.

La activarea `vnet_hdr`:

- Se elimină mai întâi descriptorii invalizi pe care nucleul ar respinge-i, pentru a preveni ca un singur pachet să ducă la eșecul întregii scrieri.
- Când lotul conține cel puțin două pachete, se face unirea pe același flux: segmentele mici se combină într-un super-pachet, iar nucleul le fragmentează o singură dată.
- Unirea UDP se activează doar după negociația cu succes a `TUN_F_USO6`.
- Fiecare pachet folosește un antet scratch permanent de 10 octeți pentru `writev`, fără a modifica pachetul original.

La întâlnirea `EAGAIN` la trimitere, se suspendă așteptând gata pentru scriere. O scriere scurtă indică faptul că o parte din octeți au fost deja pe cablu; pachetul se aruncă împreună cu eroarea, fără reîncercare.

### Planul de control

`LinuxTunCtl` adaugă/șterge adrese IPv6 și rute statice prin `AF_NETLINK` nativ, fără a invoca `ip` sau `ifconfig`.

- La injectarea unei adrese se activează `IFA_F_NODAD`, ocolind întârzierea detecției adresei duplicate.
- Instantanele de adrese și rute se actualizează la deschidere, la pornire/oprire interfață și la conflicte de prefix; adăugările obișnuite se înregistrează conform confirmării nucleului; după ștergerea unei adrese se recitește instantana de rute, deoarece nucleul dezleagă simultan sursa preferată a rutei fixate.
- O adresă păstrează un singur prefix; un alt prefix pentru aceeași adresă se șterge mai întâi, apoi se adaugă; ștergerea înlătură sursa preferată a rutei fixate.
- Metricul `0` se normalizează la prioritatea implicită a nucleului `1024`.
- Se șterg doar rutele înregistrate în instantanee; rutele cu aceeași destinație create de sistem sau de alte procese nu sunt șterse accidental.
- La dezactivarea ofload-ului, masca dispozitivului se pune la zero.

## Utilizare

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adresele și rutele devin active doar când interfața este în stare up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Nucleul nu a negociazat ofload fragmentare UDP, partea de trimitere nu va uni datagramele UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Fiecare coadă ar trebui legată de nucleul propriu; aici se demonstrează doar apelul de recepție pentru o singură coadă.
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

Planul de control – adăugarea/ștergerea adreselor și a rutelor:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Sursa preferată trebuie să fie o adresă deja declarată pe interfața curentă.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Permisii

Deschiderea `/dev/net/tun`, `TUNSETIFF`, modificarea MTU și a fanilor interfeței, adăugarea/ștergerea adreselor și rutelor prin netlink necesită `CAP_NET_ADMIN`; de obicei se rulează ca root.

La lipsa permisiunilor, eroarea de sistem operațional se mapază pe `TunError::PermissionDenied`. Crate-ul nu se auto-escaladează; pentru escaladare sau servizare, se poate combina cu trăsătura `hot` a `itun` folosind [elev](https://crates.io/crates/elev).

## Interfețe

### `LinuxTun::open`

Creează dispozitivul și returnează `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Se returnează eroare la configurație invalidă, număr de cozi peste 256, rezerva antetului insuficientă pentru antetul virtio, geometrie care depășește blocul de piscină sau eșec al apelului de sistem.

### `LinuxTunQueue`

Implementează `TunQueue<Batch = PktBatch>`, oferind `queue_idx`, `recv_batch`, `send_batch`. Cozile ar trebui legate fiecare de un nucleu independent.

### `LinuxTunCtl::set_up`

Cu `SIOCGIFFLAGS` / `SIOCSIFFLAGS` se comută doar `IFF_UP`, se păstrează ceilalți fani și se actualizează instantaneele de adrese și rute.

### `LinuxTunCtl::udp_gso`

Raportează dacă dispozitivul acceptă `TUN_F_USO6`. Doar dacă este adevărat, partea de trimitere unifică fragmentele UDP.

### Implementarea `TunCtl` pentru `LinuxTunCtl`

Oferă `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU nu poate fi mai mare decât valoarea la deschidere; ștergerea adreselor și a rutelor se face prin identitatea dispozitivului, iar dacă nu mai există se consideră reușită.

## Dependențe

- [itun_trait](https://crates.io/crates/itun_trait): cozi, plan de control și tipuri de adrese.
- [itun_pkt](https://crates.io/crates/itun_pkt): piscină, analiză IPv6, checksum și GRO/GSO.
- [hio](https://atomgit.com/net3/hio): așteptarea gata a descriptorilor de fișier prin trăsătura `watch`.
- [libc](https://crates.io/crates/libc): ioctl TUN și apeluri de sistem netlink.

## Detalii evaluare performanță

${ ./bench/detail.md }
