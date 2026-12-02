# itun_pkt

Moteur de pool de paquets, d'analyse d'en-têtes, de filtrage de bruit, de sommes de contrôle et de GRO/GSO destiné aux cartes réseau virtuelles purement IPv6.

Le back-end de plateforme l'emploie pour le traitement des paquets en réception et en émission, et le réseau virtuel l'exploite pour l'encapsulation et le fractionnement ; les deux côtés partagent la même géométrie de tampon, ce qui évite tout déplacement ou effacement de la charge sur les chemins critiques.

Pool mémoire mononucléaire basé sur [hio_buf](https://crates.io/crates/hio_buf), avec allocation par tranches de blocs alignés sur page.

## Évaluation des performances

${ ./bench.md }

## Capacités principales

### Tampons sans effacement

`PktPool` restreint `hio_buf::BufPool` à quatre classes de taille adaptées aux paquets ; un appel unique à `alloc_one` suffit pour l'allocation.

`PktBuf` enregistre le début de la charge, sa longueur et l'intervalle initialisé `init_lo..init_hi`. Les nouveaux blocs ne sont pas effacés ; les limites correspondantes ne sont complétées que lorsqu'une API doit exposer des octets non initialisés sous forme de `&[u8]`, de sorte que le chemin de réception ne génère aucun trafic d'effacement.

Les réservations d'en-tête et de pied sont des décalages de pointeur : les modifications via `push_head` / `pull_head` et `push_tail` / `pull_tail` ne déplacent pas la charge, et `spare_head_mut` et `spare_tail_mut` écrivent directement dans la zone de réservation avant le commit.

Par défaut, 128 octets de réservation d'en-tête, 32 octets de réservation de pied, et un lot de 64 slots préalloués. `block_byte` renvoie la taille du bloc de pool dans lequel la géométrie donnée se situe, `block_cap` renvoie la capacité de charge de ce bloc après déduction des réservations d'en-tête et de pied, `cfg_fits_block` détermine si la géométrie de réception tient dans le bloc de pool maximal (en incluant l'en-tête IPv6 de longueur fixe), et `max_block_byte` donne la limite du bloc de pool.

### Analyse et filtrage

`Ipv6View::parse` effectue un contrôle de limites sur l'en-tête IPv6 de longueur fixe et extrait la vue selon la longueur de charge déclarée dans l'en-tête ; renvoie `None` si la version n'est pas 6 ou si la longueur déclarée dépasse le tampon.

`flow_hash` ne hache que les champs qui ne varient pas d'un paquet à l'autre : étiquette de flux, adresses source/destination, en-tête suivant, ainsi que les ports TCP/UDP/SCTP immédiatement après l'en-tête de longueur fixe. La longueur de charge, la classe de trafic et le nombre de sauts n'interviennent pas, de sorte que les paquets de tailles différentes d'un même flux aboutissent dans la même file.

La lecture des ports exige que l'en-tête de couche transport suive immédiatement l'en-tête de longueur fixe ; en présence d'en-têtes étendus, `src_port` et `dst_port` renvoient `None` sans exploration d'en-têtes.

`should_keep` ne filtre que par adresse de destination, car c'est elle qui détermine si le paquet est destiné à la machine locale. `FilterCfg::strict` supprime à la fois `fe80::/10` et `ff00::/8` ; les paquets non IPv6 sont toujours supprimés.

### Identité de flux

`FlowKey` est l'identité de flux partagée entre GRO et mux. `FlowKey::new(src, dst)` construit une clé ne contenant que la paire d'adresses à partir de deux adresses `u128`, `addr_hash` renvoie le hachage de la paire d'adresses, que la cache de flux du mux utilise pour sélectionner le groupe. Les champs relèvent de l'implémentation interne et ne figurent pas dans l'interface publique.

### Sommes de contrôle

L'implémentation des sommes de contrôle effectue le calcul selon RFC 1071 en mots de 32 bits en endianness native sur 8 canaux de cumulation `u64` parallèles, puis replie en 16 bits, évitant les longues chaînes de dépendance et facilitant la vectorisation automatique.

- `inet_csum` cumule un segment d'octets dans la somme initiale fournie par l'appelant.
- `ipv6_pseudo_sum` cumule l'en-tête pseudo IPv6 ; `compute_partial_csum` renvoie la somme partielle que l'appareil de déchargement peut poursuivre directement.
- `fill_l4_csum` accepte les paquets TCP/UDP IPv6 de longueur fixe, remet à zéro le champ de somme de contrôle sur place et écrit la valeur complète ; renvoie `false` sans modifier le paquet si l'en-tête est tronqué, si les champs de longueur sont contradictoires ou si le protocole n'est pas pris en charge.
- Si le résultat est 0, `0xffff` est écrit pour éviter que l'interlocuteur n'interprète un champ nul comme « vérification des sommes de contrôle désactivée ».

### Agrégation en réception

`GroTable::coalesce` fusionne linéairement les segments du même flux selon le six-tuple (incluant `NetId`) au sein d'un lot, en conservant l'ordre original des paquets survivants, et renvoie le nombre de segments fusionnés.

Seuls les segments TCP ACK avec données sont fusionnés ; les phases de négociation, les segments de déconnexion et ceux portant d'autres drapeaux ne participent pas. L'UDP n'est fusionné par défaut que lorsque `coalesce_with(batch, true)` est appelé, destiné aux chemins d'émission ayant négocié le déchargement de segmentation UDP.

L'agrégation respecte la limite de longueur de charge sur 16 bits d'IPv6 et la limite du bloc de pool : en cas de dépassement, l'agrégat en cours se termine et les segments suivants deviennent de nouveaux agrégats. Chaque agrégat modifié ne recalcule la somme de contrôle de couche transport qu'une seule fois, à la fin du lot ; les paquets non modifiés conservent leur somme de contrôle initiale.

`UDP_GSO_SEG_MAX` est le nombre maximal de segments acceptés par le noyau dans un superpaquet UDP GSO unique (64 sur les anciens noyaux) ; l'agrégation côté émission ne doit pas le dépasser.

### Segmentation en émission

`gso_split` découpe un superpaquet TCP/UDP selon `PktMeta::gso_size` et l'ajoute au lot de sortie, le dernier segment recevant les octets restants ; chaque segment hérite du `net_id` et du `flow_hash` du paquet source, et le descripteur GSO est effacé. `gso_split_with` permet de préciser les réservations d'en-tête et de pied par segment, afin que la file tienne ses engagements de géométrie.

`GSO_SEG_MAX` limite le nombre de segments déployés en une fois, évitant qu'un `gso_size` extrêmement petit ne multiplie un paquet en des dizaines de milliers d'allotions. Un superpaquet à charge nulle produit toujours un paquet ordinaire. La segmentation TCP incrémente le numéro de séquence et ne conserve `FIN`/`PSH` que sur le dernier segment ; le premier segment conserve `CWR`.

En cas d'échec de segmentation, les segments préfixes déjà ajoutés au lot de sortie persistent ; l'appelant doit annuler ou supprimer ce lot, car un produit inachevé ne peut pas être émis.

`wire_ready` réécrit tout le lot sous une forme directement émettable sans appareil de déchargement : les superpaquets sont remplacés par leurs segments dans l'ordre d'origine, et les sommes de contrôle à compléter sont finalisées sur place. Les paquets qui ne peuvent pas être réécrits sont retirés du lot plutôt que de faire échouer l'ensemble, car chaque paquet restant doit pouvoir être émis tel quel. En l'absence de paquet de déchargement dans le lot, seul un contrôle descripteur est effectué, sans toucher aux données.

### Outils de test

La fonctionnalité `test-util` fournit les constructeurs de paquets `udp6`, `udp6_flow` et `tcp6` avec sommes de contrôle correctes, ainsi qu'`echo_swap` qui échange les adresses et les ports et recalcule les sommes de contrôle, pour être partagé entre les tests, les exemples et les suites de référence.

## Utilisation

Le flux ci-dessous correspond à `examples/pkt_pool.rs` : allocation d'un paquet depuis le pool, écriture d'une charge IPv6/UDP, analyse de l'en-tête, puis complétion de la somme de contrôle.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("Paquet non IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Le champ de somme de contrôle est initialement nul ; fill_l4_csum le complète sur place.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Échec du calcul de la somme de contrôle".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interface

### `PktPool::alloc_one`

Sélectionne la classe de taille minimale disponible selon `headroom + tailroom + cap` et alloue un paquet vide. Renvoie `NoSpace` si les trois sont nuls, si la somme déborde ou si aucune classe ne peut contenir. La classe de taille peut dépasser la demande ; l'excédent est intégré à la réservation de pied.

### `PktBuf::rx_buf_mut`

Renvoie une fenêtre writable allant de `head - prefix` à la fin du bloc, les octets restant dans un état « possiblement non initialisés ». Le back-end place directement le pointeur de lecture du noyau dans cette fenêtre, sans effacement préalable.

### `PktBuf::commit_rx`

Après le retour de l'appel de réception, commit les `total` octets réellement écrits comme charge et avance le pointeur de départ de `prefix`. Méthode `unsafe` : si `true` est retourné, le noyau doit avoir initialisé les `total` premiers octets de cette fenêtre.

### `PktBuf::put_payload`

Ajoute un segment d'octets à la fin de la charge, écrivant directement dans la zone cible sans effacement préalable. Renvoie `false` en cas d'espace insuffisant, le paquet reste inchangé.

### `PktBatch`

`new` préalloue un lot de slots, `with_capacity` personnalise la capacité ; `drain` et `drain_prefix` conservent le vecteur sous-jacent et vident les éléments ; `retain` conserve sur place les paquets satisfaisant le critère. Le lot implémente également `TunBatch`, de sorte que `alloc_one` peut allouer directement depuis le pool rattaché.

### `Ipv6View::parse`

Analyse l'en-tête IPv6 de longueur fixe et valide la longueur de charge déclarée. La vue renvoyée emprunte le préfixe du paquet ; les lectures et écritures ultérieures doivent libérer cet emprunt dès que possible.

### `Ipv6View::should_keep`

Détermine si un paquet doit être conservé selon l'adresse de destination. Équivalent à la fonction indépendante `should_keep(pkt, cfg)`, qui n'est qu'une combinaison d'analyse et de décision.

### `Ipv6View::flow_hash`

Renvoie le hachage de flux, utilisé pour le choix de file et le maintien de l'affinité de flux. Les en-têtes étendus ne provoquent pas d'erreur ; seuls les ports sont traités comme illisibles.

### `FlowKey`

Identité de flux partagée entre GRO et mux. `FlowKey::new(src, dst)` construit une clé ne contenant que la paire d'adresses à partir de deux adresses `u128`, `addr_hash` renvoie le hachage de la paire d'adresses, utilisé par la cache de flux du mux pour le partitionnement. Les champs sont de l'implémentation interne et ne font pas partie de l'interface publique.

### `fill_l4_csum`

Complète la somme de contrôle des paquets TCP/UDP IPv6 de longueur fixe. N'accepte que les en-têtes de couche transport que ce crate peut décoder en entier ; les autres protocoles ou paquets malformés renvoient `false`.

### `GroTable::coalesce`

Agrège sur place et renvoie le nombre de fusions. `coalesce_with(batch, udp)` contrôle la fusion de l'UDP ; les chemins d'émission qui n'ont pas négocié le déchargement de segmentation UDP doivent passer `false`.

### `gso_split` / `gso_split_with`

Découpe un superpaquet selon le descripteur et l'ajoute au lot de sortie. Réservations par défaut de 128/32 octets ; utilisez `gso_split_with` si la file s'engage sur une autre géométrie.

### `GSO_SEG_MAX`

Limite de segments déployés par un appel unique à `gso_split`, fixée à 2048.

### `wire_ready`

Réécrit tous les paquets du lot portant GSO ou ayant une somme de contrôle à compléter en paquets ordinaires prêts à l'émission. En l'absence de paquets de déchargement, le coût se limite à un contrôle descripteur par paquet.

### Fonctions auxiliaires de sommes de contrôle

- `inet_csum(data, initial)` : cumule un segment d'octets selon RFC 1071 dans la somme initiale 64 bits de l'appelant.
- `csum_fold(acc)` : replie l'accumulateur 64 bits en une somme de complément à un sur 16 bits.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)` : somme partielle de l'en-tête pseudo IPv6.
- `compute_partial_csum(...)` : renvoie la graine de somme de contrôle que l'appareil de déchargement peut poursuivre directement.

### Constantes de protocole

`IPV6_HDR_LEN` vaut 40 ; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` valent respectivement 6, 17 et 58, utilisés pour la construction et l'analyse des paquets.

### Fonctions auxiliaires de géométrie et de filtrage

- `block_byte(headroom, tailroom, mtu)` : renvoie le nombre d'octets du bloc de pool dans lequel cette géométrie se situe ; renvoie `None` si elle ne tient pas.
- `block_cap(headroom, tailroom, mtu)` : renvoie la capacité de charge de ce bloc de pool après déduction des réservations d'en-tête et de pied ; renvoie `None` si elle ne tient pas.
- `cfg_fits_block(headroom, tailroom, mtu)` : détermine si la géométrie de réception tient dans le bloc de pool maximal, en tenant compte de l'en-tête IPv6 de longueur fixe.
- `max_block_byte()` : limite du bloc de pool.
- `should_keep(pkt, cfg)` : analyse et détermine si un paquet doit être conservé ; `FilterCfg::strict()` supprime les adresses de destination de liaison locale et multicast.

### Constructeurs de paquets de test

La fonctionnalité `test-util` exporte `udp6`, `udp6_flow`, `tcp6` et `echo_swap`. Ils génèrent des paquets aux sommes de contrôle correctes, réutilisables par les tests, les exemples et les suites de référence, sans être inclus dans les builds de publication.

## Dépendances

- [itun_trait](https://crates.io/crates/itun_trait) : contrat des paquets et des lots, `PktMeta` et `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf) : pool de blocs alignés sur page et classes de taille.
- [ihash](https://crates.io/crates/ihash) : hachage de flux.

## Détails de l'évaluation des performances

${ ./bench/detail.md }
