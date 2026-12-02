# itun_mac

Backend de contrôle BSD natif et envoi/réception vectoriel par lots pour `utun` macOS.

Via un seul appel système `recvmsg_x` / `sendmsg_x` de XNU, jusqu'à 64 paquets sont transférés ; deux segments `iovec` séparent l'en-tête de 4 octets de famille de protocole de la charge utile IPv6, et le chemin de réception ne déplace ni ne remet à zéro la charge utile.

Le plan de contrôle utilise directement les `ioctl` BSD et les messages de routage `PF_ROUTE`, sans lancer de processus `ifconfig` ou `route`.

## Évaluation des performances

${ ./bench.md }

## Fonctionnalités clés

### Envoi/réception par lots

Un socket de contrôle `utun` n'est qu'une seule file, quelle que soit le nombre de files configurées ; en cas de besoin multicœur, la couche supérieure effectue un fan-out par hachage de flux sur cette file unique.

`MacTunQueue` détecte au moment de l'ouverture les symboles privés `recvmsg_x` et `sendmsg_x` :

- Quand les symboles sont disponibles, un seul appel déplace jusqu'à 64 paquets.
- Si la sandbox masque les symboles, repli automatique vers un `recvmsg` / `sendmsg` par paquet.

Les slots de réception préallouent des paquets du pool ; le deuxième iovec pointe directement vers la charge utile du paquet, le premier vers une zone tampon de 4 octets pour la famille de protocole. Une fois l'écriture du noyau terminée, seule la longueur effective est transmise, sans copie ni remise à zéro.

À l'envoi, chaque slot rétablit le marqueur de famille IPv6 puis envoie via deux segments iovec ; un tour de réception écrase ces slots tampon, d'où une réécriture à chaque envoi.

Les files vides sont suspendues via l'attente de prérêtat kqueue de `hio` ; les files ayant récemment reçu des paquets effectuent d'abord quelques réimmédiates avant suspension. Sans le runtime `hio`, `NotSupported` est retourné.

La longueur de trame admissible par un slot de réception est déterminée par la taille du bloc pool moins les réservations d'en-tête et de pied ; `mtu_bound` peut donc être inférieur à la taille du bloc ; les trames dépassant cette limite ne sont pas acceptées.

### Plan de contrôle

`MacTunCtl` gère l'activation/désactivation de l'interface, le MTU, les adresses IPv6 et le routage :

- Les drapeaux d'interface et le MTU passent par `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Les adresses passent par `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, avec `IN6_IFF_NODAD` à l'ajout.
- Le routage passe par `RTM_ADD` / `RTM_DELETE` sur le socket `PF_ROUTE`.

Un changement de préfixe d'adresse supprime d'abord l'ancienne forme avant d'ajouter la nouvelle, car Darwin accepte un alias secondaire mais conserve l'ancien masque. La suppression d'adresse ne réécrit pas les lignes de routage du noyau, elle retire uniquement la source préférée l'associant dans le snapshot : le noyau conserve la ligne et laisse le système choisir une autre adresse source, réécrire risquerait au contraire de supprimer la route.

Lors d'un changement de préfixe d'adresse, la route l'associant est d'abord capturée, puis réinstallée après le rétablissement de l'adresse :

- Échec de suppression : le snapshot est basculé en forme sans source.
- Suppression réussie mais réajout avec source en échec : tentative de réajout d'une route sans source pour éviter un trou noir vers la destination ; cette entrée n'est retirée du snapshot que si ce repli échoue également.

Le snapshot de routes ne conserve qu'une entrée par préfixe de destination, car le socket de routage matche par destination plus masque. Un `EEXIST` à l'ajout indique qu'une route existante détient déjà ce préfixe, mais pas nécessairement installée par ce handle, d'où son exclusion du snapshot ; la suppression ne transmet que les destinations consignées dans le snapshot, évitant de supprimer les routes propres à l'hôte.

## Utilisation

Le noyau attribue le nom de l'unité `utun` ; on ouvre donc d'abord la file pour obtenir le nom, puis on transmet au plan de contrôle le nom, le MTU et la limite admissible par la file :

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Le plan de contrôle applique d'abord le MTU et active l'interface.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

L'envoi/réception de paquets est identique à celui des autres backends :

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

## Permissions

La création du socket de contrôle `utun`, la modification des drapeaux et du MTU, ainsi que l'ajout/suppression d'adresses et de routes, nécessitent des privilèges root.

En cas de privilèges insuffisants, l'erreur est mappée en `TunError::PermissionDenied`. Le crate ne s'élève pas lui-même ; pour exécuter en tant que service système ou élever les privilèges, il peut être utilisé conjointement avec la fonctionnalité `hot` de `itun` et [elev](https://crates.io/crates/elev).

## Interface

### `MacTunQueue::open`

Ouvre une file `utun` selon `TunCfg`. Un nom vide ou `utun` laisse le noyau attribuer l'unité ; `utun<N>` demande l'unité spécifiée. Une configuration invalide, une géométrie de réception incompatible avec le bloc pool, ou un échec de configuration du socket retournent une erreur ; un échec de réglage des buffers n'affecte pas l'ouverture.

### `MacTunQueue::name`

Retourne le nom d'interface attribué par le noyau.

### `MacTunQueue::mtu_bound`

Retourne le MTU maximal recevable compte tenu du bloc pool actuel et des réservations. Le plan de contrôle l'utilise pour rejeter les MTU qui seraient tronqués à la réception.

### `MacTunCtl::open`

Ouvre le plan de contrôle, applique le MTU et active l'interface. `max_mtu` est généralement passé via `queue.mtu_bound()` ; un MTU inférieur au minimum IPv6 renvoie `InvalidMtu`, supérieur à la limite renvoie `NoSpace`.

### Implémentation de `TunCtl` pour `MacTunCtl`

Fournit `name`, `if_idx`, `mtu`, `set_mtu`, ajout/suppression et lecture d'adresses et de routes. La suppression des adresses et des routes est idempotente ; les routes sont matchées par destination.

## Dépendances

- [itun_trait](https://crates.io/crates/itun_trait) : files, plan de contrôle et types d'adresses.
- [itun_pkt](https://crates.io/crates/itun_pkt) : pool, analyse IPv6, sommes de contrôle et fragmentation.
- [hio](https://atomgit.com/net3/hio) : attente de prérêtat kqueue fournie par la fonctionnalité `watch`.
- [libc](https://crates.io/crates/libc) : socket de contrôle, ioctl et messages de routage Darwin.

## Détail de l'évaluation des performances

${ ./bench/detail.md }
