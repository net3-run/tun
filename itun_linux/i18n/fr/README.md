# itun_linux

Backend TUN natif pour Linux, multiqueue et accéléré par offload.

`IFF_MULTI_QUEUE` associe un descripteur de file distinct à chaque cœur, `IFF_VNET_HDR` permet de lire et d’écrire sur place l’en-tête d’offload virtio dans la zone réservée en tête de paquet, et `AF_NETLINK` gère nativement les adresses IPv6 et les routes.

Adapté à la création sous Linux de réseaux overlay ou de programmes de transfert avec une file exclusive par cœur, nécessitant les offloads GSO/GRO et une faible surcharge des appels système.

## Évaluation des performances

${ ./bench.md }

## Fonctionnalités principales

### Périphérique et files d’attente

`LinuxTun::open` crée une interface TUN et renvoie un handle de contrôle ainsi que les files d’attente ouvertes selon le nombre configuré. La première file crée l’interface, à laquelle le noyau attribue un nom, et les autres files se rattachent à cette même interface ; le nombre de files est limité à 256.

Lorsque `vnet_hdr` est activé, chaque file lit et écrit un `virtio_net_hdr` de 10 octets dans la zone réservée en tête de paquet ; la réserve d’en-tête doit donc être d’au moins 10 octets.

Les capacités d’offload sont négociées à l’ouverture du périphérique :

- Les capacités `TUN_F_CSUM`, `TUN_F_TSO6` et `TUN_F_USO6` sont demandées.
- Si un ancien noyau refuse `TUN_F_USO6`, seul l’offload TCP est conservé et le périphérique peut toujours s’ouvrir normalement ; `LinuxTunCtl::udp_gso` indique si l’offload de segmentation UDP est disponible.
- Lorsque `vnet_hdr` est désactivé, le masque d’offload du périphérique est mis à zéro afin d’éviter qu’une interface persistante ne reprenne la configuration du processus précédent.

À l’ouverture, `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` limite la taille maximale d’agrégation du périphérique à “bloc du pool − réserve d’en-tête − réserve de queue”, afin d’éviter qu’une lecture agrégée proche de 64 Kio ne puisse être stockée. Si un ancien noyau n’accepte pas cet attribut, l’étape est ignorée : seul un agrégat très proche de la limite est perdu, sans incidence sur l’ouverture.

### Réception des paquets

Les descripteurs de file sont ouverts avec `O_NONBLOCK`. Chaque réception tente une lecture non bloquante ; si la file est vide, le descripteur est confié à `wait_raw_fd` de `hio`, puis la lecture reprend une fois celui-ci prêt, sans polling actif.

Lorsque `vnet_hdr` est activé, un `readv` en deux segments est utilisé : le premier lit directement dans la zone réservée en tête de paquet, tandis que le second utilise un tampon de débordement réutilisable de 64 Kio. Un super-paquet GSO dépassant le premier iovec n’est copié qu’une fois dans un bloc du pool capable de le contenir, puis soumis normalement.

Après réception d’un paquet :

- L’en-tête virtio est décodé et les 10 octets de cadrage sont retirés ; les trames impossibles à analyser sont directement abandonnées.
- Les paquets comportant un descripteur GSO sont divisés en segments ordinaires selon la géométrie de la file ; en cas d’échec, les segments déjà ajoutés sont annulés.
- Pour les paquets `needs_csum`, la somme de contrôle est complétée sur place et le marqueur est effacé.
- Un filtrage local au lien/multidiffusion est appliqué selon l’adresse de destination, puis le hachage de flux est calculé.

Une file qui vient de recevoir un paquet effectue quelques tentatives immédiates supplémentaires avant de se suspendre, afin de réduire l’aller-retour d’ordonnancement encouru à chaque lot ; une file inactive se suspend dès la première lecture à vide.

En l’absence du runtime `hio`, la file renvoie `NotSupported` sans provoquer de panic.

### Émission des paquets

Lorsque `vnet_hdr` n’est pas activé, `wire_ready` réécrit d’abord les paquets GSO et ceux dont la somme de contrôle reste à compléter en paquets ordinaires directement transmissibles.

Lorsque `vnet_hdr` est activé :

- Les descripteurs invalides que le noyau rejetterait sont d’abord éliminés, afin qu’un seul paquet ne fasse pas échouer tout le cycle d’écriture.
- Lorsqu’un lot contient au moins deux paquets, ceux d’un même flux sont fusionnés : les petits segments forment un super-paquet, que le noyau segmente en une seule opération.
- La fusion UDP n’est activée qu’après la négociation réussie de `TUN_F_USO6`.
- Chaque paquet est écrit avec `writev` au moyen d’un en-tête tampon résident de 10 octets, sans modifier le paquet d’origine.

