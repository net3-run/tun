# itun_win

Backend de contrôle Windows Wintun avec anneau mémoire partagée et IP Helper.

Chargement dynamique de `wintun.dll`, intégration des événements de lecture au mécanisme de paquets d'attente IOCP de `hio`, et copie nécessaire entre l'anneau partagé et les paquets du pool.

Le plan de contrôle appelle IP Helper par LUID d'interface, configure le MTU, désactive la détection d'adresses en double et gère les adresses et routes IPv6.

## Évaluation des performances

${ ./bench.md }

## Capacités principales

### Liaison dynamique Wintun

`Wintun` charge la bibliothèque et résout tous les points d'entrée lors de la première utilisation ; le chemin chaud n'invoque que des pointeurs de fonction.

Ordre de chargement par défaut :

1. Le chemin spécifié par la variable d'environnement `ITUN_WINTUN_DLL`.
2. `wintun.dll` situé dans le même répertoire que le fichier exécutable.
3. Ordre de recherche système par défaut.

Les deux premières étapes sont exécutées en priorité afin d'éviter qu'un élément `PATH` malveillant ne s'empare de la DLL par simple nom de fichier ; pour éviter totalement la recherche par défaut, le déploiement doit définir la variable d'environnement ou placer la DLL à côté de l'exécutable.

Si un adaptateur homonyme existe déjà, il est ouvert directement, sinon créé ; le GUID de l'adaptateur est dérivé du nom, ce qui garantit une identité stable après redémarrage.

Wintun n'a qu'une paire d'anneaux partagés par adaptateur ; quel que soit le nombre configuré dans `queue_cnt`, seule une file est ouverte, le fan-out multi-cœurs étant géré par la couche supérieure via hachage par flux. Un adaptateur n'autorise qu'une seule session ; si un autre process tente d'ouvrir un adaptateur homonyme, `AlreadyExists` est renvoyé.

### Réception des paquets

`WinTunQueue` prélève les paquets de l'anneau de réception, les analyse, filtre IPv6, copie dans les paquets du pool puis libère immédiatement le créneau de l'anneau.

Quand l'anneau est vide, l'événement read-wait de la session est confié au pont de paquets d'attente IOCP de `hio`, sans occuper de thread de polling. Les événements synchrones ne signalent ni rupture ni erreur ; le délai d'attente est donc plafonné à 1 seconde. La prochaine réception transforme un adaptateur disparu en `ERROR_HANDLE_EOF`, évitant tout blocage indéfini.

Une seule réception traite au plus 64 tours, afin d'éviter qu'une tempête de filtrage n'occupe un cœur entier ; l'attente ne se déclenche que si aucun paquet n'a encore été obtenu au tour courant, sinon le renvoi à l'appelant est immédiat.

### Émission des paquets

Wintun ne prend pas en charge le découpage ni l'offload de somme de contrôle ; avant l'envoi, `wire_ready` décompose les super-paquets GSO en segments normaux et complète les sommes de contrôle.

Ensuite, pour chaque paquet, un créneau de l'anneau d'émission est réservé, la charge utile est copiée puis soumise :

- Quand l'anneau est plein, on cède plusieurs fois la main pour laisser au thread de l'adaptateur le temps de vidanger.
- S'il reste plein, les paquets restants sont reportés au tour suivant et le nombre de paquets émis est renvoyé.
- Un paquet à charge nulle est considéré consommé d'office.

En cas d'échec, les paquets préambule déjà soumis sont conservés hors du lot ; l'appelant les supprime pour éviter les doublons lors d'une nouvelle tentative.

### Plan de contrôle

`WinTunCtl` adresse par LUID d'interface ; un renommage d'adaptateur ne redirige pas les commandes vers une autre interface.

À l'ouverture, la ligne d'interface est configurée comme suit :

