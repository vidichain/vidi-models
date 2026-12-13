# vidi-models — overiteľné vydania modelových balíkov

**Jazyky:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> Základ prekladu: zosynchronizované s [README.md](README.md) dňa 2026-12-13; anglický kanonický text je autoritatívny.

**Distribuujte váhy modelov overiteľne.** Ťažobná práca VIDI je skutočná
inferencia, takže ťažiari sťahujú veľké balíky váh — a musia vedieť dokázať, že
balík, ktorý stiahli, je balík, ktorý bol vydaný. Toto úložisko je nástroj, ktorý
to umožňuje: zahashuje balík, publikuje digest `SHA256SUMS`, dodáva runtime
uzávierku v blokoch odolných voči prerušeniu a overuje stiahnutý balík voči
**kotve získanej mimo kanála sťahovania**. Váhy sa **nikdy necommitujú do gitu**;
dodávajú sa ako artefakty vydania.

---

## 1. Aký problém rieši

Balík modelu je adresár tenzorov, manifest a niekoľko vedľajších súborov —
niekoľko gigabajtov. Dve veci sa môžu pokaziť:

1. **Poškodenie pri prenose** — bajt sa na linke prevrátil, skrátené sťahovanie,
   obnovený prenos, ktorý zošil dva rôzne súbory.
2. **Zámena** — server, z ktorého ste sťahovali, je kompromitovaný a servíruje
   *iný, ale vnútorne konzistentný* balík.

Samotné hashovanie rieši (1), ale nie (2): ak súbory, zoznam kontrolných súčtov a
tabuľka blokov pochádzajú všetky z toho istého kanála, škodlivý zdroj ich môže
koherentne prepísať všetky. Riešením je druhá, nezávislá hodnota — **kotva** —
ktorú získate inde (z reťazca, z prieskumníka, z podpísanej poznámky k vydaniu,
z terminálu iného operátora). `vidi-models` robí z oboch kontrol jediný príkaz.

### Dve úrovne dôvery

| úroveň | čo dokazuje | ako |
|---|---|---|
| vnútorne konzistentný | súbory zodpovedajú kontrolným súčtom, ktoré prišli s nimi | kontroluje sa vždy |
| autentický | tieto kontrolné súčty sú tie, ktoré boli vydané | len s vyhovujúcou **kotvou** |

`verify`/`fetch` **nikdy nevyhlasujú autentickosť bez kotvy**. Bez kotvy stále
spustia každú lokálnu kontrolu, potom vypíšu
`UNANCHORED — self-consistent only; <reason>` a skončia s kódom 0. Čítajte ten
riadok.

---

## 2. Pojmy

| pojem | význam |
|---|---|
| **pack** | adresár súborov na vydanie (tenzory, `manifest.json`, …) |
| **`SHA256SUMS`** | zoznam kontrolných súčtov: jeden riadok `<sha256>  <path>` na súbor, zoradený |
| **kotva** | SHA-256 **samotného súboru `SHA256SUMS`** — jediná hodnota, ktorú musíte získať mimo kanála |
| **runtime uzávierka** | podmnožina balíka, ktorú ťažiar skutočne číta (pozri `dist`) |
| **dist** | vytvorí distribúciu runtime uzávierky (súbory + tabuľka blokov + metadáta vydania) |
| **fetch** | stiahne dist v obnoviteľných blokoch a potom overí |
| **`models_anchor`** | pole, ktoré bude časom niesť odpoveď `status` uzla (plánované; `--node` hlási UNANCHORED, kým sa nedodá) |

Kotva je 64-znakový hex reťazec. `anchor <dir>` ho vypíše; `verify --anchor <hex>`
a `fetch --anchor <hex>` ho overia.

---

## 3. Rýchly štart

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

`fetch` konzumuje zdroj **v tvare dist** (potrebuje `chunks.json` a
`release-manifest.json`, oba vytvorené nástrojom `dist`). Sťahujte do **nového,
prázdneho** adresára: akýkoľvek zostávajúci súbor, ktorý nie je v prichádzajúcom
`SHA256SUMS`, spôsobí, že záverečná kontrola zlyhá ako `UNLISTED file`.

