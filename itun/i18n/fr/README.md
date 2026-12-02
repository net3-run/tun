# itun

Bibliothèque de façade de carte réseau virtuelle IPv6 multiplateforme basée sur [hio](https://atomgit.com/net3/hio).

Abstraite les différences d'interfaces noyau entre Linux, macOS et Windows pour le code applicatif, en fournissant une boucle de TX/RX épinglée au cœur, un pool de paquets mononucléaire, un contrôle des adresses et des routes à l'exécution, ainsi que la capacité d'une seule carte réseau virtuelle à héberger plusieurs réseaux virtuels.

Implémenter des protocoles réseau, tunnel et de transport ne nécessite que cette crate en dépendance ; aucune sélection explicite du backend plateforme n'est requise.

## Benchmarks de performance

${ ./bench.md }

## Structure des modules

- [itun_trait](https://crates.io/crates/itun_trait) : contrôle de l'appareil IPv6, modification dynamique des adresses et des routes, contrats asynchrones `TunQueue` et `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt) : `PktPool` mononucléaire à initialisation nulle (128 octets de réserve d'en-tête et 32 octets de réserve de pied par défaut), analyse et filtrage IPv6, sommes de contrôle RFC 1071 et moteur GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux) : files indépendantes par cœur via `IFF_MULTI_QUEUE`, offload GSO/GRO TCP/UDP via `IFF_VNET_HDR`, contrôle par `AF_NETLINK` et `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac) : `utun` associé à `recvmsg_x` / `sendmsg_x` pour un IO vectorisé par lots, avec `ioctl` / `PF_ROUTE` BSD.
- [itun_win](https://crates.io/crates/itun_win) : anneau mémoire partagée Wintun branché sur IOCP pour l'attente de paquets, IP Helper avec `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock) : carte réseau simulée bidirectionnelle déterministe, sans privilèges.
- [itun_mux](https://crates.io/crates/itun_mux) : table de validation de chevauchement de préfixes, incréments de contrôle minimaux et démultiplexeur à cache de flux mononucléaire (activé par défaut avec la fonctionnalité `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup) : élévation de privilèges et services système multiplateforme, supervision de la mise à jour à chaud de bibliothèques partagées et d'exécutable avec réclamation asynchrone des anciennes versions (activé avec la fonctionnalité `hot`).

Les backends plateformes sont sélectionnés par les alias de compilation `PlatCtl`, `PlatQueue` et `open_plat` ; aucun dispatching `dyn` sur les chemins de paquets ni de contrôle.

## Relation avec hio

Le runtime, les canaux et le traitement des signaux sont unifiés dans [hio](https://atomgit.com/net3/hio) ; l'allocation des blocs de paquets est unifiée dans [hio_buf](https://crates.io/crates/hio_buf).

Cette crate active les fonctionnalités `chan` et `signal` de hio :

- `CtlHandle` utilise le canal MPMC sans verrouillage et l'unité de réponse à usage unique de `hio::chan` pour acheminer les commandes de contrôle depuis n'importe quel cœur vers le cœur de l'appareil.
- `stop::ctrl_c` utilise l'observation d'arrêt à usage unique de `hio::signal`, partageant le même loquet avec le backend de signaux du processus.

Chaque backend plateforme active la fonctionnalité `watch` et utilise `hio::watch::wait_raw_fd` pour attendre qu'un descripteur TUN, une socket de contrôle ou un événement Wintun soit prêt, sans tournis de pollage.

Le code applicatif ne dépend que de `itun` ; aucune sélection ni configuration explicite du pilote plateforme de hio n'est nécessaire.

## Modes d'exécution

`run_pinned` reçoit un `&TunCfg` et une closure « créer un réseau virtuel par index » ; `serve_local` reçoit des files déjà ouvertes, le plan de contrôle, le pool de paquets et un réseau virtuel.

### `serve_local`

Le thread courant monopolise une file ; le TX et le RX s'entrecroisent dans le même tour de boucle. Adapté au transfert mononucléaire, aux tests ou à la gestion de threads par l'appelant.

Le canal de contrôle est piloté de façon concurrente sur le même cœur ; les commandes locales ou inter-cœurs réveillent le cœur de contrôle sans pollage périodique.

### `run_pinned`

Exécution épinglée par cœur selon `queue_cnt`. Le réseau virtuel de chaque cœur est créé par la closure à partir de l'index ; la closure est appelée deux fois : avant l'ouverture de l'appareil, seule `Vnet::spec` est lue pour rejeter les géométries incompatibles, puis l'instance réellement exécutable est créée sur ce cœur. Les constructeurs ne doivent pas réserver de ressources exclusives car l'instance de sondage est immédiatement jetée.

Correspondance entre le nombre de files et le nombre de cœurs :

- Si le backend renvoie autant de files que de cœurs, chaque cœur monopolise une file et pilote l'appareil directement.
- Si le backend n'expose qu'une seule file (`utun`, Wintun), le cœur 0 détient l'appareil et distribue les paquets vers les autres cœurs selon le hachage du flux.
- Un nombre de files ni égal au nombre de cœurs ni égal à 1 (0, ou supérieur à 1 sans correspondre au nombre de cœurs) est considéré comme non pris en charge par le backend et provoque une erreur immédiate, plutôt qu'un partage forcé des files restantes.

La clé de routage de la distribution est un hachage unidirectionnel du quintuplet ; les deux sens d'une même connexion atterrissent sur des cœurs différents, donc l'état par flux doit être maintenu séparément par direction.

Lorsque le canal de la distribution est saturé, les paquets sont abandonnés comme à la sortie de la carte, sans bloquer le cœur de contrôle. Les réponses en montante occupent au plus environ `64 - 64/(nb_cœurs+1)` par lot, laissant de la place pour la sortie propre du cœur.

Les sorties du mode direct, du propriétaire de distribution et des cœurs de travail sont pollées en concurrence avec le RX et la descente : tant que `poll_tun_tx` reste `Pending` longtemps, le RX et l'arrêt continuent de fonctionner ; ce futur doit être annulable. Après un retour `Ok(0)`, le pollage reprend uniquement au prochain RX, à la réponse ou à un événement de descente.

### Validation géométrique

La géométrie des tampons de réception est déterminée par `TunCfg` ; `Vnet::spec` ne peut demander que des valeurs inférieures. Si la réserve d'en-tête, de pied ou le MTU dépasse les valeurs configurées, `run_pinned` rejette le réseau avant l'ouverture de l'appareil, ne remettant jamais un bloc plus étroit que celui promis.

`serve_local` n'a pas accès à `TunCfg` ; cette comparaison incombe à l'appelant.

### Arrêt et erreurs

L'arrêt de n'importe quel cœur (erreur ou stop) diffuse un signal d'arrêt aux autres cœurs ; le comportement est identique en mode direct et en distribution.

À la fin, l'erreur du cœur d'index minimal est renvoyée, pas celle du premier en temps ; `Closed` ne sert que de dernier recours — si une erreur réelle existe, c'est elle qui est renvoyée.

`run_pinned` n'expose pas de paramètre d'arrêt ; la source de stop ne se complète jamais, si bien que la fin ne peut qu'être une erreur. Pour un arrêt propre, utiliser `run_pinned_with_stop` : à la fin, chaque cœur exécute `on_detach` normalement et retourne `Ok(())`.

## Arrêt élégant

`run_pinned_with_stop` reçoit une fabrique d'arrêt. La fabrique est appelée une fois par cœur ; dès que **n'importe quel** futur se complète, le runner diffuse l'événement d'arrêt aux autres cœurs. La permission stockée de `Notify::notify_one` suffit à couvrir la fenêtre « non encore pollé », tandis que `notify_waiters` perd l'événement s'il n'y a pas d'attenteurs.

`itun::stop::ctrl_c` se complète au premier Ctrl+C et répond simultanément à `SIGTERM` sous Unix. Il n'est armé qu'au premier poll à l'intérieur du runtime hio ; un backend incapable d'armer le signal laisse le futur en suspens permanent, maintenant l'appareil en service plutôt que de transformer l'absence d'infrastructure de signaux en arrêt silencieux.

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
  // Fabrique appelée une fois par cœur ; la complétion de n'importe quel futur arrête tous les cœurs.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Le plan de contrôle n'existe que sur le cœur détenant le handle de contrôle. Ce cœur traite les commandes jusqu'à la fin de `on_detach` des autres cœurs ; l'attente de la fermeture du port est plafonnée à 5 s, permettant à chaque cœur de nettoyer adresses et routes dans son detach. Cependant, le retour de l'appel dépend de la complétion des futurs de chaque cœur ; si le réseau ne retourne jamais, il n'est pas annulé de force.

`serve_local` accepte également un futur `stop`. Exemple complet d'arrêt simulé en local dans `examples/ctrl_c.rs`.

Lorsqu'il faut poller dans une boucle de rendu sans attendre un futur, utiliser le loquet `CtrlC` de [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) :

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Arme Ctrl+C et SIGTERM Unix au sein du runtime hio.
  if !sig.watch_shutdown() {
    // Le thread courant n'est pas dans le runtime hio ; le signal n'est pas armé.
    return;
  }
  loop {
    // Rend une image ; une seule lecture atomique par image, aucun futur créé.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` et `hio_ctrl_c` partagent le même backend de signaux. Tant qu'on n'appelle pas `watch` / `watch_shutdown`, la simple détention du loquet n'installe aucun handler de processus et n'a pas d'effet de bord global.

## Contrôle dynamique

Chaque point d'entrée remette un `CtlHandle` clonable au réseau virtuel. Les tâches aval peuvent ajouter ou retirer des adresses et routes IPv6 virtuelles, ou ajuster le MTU, pendant que l'appareil tourne.

Le handle soumet une commande et attend que le cœur de contrôle l'applique : sans verrouillage, la commande est déplacée et non copiée ; la file n'est allouée qu'en cas de croissance.

- Un handle créé pour une exécution déjà terminée retourne immédiatement `Closed`.
- Un handle créé alors qu'aucun runner ne détient encore le service de contrôle attend la prochaine exécution, car c'est à ce moment que le cœur de contrôle existe et traite les commandes.
- Le service de contrôle ferme la génération en cours à la fin de l'exécution et ouvre une nouvelle génération vide ; une soumission en retard dans une course obtient donc `Closed` plutôt qu'une réponse indéfinie.

## Démonstration d'utilisation

### Réseau virtuel personnalisé et contrôle dynamique

Implémenter `Vnet` pour traiter les paquets IPv6 provenant du noyau, et ajouter/supprimer des adresses et routes ou ajuster le MTU à l'exécution via `CtlSink` :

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
    // Écrit l'adresse IPv6 virtuelle initiale au montage.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Ajoute la marque d'encapsulation dans la réserve de pied sur place, sans déplacer les données utiles.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Au premier paquet, ajoute adresse, route et MTU en une seule passe ; les lots suivants ne répètent pas les appels système.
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

Exemple exécutable complet dans `examples/echo_mock.rs`.

### Exécution locale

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

`MockTunPair` réside dans `itun::mock` et n'est pas réexporté à la racine de la crate ; `CtlServer`, `serve_local` et `run_pinned_with_stop` s'importent directement de la racine `itun`.

### Délexage multi-réseaux virtuels sur une carte unique

Le module `mux` (activé par défaut) utilise `ClaimTable` pour valider les chevauchements de préfixes et diffuser les incréments de contrôle minimaux, puis distribue vers le réseau virtuel correspondant via `MuxRouter` selon le cache de flux :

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
  // Le troisième paramètre est le MTU propre de l'appareil : utilisé pour restaurer quand le dernier réseau ayant déclaré un MTU se détache.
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

Exemple complet dans `examples/mux_demo.rs`.

## API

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

Piloter une file et un réseau virtuel sur le cœur courant. Vérifie d'abord que `Vnet::spec` est supportable par les blocs du pool, monte le réseau, entrecroise TX/RX, exécute `on_detach` après arrêt ou erreur. Une échec de la boucle est signalé en priorité, sinon l'échec de détachement.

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

Exécution épinglée par cœur selon `queue_cnt`, un réseau virtuel par cœur. `Placement` choisit les CPU, en privilégiant par défaut les cœurs physiques de performance. Sans source de stop, le retour n'intervient qu'en cas d'erreur de l'appareil ou à la fin des cœurs de travail en distribution.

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

Identique à `run_pinned`, mais chaque cœur reçoit un futur de stop ; la complétion de n'importe lequel diffuse l'arrêt et se termine par `Ok(())`. Le nombre de cœurs, la topologie et la géométrie sont vérifiés avant l'ouverture de l'appareil.

### `CtlServer::new`

Encapsule un handle de contrôle d'appareil synchrone déjà ouvert. Un seul instance de service par cœur d'appareil.

### `CtlServer::handle`

Crée un `CtlHandle` pointant vers la génération de contrôle courante. Après la fin de l'exécution, la soumission via ce handle retourne `Closed` ; un handle créé avant le démarrage attend la prochaine exécution.

### `CtlServer::ctl`

Emprunte le handle synchrone de l'appareil détenu par le service ; utilisable pour la configuration avant exécution ou la relecture après exécution.

### `CtlHandle`

Implémente `CtlSink`, `'static + Send + Sync + Clone`. `submit` envoie la `CtlCmd` dans la file sans verrouillage et se complète une fois la commande appliquée par le cœur de contrôle ; les méthodes raccourcies pour adresses, routes et MTU sont fournies par `CtlSink`.

### `stop::ctrl_c`

Attend le premier Ctrl+C et, sous Unix, simultanément `SIGTERM`. Sert de fabrique pour `run_pinned_with_stop` ou de futur de stop pour `serve_local`. En l'absence de backend de signaux disponible, reste en suspens permanent.

### `open_plat`

Ouvre l'appareil pour la plateforme cible et renvoie `(PlatCtl, Vec<PlatQueue>)`. Sous Linux, l'interface est amorcée ; sous macOS, les files sont d'abord ouvertes puis le plan de contrôle est établi par son nom ; sous Windows, un adaptateur et une session Wintun sont ouverts ou créés.

### `PlatCtl` / `PlatQueue`

Types de handle de contrôle et de file de plateforme choisis à la compilation : `LinuxTunCtl` / `LinuxTunQueue` sous Linux, `MacTunCtl` / `MacTunQueue` sous macOS, `WinTunCtl` / `WinTunQueue` sous Windows. Ils implémentent respectivement `TunCtl` et `TunQueue<Batch = PktBatch>`.

### `Error`

Erreurs de la couche de façade : `Tun(TunError)` pour un échec de contrat, `Io(std::io::Error)` pour un échec OS du runtime ou de l'appareil.

### `Result`

`Result<T>` est un alias de `std::result::Result<T, Error>` ; utilisé par `serve_local`, `run_pinned` et `run_pinned_with_stop`.

## Fonctionnalités optionnelles

- `mux` (par défaut) : réexporte `itun_mux` en tant que `itun::mux`, permettant à une seule carte de porter plusieurs réseaux virtuels.
- `mock` : réexporte `itun_mock` en tant que `itun::mock`, fournissant un dispositif de test sans privilèges. `MockTunPair` n'est importable que d'ici.
- `hot` : réexporte `elev` tel quel ; réexporte `hotup` en tant que `itun::hot` et `hotup::abi` en tant que `itun::abi`, pour l'élévation de privilèges, les services système et la mise à jour à chaud de bibliothèques partagées et d'exécutables.
- `full` : active `mux`, `hot` et `mock` simultanément.

## Détails des benchmarks de performance

${ ./bench/detail.md }
