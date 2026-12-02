# itun_mux

Permettre à plusieurs réseaux virtuels indépendants de réutiliser le même périphérique TUN.

Le plan de contrôle prouve d'abord que les préfixes d'adresses et de routes des différents réseaux ne se chevauchent pas, puis comprime chaque modification en un delta minimal ; le plan de données aiguille le trafic par correspondance du préfixe de destination le plus long et verrouille les flux validés dans le réseau correspondant grâce à un cache de flux borné.

Convient aux scénarios où plusieurs réseaux de couverture coexistent sur le même hôte et où l'on souhaite que tout le trafic partage une carte réseau virtuelle unique ainsi qu'une boucle de transmission/réception liée à un cœur dédié.

## Évaluation des performances

${ ./bench.md }

## Capacités fondamentales

### Déclarations mutuellement exclusives

`MuxClaim` décrit les adresses locales, les routes et le MTU qu'un réseau souhaite réserver. Les listes des deux côtés sont traitées comme des ensembles : triées, dédupliquées avant comparaison ; l'ordre fourni par l'appelant n'influe pas sur le delta.

Au sein d'une même déclaration, une adresse ne conserve que le préfixe le plus large et un préfixe de destination ne conserve que la métrique la plus basse ; cela correspond aux entrées que le noyau finit par retenir.

`ClaimTable::upsert` effectue d'abord l'intégralité des validations, puis soumet en une seule passe :

- Les adresses doivent être déclarables ; les adresses de liaison locale, multicast, boucle et non spécifiées renvoient `NotSupported`.
- La source préférée d'une route doit appartenir aux adresses du réseau concerné, sinon `Conflict` est renvoyé. Le noyau délie la source préférée d'une route dès que l'adresse disparaît ; si un autre réseau retire cette adresse, cette déclaration reste définitivement en décalage avec le périphérique et aucun delta ultérieur ne peut la corriger.
- Une nouvelle déclaration ne doit chevaucher ni les adresses ni les préfixes de routes des autres réseaux, sinon `Conflict` est renvoyé ; une déclaration refusée n'est jamais partiellement appliquée.

Un changement de préfixe d'adresse réécrit également les routes qui y sont ancrées, afin que la source préférée soit restaurée une fois l'adresse réinstallée ; si l'adresse est définitivement retirée, les routes du réseau qui y sont ancrées se voient retirer leur source préférée.

### Deltas minimaux et récupération en cas d'échec

`MuxDelta` ne transporte que les entrées réellement modifiées : ajout/suppression d'adresses, ajout/suppression de routes, nouveau MTU minimal, ou le marqueur indiquant que « le dernier réseau ayant déclaré un MTU a quitté ».

`ClaimTable::sync_ctl` rejoue le delta sur le descripteur de périphérique synchrone ; le troisième paramètre est le MTU au moment de l'ouverture du périphérique, utilisé pour le rétablir lorsque le dernier réseau ayant déclaré un MTU part.

- Avant le rejeu, on vérifie que le delta correspond encore à la table courante, y compris le MTU partagé. Si de nouvelles déclarations ont produit des deltas entre-temps, l'ancien delta renvoie `Superseded` et ne ramène pas le périphérique à un état obsolète.
- Les adresses et les routes sont appliquées en premier, le MTU en dernier ; si le périphérique rejette un MTU, cela n'entraîne pas l'échec des adresses et des routes du même delta.
- Les suppressions précèdent les ajouts, si bien qu'une adresse n'apparaît jamais deux fois de façon transitoire ; les entrées déjà présentes sur le périphérique sont ignorées, ce qui rend le rejeu d'un même delta idempotent.
- La suppression d'une adresse efface la source préférée des routes qui y sont ancrées ; c'est pourquoi le snapshot des routes est lu après la phase des adresses, permettant aux ajouts ultérieurs de réécrire la ligne concernée.