---

## 4. Príkazy

| príkaz | čo robí |
|---|---|
| `pack <dir>` | zahashuje každý súbor pod `<dir>`, zapíše `SHA256SUMS` + `manifest.json` |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | prepočíta každý hash a porovná; overí digest súčtov voči externej kotve; pri akomkoľvek zlyhaní skončí s 1 |
| `anchor <dir>` | vypíše digest `SHA256SUMS` (hodnota vyhradená na zakotvenie v reťazci) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | spustí eval runner balíka na seed datasete a vypíše potvrdenie s digestom výsledku |
| `dist <src> <out>` | zostaví runtime uzávierku `<src>` do `<out>` s tabuľkou blokov |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | blokové obnoviteľné sťahovanie (z `dir:` alebo `http://`), potom plná kontrola |

Poznámky:

- `pack` chráni existujúci **model-face** `manifest.json` (ten, ktorý nesie
  `weights`/`config`/`freqs_q`/`tied`): súbor nechá bajtovo identický a uvedie ho
  v súčtoch. Pri balíku obyčajných súborov je `manifest.json` vlastným výstupom
  tohto nástroja, je vylúčený z hashovania a potom prepísaný.
- `verify` akceptuje oba riadkové režimy coreutils — textový
  (`hash␣␣path`, ktorý zapisuje `pack`) a binárny (`hash␣*path`, ktorý nesú
  niektoré publikované balíky, voliteľne s vedúcim `\` z windowsových buildov).
  Bajty digestu sú rovnaké.
- `--chunk` pri `fetch` sa musí rovnať `chunk_size` zaznamenanému v
  `chunks.json`; nezhoda je odmietnutá pred akýmkoľvek prenosom (tabuľka je
  autoritatívna).
- Dataset pre `eval` je jeden seed na riadok: 64 hex znakov (bez ohľadu na
  veľkosť písmen) alebo desiatkové `u64`; prázdne riadky a komentáre `#` sa
  preskakujú. `--config` sa hashuje do potvrdenia ako uzávierka opätovného
  spustenia; `--out` zapíše potvrdenie do súboru.

---

## 5. Ako sa rozhoduje `verify`

1. Prečíta `SHA256SUMS`; odmietne každý riadok, ktorého cesta nie je obyčajná
   relatívna cesta (žiadne `..`, absolútne tvary, riadiace bajty, `\`, medzery,
   `?`/`#`), a odmietne duplicitné riadky (opakovaná cesta znamená ručné
   upravovanie alebo dvojitý pack).
2. Porovná množinu uvedených ciest so súbormi na disku — **chýbajúce aj
   neuvedené súbory zlyhajú rovnako**.
3. Prepočíta SHA-256 každého uvedeného súboru a porovná.
4. Skríži digest `SHA256SUMS` s autoritatívnymi metadátami, keď sú prítomné:
   `release-manifest.json` na dist strane, inak `manifest.json` na strane
   súborov.
5. Ak bola poskytnutá kotva (`--anchor`, `VIDI_MODELS_ANCHOR` alebo
   `status.models_anchor` uzla), vyžaduje, aby sa digest súčtov rovnal jej —
   `ANCHOR MISMATCH` skončí s 1. Inak vypíše dispozíciu UNANCHORED.

Iba krok 5 mení „stiahnutie je vnútorne konzistentné" na „toto je to vydanie".
Všetko pred ním môže kanál sfalšovať.

---

## 6. Formáty súborov

`SHA256SUMS` (bajtovo stabilný; kotva pokrýva presne tieto bajty):

```
<64 lowercase hex>  <relative/path>\n
```

zoradený podľa cesty (dopredné lomky), jeden riadok na súbor, konce riadkov `\n`.
Keďže kotva je SHA-256 bajtov tohto súboru, **konce riadkov a poradie sú súčasťou
kotvy**: súbor súčtov upravený na CRLF už nevyhovuje.

`manifest.json` (strana súborov, zapisuje `pack`):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — rovnaký tvar, zapisuje `dist`. `chunks.json` (len dist)
zaznamenáva `chunk_size` a pre každý súbor jeho `bytes`/`sha256` plus
`{off, len, sha256}` na každý blok. `chunks.json` sú metadáta prenosu: nie je
súčasťou súčtov, ale každý blok, ktorý opisuje, prechádza hashovou bránou počas
`fetch` a záverečná kontrola znova overí všetko voči zakotvenému `SHA256SUMS`.

Úplný bajtový kontrakt (usporiadanie adresára, pravidlá polí, model obnovy a
rozhodovací strom overovania) je v
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md).

