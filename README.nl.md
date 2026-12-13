# vidi-models — verifieerbare modelpakket-releases

**Talen:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> Vertaalbasis: afgestemd op [README.md](README.md) op 2026-12-13; de Engelse canonieke versie is gezaghebbend.

**Verdeel modelgewichten verifieerbaar.** Het mijnwerk van VIDI is echte
inferentie, dus miners downloaden grote gewichtspakketten — en moeten kunnen
bewijzen dat het pakket dat ze hebben gedownload het pakket is dat is
uitgebracht. Deze repository is het hulpmiddel dat dat mogelijk maakt: het hasht
een pakket, publiceert een `SHA256SUMS`-digest, levert de runtime-closure in
crashveilige chunks en controleert een gedownload pakket tegen een **anchor die u
buiten het downloadkanaal om hebt verkregen**. Gewichten worden **nooit in git
gecommit**; ze worden als release-artefacten geleverd.

---

## 1. Het probleem dat het oplost

Een modelpakket is een map met tensors, een manifest en wat zijbestanden —
meerdere gigabytes. Er kunnen twee dingen misgaan:

1. **Transportcorruptie** — een byte is op de lijn omgeslagen, een afgebroken
   download, een hervatte overdracht die twee verschillende bestanden aan elkaar
   heeft gelijmd.
2. **Substitutie** — de server waarvan u hebt gedownload is gecompromitteerd en
   levert een *ander maar zelfconsistent* pakket.

Alleen hashen lost (1) op, maar niet (2): als de bestanden, de checksumlijst en
de chunktabel allemaal uit hetzelfde kanaal komen, kan een kwaadwillende bron ze
allemaal samenhangend herschrijven. De oplossing is een tweede, onafhankelijke
waarde — een **anchor** — die u ergens anders vandaan haalt (van de chain, een
explorer, een ondertekende release-notitie, de terminal van een andere operator).
`vidi-models` maakt van beide controles één commando.

### Twee niveaus van vertrouwen

| niveau | wat het bewijst | hoe |
|---|---|---|
| zelfconsistent | de bestanden komen overeen met de checksums die ermee meekwamen | altijd gecontroleerd |
| authentiek | die checksums zijn de checksums die zijn uitgebracht | alleen met een overeenkomende **anchor** |

`verify`/`fetch` **claimen nooit authenticiteit zonder anchor**. Zonder anchor
voeren ze toch elke lokale controle uit en drukken dan
`UNANCHORED — self-consistent only; <reason>` af en sluiten af met 0. Lees die
regel.

---

## 2. Concepten

| term | betekenis |
|---|---|
| **pack** | een map met bestanden die moet worden uitgebracht (tensors, `manifest.json`, …) |
| **`SHA256SUMS`** | de checksumlijst: één regel `<sha256>  <path>` per bestand, gesorteerd |
| **anchor** | de SHA-256 van het `SHA256SUMS`-**bestand zelf** — de ene waarde die u buiten het kanaal om moet verkrijgen |
| **runtime-closure** | de subset van een pakket die de miner daadwerkelijk leest (zie `dist`) |
| **dist** | een runtime-closure-distributie produceren (bestanden + chunktabel + release-metadata) |
| **fetch** | een dist in hervatbare chunks downloaden en daarna verifiëren |
| **`models_anchor`** | het veld dat het `status`-antwoord van de node uiteindelijk zal bevatten (gepland; `--node` meldt UNANCHORED totdat het wordt geleverd) |

De anchor is een hex-string van 64 tekens. `anchor <dir>` drukt hem af;
`verify --anchor <hex>` en `fetch --anchor <hex>` controleren hem.

---

## 3. Snelstart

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

`fetch` verbruikt een **dist-vormige** bron (het heeft `chunks.json` en
`release-manifest.json` nodig, beide geproduceerd door `dist`). Fetch naar een
**verse, lege** map: elk achtergebleven bestand dat niet in de inkomende
`SHA256SUMS` staat, laat de afsluitende verificatie mislukken als
`UNLISTED file`.

