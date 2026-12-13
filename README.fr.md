# vidi-models — publications vérifiables de packs de modèle

**Langues :** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> Base de traduction : synchronisée avec [README.md](README.md) le 2026-12-13 ; le texte anglais fait autorité.

**Distribuez des poids de modèle de façon vérifiable.** Le travail de minage de
VIDI est de l'inférence réelle, donc les mineurs téléchargent de gros packs de
poids — et doivent pouvoir prouver que le pack qu'ils ont téléchargé est celui
qui a été publié. Ce dépôt est l'outil qui rend cela possible : il hache un pack,
publie un digest `SHA256SUMS`, livre la fermeture d'exécution en morceaux
résistants aux interruptions et vérifie un pack téléchargé par rapport à une
**ancre obtenue hors du canal de téléchargement**. Les poids ne sont **jamais
committés dans git** ; ils sont livrés comme artefacts de publication.

---

## 1. Le problème résolu

Un pack de modèle est un répertoire de tenseurs, un manifeste et quelques fichiers
annexes — plusieurs gigaoctets. Deux choses peuvent mal tourner :

1. **Corruption du transport** — un octet inversé sur le fil, un téléchargement
   tronqué, un transfert repris qui a recousu deux fichiers différents.
2. **Substitution** — le serveur depuis lequel vous avez téléchargé est compromis
   et sert un pack *différent mais autocohérent*.

