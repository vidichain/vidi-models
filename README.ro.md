# vidi-models — versiuni verificabile de pachete de model

**Limbi:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> Linie de bază a traducerii: sincronizat cu [README.md](README.md) la 2026-12-13; originalul englez canonic este autoritar.

**Distribuiți ponderile modelelor în mod verificabil.** Munca de minerit a VIDI
este inferență reală, așa că minerii descarcă pachete mari de ponderi — și trebuie
să poată dovedi că pachetul descărcat este pachetul care a fost lansat. Acest
depozit este instrumentul care face acest lucru posibil: calculează hash-ul unui
pachet, publică un digest `SHA256SUMS`, livrează închiderea de runtime în bucăți
rezistente la întrerupere și verifică un pachet descărcat față de o **ancoră
obținută în afara canalului de descărcare**. Ponderile **nu sunt niciodată
confirmate în git**; ele sunt livrate ca artefacte de versiune.

---

## 1. Problema pe care o rezolvă

Un pachet de model este un director de tensori, un manifest și câteva fișiere
auxiliare — câțiva gigabaiți. Două lucruri pot merge prost:

1. **Corupere la transport** — un octet s-a inversat pe fir, o descărcare
   trunchiată, un transfer reluat care a cusut două fișiere diferite împreună.
2. **Substituire** — serverul de la care ați descărcat este compromis și servește
   un pachet *diferit, dar auto-coerent*.

Doar hash-uirea rezolvă (1), dar nu (2): dacă fișierele, lista de sume de control
și tabelul de bucăți provin toate din același canal, o sursă malițioasă le poate
rescrie pe toate coerent. Soluția este o a doua valoare independentă — o
**ancoră** — pe care o obțineți în altă parte (din lanț, dintr-un explorator,
dintr-o notă de versiune semnată, din terminalul unui alt operator). `vidi-models`
reduce ambele verificări la o singură comandă.

### Două niveluri de încredere

| nivel | ce dovedește | cum |
|---|---|---|
| auto-coerent | fișierele corespund sumelor de control sosite cu ele | verificat întotdeauna |
| autentic | acele sume de control sunt cele care au fost lansate | numai cu o **ancoră** potrivită |

`verify`/`fetch` **nu revendică niciodată autenticitatea fără o ancoră**. Fără
ancoră, rulează totuși fiecare verificare locală, apoi afișează
`UNANCHORED — self-consistent only; <reason>` și se încheie cu codul 0. Citiți
acea linie.

---

## 2. Concepte

| termen | semnificație |
|---|---|
| **pack** | un director de fișiere de lansat (tensori, `manifest.json`, …) |
| **`SHA256SUMS`** | lista de sume de control: o linie `<sha256>  <path>` per fișier, sortată |
| **ancoră** | SHA-256 al **fișierului `SHA256SUMS` însuși** — singura valoare pe care trebuie să o obțineți în afara canalului |
| **închidere de runtime** | subsetul unui pachet pe care minerul îl citește efectiv (vezi `dist`) |
| **dist** | produce o distribuție de închidere de runtime (fișiere + tabel de bucăți + metadate de versiune) |
| **fetch** | descarcă un dist în bucăți reluabile, apoi verifică |
| **`models_anchor`** | câmpul pe care răspunsul `status` al nodului îl va purta în cele din urmă (planificat; `--node` raportează UNANCHORED până când apare) |

Ancora este un șir de 64 de caractere hexazecimale. `anchor <dir>` îl afișează;
`verify --anchor <hex>` și `fetch --anchor <hex>` îl verifică.

---

## 3. Pornire rapidă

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

`fetch` consumă o sursă **în formă de dist** (are nevoie de `chunks.json` și
`release-manifest.json`, ambele produse de `dist`). Descărcați într-un director
**nou, gol**: orice fișier rămas care nu este în `SHA256SUMS`-ul primit face ca
verificarea finală să eșueze ca `UNLISTED file`.

