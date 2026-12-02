# itun_mac

macOS `utun` marrje-dërgim vektorial në grup dhe prind natyror BSD për kontroll.

Përmes thirrjes së vetme sisteme `recvmsg_x` / `sendmsg_x` të XNU-së transferohen deri në 64 paketa, dhe dy segmente `iovec` ndajnë kryesinë e familjes së protokollit prej 4 bajtesh nga barri IPv6; shtegu i marrjes as nuk e zhvendos dhe as nuk e zero-kthen barri.

Faqja e kontrollit përdor direkt `ioctl` BSD dhe mesazhe rrugëzimi `PF_ROUTE`, pa filluar proceset `ifconfig` ose `route`.

## Vlerësimi i performancës

${ ./bench.md }

## Aftësitë bazore

### Marrje-dërgim në grup

Një soketë kontrolli `utun` është një radhë, pavarësisht nga numri i radhave të konfiguruara; kur kërkohen bërës multi-kern, shtresa e sipërme bën shpërndarje sipas hash-ut të rrjedhjes mbi radhën e vetme.

`MacTunQueue` te hapja zbulon simbolet e privatë `recvmsg_x` dhe `sendmsg_x`:

- Kur simbolet janë të disponueshme, një thirrje lëviz deri në 64 paketa.
- Kur kulla sandbox-i i fsheh simbolet, kthehet automatikisht te një `recvmsg` / `sendmsg` për paketë.

Pozicionet e marrjes pre-alojojnë paketa nga pishina, iovec i dytë tregon direkt te barri i paketës, i pari te zona e përkohshme e familjes së protokollit prej 4 bajtesh. Pas shkrimit bërësi dorëzon vetëm gjatësinë reale, nuk kopjon, nuk e zero-kthen.

Dërgimi rikthen shenuesin e familjes IPv6 për çdo pozicion, pastaj dërgon me dy segmente iovec; një raund marrjeje i mbulon këto zona të përkohshme, prandaj çdo dërgim i rishkruan.

Radha e bosh suspendohet me kqueue të `hio`-së për pritje gati; radha që sapo ka marrë paketa fillon me disa përpjekje menjëherë përpara se të suspendohet. Pa `hio` kthen `NotSupported`.

Gjatësia e kornizave që pozicionet e marrjes mund t'i mbajnë përcaktohet nga blloku i pishinës minus rezervat e kokës dhe fundit, prandaj `mtu_bound` mund të jetë më e vogël se madhësia e bllokut; kornizat më të gjata se kufiri nuk priten.

### Faqja e kontrollit

`MacTunCtl` menaxhon ndezjen/fikjen e interfaqes, MTU, adresat IPv6 dhe rrugëzimin:

- Shenuesit e interfaqes dhe MTU kalojnë përmes `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adresat kalojnë përmes `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, me `IN6_IFF_NODAD` te shtimi.
- Rrugëzimi kalon përmes `RTM_ADD` / `RTM_DELETE` mbi soketin `PF_ROUTE`.

Ndryshimi i prefiksit të adresës fshin fillimisht formën e vjetër pastaj shton, sepse Darwin pranon alias të dytë por mban maskën e vjetër. Fshirja e adresës nuk e rishkron vlerimin e rrugëzimit të bërësit, thjesht pastron burimin e preferuar që e fikson atë në snipim: bërësi e mban vlerimin dhe e lë sistemin të zgjedhë burim tjetër, rishkrimi mund ta heq rrugën.

Kur ndryshohet prefiksi i adresës, rruga që e fikon atë kapet fillimisht dhe rinstalohe pasi adresa rikthehet:

- Dështim fshirjeje: snipimi ndryshohet te forma pa burim.
- Fshirje e suksesshme por rishkrim me burim i dështuar: përpiqet të rishkruajë një rrugë pa burim për të shmangur zi te destinacioni; vetëm nëse edhe ky kthim dështon, atëherë hiqet nga snipimi.

Snipimi i rrugëzimit mban vetëm një për çdo prefiks destinacioni, sepse soketi i rrugëzimit përputhet sipas destinacionit plus maskës. Shtimi që takon `EEXIST` do të thotë se ka rrugë me atë prefiks, por nuk garanton se u instalua nga ky duar, prandaj nuk regjistrohet në snipim; fshirja dërgon vetëm destinacionet e regjistruara në snipim, për të shmangur fshirjen e rrugëve të vetë pritësit.

## Përdorimi

`utun` emri i njësishit e jep bërësi, prandaj fillimisht hap radhën për të marrë emrin, pastaj emrin, MTU-n dhe kufirin e sipërm që radha mund t'i tolerojë ia dorëzon faqes së kontrollit:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Faqja e kontrollit fillimisht e aplikon MTU-n dhe ndez interfaqen.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Marrja-dërgimi i paketeve është i njëjtë me pritësit e tjerë:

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

## Lejet

Krijimi i soketit të kontrollit `utun`, ndryshimi i shenuesve dhe MTU-t të interfaqes, shtimi dhe heqja e adresave dhe rrugëve kërkon lejat root.

Kur lejet janë të pakufishme, gabimi hartohet si `TunError::PermissionDenied`. Crate-i nuk rrit vetë privilegjet; kur kërkohet ekzekutim si shërbim sistemi ose ngritje privilegjesh, mund të përdoret [elev](https://crates.io/crates/elev) me veçorinë `hot` të `itun`.

## Interfaqet

### `MacTunQueue::open`

Hap një radhë `utun` sipas `TunCfg`. Emri bosh ose `utun` lë bërësin të ekojë njësi, `utun<N>` kërkon njësi të caktuar. Konfigurim i paligjshëm, gjeometri marrjeje që nuk shtuhet në bllok pishine ose dështim konfigurimi soketi kthen gabim; dështimi i rregullimit të buffer-it nuk ndikon te hapja.

### `MacTunQueue::name`

Kthen emrin e interfaqes të ekzuar nga bërësi.

### `MacTunQueue::mtu_bound`

Kthen MTU-n maksimal që mund të pranohet me bllokun e pishinës dhe rezervat e tanishme. Faqja e kontrollit e përdor për të refuzuar MTU që do të shtuhej te marrja.

### `MacTunCtl::open`

Hap faqen e kontrollit, aplikon MTU-n dhe ndez interfaqen. `max_mtu` zakonisht i kalohet `queue.mtu_bound()`; MTU nën vlerën minimale IPv6 kthen `InvalidMtu`, mbi kufirin kufior kthen `NoSpace`.

### Implementimi `TunCtl` i `MacTunCtl`

Ofron `name`, `if_idx`, `mtu`, `set_mtu`, shtim dhe heqje adresash dhe rrugësh si dhe lexim-kthim. Heqja e adresave dhe rrugëve është idempotente; rrugët përputhen sipas destinacionit.

## Varësitë

- [itun_trait](https://crates.io/crates/itun_trait): radhët, faqja e kontrollit dhe llojet e adresave.
- [itun_pkt](https://crates.io/crates/itun_pkt): pishina, analizë IPv6, shuma verifikuese dhe ndarja në segmente.
- [hio](https://atomgit.com/net3/hio): pritje gati me kqueue e ofruar nga veçoria `watch`.
- [libc](https://crates.io/crates/libc): soketë kontrolli Darwin, ioctl dhe mesazhe rrugëzimi.

## Detajet e vlerësimit të performancës

${ ./bench/detail.md }
