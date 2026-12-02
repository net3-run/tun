# itun_linux

Backend TUN natyror Linux me shpejtësim multi-sfilë dhe offload.

Përmes `IFF_MULTI_QUEUE` lidh deskriptorë të pavarur sfilësh për secilën bërthamë, përmes `IFF_VNET_HDR` lexon dhe shkruan në vendin e rezervuar të kokës së paketit kryesat virtio offload, dhe përmes `AF_NETLINK` natyror menaxhon adresat dhe rotat IPv6.

E përshtatshme për ndërtim në Linux të sfilëve të ekskluzive për secilën bërthamë, duke kërkuar offload GSO/GRO dhe kosto të ulët thirrjesh sistemin për rrjetet mbulesë ose programe transferimi.

## Vlerësimi i performancës

${ ./bench.md }

## Aftësitë kryesore

### Cilet dhe sfilët

`LinuxTun::open` krijon një interfet TUN, kthen një krah për kontroll dhe sfilët e hapura sipas sasisë të konfiguruar. Sfilja e parë është përgjegjëse për krijimin e interfesit dhe bërthama i bashkon emrin, sfilët e tjerë shtohen në të njëjtin interfet; numri i sfilëve ka kufi 256.

Kur `vnet_hdr` është aktivizuar, secila sfilë lexon dhe shkruan 10 bajta `virtio_net_hdr` në zonën e rezervuar të kokës së paketit; rezervoja e kokës duhet të jetë të paktën 10 bajta.

Në hapjen e cilet, negocihen aftësitë e offload:

- Kërkon `TUN_F_CSUM`, `TUN_F_TSO6` dhe `TUN_F_USO6`.
- Kur bërthama e vjetër refuzon `TUN_F_USO6`, kthehet në offload vetëm TCP, cilet mbetet e hapur normalisht; `LinuxTunCtl::udp_gso` raporton nëse offload i ndarjes UDP është i disponueshëm.
- Kur `vnet_hdr` është çaktivizuar, maska e offload në nivel cilet zero-ohet, për të parandaluar që interfetet persistente të përdorin konfigurimin e procesit të mëparshëm.

Në hapje përdoret `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` për ta ulur kufin e agregimit të cilet te "blok rezervuari − rezervoja e kokës − rezervoja e fundit", për të parandaluar mungesën e mjetit pas leximit agregues afër 64 KiB. Kur bërthama e vjetër nuk pranon këtë veti, ajo çahet, humbet vetëm një agregim afër kufirit, pa ndikuar në hapje.

### Pranimi i paketeve

Deskriptorët e sfilëve hapen me `O_NONBLOCK`. Çdo tentativë pranimi bën një lexim jo-blokues; sfilët bosh dorëzohen te `wait_raw_fd` i `hio`, dhe lexohen kur janë gati, pa rrotullim bosh.

Kur `vnet_hdr` është aktivizuar, përdoren dy faza `readv`: e para lexon drejtpërdrejt në zonën e rezervuar të kokës së paketit, e dyta bashkengat një buffer 64 KiB të ripërdorshëm. Paketat GSO mbi iovec-in e parë kopjohen vetëm një herë në një blok rezervuari që i përmban, pastaj dërgohen normalisht.

Pas marrjes së paketeve:

- Shifrohet koka virtio, hiqet korniza 10 bajta; kornizat që nuk mund të analizohen hiqen direkt.
- Paketat me deskriptor GSO ndahen sipas gjeometrisë së sfilës në segmente normale; nëse ndarja dështon, kthehen segmentet e shtuara.
- Paketat me `needs_csum` plotësohen në vend checksum dhe pastrohet shënimi.
- Filtrim sipas adresës së destinacionit për link-local/multicast, pastaj llogaritet hash i rrjedhës.

Sfilët që sapo morën pakete bëjnë disa përsëritje të menjëhershme shtesë, pastaj mbesin në pritje, për të reduktuar rrugën e një vetë të orkestrimit për secilën grup; sfilët e pastra mbesin në pritje pas leximit të parë bosh.

Në mungesë të runtime-it `hio`, sfilët kthejnë `NotSupported`, pa panic.

### Dërgimi i paketeve

Kur `vnet_hdr` nuk është aktivizuar, fillimisht përdoret `wire_ready` për t'i rishkruar paketat GSO dhe ato me checksum të papërfunduar në pakete normale gati për transmetim.

Kur `vnet_hdr` është aktivizuar:

- Fillimisht hiqen deskriptorët e keq që bërthama do t'i refuzojë, për të evituar që një paketë të dështojë të gjitha shkrimet.
- Kur në grup ka të paktën dy pakete, bëhet bashkim i rrjedhëve të njëjta, segmentet e vogla bashkohen në superpaketë, dhe bërthama i ndan një herë.
- Bashkimi UDP aktivizohet vetëm pas negociatimit të suksesshëm të `TUN_F_USO6`.
- Çdo paketë përdor kokën e qëndrueshme 10 bajta scratch për `writev`, pa ndryshuar paketën origjinale.

