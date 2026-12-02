# itun_trait

Couche de contrat du plan de données et du plan de contrôle pour une carte réseau virtuelle purement IPv6.

Les back-ends de plateforme, les moteurs de traitement de paquets et les réseaux virtuels de niveau supérieur ne dépendent que des types et traits définis ici, chaque couche n'ayant donc qu'à les implémenter une seule fois, sans savoir si le support est Linux TUN, macOS `utun`, Wintun ou un périphérique simulé en mémoire.

Ce crate ne détient ni périphérique, ni buffer, ni exécuteur, et n'impose pas non plus la manière dont un réseau virtuel adresse ses pairs.

Toutes les méthodes asynchrones renvoient un `impl Future` nu, avec une liste de capture explicite `use<..>`, sans `dyn`, future boîte ou contrainte `Send` : l'exécuteur occupe un cœur par thread, et un future peut détenir un emprunt `!Send` sur toute sa durée.

## Capacités principales

### Paquets et lots sans copie

`TunPkt` réserve un espace écriture avant et après la charge utile : les en-têtes d'encapsulation, le nonce AEAD et l'étiquette d'authentification sont lus/écrits in situ, les octets de charge utile ne sont jamais déplacés.

`TunBatch` porte les paquets dans l'ordre d'arrivée et réutilise le vecteur sous-jacent ; le chemin d'envoi appelle directement `alloc_one` pour allouer depuis le pool auquel le lot appartient, sans toucher au pool lui-même.

### File asynchrone

`TunQueue` offre une communication par lots. La réception s'ajoute au lot fourni par l'appelant et renvoie le nombre d'ajouts ; `Ok(0)` signifie qu'aucun paquet n'est disponible. L'annulation du future de réception doit laisser le lot inchangé, car l'exécuteur le met en concurrence avec le signal d'arrêt.

L'envoi renvoie le nombre d'entrées réellement consommées par le périphérique, les entrées restantes étant reportées au tour suivant. Le back-end peut fusionner les paquets d'un même flux, le renvoyé peut donc être inférieur au nombre de paquets transmis. Un échec d'envoi peut signifier une consommation partielle ; l'appelant ne peut que jeter le lot entier, sans réessai, pour éviter une remise en ligne en double.

### Plan de contrôle

`TunCtl` est un gestionnaire synchrone sur le cœur du périphérique, `CtlSink` est une soumission asynchrone tenable sur n'importe quel cœur, et `CtlCmd` est le jeu d'instructions commun : ajout/suppression d'adresses, ajout/suppression de routes, synchronisation du tableau complet et ajustement du MTU.

- Une adresse ne conserve qu'un seul préfixe ; la suppression agit par identité d'adresse, une entrée déjà inexistante étant considérée comme un succès.
- Un préfixe de destination géré ne conserve qu'une seule route ; la suppression agit par identité, une entrée déjà absente étant également considérée comme un succès.
- Les lignes créées par le système lui-même ne sont pas supprimées par les suppressions dérivées du snapshot ; les ajouts/suppressions ordinaires ne modifient pas non plus les lignes système.
- `sync_addr_li` et `sync_route_li` réalisent une réconciliation machine entière : comparaison par adresse ou préfixe de destination, seuls les deltas sont transmis. En cas de répétition d'une même adresse, la dernière occurrence l'emporte ; changer de préfixe équivaut à une suppression plus un ajout.
- La comparaison des routes passe par `norm_route` des deux côtés. L'implémentation par défaut masque le préfixe de destination sur l'adresse réseau et réduit une source préférée non spécifiée à `None` ; Linux réduit en outre le metric `0` à la priorité par défaut du noyau `1024`, de sorte que `metric: 0` sur Linux signifie priorité par défaut, et non joker. L'implémentation doit être idempotente, et `add_route`, `del_route`, `route_li` doivent utiliser la même forme.

### Snapshot du plan de contrôle

`CtlCache` conserve les adresses et routes installées sur un périphérique, permettant à `TunCtl::addr_li` et `TunCtl::route_li` de ne pas relire le noyau à chaque appel.

