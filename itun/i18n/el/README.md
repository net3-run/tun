# itun

Βιβλιοθήκη façade διαπλατφορμικών εικονικών καρτών δικτύου IPv6 βασισμένη στο [hio](https://atomgit.com/net3/hio).

Αποκρύπτει από τον επιχειρησιακό κώδικα τις διαφορές των διεπαφών πυρήνα στα Linux, macOS και Windows, παρέχοντας κύκλους αποστολής-λήψης δεσμευμένους σε kernel, μονοπύρηνους pool πακέτων, έλεγχο διεδαδρών και διαδρομών σε εκτέλεση, καθώς και τη δυνατότητα μία εικονική κάρτα δικτύου να φέρει πολλαπλά εικονικά δίκτυα.

Η υλοποίηση δικτύων επικάλυψης, σηράγγων και πρωτοκόλλων μετάδοσης εξαρτάται αποκλειστικά από αυτό το crate, χωρίς να απαιτείται άμεση επιλογή υποκείμενου υλικού πλατφόρμας.

## Αξιολόγηση Απόδοσης

${ ./bench.md }

## Δομή Modules

- [itun_trait](https://crates.io/crates/itun_trait): Έλεγχος συσκευής IPv6, δυναμικές αλλαγές διεδαδρών/διαδρομών, ασύγχρονα contracts για `TunQueue` και `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): Μονοπύρηνου `PktPool` χωρίς μηδενικοποίηση (προεπιλογή 128 byte διακράτηση κεφαλαίου και 32 byte διακράτηση ουραίου), φιλTRA parsing IPv6, RFC 1071 checksums και μηχανή GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): Ανεξάρτητοι queues ανά kernel μέσω `IFF_MULTI_QUEUE`, offload TCP/UDP GSO/GRO μέσω `IFF_VNET_HDR`, έλεγχος `AF_NETLINK` και `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` με batch vectorized I/O μέσω `recvmsg_x` / `sendmsg_x` και BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun shared-memory ring συνδεδεμένο με IOCP για αναμονή πακέτων, IP Helper ρυθμίζει `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): ΑνορФоιμομένη (unprivileged) οριστική διπλής κατεύθυνσης mock κάρτα δικτύου.
- [itun_mux](https://crates.io/crates/itun_mux): Πίνακας επιβεβαίωσης επικάλυψης prefix, ελάχιστοι διαχειριστικοί deltas και μονοπύρηνος dispatcher flow-cache (ενεργοποιείται προεπιλεγμένα με το feature `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): Διαπλατφορμική εξουσιοδότηση (elevation) και system services, επίβλεψη hot-upgrade dynamic libraries και executables, asíνχρονη ανακύκλωση παλαιών εκδόσεων (ενεργοποιείται με το feature `hot`).

Τα πλατφορμικά backends επιλέγονται μέσω compile-time aliases `PlatCtl`, `PlatQueue`, `open_plat`, ούτε οι διαδρομές πακέτων ούτε οι διαδρομές ελέγχου χρησιμοποιούν `dyn` dispatch.

## Σχέση με το hio

Το runtime, τα channels και η επεξεργασία σημάτων έχουν ενοποιηθεί στο [hio](https://atomgit.com/net3/hio), η alloκατa πακέτων στο [hio_buf](https://crates.io/crates/hio_buf).

Το παρόν crate ενεργοποιεί τα features `chan` και `signal` του hio:

- Το `CtlHandle` χρησιμοποιεί lock-free MPMC channels και one-shot ack units του `hio::chan` για να παραδίδει διαχειριστικές εντολές από οποιονδήποτε kernel στο kernel της συσκευής.
- Το `stop::ctrl_c` χρησιμοποιεί one-shot shutdown observation του `hio::signal`, μοιράζοντας τον ίδιο latch με το process signal backend.

Κάθε πλατφορμικό backend ενεργοποιεί το feature `watch`, χρησιμοποιώντας `hio::watch::wait_raw_fd` για αναμονή ετοιμότητας TUN descriptor, control socket ή Wintun event, χωρίς busy-polling.

Ο επιχειρησιακός κώδικας εξαρτάται μόνο από το `itun`, χωρίς άμεση επιλογή ή ρύθμιση πλατφορμικών drivers του hio.

## Τρόποι Εκτέλεσης

Το `run_pinned` αποδέχεται `&TunCfg` και ένα closure που «δημιουργεί εικονικό δίκτυο κατά δείκτη», το `serve_local` αποδέχεται ήδη ανοιχτά queues, control plane, packet pool και ένα εικονικό δίκτυο.

### `serve_local`

Η τρέχουσα thread αποκλείεται ένα queue, TX/RX εναλλάσσονται στον ίδιο γύρο, κατάλληλο για μονοπύρηνωση forwarding, testing ή σενάρια όπου ο caller διαχειρίζεται οι ίδιος τις threads.

Το control channel οδηγείται συγχρόνως στον ίδιο kernel, οπότε διαχειριστικές εντολές που υποβάλλονται τοπικά ή cross-core εγείρονται το control kernel χωρίς εμπιστοσύνη σε χρονισμένο polling.

### `run_pinned`

Λειτουργεί pinned ανά `queue_cnt`. Το εικονικό δίκτυο κάθε kernel δημιουργείται από το closure κατά δείκτη, το closure καλείται δύο φορές: πριν ανοίξει τη συσκευή διαβάζει μόνο το `Vnet::spec` για να απορρίψει γεωμετρίες που δεν χωρούν, στη συνέχεια δημιουργεί στο συγκεκριμένο kernel το πραγματικά εκτελούμενο instance. Ο constructor δεν πρέπει να κατέχει αποκλειστικούς πόρους, αφού το probe instance πεταγίζεται αμέσως.

Αντιστοιχία αριθμού queues με αριθμό kernels:

- Όταν ο αριθμός queues που επιστρέφει το backend ισούται με τον αριθμό kernels, κάθε kernel αποκλείεται ένα queue και οδηγεί άμεσα τη συσκευή.
- Όταν το backend εκθέτει μόνο ένα queue (`utun`, Wintun), το kernel 0 κατέχει τη συσκευή και δισπεύει (fan-out) τα πακέτα στους υπόλοιπους kernels κατά hash ροής.
- Αριθμός queues που δεν είναι ούτε ο αριθμός kernels ούτε 1 (0, ή περισσότερα αλλά όχι ίσα με kernels) θεωρείται μη υποστηριζόμενος από το backend, επιστρέφει σφάλμα άμεσα αντί να χωριστεί βίαια στα υπόλοιπα queues σε πολλαπλά kernels.

Το routing key του fan-out είναι one-way five-tuple hash, και τα δύο κατεύθυνση της ίδιας σύνδεσης καταλήγουν σε διαφορετικά kernels, οπότε το per-flow state πρέπει να χωρίζεται ανά κατεύθυνση.

Όταν το channel της διαδρομής fan-out γεμίσει, τα πακέτα ρίπτονται ως NIC-level drops χωρίς εμπλοκή του control kernel. Οι upstream replies καταλαμβάνουν ανά batch το πολύ ~`64 - 64/(αριθμός_kernels+1)`, αφήνοντας χώρο για την ίδια την εξοδο του kernel.

Οι εξοδοι straight, fan-out owner και worker kernels poll συγχρόνως με RX/downstream: το `poll_tun_tx` μπορεί ακόμα να λάβει και να ανταποκριθεί σε shutdown ενώ παραμένει `Pending` μακροχρόνια, πρέπει να είναι cancellable. Μετά από `Ok(0)`, η επανα-polling περιμένει το επόμενο RX, reply ή downstream event.

### Έλεγχος Γεωμετρίας

Η γεωμετρία του RX buffer καθορίζεται από το `TunCfg`, το `Vnet::spec` μπορεί μόνο να ζητήσει λιγότερο. Όταν η διακράτηση κεφαλαίου, ουραίου ή MTU υπερβαίνει τις ρυθμισμένες τιμές, το `run_pinned` απορρίπτει το δίκτυο πριν ανοίξει τη συσκευή, χωρίς να παραδώσει blocks πιο στενά από την υπόσχεση.

Το `serve_local` δεν έχει πρόσβαση στο `TunCfg`, η σύγκριση αυτή είναι ευθύνη του caller.

### Shutdown & Σφάλματα

Οποιοδήποτε kernel τελειώνει (σφάλμα ή stop) διαδίδει stop στα υπόλοιπα kernels, η συμπεριφορά straight και fan-out είναι ομοιόμορφη.

Μετά το τέλος όλων, επιστρέφεται το σφάλμα του αποτυχημένου kernel με τον μικρότερο δείκτη, όχι το χρονικά πρώτο, `Closed` χρησιμεύει μόνο ως fallback, όταν υπάρχει πραγματικό σφάλμα επιστρέφεται αυτό.

Το `run_pinned` από μόνο του δεν φέρει παράμετρο stop, η πηγή stop δεν ολοκληρώνεται ποτέ, οπότε τελειώνει μόνο με σφάλμα. Για καθαρό shutdown χρησιμοποιείστε `run_pinned_with_stop`, μετά το τέλος κάθε kernel εκτελεί κανονικά το `on_detach` και επιστρέφει `Ok(())`.

## Καθαρό Shutdown

Το `run_pinned_with_stop` αποδέχεται ένα stop factory. Το factory καλείται ένα φορά ανά kernel, αλλά μόλις **οποιοδήποτε** future ολοκληρωθεί, ο runner διαδίδει stop event στα υπόλοιπα kernels, το stored permit του `Notify::notify_one` επαρκεί για να καλύψει το window «δεν έχει poll-αρεί ακόμα», ενώ το `notify_waiters` χάνει events όταν δεν υπάρχουν waiters.

Το `itun::stop::ctrl_c` ολοκληρώνεται στο πρώτο Ctrl+C, στο Unix ανταποκρίνεται και σε `SIGTERM`. Πρέπει να arm-αρεί στο πρώτο poll εντός του hio runtime; backends που δεν μπορούν να arm-άρουν signaλ αφήνουν το future να hang-άρει αιώνια, διατηρώντας τη συσκευή σε λειτουργία, αντί να μετατρέψουν λείπουσα signal facilities σε σιωπηλό shutdown.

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
  // Το factory καλείται μία φορά ανά kernel, οποιοδήποτε future completion σταματά όλα τα kernels.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Το control plane υπάρχει μόνο στο kernel που κατέχει τον control handle. Αυτό το kernel συνεχίζει να επεξεργάζεται εντολές μέχρι το `on_detach` των υπόλοιπων kernels να ολοκληρωθεί; η αναμονή κλεισίματος ports έχει όριο 5 δευτερολέπτων, οπότε κάθε kernel μπορεί να καθαρίσει διεδαδρες και διαδρομές στο detach. Ωστόσο, η επιστροφή της κλήσης εξαρτάται από το αν τα futures κάθε kernel τελειώνουν, αν το δίκτυο από μόνο του δεν επιστρέφει ποτέ, δεν ακυρώνεται βίαια.

Το `serve_local` αποδέχεται επίσης `stop` future. Για πλήρες παράδειγμα local mock shutdown δείτε `examples/ctrl_c.rs`.

Όταν χρειάζεται polling σε render loop χωρίς await future, χρησιμοποιήστε το latch `CtrlC` του [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Arm-άρει Ctrl+C και Unix SIGTERM εντός του hio runtime.
  if !sig.watch_shutdown() {
    // Η τρέχουσα thread δεν είναι εντός του hio runtime, τα signaλ δεν είναι armed.
    return;
  }
  loop {
    // Render-άρει ένα frame, μία atomic read ανά frame, δεν δημιουργεί future.
    if sig.hit() {
      break;
    }
  }
}
```

Το `itun::stop::ctrl_c` και το `hio_ctrl_c` μοιράζονται το ίδιο signal backend. Επισημαίεται ότι χωρίς κλήση `watch` / `watch_shutdown`, το κατέχωμα του latch από μόνο του δεν εγκαθιστά process handlers ούτε παράγει global side effects.

## Δυναμικός Έλεγχος

Κάθε entry point παραδίδει clone-αρό `CtlHandle` στο εικονικό δίκτυο. Downstream tasks μπορούν να προσθέτουν/αφαιρούν εικονικές IPv6 διεδαδρες και διαδρομές κατά τη λειτουργία της συσκευής, ή να ρυθμίσουν MTU.

Το handle υποβάλλει μία εντολή και περιμένει εφαρμογή από το control kernel, lock-free όλη τη διάρκεια, η εντολή μετακινείται αντί να αντιγράφεται, το queue alloκαta μόνο при expansão.

- Handles που δημιουργούνται για ήδη ολοκληρωμένη εκτέλεση επιστρέφουν άμεσα `Closed`.
- Handles που δημιουργούνται όταν δεν υπάρχει runner που κατέχει το control service περιμένουν την επόμενη εκτέλεση, αφού τότε είναι που το control kernel υπάρχει και επεξεργάζεται εντολές.
- Το control service κλείνει την τρέχουσα generation στο τέλος της εκτέλεσης και ανοίγει νέα κενή generation, οπότε late-αρχόμενες υποβολές σε race получают και αυτές `Closed`, αντί να αψηφούνται οριστικά.

## Παραδείγματα Χρήσης

### Προσαρμοσμένα Εικονικά Δίκτυα & Δυναμικός Έλεγχος

Υλοποιήστε `Vnet` για επεξεργασία IPv6 πακέτων από τον πυρήνα και χρησιμοποιήστε `CtlSink` για προσθήκη/αφαίρεση διεδαδρών, διαδρομών ή ρύθμιση MTU σε εκτέλεση:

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
    // Γράφει αρχικές εικονικές IPv6 διεδαδρες κατά το attach.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Προσθέτει encapsulation markers στο reserved tail in-place, χωρίς μετακίνηση payload.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Στο πρώτο πακέτο προσθέτει διεδαδρες, διαδρομές και ρυθμίζει MTU σε μία κλήση, τα επόμενα batches δεν επαναλαμβάνουν syscalls.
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

Για πλήρες runnable παράδειγμα δείτε `examples/echo_mock.rs`.

### Τοπική Εκτέλεση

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

Το `MockTunPair` βρίσκεται στο `itun::mock`, δεν re-εξαγεται στη ρίζα του crate, το `CtlServer`, `serve_local`, `run_pinned_with_stop` εισάγονται άμεσα από τη ρίζα του `itun`.

### Διανομή Πολλαπλών Εικονικών Δικτύων σε Μία Κάρτα Δικτύου

Το προεπιλεγμένο ενεργό module `mux` χρησιμοποιεί `ClaimTable` για επιβεβαίωση επικάλυψης prefix και παραπομπή ελάχιστων διαχειριστικών deltas, κατανέμοντας στα αντίστοιχα εικονικά δίκτυα μέσω flow-cache του `MuxRouter`:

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
  // Η τρίτη παράμετρος είναι το MTU της ίδιας της συσκευής: χρησιμοποιείται για επαναφορά όταν το τελευταίο δίκτυο που δήλωσε MTU αποχωρεί.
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

Για πλήρες παράδειγμα δείτε `examples/mux_demo.rs`.

## Διεπαφές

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

Οδηγεί ένα queue και ένα εικονικό δίκτυο στο τρέχον kernel. Πρώτα επιβεβαιώνει ότι το `Vnet::spec` μπορεί να φέρει από pool blocks, μετά attaches το δίκτυο, εναλλάσσει TX/RX, εκτελεί `on_detach` σε stop ή σφάλμα. Τα failures του loop αναφέρονται προτεραιότατα, αλλιώς αναφέρεται failure detach.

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

Λειτουργεί pinned ανά `queue_cnt`, ένα εικονικό δίκτυο ανά kernel. Το `Placement` επιλέγει CPU, προτεραιότητα σε φυσικά performance cores κατά προεπιλογή. Χωρίς πηγή stop, επιστρέφει μόνο σε σφάλμα συσκευής ή τέλος fan-out worker kernel.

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

Ίδιο με `run_pinned`, αλλά κάθε kernel αποκτά ένα stop future, οποιοδήποτε completion διαδίδει stop και τελειώνει με `Ok(())`. Αριθμός kernels, topoloyia και γεωμετρία επιβεβαιώνονται πριν ανοίξει τη συσκευή.

### `CtlServer::new`

Wrap-άρει έναν ήδη ανοιχτό synchronous device control handle. Κάθε device kernel πρέπει να έχει μόνο ένα service instance.

### `CtlServer::handle`

Δημιουργεί `CtlHandle` που δείχνει στην τρέχουσα control generation. Μετά το τέλος της εκτέλεσης, το handle επιστρέφει `Closed` σε υποβολή εντολής, handles που δημιουργήθηκαν πριν την εκτέλεση περιμένουν την επόμενη.

### `CtlServer::ctl`

Δανίζει το synchronous device handle που κατέχει το service, διαθέσιμο για pre-run ρύθμιση ή post-run read-back.

### `CtlHandle`

Υλοποιεί `CtlSink`, `'static + Send + Sync + Clone`. Το `submit` στέλνει `CtlCmd` στο lock-free queue και ολοκληρώνεται μετά την εφαρμογή από το control kernel, convenience methods για διεδαδρες, διαδρομές και MTU παρέχονται από το `CtlSink`.

### `stop::ctrl_c`

Αναμονή για πρώτο Ctrl+C, στο Unix και για `SIGTERM` ταυτόχρονα. Χρησιμοποιείται ως factory για `run_pinned_with_stop` ή stop future για `serve_local`. Όταν δεν υπάρχει διαθέσιμο signal backend, hang-άρει οριστικά.

### `open_plat`

Ανοίγει τη συσκευή κατά την πλατφόρμα προορισμού και επιστρέφει `(PlatCtl, Vec<PlatQueue>)`. Το Linux brings up τη διεπαφή, το macOS ανοίγει πρώτα queues και μετά δημιουργεί control plane μέσω του ονόματος, το Windows ανοίγει ή δημιουργεί Wintun adapter και session.

### `PlatCtl` / `PlatQueue`

Πλατφορμικοί τύποι control handle και queue που επιλέγονται compile-time: Linux `LinuxTunCtl` / `LinuxTunQueue`, macOS `MacTunCtl` / `MacTunQueue`, Windows `WinTunCtl` / `WinTunQueue`. Υλοποιούν αντιστοίχως `TunCtl` και `TunQueue<Batch = PktBatch>`.

### `Error`

Σφάλματα façade: `Tun(TunError)` προωθεί contract failures, `Io(std::io::Error)` προωθεί OS failures του runtime ή της συσκευής.

### `Result`

`Result<T>` είναι alias του `std::result::Result<T, Error>`, χρησιμοποιείται από `serve_local`, `run_pinned` και `run_pinned_with_stop`.

## Προαιρετικά Χαρακτηριστικά

- `mux` (προεπιλογή): re-εξάγει το `itun_mux` ως `itun::mux`, φέρνοντας πολλαπλά εικονικά δίκτυα σε μία κάρτα δικτύου.
- `mock`: re-εξάγει το `itun_mock` ως `itun::mock`, παρέχοντας unprivileged test device. Το `MockTunPair` εισάγεται μόνο από εδώ.
- `hot`: re-εξάγει το `elev` ως είναι, re-εξάγει το `hotup` ως `itun::hot` και το `hotup::abi` ως `itun::abi`, για elevation, system services και hot-upgrade dynamic libraries/executables.
- `full`: ενεργοποιεί ταυτόχρονα `mux`, `hot` και `mock`.

## Λεπτομέρειες Αξιολόγησης Απόδοσης

${ ./bench/detail.md }