Në takimin me `EAGAIN` gjatë dërgimit, mbeset në pritje derisa shkrimi të jetë gati. Një shkrim i shkurtër do të thotë se disa bajta u transmetuan tashmë; paketa hiqet së bashku me gabimin, pa riprovim.

### Plani i kontrollit

`LinuxTunCtl` shton dhe fshin adresat dhe rotat statike IPv6 përmes `AF_NETLINK` natyror, pa thirrur `ip` ose `ifconfig`.

- Kur futet adresa, aktivizohet `IFA_F_NODAD`, duke anulluar vonesën e detektimit të adresave duplikat.
- Snapshotet e adresave dhe rotave rifreskohen në hapje, ndezje/fshirje të interfesit dhe konflikt prefiksi; shtimet e rregullta rrëfihen sipas konfirmimit të bërthamës, pas fshirjes së adresës ritheksohet snapshoti i rotave, sepse bërthama njëherësh zbarkon burimin e preferuar të rotave të ngjeshura.
- Një adresë mban vetëm një prefiks; një prefiks tjetër për të njëjtën adresë fshihet fillimisht pastaj shtohet, fshirja pastron burimin e preferuar të rotave të ngjeshura.
- Metrika `0` normalizohet te prioriteti i paracaktuar i bërthamës `1024`.
- Fshihen vetëm rotat e regjistruara në snapshot; rotat me të njëjtin destinacion të krijuara nga sistemi ose procese të tjera nuk fshihen gabimisht.
- Kur offload-i çaktivizohet, maska e cilet zero-ohet.

## Përdorimi

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adresat dhe rotat hyjnë në fuqi vetëm kur interfeti është në gjendjen up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Bërthama nuk ka negociuar offload-in e ndarjes UDP, ana e dërgimit nuk do t'i bashkojë datagramat UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Çdo sfilë duhet të lidhet në bërthamën e vet; këtu demonstrohet vetëm thirrja e pranimit të një sfile të vetme.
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

Plani i kontrollit shton/fshin adresat dhe rotat:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Burimi i preferuar duhet të jetë një adresë e shpallur më parë në këtë interfet.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Lejet

Hapja e `/dev/net/tun`, `TUNSETIFF`, ndryshimi i MTU dhe shenave të interfesit, shtimi/fshirja e adresave dhe rotave përmes netlink — gjithë kërkojnë `CAP_NET_ADMIN`, zakonisht ekzekutohet si root.

Kur lejet nuk mjaftojnë, gabimi i sistemit operativ hartohet si `TunError::PermissionDenied`. Crate nuk rrit vetë lejet; kur kërkohet ngritje lejesh ose shërbim, mund të përdoret veçoria `hot` e `itun` së bashku me [elev](https://crates.io/crates/elev).

## Interfetet

### `LinuxTun::open`

Krijon cilet dhe kthen `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Kthen gabim kur konfigurimi është i paligjshëm, numri i sfilëve te 256, rezervoja e kokës nuk e përmend kokën virtio, gjeometria te blloku i rezervuar ose thirrja e sistemit operativ dështon.

### `LinuxTunQueue`

Implementon `TunQueue<Batch = PktBatch>`, ofron `queue_idx`, `recv_batch`, `send_batch`. Sfilët duhet të lidhen secila në bërthamën e vet të pavarur.

### `LinuxTunCtl::set_up`

Përdor `SIOCGIFFLAGS` / `SIOCSIFFLAGS` për të ndërruar vetëm `IFF_UP`, duke ruajtur shenat e tjera, dhe rifreskon snapshotet e adresave dhe rotave.

### `LinuxTunCtl::udp_gso`

Raporton nëse cilet pranon `TUN_F_USO6`. Vetëm kur është e vërtetë, ana e dërgimit bashkon ndarjet UDP.

### Implementimi i `TunCtl` për `LinuxTunCtl`

Ofron `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU nuk mund të jetë më i lartë se vlera e hapjes; fshirja e adresave dhe rotave përputhet sipas identitetit të cilet, mos-ezistenca konsiderohet sukses.

## Varësitë

- [itun_trait](https://crates.io/crates/itun_trait): Sfilët, plani i kontrollit dhe llojet e adresave.
- [itun_pkt](https://crates.io/crates/itun_pkt): Rezervuari, analiza IPv6, checksum dhe GRO/GSO.
- [hio](https://atomgit.com/net3/hio): Pritja e gatishmërisë së deskriptorit të skedarit e ofruar nga veçoria `watch`.
- [libc](https://crates.io/crates/libc): Thirrjet sistemet TUN ioctl dhe netlink.

## Detajet e vlerësimit të performancës

${ ./bench/detail.md }