---

## 7. Ako je organizovaný kód (`crates/vidi-models/src/main.rs`)

| oblasť | kotvy | zodpovednosť |
|---|---|---|
| CLI dispečing | `main`, `dir_of` | smerovanie slovies; používateľská strana skončí s 2 |
| bezpečnosť ciest | `safe_rel` | jedna brána pre každú cestu metadát: len relatívna, žiadne prechádzanie/absolútne/riadiace/oddeľovače/názvy zariadení Windows |
| jadro pack/verify | `collect`, `sha256_file`, `write_sums`, `verify_dir` | prechádzanie (symlinky odmietnuté), hashovanie, trojcestné porovnanie, krížové kontroly |
| kotva | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | získanie kotvy explicitne/ENV/uzlom; zverejnenie UNANCHORED |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | zostavenie uzávierky, tabuľka blokov, ohraničený HTTP range GET, obnova riadená hashom |
| eval runner | `hex32`, `parse_seed_line`, `cmd_eval` | typované brány manifestu, CPU referenčný forward, digest výsledku |
| spoločné | `die`, `hex`, tests | typovaná exit-1 strana; unit pin-y |

Prenosová cesta je zámerne **len stdlib** (žiadny HTTP klientský crate): malá
ohraničená požiadavka, dvojfázové čítanie hlavičky/tela a tabuľka blokov
validovaná predtým, než sa pohne čo i len jeden bajt.

---

## 8. Návratové kódy

| kód | spúšťač |
|---|---|
| 0 | úspech — vypísané `verify OK` (prípadne s dispozíciou UNANCHORED) |
| 1 | akékoľvek operačné zlyhanie: IO/transport, poškodené artefakty, nezhoda hash/kotva, poškodený blok, porušenie tabuľky, odtlačok tabuľky transcendentných konštánt, odmietnuté zostavenie balíka |
| 2 | používanie — neznámy príkaz, chýbajúci pozičný argument |
| 9 | drill hák `VIDI_FETCH_DIE_AFTER_CHUNKS` (len debug buildy; poškodená hodnota sa ignoruje) |

## 9. Premenné prostredia

| premenná | účinok |
|---|---|
| `VIDI_MODELS_ANCHOR` | predvolená kotva pre `verify`/`fetch`, keď `--anchor` chýba; musí byť 64 hex, inak beh zomrie |
| `VIDI_MODELS_CHUNK` | veľkosť bloku `dist` v bajtoch (predvolene 64 MiB). **Nenastavená** → predvolená; **nastavená, ale nie kladné celé číslo** → typovaný exit 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | drill len pre debug: prerušiť po N stiahnutých blokoch (exit 9) |

---

## 10. Hraničné podmienky a známe obmedzenia

Prečítajte si to pred písaním automatizácie navrchu:

- **Názvy súborov**: cesty s medzerami, spätnými lomkami, `?`, `#`, riadiacimi
  znakmi, absolútnymi tvarmi alebo segmentmi `..` sú odmietnuté pri packu (a
  znova pri verify/fetch). Rezervované názvy zariadení Windows (`con`, `nul`,
  `com1`, …) sú odmietnuté na Windows. Názvy súborov, ktoré nie sú UTF-8, sú pri
  packu odmietnuté typovanou chybou.
- **Symlinky** v balíku sú odmietnuté: symlinkovaný adresár by zacyklil
  prechádzanie a symlinkovaný súbor by hashoval bajty, ktoré balík nenesie.
- **Veľkosť bloku**: `dist` odmietne blok väčší ako 1 GiB a `fetch` odmietne
  takú tabuľku — obe strany zdieľajú rovnaký strop (predvolene 64 MiB).
