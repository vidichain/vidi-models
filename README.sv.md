# vidi-models — verifierbara utgåvor av modellpaket

**Språk:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> Översättningsbas: synkroniserad med [README.md](README.md) 2026-12-13; den engelska kanoniska texten är auktoritativ.

**Distribuera modellvikter verifierbart.** VIDI:s gruvdriftsarbete är verklig
inferens, så gruvarbetare laddar ner stora viktpaket — och måste kunna bevisa att
paketet de laddade ner är paketet som gavs ut. Det här arkivet är verktyget som
gör det möjligt: det hashar ett paket, publicerar en `SHA256SUMS`-digest,
levererar runtime-stängningen i avbrottssäkra bitar och kontrollerar ett
nedladdat paket mot ett **ankare som hämtats utanför nedladdningskanalen**.
Vikter **committas aldrig till git**; de levereras som release-artefakter.

---

## 1. Problemet det löser

Ett modellpaket är en katalog med tensorer, ett manifest och några sidofiler —
flera gigabyte. Två saker kan gå fel:

1. **Transportkorruption** — en byte vände på vägen, en trunkerad nedladdning, en
   återupptagen överföring som sydde ihop två olika filer.
2. **Utbyte** — servern du laddade ner från är komprometterad och serverar ett
   *annat men självkonsistent* paket.

Enbart hashning löser (1) men inte (2): om filerna, kontrollsummelistan och
bittabellen alla kommer från samma kanal kan en illasinnad källa skriva om dem
alla koherent. Lösningen är ett andra, oberoende värde — ett **ankare** — som du
hämtar någon annanstans (från kedjan, en utforskare, en signerad
utgivningsanteckning, en annan operatörs terminal). `vidi-models` gör båda kontrollerna till
ett enda kommando.

### Två förtroendenivåer

| nivå | vad det bevisar | hur |
|---|---|---|
| självkonsistent | filerna matchar kontrollsummorna som kom med dem | kontrolleras alltid |
| autentisk | dessa kontrollsummor är de som gavs ut | endast med ett matchande **ankare** |

`verify`/`fetch` **hävdar aldrig autenticitet utan ett ankare**. Utan ankare kör
de ändå varje lokal kontroll och skriver sedan ut
`UNANCHORED — self-consistent only; <reason>` och avslutar med 0. Läs den raden.

---

## 2. Begrepp

| term | betydelse |
|---|---|
| **pack** | en katalog med filer som ska ges ut (tensorer, `manifest.json`, …) |
| **`SHA256SUMS`** | kontrollsummelistan: en rad `<sha256>  <path>` per fil, sorterad |
| **ankare** | SHA-256 för **själva `SHA256SUMS`-filen** — det enda värde du måste hämta utanför kanalen |
| **runtime-stängning** | delmängden av ett paket som gruvarbetaren faktiskt läser (se `dist`) |
| **dist** | producera en runtime-stängningsdistribution (filer + bittabell + releasemetadata) |
| **fetch** | ladda ner en dist i återupptagbara bitar och verifiera sedan |
| **`models_anchor`** | fältet som nodens `status`-svar så småningom kommer att bära (planerat; `--node` rapporterar UNANCHORED tills det levereras) |

Ankaret är en sträng på 64 hextecken. `anchor <dir>` skriver ut det;
`verify --anchor <hex>` och `fetch --anchor <hex>` kontrollerar det.

---

## 3. Snabbstart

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

`fetch` konsumerar en **dist-formad** källa (den behöver `chunks.json` och
`release-manifest.json`, båda producerade av `dist`). Ladda ner till en **fräsch,
tom** katalog: varje kvarvarande fil som inte finns i den inkommande
`SHA256SUMS` gör att den avslutande verifieringen misslyckas som `UNLISTED file`.

---

## 4. Kommandon

| kommando | vad det gör |
|---|---|
| `pack <dir>` | hashar varje fil under `<dir>`, skriver `SHA256SUMS` + `manifest.json` |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | räknar om varje hash och jämför; kontrollerar summdigesten mot ett externt ankare; avslutar med 1 vid varje fel |
| `anchor <dir>` | skriver ut `SHA256SUMS`-digesten (värdet som reserverats för ankring i kedjan) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | kör paketets eval-runner på ett seed-dataset och skriver ut ett resultatdigest-kvitto |
| `dist <src> <out>` | monterar runtime-stängningen av `<src>` i `<out>` med en bittabell |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | bitvis återupptagbar nedladdning (från `dir:` eller `http://`) och sedan full verifiering |

Anmärkningar:

- `pack` skyddar ett befintligt **model-face** `manifest.json` (ett som bär
  `weights`/`config`/`freqs_q`/`tied`): det lämnar filen byte-identisk och listar
  den i summorna. På ett paket med vanliga filer är `manifest.json` det här
  verktygets egen utdata och utesluts från hashning och skrivs sedan om.
