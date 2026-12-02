# itun_bench

Suite de référence de performance pour le traitement des paquets et les tests bout-en-bout de `itun`.

Collecte unifiée du débit, des latences P50/P99 par unité, de la RSS, des compteurs de commutations de contexte et des empreintes de sortie déterministes ; s'exécute sur des devices mémoire non privilégiés comme sur des devices TUN réels pour comparer avec d'autres implémentations.

Outil destiné à l'espace de travail et non publié, dont l'entrée est `examples/bench.rs` et deux `[[bench]]` avec `harness = false`.

## Évaluation des performances

${ ./bench.md }

## Utilisation de base

```sh
# Exécuter les deux suites avec sortie JSON
cargo run --profile bench --example bench -p itun_bench -- --json all

# Tester uniquement le traitement des paquets
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# Ajouter une boucle TUN réelle ; nécessite les permissions pour ouvrir /dev/net/tun, utun ou Wintun
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Il est également possible d'exécuter un harness individuel directement :

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suites

### Suite de traitement des paquets

Sans ouvrir de device, mesure directement les chemins chauds de `itun_pkt` et `itun_mux`.

| Scénario | Contenu | Unité |
| --- | --- | --- |
| `ipv6_parse` | Analyse des en-têtes IPv6 de longueur fixe et filtrage par adresse de destination, mélangeant paquets routables, link-local et multicast | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | Recalcul des sommes de contrôle TCP/UDP | `pkt` |
| `gro_tcp` / `gro_udp` | Agrégation à la réception d'un lot de segments d'un même flux | `batch` |
| `gso_tcp` / `gso_udp` | Ségmentation à l'envoi d'un superpaquet | `split` |
| `mux_cache_hit` | Aiguillage après hit du cache de flux | `batch` |
| `mux_lpm_miss` | Correspondance de préfixe le plus long après purge du cache | `batch` |

### Suite bout-en-bout

Le scénario par défaut `serve_local` exécute une boucle complète sur `MockTunPair` : la contrepartie injecte la demande, le réseau virtuel échange les adresses et ports avant le renvoi, puis la contrepartie consomme la réponse. Un aller-retour couvre la réception par le device, le filtrage, l'allocation de pool, la distribution réseau et l'émission par le device.

`--real-tun` ajoute le scénario `real_tun`, exécutant la même boucle sur un device réel :

- Linux : deux configurations, `itun+vnet_hdr` et `itun`.
- macOS : `itun` sur `utun`.
- Windows : `itun` sur Wintun.

Avec la fonctionnalité `cmp` activée, les scénarios réels incluent également une ligne de référence `tun-rs`.

### Méthodologie de mesure

Chaque scénario calibre d'abord un lot de charge de travail pour qu'un échantillon approche la fenêtre cible, puis collecte 31 échantillons.

Les deux suites comptabilisent les octets de charge effectivement transportés par le device, ce qui permet de comparer directement les lignes d'une plateforme à l'autre.

Chaque ligne rapporte :

- `p50_ns` / `p99_ns` : temps médian et 99ᵉ percentile par unité de travail.
- `mpps` / `throughput_gbps` : déduits du nombre de paquets et d'octets de l'échantillon médian.
- `rss_kib` : RSS de pointe du processus.
- `sys_cnt` / `ctx_sw` : commutations de contexte volontaires et involontaires ; Windows ne dispose pas de compteurs correspondants, les deux colonnes restent à zéro.
- `parity` : empreinte déterministe de la sortie de ce scénario.

Les empreintes des deux scénarios bout-en-bout sont issues des octets effectivement renvoyés par le device ; renvoyer un paquet erroné modifie l'empreinte, et ne pas renvoyer de paquet fait passer la ligne en « ignorée ».

Les lignes n'ayant pas atteint le nombre d'allers-retours cible, ayant échoué à ouvrir le device ou ayant rencontré une erreur pendant la mesure sont marquées ignorées dans leur intégralité et ne participent pas à la comparaison des empreintes du rapport.

## Paramètres de ligne de commande

Les paramètres d'exécution se trouvent après `--` :

- Arguments positionnels `pkt`, `tun`, `all` : sélection de la suite, défaut `all`.
- `--json` : imprime un rapport JSON sur la sortie standard, destiné à être analysé par le script de collecte multi-hôtes.
- `--real-tun` : ajoute les scénarios de device réel nécessitant des privilèges.
- `--sec <secondes>` : fenêtre cible par échantillon, plage `0.001` à `1.0`, défaut `0.05`.
- `--filter <sous-chaine>` : ne conserve que les lignes dont le nom de scénario ou le nom d'implémentation contient cette sous-chaîne.
- `--bench` : marqueur transmis par Cargo aux cibles `harness = false`, ignoré par le programme.

`--features cmp` est une fonctionnalité de compilation Cargo, non un paramètre d'exécution ; elle intègre l'implémentation de référence `tun-rs` dans le binaire.

Les paramètres inconnus sont affichés sur la sortie d'erreur puis ignorés ; le script enveloppe peut ajouter ses propres paramètres sans interrompre une collecte de longue durée.

## Rapport JSON

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "modèle du CPU"
  },
  "row_li": [
    {
      "scene": "ipv6_parse",
      "imp": "itun",
      "unit": "pkt",
      "iter": 0,
      "p50_ns": 0.0,
      "p99_ns": 0.0,
      "mpps": 0.0,
      "throughput_gbps": 0.0,
      "rss_kib": 0,
      "sys_cnt": 0,
      "ctx_sw": 0,
      "parity": "fedcba9876543210",
      "skip": ""
    }
  ]
}
```