- **Koncové body**: `fetch` hovorí len obyčajným `http://` — žiadne TLS, žiadne
  presmerovania — a zostavuje ciele požiadaviek z názvov súborov bez
  percentuálneho kódovania. Názvy obsahujúce `%` môžu vyžadovať HTTP server,
  ktorý toleruje surové ciele.
- **Limity metadát**: telá `chunks.json`/`SHA256SUMS` stiahnuté bez dĺžky sú
  obmedzené na 64 MiB; hlavičky odpovedí sú obmedzené na 64 KiB.
- **Eval tenzory**: každé okno tenzora je obmedzené na 4 GiB; offset/count/shape
  (vrátane count jednorozmerného vektora) a rozmery configu sa všetky typovo
  kontrolujú pred zostavením enginu. Eval načíta súbor váh do pamäte — dimenzujte
  stroj podľa toho.
- **Neznáme prepínače a nadbytočné argumenty sú odmietnuté** každým slovesom
  (exit 2), takže preklep ako `--anchro` je chyba namiesto tichého behu s
  UNANCHORED.
- **`fetch` potrebuje čistý výstupný adresár** a zdroj v tvare dist (pozri
  Rýchly štart); zdroj `dir:` nesmie byť samotným výstupným adresárom ani sa s
  ním vnárať.
- **`pack` nikdy neprepíše neznámy manifest**: existujúci `manifest.json`, ktorý
  nie je ani modelovým manifestom, ani stranou súborov tohto nástroja, je
  odmietnutý (skrátený modelový manifest bol predtým zničený presne touto
  cestou).

---

## 11. Zostavovanie a testovanie

`cargo build --release` v pracovnej kópii tohto úložiska. Eval runner závisí od
dvoch crate-ov zo susedného úložiska
[vidi-kernels](https://github.com/vidichain/vidi-kernels) — `vidi-kernels-ref`
(CPU referenčný engine) a `pow2-pcg64` (odvodenie seed→prompt) — rozlíšených ako
lokálne path závislosti v tomto zdrojovom strome; samostatné zostavenie ich rozlíši rovnako, keď checkout susedného úložiska leží vedľa tohto úložiska (ci si ho stiahne pripnuté na jeho vydanú značku).

`cargo test -p vidi-models` spúšťa unit pin-y plus integračné rodiny:
determinizmus packu, rovnosť množiny ciest, odmietnutie duplicitných riadkov,
dispozície kotvy, súčty v binárnom režime, nepriateľské tabuľky blokov,
vopred zasadené symlinky, nepriateľské HTTP odpovede a brány manifestu/datasetu
eval.

---

## 12. Sprievodné úložiská

[vidi-mine](https://github.com/vidichain/vidi-mine) konzumuje balíky — jeho
`TN_PACK_DIR` ukazuje na adresár balíka vytvorený príkazmi `dist`/`fetch` tohto
nástroja. [vidi-node](https://github.com/vidichain/vidi-node) drží reťazec, na
ktorý bude kotva zaznamenaná (strana uzla zatiaľ neposkytuje `models_anchor`,
takže `--node` v súčasnosti hlási UNANCHORED s týmto dôvodom; `--anchor` je dnes
funkčný nosič).

Tokeny testnetu nemajú žiadnu hodnotu.

## Licencia

Apache-2.0 — pozri [`LICENSE`](LICENSE).

**Ak používate tento kód**, Apache-2.0 vám umožňuje používať ho, upravovať a
ďalej šíriť — vrátane v uzavretých a komerčných produktoch — bez zverejnenia
vašich vlastných zmien. Na oplátku zachovajte viditeľné uvedenie autorstva:
dodávajte [`LICENSE`](LICENSE) spolu s kódom, zachovajte upozornenia na autorské
práva/SPDX v zdrojových súboroch a označte súbory, ktoré ste zmenili. Nemusíte
uvádzať VIDI v UI ani marketingu svojho produktu; povinnosť sa viaže na
distribuovaný kód. Nesmiete používať názov alebo logo VIDI tak, ako keby bol váš
produkt oficiálny.