Tout échec à une étape marque la table comme nécessitant une réparation. La prochaine modification de déclaration ressignale l'ensemble des entrées actuelles et complète les suppressions inachevées du delta échoué ; sinon les adresses ou les routes d'un réseau retiré resteraient définitivement sur le périphérique.

`ClaimTable::submit` soumet via un `CtlSink` asynchrone en réutilisant le même contrôle de fraîcheur et la même comptabilité des échecs. `MuxDelta::submit` est une entrée de soumission nue destinée aux contextes où aucune table n'est disponible : il ne peut ni comparer le snapshot du périphérique ni vérifier si le delta est encore à jour ; il ne convient qu'aux endroits où l'on n'a pas accès à `ClaimTable`.

### Aiguillage sans verrou

`MuxRouter` construit des buckets de hachage selon la longueur du préfixe et interroge du préfixe le plus long au plus court ; si l'adresse source d'un flux n'est pas contenue dans le préfixe de destination, elle doit en outre appartenir au réseau correspondant.

Les chemins de réception et d'émission ne prennent aucun verrou, ne manipulent aucune variable atomique, n'effectuent aucune allocation sur le tas par paquet et ne passent par aucun tampon intermédiaire :

- `dispatch_rx` sélectionne le réseau d'après l'adresse de destination, vérifie l'appartenance de l'adresse source, écrit dans `PktMeta::net_id`, puis transmet au callback dans l'ordre d'origine.
- `collect_tx` ne vérifie que que l'adresse de destination appartient au réseau émetteur. Les réseaux virtuels sont du code du même processus détenant le descripteur du périphérique ; la contrefaçon d'adresses source n'est pas une frontière que ce niveau peut défendre ; ne vérifier que la destination permet également aux réseaux d'utiliser légitiment des adresses source de liaison locale.

`FlowCache` utilise la paire d'adresses de `itun_pkt::FlowKey` comme clé, sélectionne le groupe via `addr_hash`, adopte une organisation associée à 4 voies avec une limite fixe `FLOW_CACHE_LIMIT` (4096 entrées) ; les entrées expirent après `FLOW_TTL_SEC` (180 s) d'inactivité. Le type est défini par `itun_pkt`, `itun_mux` n'exporte plus de type homonyme. Le vidage complet de la table s'effectue en temps constant grâce à un numéro de génération, sans toucher au tas.

Une mise à jour à chaud sans modification de la liste de préfixes (par exemple un simple ajustement du MTU) préserve le cache de flux ; tout changement de préfixes vide le cache, car le réseau référencé dans le cache ne possède plus nécessairement l'adresse de destination qui l'y avait ancré.

### Façade

`Mux` détient à la fois `ClaimTable` et `MuxRouter`. Une modification de déclaration met à jour simultanément la table de contrôle, les préfixes de routes et le delta, évitant ainsi de n'actualiser que la table en oubliant les routes, ce qui ferait continuer le trafic vers un réseau retiré.

Les deux objets restent utilisables indépendamment : lorsqu'il faut piloter le plan de contrôle et le plan de données depuis des cœurs différents, il suffit de composer directement `ClaimTable` et `MuxRouter`.

## Utilisation