---

## 4. Comenzi

| comandă | ce face |
|---|---|
| `pack <dir>` | calculează hash-ul fiecărui fișier din `<dir>`, scrie `SHA256SUMS` + `manifest.json` |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | recalculează fiecare hash și compară; verifică digestul sumelor față de o ancoră externă; ieșire 1 la orice eșec |
| `anchor <dir>` | afișează digestul `SHA256SUMS` (valoarea rezervată pentru ancorarea în lanț) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | rulează runner-ul eval al pachetului pe un set de date seed și afișează o chitanță-digest a rezultatului |
| `dist <src> <out>` | asamblează închiderea de runtime a `<src>` în `<out>` cu un tabel de bucăți |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | descărcare în bucăți reluabilă (din `dir:` sau `http://`), apoi verificare completă |

Note:

- `pack` protejează un `manifest.json` **model-face** existent (unul care poartă
  `weights`/`config`/`freqs_q`/`tied`): lasă fișierul identic octet cu octet și îl
  listează în sume. Pe un pachet de fișiere simple, `manifest.json` este propria
  ieșire a instrumentului și este exclus de la hash-uire, apoi rescris.
- `verify` acceptă ambele moduri de linie coreutils — text (`hash␣␣path`, ce scrie
  `pack`) și binar (`hash␣*path`, pe care îl poartă unele pachete publicate,
  opțional cu un `\` inițial din build-urile Windows). Octeții digestului sunt
  aceiași.
- `--chunk` la `fetch` trebuie să fie egal cu `chunk_size` înregistrat în
  `chunks.json`; o nepotrivire este refuzată înainte de orice transfer (tabelul
  este autoritar).
- Setul de date al `eval` este un seed pe linie: 64 de caractere hex (fără
  distincție de majuscule/minuscule) sau un `u64` zecimal; liniile goale și
  comentariile `#` sunt ignorate. `--config` este hash-uit în chitanță ca
  închidere de re-rulare; `--out` scrie chitanța într-un fișier.

---

## 5. Cum decide `verify`

1. Citește `SHA256SUMS`; refuză orice linie al cărei path nu este un path relativ
   simplu (fără `..`, absolut, octeți de control, `\`, spații, `?`/`#`) și refuză
   liniile duplicate (un path repetat înseamnă editare manuală sau un pack dublu).
2. Compară mulțimea de path-uri listate cu fișierele de pe disc — **fișierele
   lipsă și cele nelistate eșuează amândouă**.
3. Recalculează SHA-256 pentru fiecare fișier listat și compară.
4. Verifică încrucișat digestul `SHA256SUMS` cu metadatele autoritare când sunt
   prezente: `release-manifest.json` pe o față dist, altfel `manifest.json` pe o
   față de fișiere.
5. Dacă a fost furnizată o ancoră (`--anchor`, `VIDI_MODELS_ANCHOR` sau
   `status.models_anchor` al nodului), cere ca digestul sumelor să fie egal cu ea
   — `ANCHOR MISMATCH` iese cu 1. Altfel afișează dispoziția UNANCHORED.

Numai pasul 5 transformă „descărcarea este intern consistentă" în „aceasta este
versiunea". Tot ce vine înaintea lui poate fi falsificat de canal.

---

## 6. Formate de fișiere

`SHA256SUMS` (stabil la nivel de octet; ancora acoperă exact acești octeți):

```
<64 lowercase hex>  <relative/path>\n
```

sortat după path (slash-uri normale), o linie per fișier, terminații de linie
`\n`. Deoarece ancora este SHA-256 al octeților acestui fișier, **terminațiile de
linie și ordinea fac parte din ancoră**: un fișier de sume editat cu CRLF nu mai
corespunde.

`manifest.json` (față de fișiere, scris de `pack`):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — aceeași formă, scris de `dist`. `chunks.json` (numai
dist) înregistrează `chunk_size` și, per fișier, `bytes`/`sha256` plus
`{off, len, sha256}` per bucată. `chunks.json` este metadată de transfer: nu face
parte din sume, dar fiecare bucată pe care o descrie este hash-verificată în
timpul `fetch`, iar verificarea finală recontrolează totul față de `SHA256SUMS`
ancorat.

Contractul complet la nivel de octet (aspectul directorului, regulile câmpurilor,
modelul de reluare și arborele de decizie al verificării) este în
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md).

---

## 7. Cum este organizat codul (`crates/vidi-models/src/main.rs`)

| zonă | ancore | responsabilitate |
|---|---|---|
| dispecerizare CLI | `main`, `dir_of` | rutarea verbelor; fața de utilizare iese cu 2 |
| siguranța path-urilor | `safe_rel` | o singură poartă pentru fiecare path de metadată: doar relativ, fără traversare/absolut/control/separatori/nume de dispozitiv Windows |
| nucleu pack/verify | `collect`, `sha256_file`, `write_sums`, `verify_dir` | parcurgere (symlink-urile refuzate), hash, comparație în trei direcții, verificări încrucișate |
| ancoră | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | obținerea ancorei explicit/ENV/nod; divulgarea UNANCHORED |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | asamblarea închiderii, tabelul de bucăți, HTTP range GET mărginit, reluare condusă de hash |
| runner eval | `hex32`, `parse_seed_line`, `cmd_eval` | porți tipizate de manifest, forward de referință CPU, digest de rezultat |
| comun | `die`, `hex`, tests | față tipizată exit-1; pin-uri unitare |

Calea de transfer este în mod deliberat **doar stdlib** (fără crate de client
HTTP): o cerere mică și mărginită, citire headers/corp în două faze și un tabel
de bucăți validat înainte de a se mișca vreun octet.

---

## 8. Coduri de ieșire

| cod | declanșator |
|---|---|
| 0 | succes — s-a afișat `verify OK` (posibil cu dispoziția UNANCHORED) |
| 1 | orice eșec operațional: IO/transport, artefacte malformate, nepotrivire hash/ancoră, bucată coruptă, încălcare de tabel, amprenta tabelului de constante transcendente, build de pachet respins |
| 2 | utilizare — comandă necunoscută, argument pozițional lipsă |
| 9 | cârlig de drill `VIDI_FETCH_DIE_AFTER_CHUNKS` (numai build-uri debug; valoarea malformată este ignorată) |

## 9. Variabile de mediu

| variabilă | efect |
|---|---|
| `VIDI_MODELS_ANCHOR` | ancoră implicită pentru `verify`/`fetch` când `--anchor` lipsește; trebuie să fie 64 hex, altfel rularea moare |
| `VIDI_MODELS_CHUNK` | dimensiunea bucății `dist` în octeți (implicit 64 MiB). **Nesetată** → implicit; **setată dar nu întreg pozitiv** → exit 1 tipizat |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | drill numai debug: abort după N bucăți descărcate (exit 9) |

---

## 10. Condiții de limită și limitări cunoscute

Citiți aceasta înainte de a scrie automatizări deasupra:

- **Nume de fișiere**: path-urile cu spații, backslash-uri, `?`, `#`, caractere
  de control, forme absolute sau segmente `..` sunt refuzate la momentul pack
  (și din nou la verify/fetch). Numele de dispozitiv rezervate Windows (`con`,
  `nul`, `com1`, …) sunt refuzate pe Windows. Numele de fișiere care nu sunt
  UTF-8 sunt refuzate la momentul pack cu o eroare tipizată.
- **Symlink-urile** dintr-un pachet sunt refuzate: un director symlink ar bucla
  parcurgerea, iar un fișier symlink ar hash-ui octeți pe care pachetul nu îi
  poartă.
- **Dimensiunea bucății**: `dist` refuză o bucată mai mare de 1 GiB, iar `fetch`
  refuză o astfel de tabelă — cele două fețe împart același plafon (implicit
  64 MiB).
- **Endpoint-uri**: `fetch` vorbește doar `http://` simplu — fără TLS, fără
  redirectări — și construiește țintele cererilor din numele fișierelor fără
  codificare procentuală. Numele care conțin `%` pot necesita un server HTTP care
  tolerează ținte brute.
- **Limite de metadată**: corpurile `chunks.json`/`SHA256SUMS` descărcate fără
  lungime sunt limitate la 64 MiB; antetele de răspuns sunt limitate la 64 KiB.
- **Tensori eval**: fiecare fereastră de tensor este limitată la 4 GiB;
  offset/count/shape (inclusiv count-ul unui vector 1-D) și dimensiunile
  config-ului sunt toate verificate de tip înainte de construirea motorului. Eval
  încarcă fișierul de ponderi în memorie — dimensionați mașina în consecință.
- **Steagurile necunoscute și argumentele în surplus sunt refuzate** de fiecare
  verb (exit 2), așa că o greșeală de tipar precum `--anchro` este o eroare în
  loc de o rulare UNANCHORED silențioasă.
- **`fetch` are nevoie de un director de ieșire curat** și de o sursă în formă de
  dist (vezi Pornire rapidă); o sursă `dir:` nu poate fi chiar directorul de
  ieșire și nu se poate imbrica cu el.
- **`pack` nu suprascrie niciodată un manifest necunoscut**: un `manifest.json`
  existent care nu este nici manifest de model, nici fața de fișiere a acestui
  instrument este refuzat (un manifest de model trunchiat era distrus exact pe
  această cale).

---

## 11. Compilare și testare

`cargo build --release` într-o copie de lucru a acestui depozit. Runner-ul eval
depinde de două crate-uri din depozitul frate
[vidi-kernels](https://github.com/vidichain/vidi-kernels) — `vidi-kernels-ref`
(motor de referință CPU) și `pow2-pcg64` (derivarea seed→prompt) — rezolvate ca
dependențe locale de tip path în acest arbore sursă; un build autonom le rezolvă la fel când checkout-ul depozitului frate se află lângă acest depozit (ci-ul îl aduce fixat pe tag-ul său de versiune).

`cargo test -p vidi-models` rulează pin-urile unitare plus familiile de
integrare: determinismul pack, egalitatea mulțimii de path-uri, refuzul liniilor
duplicate, dispozițiile ancorei, sumele în mod binar, tabele de bucăți ostile,
symlink-uri plantate în prealabil, răspunsuri HTTP ostile și porțile
manifest/set de date eval.

---

## 12. Depozite însoțitoare

[vidi-mine](https://github.com/vidichain/vidi-mine) consumă pachetele —
`TN_PACK_DIR` al său indică un director de pachet produs de `dist`/`fetch` al
acestui instrument. [vidi-node](https://github.com/vidichain/vidi-node) deține
lanțul pe care va fi înregistrată ancora (fața nodului nu servește încă
`models_anchor`, așa că `--node` raportează în prezent UNANCHORED cu acel motiv;
`--anchor` este purtătorul funcțional astăzi).

Tokenurile de testnet nu au valoare.

## Licență

Apache-2.0 — vezi [`LICENSE`](LICENSE).

**Dacă utilizați acest cod**, Apache-2.0 vă permite să îl utilizați, modificați și
redistribuiți — inclusiv în produse cu sursă închisă și comerciale — fără a
publica propriile modificări. În schimb, păstrați atribuirea vizibilă: livrați
[`LICENSE`](LICENSE) împreună cu codul, păstrați notificările de drept de autor/
SPDX în fișierele sursă și marcați fișierele pe care le-ați modificat. Nu
trebuie să menționați VIDI în UI-ul sau marketingul produsului dumneavoastră;
obligația se atașează codului distribuit. Nu puteți folosi numele sau logo-ul
VIDI ca și cum produsul dumneavoastră ar fi oficial.