L’émission est suspendue en attente de disponibilité en écriture lorsqu’elle rencontre `EAGAIN`. Une écriture partielle indique que certains octets ont déjà été transmis ; le paquet est alors abandonné avec l’erreur et aucune nouvelle tentative n’est effectuée.

### Plan de contrôle

`LinuxTunCtl` ajoute et supprime des adresses IPv6 et des routes statiques via `AF_NETLINK` natif, sans appeler `ip` ni `ifconfig`.

- Lors de l’ajout d’une adresse, `IFA_F_NODAD` est activé afin d’éviter le délai de détection des adresses dupliquées.
- Les instantanés des adresses et des routes sont actualisés à l’ouverture, à l’activation ou à la désactivation de l’interface et en cas de conflit de préfixes ; les ajouts ordinaires sont comptabilisés après confirmation du noyau. Après la suppression d’une adresse, l’instantané des routes est relu, car le noyau dissocie également la source préférée des routes épinglées.
- Une seule forme de préfixe est conservée par adresse ; pour une même adresse, un autre préfixe est d’abord supprimé puis ajouté, et cette suppression efface la source préférée des routes épinglées.
- La métrique `0` est normalisée en priorité `1024`, valeur par défaut du noyau.
- Seules les routes consignées dans l’instantané sont supprimées ; les routes vers la même destination créées par le système ou d’autres processus ne sont pas supprimées par erreur.
- La désactivation des offloads met à zéro le masque du périphérique.

## Utilisation

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Les adresses et les routes ne prennent effet qu’une fois l’interface à l’état up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Si le noyau n’a pas négocié l’offload de segmentation UDP, le côté émission ne fusionne pas les datagrammes UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Chaque file doit être liée à son propre cœur ; cet exemple ne montre que l’appel de réception d’une seule file.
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

Ajout et suppression d’adresses et de routes via le plan de contrôle :

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // La source préférée doit être une adresse déjà déclarée sur cette interface.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Privilèges

L’ouverture de `/dev/net/tun`, l’appel `TUNSETIFF`, la modification de la MTU et des indicateurs de l’interface, ainsi que l’ajout et la suppression d’adresses et de routes via netlink nécessitent `CAP_NET_ADMIN`, ce qui implique généralement une exécution en tant que root.

En cas de privilèges insuffisants, les erreurs du système d’exploitation sont converties en `TunError::PermissionDenied`. Le crate n’élève pas lui-même les privilèges ; si une élévation ou une exécution en service est nécessaire, [elev](https://crates.io/crates/elev) peut être utilisé avec la fonctionnalité `hot` d’`itun`.

## Interface

### `LinuxTun::open`

Crée le périphérique et renvoie `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Une erreur est renvoyée si la configuration est invalide, si le nombre de files dépasse 256, si la réserve d’en-tête ne peut pas contenir l’en-tête virtio, si la géométrie dépasse la taille d’un bloc du pool ou si un appel du système d’exploitation échoue.

### `LinuxTunQueue`

Implémente `TunQueue<Batch = PktBatch>` et fournit `queue_idx`, `recv_batch` et `send_batch`. Chaque file doit être liée à un cœur distinct.

### `LinuxTunCtl::set_up`

Utilise `SIOCGIFFLAGS` / `SIOCSIFFLAGS` pour ne basculer que `IFF_UP`, préserve les autres indicateurs et actualise les instantanés des adresses et des routes.

### `LinuxTunCtl::udp_gso`

Indique si le périphérique accepte `TUN_F_USO6`. L’émission ne fusionne les segments UDP que si le résultat est vrai.

### Implémentation de `TunCtl` pour `LinuxTunCtl`

Fournit `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li` et `norm_route`. La MTU ne peut pas dépasser la valeur fixée à l’ouverture ; les suppressions d’adresses et de routes s’appuient sur l’identité du périphérique, et une cible déjà absente est considérée comme un succès.

## Dépendances

- [itun_trait](https://crates.io/crates/itun_trait) : files d’attente, plan de contrôle et types d’adresses.
- [itun_pkt](https://crates.io/crates/itun_pkt) : pools, analyse IPv6, sommes de contrôle et GRO/GSO.
- [hio](https://atomgit.com/net3/hio) : attente de disponibilité des descripteurs de fichiers, fournie par la fonctionnalité `watch`.
- [libc](https://crates.io/crates/libc) : ioctl TUN et appels système netlink.

## Détail de l’évaluation des performances

${ ./bench/detail.md }
