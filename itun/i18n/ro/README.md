# itun

Bibliotecă de fașadă pentru interfață de rețea virtuală IPv6 cross-platform, bazată pe [hio](https://atomgit.com/net3/hio).

Ascunde codului de afaceri diferențele de interfață la nivel de nucleu dintre Linux, macOS și Windows, oferind un ciclu de primire/transmitere legat de nucleu, un pool de pachete pe un singur nucleu, controlul adreselor și rutelor în timpul rulării, precum și capacitatea de a purta multiple rețele virtuale pe o singură interfață de rețea virtuală.

Implementările pentru protocoalele de rețea, tunel și transport depind exclusiv de acest crate, fără a fi necesară selectarea directă a backend-ului de platformă.

## Evaluare de performanță

${ ./bench.md }

## Structura modulor

- [itun_trait](https://crates.io/crates/itun_trait): control dispozitiv IPv6, modificare dinamică de adrese/rute, contracte asincrone pentru `TunQueue` și `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` pe un singur nucleu cu zero-clear (rezervare implicită de antet de 128 octeți și rezervare de coadă de 32 octeți), parcurgere și filtrare IPv6, sume de control RFC 1071 și motor GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): cozi independente pe nucleu prin `IFF_MULTI_QUEUE`, offloading GSO/GRO TCP/UDP prin `IFF_VNET_HDR`, control `AF_NETLINK` și `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` cu primire/transmitere vectorială în lot prin `recvmsg_x` / `sendmsg_x` și `ioctl` / `PF_ROUTE` BSD.
- [itun_win](https://crates.io/crates/itun_win): inel de memorie partajată Wintun conectat la așteptarea de pachete prin IOCP, configurare IP Helper cu `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): interfață de rețea simulată, deterministă, bidirecțională, fără privilegii.
- [itun_mux](https://crates.io/crates/itun_mux): tabel de verificare a suprapunerii prefixelor, increment de control minim și router pe un singur nucleu cu cache de fluxuri (activat implicit prin caracteristica `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): escaladare de privilegii cross-platform și servicii de sistem, supraveghere pentru actualizare „la cald" a bibliotecilor dinamice și fișierelor executabile, precum și eliberare asincronă a versiunilor vechi (activate prin caracteristica `hot`).

Backend-ul de platformă este selectat prin aliasuri la timpul de compilare `PlatCtl`, `PlatQueue`, `open_plat`; nici calea de pachete, nici calea de control nu folosesc dispatch `dyn`.

## Relația cu hio

Runtime-ul, canalele și procesarea semnalurilor au fost unificate în [hio](https://atomgit.com/net3/hio); alocarea blocurilor de pachete a fost unificată în [hio_buf](https://crates.io/crates/hio_buf).

Acest crate activează caracteristicile `chan` și `signal` ale hio:

- `CtlHandle` folosește canalul MPMC fără blocaj și unitatea de răspuns unică din `hio::chan` pentru a transmite comenzi de control de pe orice nucleu către nucleul dispozitivului.
- `stop::ctrl_c` folosește observarea unică de oprire din `hio::signal`, partajând aceeași lățiță cu backend-ul de semnale ale procesului.

Fiecare backend de platformă activează caracteristica `watch` și folosește `hio::watch::wait_raw_fd` pentru a aștepta pregătirea descriptorului TUN, a socketului de control sau a evenimentului Wintun, fără polling în gol.

Codul de afaceri depinde doar de `itun`, fără a necesita selectarea sau configurarea directă a driverelor de platformă hio.

## Mod de rulare

`run_pinned` primește `&TunCfg` și o închisoare care „creează o rețea virtuală după indicie"; `serve_local` primește o coadă deja deschisă, plan de control, pool de pachete și o rețea virtuală.

### `serve_local`

Thread-ul curent deține exclusiv o coadă; primirea și transmiterea se alternează în aceeași rundă, potrivit pentru transfer pe un singur nucleu, testare sau scenarii în care apelatorul gestionează singur thread-urile.

Canalul de control este condus concurent pe același nucleu, astfel încât comenzile de control transmise local sau între nuclee pot trezi nucleul de control, fără a depinde de un polling programat.

### `run_pinned`

Rularea legată de nuclee conform `queue_cnt`. Rețeaua virtuală de pe fiecare nucleu este creată de închisoare după indicie; închisoarea este apelată de două ori: înainte de deschiderea dispozitivului se citește doar `Vnet::spec` pentru a respinge geometriile care nu încap, apoi pe acel nucleu se creează instanța care rulează efectiv. Funcția constructor nu poate reține resurse exclusive, deoarece instanța de sonde se elimină imediat.

Corespondența dintre numărul de cozi și numărul de nuclee:

- Când numărul de cozi returnat de backend este egal cu numărul de nuclee, fiecare nucleu deține exclusiv o coadă și conduce direct dispozitivul.
- Când backend-ul expune o singură coadă (`utun`, Wintun), nucleul 0 deține dispozitivul și distribuie pachetele către celelalte nuclee pe baza unui hash de flux.
- Dacă numărul de cozi nu este nici numărul de nuclee, nici 1 (0 sau mai multe, dar diferite de numărul de nuclee), se consideră că backend-ul nu este susținut și se emite o eroare direct, în loc să se împartă forțat cozile rămase pe mai multe nuclee.

Cheia de rutare pentru distribuire este un hash unidirecțional al cinciumei; cele două direcții ale aceleiași conexiuni ajung pe nuclee diferite, deci starea per flux trebuie separată pe direcții.

Când canalul pe calea de distribuire este plin, pachetele sunt eliminate ca la o interfață de rețea, fără a bloca nucleul de control. Răspunsurile upstream ocupă cel mult aproximativ `64 - 64/(nr_nuclee+1)` pe lot, lăsând loc ieșirii propriului nucleu.

Ieșirea conexiunii directe, a owner-ului de distribuire și a nucleelor de lucru este interogată concurent cu primirea/pachetele în jos: chiar dacă `poll_tun_tx` rămâne `Pending` pe termen lung, se poate primi și se poate răspunde la oprire; acesta trebuie să fie anulabil. După returnarea `Ok(0)`, se așteaptă următoarea primire, răspuns sau eveniment în jos pentru a reîncepe interogarea.

### Validare geometrică

Geometria buffer-ului de primire este determinată de `TunCfg`; `Vnet::spec` poate solicita doar mai puțin. Dacă rezervarea de antet, rezervarea de coadă sau MTU depășește valorile configurate, `run_pinned` respinge rețeaua înainte de deschiderea dispozitivului, fără a livra un bloc mai îngust decât cel promis.

`serve_local` nu are acces la `TunCfg`; această comparație este responsabilitatea apelantului.

### Oprire și erori

Orice nucleu care se termină (cu eroare sau stop) difuzează oprirea către celelalte nuclee; comportamentul este identic pentru conexiunea directă și pentru distribuire.

La terminarea tuturor, se returnează eroarea nucleului eșuat cu cel mai mic indice, nu cel mai timpuriu în ordine cronologică; `Closed` este doar o valoare de rezervă — dacă există o eroare reală, se returnează acea eroare.

`run_pinned` nu include un parametru de oprire; sursa stop nu se termină niciodată, deci poate fi încheiată doar cu eroare. Pentru o oprire curată, folosiți `run_pinned_with_stop`; la terminare, fiecare nucleu execută `on_detach` normal și returnează `Ok(())`.

## Oprire elegantă

`run_pinned_with_stop` primește o fabrică de oprire. Fabrica este apelată o dată pe nucleu, dar dacă **oricare** future se completează, runner-ul difuzează evenimentul de oprire către celelalte nuclee; permisiunea stocată de `Notify::notify_one` este suficientă pentru a acoperi fereastra „nu a fost încă interogat", în timp ce `notify_waiters` pierde evenimentul când nu există așteptători.

`itun::stop::ctrl_c` se completează la prima apăsare Ctrl+C și, pe Unix, răspunde și la `SIGTERM`. Trebuie să fie interogat pentru prima dată în runtime-ul hio pentru a fi armat; backend-urile care nu pot arma semnalul vor păstra future-ul în suspendare permanentă, menținând dispozitivul în funcțiune, în loc să transforme lipsa facilității de semnalare într-o oprire silențioasă.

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
  // Fabrica este apelată o dată pe nucleu; completarea oricărui future oprește toate nucleele.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Planul de control există doar pe nucleul care deține mânerul de control. Acest nucleu prelucrează comenzi până la terminarea `on_detach` de pe celelalte nuclee; așteptarea închiderii portului are un timp maxim de 5 secunde, astfel încât fiecare nucleu poate curăța adresele și rutele în detach. Totuși, returnarea apelului depinde în continuare de finalizarea future-urilor de pe fiecare nucleu; dacă rețeaua în sine nu se întoarce niciodată, nu va fi anulată forțat.

`serve_local` acceptă de asemenea un future `stop`. Exemplu complet de oprire în simulare locală: `examples/ctrl_c.rs`.

Când este necesar polling în bucla de randare fără a aștepta un future, folosiți lățița `CtrlC` din [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Armează Ctrl+C și SIGTERM pe Unix în runtime-ul hio.
  if !sig.watch_shutdown() {
    // Thread-ul curent nu este în runtime-ul hio; semnalul nu este armat.
    return;
  }
  loop {
    // Randează un cadru; o singură citire atomică pe cadru, fără a crea un future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` și `hio_ctrl_c` partajează același backend de semnale. Atâta timp cât nu se apelează `watch` / `watch_shutdown`, deținerea lățiței nu instalează un handler de proces și nu produce efecte secundare globale.

## Control dinamic

Fiecare intrare înmânează rețelei virtuale un `CtlHandle` clonabil. Sarcinile din aval pot adăuga sau elimina adrese și rute IPv6 virtuale în timpul funcționării dispozitivului, sau pot ajusta MTU.

Mânerul transmite o comandă și așteaptă aplicarea de către nucleul de control: întregul flux este fără blocaj, comanda este mutată, nu copiată, iar coada este alocată doar la extindere.

- Un mâner creat pentru o rulare deja încheiată returnează imediat `Closed`.
- Un mâner creat în timp ce niciun runner nu deține serviciul de control va aștepta următoarea rulare, deoarece abia atunci nucleul de control există și prelucrează comenzi.
- Serviciul de control închide generația curentă la terminarea rularii și deschide o generație nouă goală, astfel încât trimiturile tardive într-o condiție de cursă primesc de asemenea `Closed`, nu un răspuns care nu se produce niciodată.

## Demonstrații de utilizare

### Rețea virtuală personalizată și control dinamic

Implementați `Vnet` pentru a prelua pachetele IPv6 de la nucleu și folosiți `CtlSink` pentru a adăuga/elimina adrese, rute sau a ajusta MTU în timpul rulării:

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
    // Scrie adresele IPv6 virtuale inițiale la montare.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Adaugă marcaje de încapsulare în coada rezervată, pe loc, fără a muta datele de sarcină.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // La primul pachet, adaugă adresele, rutele și ajustează MTU o singură dată; loturile ulterioare nu repetă apelurile de sistem.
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

Exemplu complet funcțional: `examples/echo_mock.rs`.

### Rulare locală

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

`MockTunPair` se află în `itun::mock` și nu este reexportat la rădăcina crate-ului; `CtlServer`, `serve_local`, `run_pinned_with_stop` se importă direct de la rădăcina `itun`.

### Distribuire pe o singură interfață pentru multiple rețele virtuale

Modulul `mux`, activat implicit, folosește `ClaimTable` pentru a verifica suprapunerea prefixelor și a transmite incrementul de control minim, distribuind prin `MuxRouter` pe baza unui cache de fluxuri către rețeaua virtuală corespunzătoare:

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
  // Al treilea parametru este MTU-ul propriu al dispozitivului: când ultima rețea care a declarat un MTU pleacă, acesta este restaurat.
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

Exemplu complet: `examples/mux_demo.rs`.

## Interfețe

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

Conduce o coadă și o rețea virtuală pe nucleul curent. Validează mai întâi că `Vnet::spec` poate fi suportat de blocurile din pool, apoi montează rețeaua, alternează primirea/transmiterea și execută `on_detach` la oprire sau eroare. Eroarea buclei este raportată în prioritate; în caz contrar, se raportează eroarea de deconectare.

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

Rulează legată de nuclee conform `queue_cnt`, cu o rețea virtuală pe nucleu. `Placement` selectează CPU-ul; implicit prioritizează nucleele fizice de performanță. Fără sursă de oprire, se poate returna doar la eroare de dispozitiv sau la terminarea nucleului de lucru pentru distribuire.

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

Identic cu `run_pinned`, dar fiecare nucleu primește un future de oprire; completarea oricărui future difuzează oprirea și se termină cu `Ok(())`. Numărul de nuclee, topologia și geometria sunt verificate înainte de deschiderea dispozitivului.

### `CtlServer::new`

Îmbracă un mâner de control de dispozitiv sincron deja deschis. Trebuie să existe o singură instanță de serviciu pe fiecare nucleu de dispozitiv.

### `CtlServer::handle`

Creați un `CtlHandle` care indică generația curentă de control. După terminarea rularii, comanda transmisă de acest mâner returnează `Closed`; un mâner creat înainte de rulare așteaptă următoarea rulare.

### `CtlServer::ctl`

Împrumută mânerul de dispozitiv sincron deținut de serviciu; poate fi folosit pentru configurare înainte de rulare sau citire retroactivă după rulare.

### `CtlHandle`

Implementează `CtlSink`, cu trait-urile `'static + Send + Sync + Clone`. `submit` trimite `CtlCmd` într-o coadă fără blocaj și se completează după aplicarea pe nucleul de control; metodele rapide pentru adrese, rute și MTU sunt furnizate de `CtlSink`.

### `stop::ctrl_c`

Așteaptă primul Ctrl+C și, pe Unix, simultan `SIGTERM`. Se folosește ca fabrică pentru `run_pinned_with_stop` sau ca future de oprire pentru `serve_local`. Fără un backend de semnale disponibil, se suspendă permanent.

### `open_plat`

Deschide dispozitivul pentru platforma țintă și returnează `(PlatCtl, Vec<PlatQueue>)`. Linux lansează interfața; macOS deschide mai întâi cozile, apoi stabilește planul de control pe baza numelui acesteia; Windows deschide sau creează adaptorul și sesiunea Wintun.

### `PlatCtl` / `PlatQueue`

Tipurile de mâner de control și coadă ale platformei, selectate la compilare: pe Linux `LinuxTunCtl` / `LinuxTunQueue`, pe macOS `MacTunCtl` / `MacTunQueue`, pe Windows `WinTunCtl` / `WinTunQueue`. Acestea implementează respectiv `TunCtl` și `TunQueue<Batch = PktBatch>`.

### `Error`

Erori la nivel de fașadă: `Tun(TunError)` propagatează eșecul contractului, `Io(std::io::Error)` propagatează eroarea de sistem de operații a runtime-ului sau a dispozitivului.

### `Result`

`Result<T>` este un alias pentru `std::result::Result<T, Error>`, folosit de `serve_local`, `run_pinned` și `run_pinned_with_stop`.

## Caracteristici opționale

- `mux` (implicit): reexportă `itun_mux` ca `itun::mux`, permițând unei singure interfețe de rețea să suporte multiple rețele virtuale.
- `mock`: reexportă `itun_mock` ca `itun::mock`, oferind un dispozitiv de testare fără privilegii. `MockTunPair` se poate importa doar de aici.
- `hot`: reexportează `elev` neschimbat; reexportează `hotup` ca `itun::hot` și `hotup::abi` ca `itun::abi`, pentru escaladare de privilegii, servicii de sistem și actualizare „la cald" a bibliotecilor dinamice și fișierelor executabile.
- `full`: activează simultan `mux`, `hot` și `mock`.

## Detalii evaluare de performanță

${ ./bench/detail.md }