- `DadTransmits = 0`, les nouvelles adresses n'ont pas à attendre la détection d'adresses en double.
- Désactiver les annonces de routage et la configuration managée/étatique, afin d'éviter que le système n'injecte des adresses que le tunnel supprimera ensuite.
- `NlMtu` utilise la valeur configurée.

Les instantanés des adresses et des routes sont initialisés depuis le noyau à l'ouverture ; la réouverture de l'appareil reste idempotente :

- Lors de l'ajout d'une adresse, si elle existe déjà mais avec un préfixe différent, la ligne existante est lue puis mise à jour avec le nouveau préfixe.
- La suppression d'une adresse inexistante est considérée comme réussie.
- Les routes sont adressées par interface, préfixe de destination et prochain saut ; seules les lignes on-link de `MIB_IPPROTO_NETMGMT` sont installées et supprimées.
- La suppression de route ne concerne que les préfixes de destination enregistrés dans l'instantané, afin d'éviter de supprimer par erreur des lignes créées par d'autres processus après `open`.
- Les lignes créées automatiquement par le système pour les adresses d'interface ne sont ni réécrites ni supprimées.
- Les lignes de transfert Windows ne comportent pas de champ de source préférée ; `pref_src` ne participe qu'au calcul des différences de cache ; la métrique est réécrite à la valeur demandée sur les lignes en conflit.

## Utilisation

Ouvrir depuis l'ordre de recherche par défaut :

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Spécifier le chemin de la DLL :

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Renvoie LibLoad si le chemin n'existe pas ou si la bibliothèque ne peut pas être chargée.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

La réception et l'émission des paquets sont identiques à celles des autres backends :

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Autorisations et déploiement

La création ou l'ouverture d'un adaptateur Wintun, ainsi que la configuration des interfaces, des adresses et des routes IP Helper, requièrent des droits d'administrateur.

`wintun.dll` doit être déployé avec le programme ; un échec de chargement renvoie `Error::LibLoad`, un point d'entrée manquant renvoie `Error::Symbol`. En cas de droits insuffisants, l'état Win32 est mappé sur `TunError::PermissionDenied`.

Le crate ne s'élève pas de privilèges par lui-même et ne désinstalle pas le paquet pilote : le pilote Wintun est une ressource partagée au niveau machine, gérée par le déploiement.

## Interface

### `itun_win::open`

Charge Wintun depuis l'ordre de recherche par défaut, ouvre ou crée l'adaptateur, démarre la session et renvoie `(WinTunCtl, Vec<WinTunQueue>)`. Renvoie une erreur si la configuration est illégale, si la géométrie ne rentre pas dans un bloc du pool, si le chargement de la bibliothèque échoue ou si un appel Win32 échoue.

### `itun_win::open_with_dll`

Identique à `open`, mais charge la DLL depuis un chemin explicite ; renvoie `LibLoad` si le chemin est indisponible.

### `DLL_ENV`

Nom de la variable d'environnement qui permet de préempter le chemin de la DLL, valeur : `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implémente `TunQueue<Batch = PktBatch>`, `queue_idx` est toujours 0. La réception copie dans les paquets du pool ; l'émission découpe puis écrit dans l'anneau partagé.

### `WinTunCtl`

Implémente `TunCtl`, offrant `name`, `if_idx`, `mtu`, `set_mtu`, ajout/suppression et relecture des adresses et des routes. Le MTU ne peut pas dépasser la valeur d'ouverture ; la suppression d'une adresse ou d'une route inexistante est considérée comme réussie.

## Dépendances

- [itun_trait](https://crates.io/crates/itun_trait) : files, plan de contrôle et types d'adresses.
- [itun_pkt](https://crates.io/crates/itun_pkt) : pool, analyse IPv6 et segmentation `wire_ready`.
- [hio](https://atomgit.com/net3/hio) : pont de paquets d'attente IOCP fourni par la fonctionnalité `watch`.
- [windows-sys](https://crates.io/crates/windows-sys) : chargement de Wintun et appels IP Helper.

## Détails de l'évaluation des performances

${ ./bench/detail.md }
