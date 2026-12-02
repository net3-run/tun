# itun_mock

Simulateur de carte réseau virtuelle bidirectionnelle sans privilèges.

Relie deux liens virtuels en mémoire et permet d'exécuter l'ensemble des flux de réception de paquets, de filtrage, de répartition, de contre-pression et de plan de contrôle, sans droits administrateur, pilote noyau ni périphérique physique.

Convient aux tests unitaires, aux exemples et aux suites de référence, et peut s'exécuter sous Miri.

## Capacités principales

### Extrémités par paires

`MockTunPair::new` crée les deux extrémités selon `TunCfg`. Chaque extrémité dispose d'un plan de contrôle indépendant et de `queue_cnt` files d'attente ; sans nom, les deux extrémités sont nommées respectivement `mock0` et `mock1` ; avec un nom configuré, les deux extrémités partagent le même nom, car elles décrivent le même lien virtuel.

Les files d'attente sont basées sur `Rc<RefCell<..>>`, l'objet entier est `!Send`, cohérent avec le monofilaire qu'il remplace, et doit rester sur le thread qui l'a créé.

### Plan de données

Les paquets envoyés vers une extrémité passent d'abord par le filtrage de bruit et de MTU propre à cette extrémité, puis sont acheminés par hachage du 5-tuplé IPv6 vers l'une des files d'attente de l'autre extrémité, simulant le comportement RSS d'une vraie carte réseau multi-files.

Les blocs de la pool sont transférés directement entre les extrémités ; un aller-retour ne déplace qu'un pointeur, sans copier les octets de charge utile ; quand le dernier détenteur d'un bloc le libère, il retourne à la pool d'origine.

Chaque file d'attente stocke au maximum `QUEUE_CAP` (64) paquets :

- `send_batch` n'accepte que le préfixe qui tient et qui a été routé dans l'ordre ; si le premier paquet ne tient pas, il renvoie 0 et les autres restent dans le lot.
- `recv_batch` se suspend sur une file vide jusqu'à ce que l'autre extrémité écrive et réveille, ce qui permet de vérifier la contre-pression et la sécurité de l'annulation.

Le filtrage de bruit et de dépassement de MTU est effectué des deux côtés, émission et réception ; les backends réels ne filtrent que côté réception, le double est plus strict.

La réception réutilise directement le `PktMeta` de l'émetteur, y compris `net_id` et les descripteurs GSO, sans simuler la reconstruction des descripteurs par un périphérique réel. Les tests qui dépendent de métadonnées inter-périphériques ne tiennent que pour le double.

Le nombre de files par extrémité est strictement égal à `queue_cnt` ; les cas de répartition multi-files ne représentent donc que Linux ; les backends réels macOS et Windows n'ouvrent qu'une seule file.

### Plan de contrôle

`MockTunCtl` maintient en mémoire le MTU, les adresses IPv6 virtuelles et la table de routage, et permet une relecture en temps réel pour vérifier les effets d'un contrôle dynamique. La sémantique est alignée sur les backends réels :

- Une adresse, un préfixe ; un préfixe de destination, une route ; la suppression agit par identité.
- Les adresses lien-local, multicast, loopback et non spécifiées renvoient `NotSupported`.
- La suppression d'une adresse efface la source préférée des routes épinglées.
- `add_route` ne remplace une ligne que si le métrique diffère, conformément à Linux et Windows ; macOS conserve l'ancienne ligne, changer de métrique requiert une suppression plus un ajout via `sync_route_li`.
- `del_route` supprime par préfixe de destination, conformément à macOS et Windows ; Linux supprime par destination plus métrique et ne supprime que les lignes de l'instantané.
- Modifier un préfixe n'efface pas la source préférée, conformément à macOS et Windows ; Linux l'efface.
- `norm_route` applique la règle Linux en repliant le métrique `0` en `1024`.

Le double adopte la règle de repli du métrique Linux, afin qu'une même déclaration reste cohérente sur les trois backends ; `del_addr` efface la source préférée des routes épinglées, conformément à Linux et macOS. Pour une sémantique de suppression de routes strictement Linux, utiliser le double de périphérique présent dans les tests mux.

À l'ouverture, la réservation d'en-tête de 10 octets du `vnet_hdr` et la borne supérieure de 256 files d'attente sont vérifiées, conformément à Linux. `set_mtu` rejette toute valeur inférieure au minimum IPv6 ou supérieure au MTU au moment de l'ouverture : la fenêtre de réception est fixée à l'ouverture, comme pour un périphérique réel, il ne peut l'élargir qu'en rouvrant.

## Utilisation

Le flux ci-dessous est identique à `examples/pair_echo.rs` : ajouter une adresse à une extrémité, envoyer un paquet IPv6/UDP depuis l'autre, puis recevoir sur l'extrémité opposée et relire le plan de contrôle.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Construit un paquet IPv6/UDP ; le périphérique simulé ne filtre et ne répartit que sur l'en-tête IPv6.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(1500);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg)?;
  let local: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  side_a.ctl.add_addr(local)?;

  let mut server = side_a.queue_li.remove(0);
  let mut client = side_b.queue_li.remove(0);
  let peer: Ipv6Addr = "2001:db8:1::2".parse()?;
  let rt = Runtime::new()?;

  rt.block_on(async {
    let raw = udp_packet(peer, local.addr(), b"ping");
    let mut tx = PktBatch::new(PktPool::new());
    let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    tx.push(pkt);
    let sent = client.send_batch(&mut tx).await?;

    // L'autre extrémité achemine par hachage du 5-tuplé IPv6 ; avec une seule file, le paquet tombe nécessairement dans cette file.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Envoyé {sent} paquets, reçu {got} paquets, première charge utile de {} octets",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}，adresse={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interface

### `MockTunPair::new`

Crée les deux extrémités selon la configuration. Retourne une erreur si la configuration est illégale, si la géométrie de réception ne rentre pas dans un bloc de pool, si la réservation d'en-tête du `vnet_hdr` est inférieure à 10 octets, ou si le nombre de files est 0 ou supérieur à 256, sans laisser d'objet à demi construit.

### `MockSide`

Deux champs publics par extrémité : `ctl` pour le plan de contrôle, et `queue_li` pour les files d'attente ordonnées par `queue_idx`.

### `MockTunQueue::rx_len`

Renvoie le nombre de paquets en attente dans cette file. Les tests peuvent vérifier que la file n'est pas vide avant que `recv_batch` ne se suspende.

### `QUEUE_CAP`

Capacité d'une file de réception individuelle, fixée à 64.

### `MockTunCtl`

Implémente `TunCtl` et fournit `name`, `if_idx`, `mtu`, `set_mtu`, l'ajout/suppression et la relecture des adresses et routes, ainsi que `norm_route`. L'ajout et la suppression sont idempotents ; `sync_addr_li` et `sync_route_li` convergent sans cas particuliers.

## Dépendances

- [itun_trait](https://crates.io/crates/itun_trait) : contrat de périphérique, de files d'attente, de plan de contrôle et de réseau virtuel.
- [itun_pkt](https://crates.io/crates/itun_pkt) : blocs de pool, analyse IPv6 et filtrage de bruit.
- [hio](https://atomgit.com/net3/hio) : primitive de réveil monofilaire fournie par la fonctionnalité `sync`.