---

## 4. Commando's

| commando | wat het doet |
|---|---|
| `pack <dir>` | elk bestand onder `<dir>` hashen, `SHA256SUMS` + `manifest.json` schrijven |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | elke hash herberekenen en vergelijken; de sums-digest tegen een externe anchor controleren; bij elke fout afsluiten met 1 |
| `anchor <dir>` | de `SHA256SUMS`-digest afdrukken (de waarde die is gereserveerd voor verankering op de chain) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | de eval-runner van het pakket op een seed-dataset uitvoeren en een resultaat-digest-receipt afdrukken |
| `dist <src> <out>` | de runtime-closure van `<src>` samenstellen in `<out>` met een chunktabel |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | chunkgewijs hervatbare fetch (vanuit `dir:` of `http://`), daarna volledige verificatie |

Notities:

- `pack` beschermt een bestaand **model-face**-`manifest.json` (een met
  `weights`/`config`/`freqs_q`/`tied`): het laat het bestand byte-identiek en
  vermeldt het in de sums. Bij een gewoon bestandspakket is `manifest.json` de
  eigen uitvoer van dit hulpmiddel en wordt het van hashen uitgesloten en daarna
  herschreven.
- `verify` accepteert beide coreutils-regelmodi — tekst (`hash␣␣path`, wat `pack`
  schrijft) en binair (`hash␣*path`, wat sommige gepubliceerde pakketten bevatten,
  optioneel met een voorafgaande `\` van Windows-builds). De digest-bytes zijn
  hetzelfde.
- `--chunk` bij `fetch` moet gelijk zijn aan de `chunk_size` die in `chunks.json`
  is vastgelegd; een afwijking wordt vóór elke overdracht geweigerd (de tabel is
  gezaghebbend).
- De dataset van `eval` is één seed per regel: 64 hex-tekens
  (hoofdletterongevoelig) of een decimale `u64`; lege regels en `#`-commentaar
  worden overgeslagen. `--config` wordt als herhaal-closure in de receipt
  gehasht; `--out` schrijft de receipt naar een bestand.

---

## 5. Hoe `verify` beslist

1. Lees `SHA256SUMS`; weiger elke regel waarvan het pad geen gewoon relatief pad
   is (geen `..`, absoluut, stuurbytes, `\`, spaties, `?`/`#`), en weiger dubbele
   regels (een herhaald pad betekent handmatig bewerken of een dubbel pack).
2. Vergelijk de vermelde padverzameling met de bestanden op schijf —
   **ontbrekende en niet-vermelde bestanden falen beide**.
3. Herbereken de SHA-256 van elk vermeld bestand en vergelijk.
4. Controleer de `SHA256SUMS`-digest tegen gezaghebbende metadata indien
   aanwezig: `release-manifest.json` op een dist-face, anders `manifest.json` op
   een bestandsface.
5. Als een anchor is opgegeven (`--anchor`, `VIDI_MODELS_ANCHOR`, of de
   `status.models_anchor` van de node), eis dan dat de sums-digest ermee
   overeenkomt — `ANCHOR MISMATCH` sluit af met 1. Anders de
   UNANCHORED-dispositie afdrukken.

Alleen stap 5 verandert "de download is intern consistent" in "dit is de
release". Alles daarvoor kan door het kanaal worden vervalst.

---

## 6. Bestandsformaten

`SHA256SUMS` (byte-stabiel, de anchor dekt exact deze bytes):

```
<64 lowercase hex>  <relative/path>\n
```

gesorteerd op pad (voorwaartse schuine strepen), één regel per bestand,
`\n`-regeleinden. Omdat de anchor de SHA-256 van de bytes van dit bestand is,
**maken regeleinden en volgorde deel uit van de anchor**: een sums-bestand dat
naar CRLF is bewerkt, komt niet meer overeen.

`manifest.json` (bestandsface, geschreven door `pack`):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — dezelfde vorm, geschreven door `dist`. `chunks.json`
(alleen dist) legt `chunk_size` vast en per bestand de `bytes`/`sha256` plus
`{off, len, sha256}` per chunk. `chunks.json` is overdrachtsmetadata: het maakt
geen deel uit van de sums, maar elke chunk die het beschrijft, wordt tijdens
`fetch` hash-gecontroleerd, en de afsluitende verificatie controleert alles
opnieuw tegen de verankerde `SHA256SUMS`.

Het volledige contract op byteniveau (maplayout, veldregels, hervatmodel en de
verificatie-beslisboom) staat in
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md).

---

## 7. Hoe de code is georganiseerd (`crates/vidi-models/src/main.rs`)

| gebied | ankers | verantwoordelijkheid |
|---|---|---|
| CLI-dispatch | `main`, `dir_of` | verb-routing; usage-face sluit af met 2 |
| padveiligheid | `safe_rel` | één poort voor elk metadatapad: alleen-relatief, geen traversal/absoluut/stuur/separatoren/Windows-apparaatnamen |
| pack/verify-kern | `collect`, `sha256_file`, `write_sums`, `verify_dir` | walk (symlinks geweigerd), hashen, driewegvergelijking, kruiscontroles |
| anchor | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | anchor-verwerving expliciet/ENV/node; UNANCHORED-openbaarmaking |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | closure-samenstelling, chunktabel, begrensde HTTP-range-GET, hash-gedreven hervatting |
| eval-runner | `hex32`, `parse_seed_line`, `cmd_eval` | getypeerde manifest-poorten, CPU-referentie-forward, resultaat-digest |
| gedeeld | `die`, `hex`, tests | getypeerd exit-1-face; unit-pins |

Het overdrachtspad is bewust **alleen-stdlib** (geen HTTP-client-crate): een
klein begrensd verzoek, tweefasig header/body-lezen en een chunktabel die wordt
gevalideerd voordat er een byte beweegt.

---

## 8. Exitcodes

| code | trigger |
|---|---|
| 0 | succes — `verify OK` afgedrukt (mogelijk met de UNANCHORED-dispositie) |
| 1 | elke operationele fout: IO/transport, misvormde artefacten, hash-/anchor-mismatch, corrupte chunk, tabelovertreding, vingerafdruk van de transcendental-tabel, geweigerde pakket-build |
| 2 | usage — onbekend commando, ontbrekend positioneel argument |
| 9 | drill-hook `VIDI_FETCH_DIE_AFTER_CHUNKS` (alleen debug-builds; misvormde waarde genegeerd) |

## 9. Omgevingsvariabelen

| var | effect |
|---|---|
| `VIDI_MODELS_ANCHOR` | standaard-anchor voor `verify`/`fetch` wanneer `--anchor` ontbreekt; moet 64 hex zijn of de run sterft |
| `VIDI_MODELS_CHUNK` | `dist`-chunkgrootte in bytes (standaard 64 MiB). **Niet gezet** → standaard; **gezet maar geen positief geheel getal** → getypeerde exit 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | alleen-debug-drill: afbreken na N gefetchte chunks (exit 9) |

---

## 10. Randvoorwaarden en bekende beperkingen

Lees dit voordat u automatisering erop bouwt:

- **Bestandsnamen**: paden met spaties, backslashes, `?`, `#`, stuurtekens,
  absolute vormen of `..`-segmenten worden op pack-tijd geweigerd (en opnieuw bij
  verify/fetch). Windows-gereserveerde apparaatnamen (`con`, `nul`, `com1`, …)
  worden op Windows geweigerd. Niet-UTF-8-bestandsnamen worden op pack-tijd met
  een getypeerde fout geweigerd.
- **Symlinks** in een pakket worden geweigerd: een gesymlinkte map zou de walk
  laten rondlopen en een gesymlinkt bestand zou bytes hashen die het pakket niet
  bevat.
- **Chunkgrootte**: `dist` weigert een chunk groter dan 1 GiB, en `fetch`
  weigert zo'n tabel — beide faces delen dezelfde limiet (standaard 64 MiB).
- **Eindpunten**: `fetch` spreekt alleen gewone `http://` — geen TLS, geen
  redirects — en bouwt verzoekdoelen uit bestandsnamen zonder percent-encoding.
  Namen met `%` hebben mogelijk een HTTP-server nodig die ruwe doelen tolereert.
- **Metadata-plafonds**: `chunks.json`/`SHA256SUMS`-bodies die zonder lengte
  worden gefetcht, zijn begrensd op 64 MiB; responsheaders zijn begrensd op
  64 KiB.
- **Eval-tensors**: elk tensorvenster is begrensd op 4 GiB; offset/count/shape
  (inclusief de count van een 1-D-vector) en de config-dims worden allemaal
  type-gecontroleerd voordat de engine wordt gebouwd. Eval laadt het
  gewichtsbestand in het geheugen — dimensioneer de machine dienovereenkomstig.
- **Onbekende flags en overtollige argumenten worden geweigerd** door elk
  werkwoord (exit 2), dus een typefout zoals `--anchro` is een fout in plaats
  van een stille UNANCHORED-run.
- **`fetch` heeft een schone uitvoermap nodig** en een dist-vormige bron (zie
  Snelstart); een `dir:`-bron mag niet de uitvoermap zelf zijn of ermee
  genest zijn.
- **`pack` overschrijft nooit een onbekend manifest**: een bestaand
  `manifest.json` dat noch een modelmanifest noch het bestandsface van dit
  hulpmiddel is, wordt geweigerd (een afgekapt modelmanifest werd vroeger juist
  via dit pad vernietigd).

---

## 11. Bouwen en testen

`cargo build --release` in een checkout van deze repo. De eval-runner is
afhankelijk van twee crates uit de zusterrepository
[vidi-kernels](https://github.com/vidichain/vidi-kernels) — `vidi-kernels-ref`
(CPU-referentie-engine) en `pow2-pcg64` (seed→prompt-afleiding) — die in deze
bronboom als lokale pad-afhankelijkheden worden opgelost; een zelfstandige build lost ze op dezelfde manier zodra de checkout van de zusterrepository naast deze repository staat (de ci haalt die op, gepind op de release-tag).

`cargo test -p vidi-models` voert de unit-pins plus de integratiefamilies uit:
pack-determinisme, padverzameling-gelijkheid, weigering van dubbele regels,
anchor-disposities, sums in binaire modus, vijandige chunktabellen,
symlink-voorplanting, vijandige HTTP-responses en eval-manifest-/dataset-poorten.

---

## 12. Begeleidende repo's

[vidi-mine](https://github.com/vidichain/vidi-mine) verbruikt de pakketten — zijn
`TN_PACK_DIR` wijst naar een pakketmap die is geproduceerd door `dist`/`fetch`
van dit hulpmiddel. [vidi-node](https://github.com/vidichain/vidi-node) bevat de
chain waarop de anchor zal worden vastgelegd (het node-face levert
`models_anchor` nog niet, dus `--node` meldt momenteel UNANCHORED met die reden;
`--anchor` is vandaag de werkende drager).

Testnet-tokens hebben geen waarde.

## Licentie

Apache-2.0 — zie [`LICENSE`](LICENSE).

**Als u deze code gebruikt**, staat Apache-2.0 u toe om hem te gebruiken, te
wijzigen en te herdistribueren — ook in closed-source- en commerciële producten —
zonder uw eigen wijzigingen te publiceren. In ruil daarvoor houdt u de
naamsvermelding zichtbaar: lever de [`LICENSE`](LICENSE) mee met de code, behoud
de copyright-/SPDX-vermeldingen in de bronbestanden en markeer bestanden die u
hebt gewijzigd. U hoeft VIDI niet te vermelden in uw product-UI of marketing; de
verplichting kleeft aan de gedistribueerde code. U mag de naam of het logo van
VIDI niet gebruiken alsof uw product officieel is.