Il ne maintient que le snapshot et les règles d'identité ; les appels système, l'idempotence errno et les formes normalisées par plateforme restent côté back-end :

- Une adresse ne conserve qu'un seul préfixe ; la suppression agit par identité d'adresse et efface toutes les formes de préfixe de cette adresse.
- Par défaut, un préfixe de destination ne conserve qu'une route ; sur Linux, les routes gérées sont distinguées par préfixe de destination plus metric, tandis que macOS, Windows et les périphériques simulés dédoublonnent par préfixe de destination.
- Lors d'un remplacement par le tableau complet du noyau, seuls les doublons exacts sont éliminés ; les routes multiples de même destination mais de metric différent restent donc visibles dans le noyau jusqu'à ce que le back-end supprime les lignes obsolètes.
- Après suppression d'une adresse, les routes qui s'y rattachent n'ont que leur source préférée vidée ; la ligne elle-même est conservée.

### Cycle de vie du réseau virtuel

`Vnet` définit quatre phases : montage, réception, poll d'envoi et démontage. Le gestionnaire de contrôle est passé par appel et non stocké dans le réseau, ce dernier ne pouvant donc détenir de gestionnaire dont la durée de vie excèderait celle du périphérique.

Les réservations d'en-tête, de queue et le MTU déclarés dans `VnetSpec` ne peuvent excéder les valeurs configurées de `TunCfg`. La géométrie du buffer de réception est déterminée par le périphérique ; `run_pinned` refuse une déclaration plus large avant l'ouverture du périphérique, tandis que `serve_local` n'ayant pas de `TunCfg` à comparer, la responsabilité incombe à l'appelant.

### Description de paquet et types d'adresse

`PktMeta` est fixe et ne dépasse pas 16 octets ; il porte le hash de flux, le `NetId`, la taille de segment GSO, la position de la somme de contrôle et son état. Les paquets GSO se répartissent en trois états : sans offload et somme de contrôle complète, sans offload mais somme de contrôle à compléter, avec offload de segmentation ; lorsqu'un offload est présent, le créneau de somme de contrôle est déduit du type d'offload, `needs_csum` n'étant plus l'autorité de référence.

`Ipv6Cidr` conserve les bits hôtes au moment de la construction, car la déclaration d'adresse doit être transmise telle quelle au noyau ; seuls `network` et `Ipv6Route::masked` traitent le réseau masqué comme identité. `is_claimable` ne vérifie que l'adresse, refusant les adresses de liaison locale, multicast, de boucle et non spécifiées ; la longueur du préfixe est jugée par l'appelant, le back-end renvoyant uniformément `NotSupported` pour ces déclarations.

Le champ `pref_src` de `Ipv6Route` est effectif sur Linux et macOS ; la ligne de transfert avant de Windows ne possède pas ce champ, qui ne participe qu'aux deltas de cache ; le `metric` est effectif sur Linux et Windows, le message de routage macOS ne le portant pas, il ne participe également qu'aux deltas de cache.

Les valeurs par défaut de `TunCfg` suffisent à ouvrir directement une carte IPv6 monofile : MTU 1500, réservation d'en-tête de 128 octets, réservation de queue de 32 octets, filtrage du bruit de liaison locale et multicast, `vnet_hdr` activé. Le nom est limité à 15 octets de lettres, chiffres, `_`, `-`, `.`, sans pouvoir se terminer par un point ou un espace.

## Implémentation minimale