- `verify` accepterar båda coreutils radlägena — text (`hash␣␣path`, vad `pack`
  skriver) och binärt (`hash␣*path`, vad vissa publicerade paket bär, valfritt
  med ett inledande `\` från Windows-byggen). Digestens byte är desamma.
- `--chunk` på `fetch` måste vara lika med `chunk_size` som registrerats i
  `chunks.json`; en avvikelse avvisas före varje överföring (tabellen är
  auktoritativ).
- `eval`s dataset är ett seed per rad: 64 hextecken (skiftlägesokänsligt) eller
  ett decimalt `u64`; tomma rader och `#`-kommentarer hoppas över. `--config`
  hashas in i kvittot som en omkörningsstängning; `--out` skriver kvittot till en
  fil.

---

## 5. Hur `verify` avgör

1. Läs `SHA256SUMS`; avvisa varje rad vars path inte är en vanlig relativ path
   (inga `..`, absoluta former, styrtecken, `\`, mellanslag, `?`/`#`) och avvisa
   dubblerade rader (en upprepad path betyder handredigering eller en dubbel
   pack).
2. Jämför den listade path-mängden med filerna på disk — **saknade och icke
   listade filer misslyckas båda**.
3. Räkna om SHA-256 för varje listad fil och jämför.
4. Korskontrollera `SHA256SUMS`-digesten mot auktoritativ metadata när den finns:
   `release-manifest.json` på en dist-yta, annars `manifest.json` på en fil-yta.
5. Om ett ankare angavs (`--anchor`, `VIDI_MODELS_ANCHOR` eller nodens
   `status.models_anchor`), kräv att summdigesten är lika med det —
   `ANCHOR MISMATCH` avslutar med 1. Annars skrivs UNANCHORED-dispositionen ut.

Endast steg 5 förvandlar "nedladdningen är internt konsistent" till "detta är
utgåvan". Allt före det kan förfalskas av kanalen.

---

## 6. Filformat

`SHA256SUMS` (bajtstabil; ankaret täcker exakt dessa byte):

```
<64 lowercase hex>  <relative/path>\n
```

sorterad efter path (snedstreck), en rad per fil, `\n`-radbrytningar. Eftersom
ankaret är SHA-256 av den här filens byte är **radbrytningar och ordning en del
av ankaret**: en summafil som redigerats till CRLF matchar inte längre.

`manifest.json` (fil-yta, skriven av `pack`):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — samma form, skriven av `dist`. `chunks.json` (endast
dist) registrerar `chunk_size` och, per fil, dess `bytes`/`sha256` plus
`{off, len, sha256}` per bit. `chunks.json` är överföringsmetadata: det ingår
inte i summorna, men varje bit det beskriver hash-grindas under `fetch`, och den
avslutande verifieringen kontrollerar om allt mot den ankrade `SHA256SUMS`.

Det fullständiga byte-kontraktet (kataloglayout, fältregler, återupptagningsmodell
och verifieringens beslutsträd) finns i
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md).

---

## 7. Hur koden är organiserad (`crates/vidi-models/src/main.rs`)

| område | ankare | ansvar |
|---|---|---|
| CLI-dispatch | `main`, `dir_of` | verbdirigering; användningsytan avslutar med 2 |
| pathsäkerhet | `safe_rel` | en grind för varje metadatapath: endast relativ, ingen traversal/absolut/styrtecken/separatorer/Windows-enhetsnamn |
| pack/verify-kärna | `collect`, `sha256_file`, `write_sums`, `verify_dir` | genomgång (symlänkar avvisas), hashning, trevägskomparation, korskontroller |
| ankare | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | ankare explicit/ENV/nod; UNANCHORED-upplysning |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | stängningsmontering, bittabell, avgränsad HTTP range GET, hashdriven återupptagning |
| eval-runner | `hex32`, `parse_seed_line`, `cmd_eval` | typade manifestgrindar, CPU-referens-forward, resultatdigest |
| delat | `die`, `hex`, tests | typad exit-1-yta; unit-pinnar |

Överföringsvägen är medvetet **enbart stdlib** (ingen HTTP-klientcrate): en liten
avgränsad begäran, tvåfasig läsning av header/body och en bittabell som
valideras innan någon byte flyttas.

---

## 8. Exitkoder

| kod | utlösare |
|---|---|
| 0 | framgång — `verify OK` utskrivet (möjligen med UNANCHORED-dispositionen) |
| 1 | varje operativt fel: IO/transport, missformade artefakter, hash/ankare-mismatch, korrupt bit, tabellöverträdelse, fingeravtryck för tabellen över transcendenta konstanter, avvisat paketbygge |
| 2 | användning — okänt kommando, saknat positionellt argument |
| 9 | drillkrok `VIDI_FETCH_DIE_AFTER_CHUNKS` (endast debug-byggen; missformade värden ignoreras) |

## 9. Miljövariabler

| variabel | effekt |
|---|---|
| `VIDI_MODELS_ANCHOR` | standardankare för `verify`/`fetch` när `--anchor` saknas; måste vara 64 hex annars dör körningen |
| `VIDI_MODELS_CHUNK` | `dist`-bitstorlek i byte (standard 64 MiB). **Oaven** → standard; **satt men inte ett positivt heltal** → typad exit 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | endast debug-drill: avbryt efter N hämtade bitar (exit 9) |

---

## 10. Gränsvillkor och kända begränsningar

Läs detta innan du bygger automation ovanpå:

- **Filnamn**: paths med mellanslag, bakåtsnedstreck, `?`, `#`, styrtecken,
  absoluta former eller `..`-segment avvisas vid pack (och igen vid verify/fetch).
  Windows reserverade enhetsnamn (`con`, `nul`, `com1`, …) avvisas på Windows.
  Filnamn som inte är UTF-8 avvisas vid pack med ett typat fel.
- **Symlänkar** i ett paket avvisas: en symlänkad katalog skulle loopa
  genomgången och en symlänkad fil skulle hasha byte som paketet inte bär.
- **Bitstorlek**: `dist` avvisar en bit större än 1 GiB, och `fetch` avvisar en
  sådan tabell — de två ytorna delar samma tak (standard 64 MiB).
- **Endpoints**: `fetch` talar endast vanlig `http://` — ingen TLS, inga
  omdirigeringar — och bygger begäransmål från filnamn utan procentkodning.
  Namn som innehåller `%` kan kräva en HTTP-server som tolererar råa mål.
- **Metadatatak**: `chunks.json`/`SHA256SUMS`-kroppar som hämtas utan längd
  begränsas till 64 MiB; svarshuvuden begränsas till 64 KiB.
- **Eval-tensorer**: varje tensorfönster begränsas till 4 GiB;
  offset/count/shape (inklusive count för en 1-D-vektor) och config-dimensionerna
  typkontrolleras alla innan motorn byggs. Eval laddar viktfilen i minnet —
  dimensionera maskinen därefter.
- **Okända flaggor och överskottsargument avvisas** av varje verb (exit 2), så
  en felstavning som `--anchro` är ett fel i stället för en tyst
  UNANCHORED-körning.
- **`fetch` behöver en ren utdatakatalog** och en dist-formad källa (se
  Snabbstart); en `dir:`-källa får inte vara själva utdatakatalogen eller nästla
  sig med den.
- **`pack` skriver aldrig över ett okänt manifest**: ett befintligt
  `manifest.json` som varken är ett modellmanifest eller det här verktygets
  fil-yta avvisas (ett trunkerat modellmanifest förstördes tidigare av exakt den
  här vägen).

---

## 11. Bygga och testa

`cargo build --release` i en arbetskopia av det här arkivet. Eval-runnern beror
på två crates från det närliggande
[vidi-kernels](https://github.com/vidichain/vidi-kernels)-arkivet —
`vidi-kernels-ref` (CPU-referensmotor) och `pow2-pcg64` (seed→prompt-derivering)
— lösta som lokala path-beroenden i det här källträdet; ett fristående bygge löser dem på samma sätt när närliggande arkivets checkout ligger bredvid detta arkiv (ci hämtar arkivet pinnat på dess release-tagg).

`cargo test -p vidi-models` kör unit-pinnarna plus integrationsfamiljerna:
pack-determinism, path-mängdlikhet, avvisande av dubblerade rader,
ankardispositioner, summor i binärt läge, fientliga bittabeller, i förväg
planterade symlänkar, fientliga HTTP-svar och eval-manifest/dataset-grindar.

---

## 12. Kompletterande arkiv

[vidi-mine](https://github.com/vidichain/vidi-mine) konsumerar paketen — dess
`TN_PACK_DIR` pekar på en paketkatalog producerad av det här verktygets
`dist`/`fetch`. [vidi-node](https://github.com/vidichain/vidi-node) håller kedjan
som ankaret kommer att registreras på (nodens yta serverar ännu inte
`models_anchor`, så `--node` rapporterar för närvarande UNANCHORED med det skälet;
`--anchor` är den fungerande bäraren idag).

Testnätstoken har inget värde.

## Licens

Apache-2.0 — se [`LICENSE`](LICENSE).

**Om du använder den här koden** låter Apache-2.0 dig använda, ändra och
vidaredistribuera den — även i slutna och kommersiella produkter — utan att
publicera dina egna ändringar. I gengäld ska du hålla erkännandet av
upphovsmannaskapet synligt:
leverera [`LICENSE`](LICENSE) tillsammans med koden, behåll
upphovsrätts-/SPDX-notiserna i källfilerna och markera filer du ändrat. Du
behöver inte nämna VIDI i din produkt-UI eller marknadsföring; skyldigheten
följer den distribuerade koden. Du får inte använda VIDI-namnet eller logotypen
som om din produkt vore officiell.