Les champs numériques sont purement indicatifs et ne représentent pas des résultats de mesure.

Description des champs :

- `parity` : n'inclut que les `scénario/implémentation:empreinte_de_sortie` des lignes non ignorées, trié puis haché, indépendant du temps de passage ; ainsi, des hôtes et des builds différents produiront la même valeur tant que les sorties sont identiques.
- `meta` : système d'exploitation, architecture, parallélisme disponible et modèle de CPU détecté au mieux.
- `unit` : nombre d'exécutions par unité de temps, par exemple un paquet, un lot ou une ségmentation.
- `iter` : nombre d'unités contenues dans un échantillon.
- `skip` : non vide signifie que la ligne n'a pas été mesurée ; les autres champs numériques sont à zéro.

Les lignes ignorées n'entrent pas dans l'empreinte du rapport : un échec de permission ou un device occupé n'implique pas une incertitude de sortie ; le script de collecte compare séparément quels scénarios ont été ignorés et pourquoi.

## Collecte multi-hôtes

`bench/bench.js` compile et collecte nativement, hôte par hôte, selon la liste des hôtes de `~/.config/action/bench.js`, écrit les rapports bruts dans `bench/data/<hôte>.json`, vérifie les empreintes inter-hôtes puis téléverse les graphiques, et rend l'aperçu et les détails dans `i18n/zh/bench.md` et `bench/detail.md` de chaque crate évalué : `itun`, `itun_pkt`, `itun_mux`, `itun_bench` ainsi que `itun_linux`, `itun_mac`, `itun_win` correspondant aux lignes des cartes réseau réelles.

```sh
./itun_bench/bench/bench.js                 # tous les hôtes de la liste
./itun_bench/bench/bench.js --local         # hôte local uniquement
./itun_bench/bench/bench.js --host n1,winyx # hôtes spécifiés
./itun_bench/bench/bench.js --real-tun      # ajoute les lignes de device réel et utilise --features cmp
./itun_bench/bench/bench.js --render        # sans collecte, re-rendu à partir du cache
./itun_bench/bench/bench.js --offline       # conserve les liens SVG existants, sans téléversement
./itun_bench/bench/bench.js --timeout 1800  # limite temps réel par hôte, défaut 1800 s
```

La collecte écrit via un répertoire temporaire ; en cas d'échec ou de dépassement de délai d'un hôte, le dernier bon résultat est conservé, évitant qu'un fichier partiellement écrit ne se mêle à la session courante.

- Les hôtes en échec sont exclus de la fusion de la session ; les autres continuent la validation et le rendu. La session n'est arrêtée que s'il ne reste aucun hôte valide.
- Comparaison des ensembles de lignes ignorées, des empreintes du rapport, des empreintes des lignes partagées entre les familles de boucle et de device réel, ainsi que des empreintes internes des lignes de device réel.
- `--render --offline` ne fait que lire le cache pour régénérer les tableaux et les graphiques.

## Device réel et référence

Les scénarios réels requièrent les permissions pour ouvrir `/dev/net/tun` (Linux), `utun` (macOS) ou Wintun (Windows), et modifient les tables d'adresses et de routage de l'hôte. Il est recommandé de les exécuter sur un hôte dédié ou dans un espace de noms isolé.

- Linux nécessite en général `CAP_NET_ADMIN`, macOS requiert root, et Windows exige des privilèges administrateur.
- Les hôtes non autorisés marquent les lignes réelles comme ignorées au lieu d'interrompre toute la session de collecte.
- Côté Windows, les deux implémentations résolvent `wintun.dll` par elles-mêmes ; pour un emplacement non par défaut, définir `ITUN_WINTUN_DLL`, le script de collecte le transmet à l'environnement d'exécution distant.

La référence `tun-rs` n'existe que lorsque la fonctionnalité `cmp` est activée. Elle utilise les mêmes adresses IPv6, MTU et trafic UDP en boucle, avec une méthodologie de mesure identique aux lignes `itun`, permettant une lecture côte à côte des lignes sur un même hôte.

L'aperçu de ce kit figure dans la section « Évaluation des performances » en tête de document ; tous les scénarios et le détail des cartes réseau réelles se trouvent dans la section « Détail de l'évaluation des performances » en fin de document ; les sections correspondantes de chaque crate sont générées à partir de la même série de données.

## Tests

Les opérations arithmétiques les plus sujettes à des erreurs silencieuses dans le rapport sont couvertes par `tests/` : interpolation P50/P99, conversion de débit, et exclusion des lignes ignorées de l'empreinte du rapport. À exécuter après activation de la fonctionnalité `test-util` :

```sh
cargo test -p itun_bench --features test-util
```

## Détail de l'évaluation des performances

${ ./bench/detail.md }