Implémenter un réseau qui ne fait que vider le lot de réception et qui déclare une adresse au montage :

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Écriture de l'adresse IPv6 virtuelle au montage ; en cas d'échec, l'exécution est interrompue.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Le lot est réutilisé ; si le réseau doit conserver un paquet, il doit le copier lui-même.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Renvoie 0 s'il n'y a pas de paquets à envoyer ; le chemin d'envoi attend le prochain événement du périphérique pour repoller.
    Ok(0)
  }
}
```

## Interfaces

### `Vnet`

Point d'entrée unique du cycle de vie du réseau. `on_attach` et `on_detach` réussissent par défaut ; `on_tun_rx` et `poll_tun_tx` doivent être implémentés. L'exécuteur poll en parallèle la réception et `poll_tun_tx` ; si la réception termine d'abord, le future d'envoi est abandonné, ce qui permet au réseau de mettre des paquets dans le lot à l'avance, mais chaque paquet déjà dans le lot doit pouvoir être envoyé individuellement.

### `VnetSpec`

Déclare les réservations d'en-tête, de queue et la longueur maximale de paquet requises par le réseau. Les valeurs par défaut sont identiques à `TunCfg`.

### `TunQueue`

File du périphérique. `recv_batch` ne peut être annulé que durant l'attente de paquet ; `send_batch` ne garantit pas la sécurité de l'annulation, il est simplement jeté lors du démontage du périphérique.

### `TunCtl`

Gestionnaire de contrôle synchrone. `apply_cmd` distribue `CtlCmd` vers les méthodes concrètes ; `sync_addr_li` et `sync_route_li` fournissent une réconciliation minimale par deltas ; `norm_route` définit la forme sous laquelle le périphérique stocke les routes.

### `CtlSink`

Soumission de contrôle asynchrone. `submit` soumet une instruction et se résout une fois appliquée par le périphérique ; les autres méthodes sont des raccourcis vers les opérations homonymes de `TunCtl`. La synchronisation du tableau complet réconcilie l'ensemble du périphérique ; lorsque plusieurs réseaux partagent un même périphérique, il faut ajouter/supprimer une à une.

### `CtlCache`

Snapshot d'adresses et de routes partagé entre back-ends. `addr_li` / `route_li` renvoient une liste en lecture seule triée et dédoublonnée ; `replace_addr_li` / `replace_route_li` remplacent par le tableau complet du noyau ; `record_addr` / `forget_addr` maintiennent un préfixe par identité d'adresse, `addr` renvoie la première forme de cette adresse, `contains_addr` teste si une forme exacte existe ; `record_route` / `forget_route` maintiennent une route par préfixe de destination, `record_route_at` / `forget_route_at` servent sur Linux à distinguer par préfixe de destination plus metric ; `route_other_metric` cherche les lignes anciennes de même destination mais de metric différent ; `clear_pref_src` vide la source préférée des routes rattachées après suppression d'une adresse. Les appels système et le traitement errno ne relèvent pas de ce type.

### `CtlCmd`

Enumération des instructions de contrôle : `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Interface d'édition in situ des en-têtes et queues d'un paquet. Chaque opération réussit ou laisse le paquet inchangé : en cas de réservation insuffisante, renvoie `false` ou `None`, sans tronquer la charge utile.

### `TunBatch`

Conteneur de lot ordonné : `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` sert à retirer les paquets de tête déjà reçus par le périphérique.

### `TunCfg`

Configuration du périphérique. `validate` vérifie avant ouverture le MTU minimal, un nombre de files non nul et la légitimité du nom d'interface ; la plateforme peut tout de même refuser une valeur acceptée par ce type, le rapport étant fait par le back-end concret.

### `Ipv6Cidr`

Adresse avec longueur de préfixe. Prend en charge `FromStr` : une adresse nue est analysée en `/128`, `addr/prefix` en le préfixe correspondant ; un préfixe supérieur à 128 renvoie `InvalidCidr`. `is_claimable` détermine si l'adresse peut être déclarée.

### `Ipv6Route`

Préfixe de destination, source préférée et metric. `masked` masque la destination sur l'adresse réseau et réduit une source préférée non spécifiée à `None`.

### `NetId`

Identifiant de réseau virtuel, porté dans `PktMeta` avec le paquet, permettant au répartiteur de distinguer les réseaux sans réanalyser la charge utile.

### `TunError`

Erreur unifiée du contrat. Le back-end mappe les échecs du système d'exploitation vers les variantes sémantiques `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`, etc. ; les erreurs non classifiables restent `Io`.