Le hachage seul corrige (1) mais pas (2) : si les fichiers, la liste de sommes de
contrôle et la table de morceaux viennent tous du même canal, une source malveillante
peut les réécrire tous de façon cohérente. La solution est une seconde valeur
indépendante — une **ancre** — que vous obtenez ailleurs (depuis la chaîne, un
explorateur, une note de publication signée, le terminal d'un autre opérateur). `vidi-models`
fait des deux vérifications une seule commande.

### Deux niveaux de confiance

| niveau | ce qu'il prouve | comment |
|---|---|---|
| autocohérent | les fichiers correspondent aux sommes arrivées avec eux | toujours vérifié |
| authentique | ces sommes sont celles qui ont été publiées | seulement avec une **ancre** correspondante |

`verify`/`fetch` **ne revendiquent jamais l'authenticité sans ancre**. Sans ancre,
ils exécutent quand même toutes les vérifications locales, puis affichent
`UNANCHORED — self-consistent only; <reason>` et sortent avec 0. Lisez cette ligne.

---

## 2. Concepts

| terme | signification |
|---|---|
| **pack** | un répertoire de fichiers à publier (tenseurs, `manifest.json`, …) |
| **`SHA256SUMS`** | la liste de sommes de contrôle : une ligne `<sha256>  <path>` par fichier, triée |
| **ancre** | le SHA-256 du **fichier `SHA256SUMS` lui-même** — la seule valeur que vous devez obtenir hors bande |
| **fermeture d'exécution** | le sous-ensemble d'un pack que le mineur lit réellement (voir `dist`) |
| **dist** | produit une distribution de fermeture d'exécution (fichiers + table de morceaux + métadonnées de publication) |
| **fetch** | télécharge une dist en morceaux reprenables, puis vérifie |
| **`models_anchor`** | le champ que la réponse `status` du nœud finira par porter (prévu ; `--node` signale UNANCHORED tant qu'il n'est pas livré) |

L'ancre est une chaîne de 64 caractères hexadécimaux. `anchor <dir>` l'affiche ;
`verify --anchor <hex>` et `fetch --anchor <hex>` la vérifient.

---

## 3. Démarrage rapide

```sh
# build (see "Building" below)
cargo build --release

# hash a pack and write SHA256SUMS + manifest.json
vidi-models pack ./pack-0.6b-int8

# the value you publish out-of-band (chain record, release note, …)
vidi-models anchor ./pack-0.6b-int8          # -> 9f2c…

# verify locally (self-consistency only)
vidi-models verify ./pack-0.6b-int8
# verify against an anchor you got elsewhere
vidi-models verify ./pack-0.6b-int8 --anchor <64-hex>

# ship only the miner's runtime closure, then fetch it elsewhere:
vidi-models dist ./pack-0.6b-int8 ./dist-0.6b
vidi-models fetch dir:./dist-0.6b ./restored --anchor <64-hex>
vidi-models fetch http://example.org/dist/ ./restored --anchor <64-hex>
```

`fetch` consomme une source **au format dist** (il a besoin de `chunks.json` et
`release-manifest.json`, tous deux produits par `dist`). Téléchargez dans un
répertoire **neuf et vide** : tout fichier résiduel qui n'est pas dans le
`SHA256SUMS` entrant fait échouer la vérification finale comme `UNLISTED file`.

---

## 4. Commandes

| commande | ce qu'elle fait |
|---|---|
| `pack <dir>` | hache chaque fichier sous `<dir>`, écrit `SHA256SUMS` + `manifest.json` |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | recalcule chaque hash et compare ; vérifie le digest des sommes contre une ancre externe ; sort avec 1 à la moindre défaillance |
| `anchor <dir>` | affiche le digest de `SHA256SUMS` (la valeur réservée à l'ancrage sur chaîne) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | exécute le runner d'eval du pack sur un dataset de graines et affiche un reçu avec le digest du résultat |
| `dist <src> <out>` | assemble la fermeture d'exécution de `<src>` dans `<out>` avec une table de morceaux |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | téléchargement reprenable par morceaux (depuis `dir:` ou `http://`), puis vérification complète |

Remarques :

- `pack` protège un `manifest.json` de **face modèle** existant (un fichier portant
  `weights`/`config`/`freqs_q`/`tied`) : il laisse le fichier identique octet pour
  octet et le liste dans les sommes. Sur un pack de fichiers simple, `manifest.json`
  est la sortie propre à cet outil et il est exclu du hachage, puis réécrit.
- `verify` accepte les deux modes de ligne de coreutils — texte (`hash␣␣path`, ce
  qu'écrit `pack`) et binaire (`hash␣*path`, ce que portent certains packs publiés,
  éventuellement avec un `\` initial issu des builds Windows). Les octets du digest
  sont les mêmes.
- `--chunk` sur `fetch` doit être égal au `chunk_size` enregistré dans
  `chunks.json` ; une divergence est refusée avant tout transfert (la table fait
  autorité).
- Le dataset d'`eval` est une graine par ligne : 64 caractères hex (insensible à la
  casse) ou un `u64` décimal ; les lignes vides et les commentaires `#` sont
  ignorés. `--config` est haché dans le reçu comme fermeture de réexécution ;
  `--out` écrit le reçu dans un fichier.

---

## 5. Comment `verify` décide

1. Lit `SHA256SUMS` ; refuse toute ligne dont le chemin n'est pas un chemin
   relatif simple (pas de `..`, absolu, octets de contrôle, `\`, espaces, `?`/`#`),
   et refuse les lignes en double (un chemin répété signifie édition manuelle ou
   double pack).
2. Compare l'ensemble des chemins listés avec les fichiers sur disque — **les
   fichiers manquants et les fichiers non listés échouent tous deux**.
3. Recalcule le SHA-256 de chaque fichier listé et compare.
4. Recoupe le digest de `SHA256SUMS` avec les métadonnées faisant autorité
   lorsqu'elles sont présentes : `release-manifest.json` sur une face dist, sinon
   `manifest.json` sur une face fichiers.
5. Si une ancre a été fournie (`--anchor`, `VIDI_MODELS_ANCHOR`, ou le
   `status.models_anchor` du nœud), exige que le digest des sommes lui soit égal —
   `ANCHOR MISMATCH` sort avec 1. Sinon, affiche la disposition UNANCHORED.

Seule l'étape 5 transforme « le téléchargement est cohérent en interne » en
« c'est la publication ». Tout ce qui précède peut être forgé par le canal.

---

## 6. Formats de fichier

`SHA256SUMS` (stable en octets, l'ancre couvre ces octets exacts) :

```
<64 lowercase hex>  <relative/path>\n
```

trié par chemin (barres obliques), une ligne par fichier, fins de ligne `\n`.
Comme l'ancre est le SHA-256 des octets de ce fichier, **les fins de ligne et
l'ordre font partie de l'ancre** : un fichier de sommes édité en CRLF ne
correspond plus.

`manifest.json` (face fichiers, écrit par `pack`) :

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — la même forme, écrit par `dist`. `chunks.json` (dist
uniquement) enregistre `chunk_size` et, par fichier, ses `bytes`/`sha256` plus
`{off, len, sha256}` par morceau. `chunks.json` est une métadonnée de transfert :
il ne fait pas partie des sommes, mais chaque morceau qu'il décrit est contrôlé
par hash pendant `fetch`, et la vérification finale recontrôle tout contre le
`SHA256SUMS` ancré.

Le contrat complet au niveau de l'octet (agencement du répertoire, règles de
champs, modèle de reprise et l'arbre de décision de vérification) se trouve dans
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md).

---

## 7. Comment le code est organisé (`crates/vidi-models/src/main.rs`)

| zone | ancres | responsabilité |
|---|---|---|
| répartition CLI | `main`, `dir_of` | routage des verbes ; la face d'usage sort avec 2 |
| sûreté des chemins | `safe_rel` | une seule porte pour chaque chemin de métadonnées : relatif uniquement, sans traversal/absolu/contrôle/séparateurs/noms de périphérique Windows |
| cœur pack/verify | `collect`, `sha256_file`, `write_sums`, `verify_dir` | parcours (liens symboliques refusés), hachage, comparaison triple, recoupements |
| ancre | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | acquisition d'ancre explicite/ENV/nœud ; divulgation UNANCHORED |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | assemblage de la fermeture, table de morceaux, GET HTTP par plages borné, reprise guidée par hash |
| runner eval | `hex32`, `parse_seed_line`, `cmd_eval` | portes de manifeste typées, forward de référence CPU, digest du résultat |
| partagé | `die`, `hex`, tests | face typée de sortie 1 ; pins unitaires |

Le chemin de transfert est délibérément **stdlib uniquement** (pas de crate client
HTTP) : une petite requête bornée, une lecture en-tête/corps en deux phases et une
table de morceaux validée avant que le moindre octet ne bouge.

---

## 8. Codes de sortie

| code | déclencheur |
|---|---|
| 0 | succès — `verify OK` affiché (éventuellement avec la disposition UNANCHORED) |
| 1 | toute défaillance opérationnelle : IO/transport, artefacts malformés, divergence de hash/ancre, morceau corrompu, violation de table, empreinte de table transcendante, build de pack refusé |
| 2 | usage — commande inconnue, argument positionnel manquant |
| 9 | crochet d'exercice `VIDI_FETCH_DIE_AFTER_CHUNKS` (builds de débogage uniquement ; valeur malformée ignorée) |

## 9. Variables d'environnement

| var | effet |
|---|---|
| `VIDI_MODELS_ANCHOR` | ancre par défaut pour `verify`/`fetch` quand `--anchor` est absent ; doit être 64 hex sinon l'exécution meurt |
| `VIDI_MODELS_CHUNK` | taille de morceau de `dist` en octets (64 MiB par défaut). **Non définie** → défaut ; **définie mais pas un entier positif** → sortie typée 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | exercice de débogage uniquement : abandonne après N morceaux téléchargés (sortie 9) |

---

## 10. Conditions limites et limitations connues

Lisez ceci avant d'écrire de l'automatisation par-dessus :

- **Noms de fichiers** : les chemins avec espaces, barres obliques inverses, `?`,
  `#`, caractères de contrôle, formes absolues ou segments `..` sont refusés au
  moment du pack (et de nouveau à verify/fetch). Les noms de périphérique réservés
  de Windows (`con`, `nul`, `com1`, …) sont refusés sous Windows. Les noms de
  fichier non UTF-8 sont refusés au moment du pack avec une erreur typée.
- **Liens symboliques** dans un pack sont refusés : un répertoire lié
  symboliquement ferait boucler le parcours et un fichier lié symboliquement
  hacherait des octets que le pack ne porte pas.
- **Taille de morceau** : `dist` refuse un morceau supérieur à 1 GiB, et `fetch`
  refuse une telle table — les deux faces partagent le même plafond (64 MiB par
  défaut).
- **Points de terminaison** : `fetch` ne parle que `http://` simple — pas de TLS,
  pas de redirections — et construit les cibles de requête à partir des noms de
  fichier sans encodage en pourcentage. Les noms contenant `%` peuvent nécessiter
  un serveur HTTP qui tolère les cibles brutes.
- **Plafonds de métadonnées** : les corps `chunks.json`/`SHA256SUMS` téléchargés
  sans longueur sont plafonnés à 64 MiB ; les en-têtes de réponse sont plafonnés à
  64 KiB.
- **Tenseurs d'eval** : chaque fenêtre de tenseur est plafonnée à 4 GiB ;
  offset/count/shape (y compris le count d'un vecteur 1-D) et les dimensions de la
  config sont tous vérifiés par type avant la construction du moteur. Eval charge
  le fichier de poids en mémoire — dimensionnez la machine en conséquence.
- **Les drapeaux inconnus et les arguments en surplus sont refusés** par tous les
  verbes (sortie 2), donc une faute de frappe comme `--anchro` est une erreur
  plutôt qu'une exécution UNANCHORED silencieuse.
- **`fetch` a besoin d'un répertoire de sortie propre** et d'une source au format
  dist (voir Démarrage rapide) ; une source `dir:` ne peut pas être le répertoire
  de sortie lui-même ni s'imbriquer avec lui.
- **`pack` n'écrase jamais un manifeste inconnu** : un `manifest.json` existant
  qui n'est ni un manifeste de modèle ni la face fichiers de cet outil est refusé
  (un manifeste de modèle tronqué était détruit exactement par ce chemin).

---

## 11. Compilation et tests

`cargo build --release` dans une copie de ce dépôt. Le runner d'eval dépend de
deux crates du dépôt frère
[vidi-kernels](https://github.com/vidichain/vidi-kernels) — `vidi-kernels-ref`
(moteur de référence CPU) et `pow2-pcg64` (dérivation seed→prompt) — résolus comme
dépendances de chemin locales dans cette arborescence source ; un build autonome les résout de la même façon lorsque le checkout du dépôt frère est à côté de ce dépôt (le ci le récupère épinglé à son tag de version).

`cargo test -p vidi-models` exécute les pins unitaires plus les familles
d'intégration : déterminisme du pack, égalité d'ensembles de chemins, refus des
lignes en double, dispositions d'ancre, sommes en mode binaire, tables de morceaux
hostiles, pré-plantation de liens symboliques, réponses HTTP hostiles et portes de
manifeste/dataset d'eval.

---

## 12. Dépôts complémentaires

[vidi-mine](https://github.com/vidichain/vidi-mine) consomme les packs — son
`TN_PACK_DIR` pointe vers un répertoire de pack produit par le `dist`/`fetch` de
cet outil. [vidi-node](https://github.com/vidichain/vidi-node) détient la chaîne
sur laquelle l'ancre sera enregistrée (la face nœud ne sert pas encore
`models_anchor`, donc `--node` signale actuellement UNANCHORED pour cette raison ;
`--anchor` est le porteur qui fonctionne aujourd'hui).

Les jetons de testnet n'ont aucune valeur.

## Licence

Apache-2.0 — voir [`LICENSE`](LICENSE).

**Si vous utilisez ce code**, Apache-2.0 vous permet de l'utiliser, de le modifier
et de le redistribuer — y compris dans des produits à code fermé et commerciaux —
sans publier vos propres changements. En retour, gardez l'attribution visible :
livrez le [`LICENSE`](LICENSE) avec le code, conservez les mentions de
copyright/SPDX dans les fichiers source et marquez les fichiers que vous avez
modifiés. Vous n'avez pas à créditer VIDI dans l'interface ou le marketing de votre
produit ; l'obligation s'attache au code distribué. Vous ne pouvez pas utiliser le
nom ou le logo VIDI comme si votre produit était officiel.