Le flux ci-dessous est identique à `examples/claim_router.rs` : déclarer deux préfixes non chevauchants, vérifier qu'une déclaration en conflit est rejetée, puis aiguiller les paquets vers le réseau correspondant d'après leur préfixe de destination.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Construit un paquet IPv6/UDP ; l'aiguillage ne lit que les adresses et ne vérifie pas les sommes de contrôle de la couche transport.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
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

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} adresses +{} routes ; net_b +{} adresses +{} routes ; MTU effectif={:?} ",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Une adresse ou une route ne peut appartenir qu'à un seul réseau ; une déclaration en chevauchement est refusée avant application.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("Aiguillé vers {net:?}, charge utile de {} octets", pkt.payload().len());
  });
  Ok(())
}
```

Pour appliquer un delta au périphérique, utilisez le descripteur synchrone :

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Le troisième paramètre est le MTU au moment de l'ouverture du périphérique ; il sert à le rétablir lorsque la dernière déclaration de MTU part.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interface

### `ClaimTable::upsert`

Remplace la déclaration complète d'un réseau et renvoie le delta minimal. En cas d'échec de validation, ni la table ni le périphérique ne sont modifiés.

### `ClaimTable::add_addr` / `del_addr`

Ajoute ou retire une adresse à partir de la déclaration existante et renvoie le delta. Si l'adresse est déjà déclarée ou n'existe plus, un delta vide est renvoyé, sans appel système.

### `ClaimTable::add_route` / `del_route`

Ajoute ou retire une route à partir de la déclaration existante et renvoie le delta. La route est d'abord normalisée selon les adresses du réseau avant d'être comparée.

### `ClaimTable::remove`

Retire un réseau et renvoie l'ensemble des adresses et des routes qu'il libère.

### `ClaimTable::claim` / `effective_mtu`

Lit la déclaration courante d'un réseau ainsi que le MTU minimal déclaré par l'ensemble des réseaux montés.

### `ClaimTable::sync_ctl`

Rejoue le delta sur `TunCtl`. Vérifie d'abord la fraîcheur ; en cas d'échec, enregistre l'état de réparation en attente ; le MTU est appliqué en dernier.

### `ClaimTable::submit`

Soumet le delta de manière asynchrone via `CtlSink` ; les validations et la comptabilité des échecs sont identiques à `sync_ctl`.

### `MuxDelta::is_empty`

Détermine si le delta ne contient aucune opération sur le périphérique.

### `MuxDelta::submit`

Soumet directement le delta en l'absence de `ClaimTable` : suppressions d'abord, ajouts ensuite, MTU en dernier. La fraîcheur ne peut être vérifiée ; la convergence d'une soumission en double repose uniquement sur l'idempotence des opérations périphérique.

### `MuxRouter::upsert`

Installe ou remplace les préfixes de destination détenus par un réseau. La liste de préfixes est comparée après normalisation ; seuls les changements de liste déclenchent la reconstruction des buckets et le vidage du cache de flux.

### `MuxRouter::remove`

Retire le réseau et vide les flux qui y sont ancrés.

### `MuxRouter::dispatch_rx`

Correspondance par préfixe de destination le plus long, vérification de l'appartenance de l'adresse source, écriture dans `net_id` puis passage au callback. Les paquets sans correspondance ou dont la source n'appartient pas au réseau sont rejetés.

### `MuxRouter::collect_tx`

Regroupe les paquets dont l'adresse de destination appartient à `net` dans le lot de sortie de la carte réseau, écrit `net_id` ; les autres paquets sont rejetés.

### `MuxRouter::flow_len`

Renvoie le nombre de flux actuellement ancrés, utile pour observer la turbulence du cache.

### `FlowCache::get` / `insert`

Interface publique de lecture et d'écriture du cache, type de clé issu de `itun_pkt` :

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Clé ne contenant que la paire d'adresses ; les autres champs relèvent de l'implémentation interne de itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` ne renouvelle pas l'horodatage ; `insert`, lorsqu'un groupe est plein, écrase l'entrée expirée ou la plus ancienne.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` met à jour à la fois la table de déclarations et les préfixes de routes ; en cas de refus, les deux moitiés restent intactes.

## Dépendances

- [itun_trait](https://crates.io/crates/itun_trait) : adresses, routes, `TunCtl`, `CtlSink` et `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt) : parsing IPv6, lots de paquets et clé de cache de flux `FlowKey`.
- [ihash](https://crates.io/crates/ihash) : hachage des tables de préfixes et du cache de flux.
- [coarsetime](https://crates.io/crates/coarsetime) : horloge à grains grossiers pour le cache de flux.

## Détails de l'évaluation des performances

${ ./bench/detail.md }
