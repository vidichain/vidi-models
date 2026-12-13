# vidi-models — provjerljiva izdanja paketa modela

**Jezici:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> Osnova prijevoda: usklađeno s [README.md](README.md) 2026-12-13; engleski kanonski tekst je mjerodavan.

**Distribuirajte težine modela na provjerljiv način.** Rudarski rad VIDI je
stvarna inferencija, pa rudari preuzimaju velike pakete težina — i moraju moći
dokazati da je paket koji su preuzeli upravo paket koji je objavljen. Ovaj
repozitorij je alat koji to omogućuje: računa hash paketa, objavljuje sažetak
`SHA256SUMS`, isporučuje zatvorenje izvršnog okruženja u chunkovima otpornima na
prekid i provjerava preuzeti paket prema **anchora dobivenom izvan kanala za
preuzimanje**. Težine se **nikada ne commitaju u git**; isporučuju se kao
artefakti izdanja.

---

## 1. Problem koji rješava

Paket modela je direktorij tenzora, manifest i nekoliko popratnih datoteka —
nekoliko gigabajta. Dvije stvari mogu poći po zlu:

1. **Korupcija pri prijenosu** — bajt se okrenuo na vezi, prekinuto preuzimanje,
   nastavljeni prijenos koji je spojio dvije različite datoteke.
2. **Zamjena** — poslužitelj s kojeg ste preuzeli je kompromitiran i poslužuje
   *drugačiji, ali interno konzistentan* paket.

Samo hashiranje rješava (1), ali ne (2): ako datoteke, popis kontrolnih zbrojeva
i tablica chunkova svi dolaze iz istog kanala, zlonamjerni izvor može ih sve
koherentno prepisati. Rješenje je druga, neovisna vrijednost — **anchor** — koju
dobivate negdje drugdje (s lanca, iz explorera, iz potpisane bilješke o izdanju,
s terminala drugog operatera). `vidi-models` oba provjeravanja svodi na jednu naredbu.

### Dvije razine povjerenja

| razina | što dokazuje | kako |
|---|---|---|
| interno konzistentno | datoteke odgovaraju kontrolnim zbrojevima koji su stigli s njima | uvijek provjereno |
| autentično | ti kontrolni zbrojevi su oni koji su objavljeni | samo s odgovarajućim **anchorom** |

`verify`/`fetch` **nikada ne tvrde autentičnost bez anchora**. Bez anchora ipak
izvršavaju svaku lokalnu provjeru, a zatim ispisuju
`UNANCHORED — self-consistent only; <reason>` i izlaze s 0. Pročitajte taj redak.

---

## 2. Koncepti

| pojam | značenje |
|---|---|
| **pack** | direktorij datoteka koje treba objaviti (tenzori, `manifest.json`, …) |
| **`SHA256SUMS`** | popis kontrolnih zbrojeva: jedan redak `<sha256>  <path>` po datoteci, sortiran |
| **anchor** | SHA-256 **same datoteke** `SHA256SUMS` — jedina vrijednost koju morate dobiti izvan kanala |
| **zatvorenje izvršnog okruženja** | podskup paketa koji rudar zapravo čita (vidi `dist`) |
| **dist** | proizvesti distribuciju zatvorenja izvršnog okruženja (datoteke + tablica chunkova + metapodaci izdanja) |
| **fetch** | preuzeti dist u chunkovima koji se mogu nastaviti, zatim provjeriti |
| **`models_anchor`** | polje koje će odgovor `status` čvora na kraju nositi (planirano; `--node` prijavljuje UNANCHORED dok se ne isporuči) |

Anchor je niz od 64 heksadecimalna znaka. `anchor <dir>` ga ispisuje;
`verify --anchor <hex>` i `fetch --anchor <hex>` ga provjeravaju.

---

## 3. Brzi početak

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

`fetch` konzumira izvor **u obliku dista** (potrebni su mu `chunks.json` i
`release-manifest.json`, oba proizvedena od `dist`). Preuzimajte u **svježi,
prazan** direktorij: svaka preostala datoteka koje nema u dolaznom `SHA256SUMS`
čini da završna provjera ne uspije kao `UNLISTED file`.

---

## 4. Naredbe

| naredba | što radi |
|---|---|
| `pack <dir>` | hashira svaku datoteku pod `<dir>`, zapisuje `SHA256SUMS` + `manifest.json` |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | ponovno izračunava svaki hash i uspoređuje; provjerava sažetak suma prema vanjskom anchoru; izlazi s 1 pri svakom neuspjehu |
| `anchor <dir>` | ispisuje sažetak `SHA256SUMS` (vrijednost rezerviranu za anchiranje na lancu) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | pokreće eval runner paketa na seed datasetu i ispisuje potvrdu sažetka rezultata |
| `dist <src> <out>` | sastavlja zatvorenje izvršnog okruženja `<src>` u `<out>` s tablicom chunkova |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | chunkovno preuzimanje koje se može nastaviti (iz `dir:` ili `http://`), zatim puna provjera |

Bilješke:

- `pack` štiti postojeći `manifest.json` **model-face** (onaj koji nosi
  `weights`/`config`/`freqs_q`/`tied`): ostavlja datoteku bajt-identičnom i
  navodi je u sumama. Na običnom paketu datoteka, `manifest.json` je vlastiti
  izlaz ovog alata i isključen je iz hashiranja, a zatim prepisan.
- `verify` prihvaća oba načina redaka coreutilsa — tekstualni (`hash␣␣path`, što
  `pack` zapisuje) i binarni (`hash␣*path`, što nose neki objavljeni paketi,
  opcionalno s vodećim `\` iz Windows buildova). Bajtovi sažetka su isti.
- `--chunk` na `fetch` mora biti jednak `chunk_size` zabilježenom u
  `chunks.json`; neslaganje se odbija prije bilo kakvog prijenosa (tablica je
  mjerodavna).
- Dataset za `eval` je jedan seed po retku: 64 heksadecimalna znaka (neosjetljivo
  na velika i mala slova) ili decimalni `u64`; prazni reci i komentari `#` se
  preskaču. `--config` se hashira u potvrdu kao zatvorenje ponovnog pokretanja;
  `--out` zapisuje potvrdu u datoteku.

---

## 5. Kako `verify` odlučuje

1. Pročitajte `SHA256SUMS`; odbijte svaki redak čija putanja nije obična
   relativna putanja (bez `..`, apsolutna, kontrolni bajtovi, `\`, razmaci,
   `?`/`#`), i odbijte duplicirane retke (ponovljena putanja znači ručno
   uređivanje ili dvostruki pack).
2. Usporedite navedeni skup putanja s datotekama na disku — **nedostajuće i
   nenavedene datoteke oboje padaju**.
3. Ponovno izračunajte SHA-256 svake navedene datoteke i usporedite.
4. Unakrsno provjerite sažetak `SHA256SUMS` prema mjerodavnim metapodacima kada
   su prisutni: `release-manifest.json` na dist-faceu, inače `manifest.json` na
   faceu datoteka.
5. Ako je anchor dostavljen (`--anchor`, `VIDI_MODELS_ANCHOR` ili
   `status.models_anchor` čvora), zahtijevajte da sažetak suma bude jednak njemu
   — `ANCHOR MISMATCH` izlazi s 1. Inače ispišite UNANCHORED dispoziciju.

Samo korak 5 pretvara „preuzimanje je interno konzistentno" u „ovo je izdanje".
Sve prije njega kanal može krivotvoriti.

---

## 6. Formati datoteka

`SHA256SUMS` (bajt-stabilan, anchor pokriva točno te bajtove):

```
<64 lowercase hex>  <relative/path>\n
```

sortirano po putanji (kose crte naprijed), jedan redak po datoteci, završeci
redaka `\n`. Budući da je anchor SHA-256 bajtova ove datoteke, **završeci
redaka i poredak dio su anchora**: datoteka suma uređena na CRLF više ne
odgovara.

`manifest.json` (face datoteka, zapisuje `pack`):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — isti oblik, zapisuje `dist`. `chunks.json` (samo dist)
bilježi `chunk_size` i, po datoteci, njezine `bytes`/`sha256` plus
`{off, len, sha256}` po chunku. `chunks.json` su metapodaci prijenosa: nije dio
suma, ali svaki chunk koji opisuje hash-se provjerava tijekom `fetch`, a završna
provjera ponovno provjerava sve prema anchiranom `SHA256SUMS`.

Puni ugovor na razini bajtova (izgled direktorija, pravila polja, model
nastavljanja i stablo odlučivanja provjere) nalazi se u
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md).

---

## 7. Kako je kod organiziran (`crates/vidi-models/src/main.rs`)

| područje | anchori | odgovornost |
|---|---|---|
| CLI dispatch | `main`, `dir_of` | usmjeravanje glagola; usage face izlazi s 2 |
| sigurnost putanja | `safe_rel` | jedan gate za svaku putanju metapodataka: samo-relativna, bez traversal/apsolutne/kontrolnih/separatora/Windows naziva uređaja |
| jezgra pack/verify | `collect`, `sha256_file`, `write_sums`, `verify_dir` | šetnja (simboličke veze odbijene), hashiranje, trostruka usporedba, unakrsne provjere |
| anchor | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | pribavljanje anchora eksplicitno/ENV/čvor; UNANCHORED objelodanjivanje |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | sastavljanje zatvorenja, tablica chunkova, ograničeni HTTP range GET, nastavljanje vođeno hashom |
| eval runner | `hex32`, `parse_seed_line`, `cmd_eval` | tipizirani gateovi manifesta, CPU referentni forward, sažetak rezultata |
| zajedničko | `die`, `hex`, testovi | tipizirani exit-1 face; unit pinovi |

Putanja prijenosa namjerno je **samo-stdlib** (bez HTTP client cratea): mali
ograničeni zahtjev, dvofazno čitanje zaglavlja/tijela i tablica chunkova
validirana prije nego se pomakne ijedan bajt.

---

## 8. Izlazni kodovi

| kod | okidač |
|---|---|
| 0 | uspjeh — ispisan `verify OK` (moguće s UNANCHORED dispozicijom) |
| 1 | svaki operativni neuspjeh: IO/transport, neispravni artefakti, neslaganje hasha/anchora, korumpirani chunk, kršenje tablice, fingerprint tablice transcendentalnih vrijednosti, odbijena gradnja paketa |
| 2 | usage — nepoznata naredba, nedostajući pozicijski argument |
| 9 | drill hook `VIDI_FETCH_DIE_AFTER_CHUNKS` (samo debug buildovi; neispravna vrijednost ignorirana) |

## 9. Varijable okruženja

| varijabla | učinak |
|---|---|
| `VIDI_MODELS_ANCHOR` | zadani anchor za `verify`/`fetch` kada `--anchor` nedostaje; mora biti 64 hex ili pokretanje umire |
| `VIDI_MODELS_CHUNK` | veličina chunka `dist` u bajtovima (zadano 64 MiB). **Nepostavljena** → zadano; **postavljena, ali nije pozitivan cijeli broj** → tipizirani exit 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | drill samo u debugu: prekini nakon N preuzetih chunkova (exit 9) |

---

## 10. Rubni uvjeti i poznata ograničenja

Pročitajte ovo prije nego što na tome izgradite automatizaciju:

- **Nazivi datoteka**: putanje s razmacima, obrnutim kosim crtama, `?`, `#`,
  kontrolnim znakovima, apsolutnim oblicima ili segmentima `..` odbijaju se u
  vrijeme packa (i ponovno pri verify/fetch). Rezervirani nazivi uređaja u
  Windowsima (`con`, `nul`, `com1`, …) odbijaju se na Windowsima. Nazivi
  datoteka koji nisu UTF-8 odbijaju se u vrijeme packa s tipiziranom pogreškom.
- **Simboličke veze** u paketu se odbijaju: simbolički povezan direktorij
  zapetljao bi šetnju, a simbolički povezana datoteka hashirala bi bajtove koje
  paket ne nosi.
- **Veličina chunka**: `dist` odbija chunk veći od 1 GiB, a `fetch` odbija
  takvu tablicu — oba facea dijele istu gornju granicu (zadano 64 MiB).
- **Krajnje točke**: `fetch` govori samo obični `http://` — bez TLS-a, bez
  preusmjeravanja — i gradi ciljeve zahtjeva iz naziva datoteka bez postotnog
  kodiranja. Nazivi koji sadrže `%` mogu zahtijevati HTTP poslužitelj koji
  tolerira sirove ciljeve.
- **Gornje granice metapodataka**: tijela `chunks.json`/`SHA256SUMS` preuzeta bez
  duljine ograničena su na 64 MiB; zaglavlja odgovora ograničena su na 64 KiB.
- **Eval tenzori**: svaki prozor tenzora ograničen je na 4 GiB;
  offset/count/shape (uključujući count 1-D vektora) i dimenzije konfiguracije
  svi se tipski provjeravaju prije nego se motor izgradi. Eval učitava datoteku
  težina u memoriju — dimenzionirajte stroj u skladu s tim.
- **Nepoznate zastavice i suvišni argumenti odbijaju se** od svakog glagola
  (izlaz 2), pa je tipfeler poput `--anchro` pogreška umjesto tihog
  UNANCHORED pokretanja.
- **`fetch` treba čisti izlazni direktorij** i izvor u obliku dista (vidi Brzi
  početak); `dir:` izvor ne smije biti sam izlazni direktorij niti se s njim
  gnijezditi.
- **`pack` nikada ne prepisuje nepoznati manifest**: postojeći `manifest.json`
  koji nije ni manifest modela ni face datoteka ovog alata odbija se (krnji
  manifest modela nekoć je bio uništen upravo tim putem).

---

## 11. Izgradnja i testiranje

`cargo build --release` u checkoutu ovog repozitorija. Eval runner ovisi o dva
cratea iz sestrinskog repozitorija
[vidi-kernels](https://github.com/vidichain/vidi-kernels) — `vidi-kernels-ref`
(CPU referentni motor) i `pow2-pcg64` (izvođenje seed→prompt) — razriješenih kao
lokalne path ovisnosti u ovom izvornom stablu; samostalna gradnja ih razrješava na isti način kad je checkout sestrinskog repozitorija uz ovaj repozitorij (ci ga dohvaća prikovanog na izdanu oznaku).

`cargo test -p vidi-models` pokreće unit pinove plus integracijske obitelji:
determinizam packa, jednakost skupa putanja, odbijanje dupliciranih redaka, anchor
dispozicije, sume u binarnom načinu, neprijateljske tablice chunkova, prethodno
postavljanje simboličkih veza, neprijateljske HTTP odgovore i eval
manifest/dataset gateove.

---

## 12. Popratni repozitoriji

[vidi-mine](https://github.com/vidichain/vidi-mine) konzumira pakete — njegov
`TN_PACK_DIR` pokazuje na direktorij paketa proizveden od `dist`/`fetch` ovog
alata. [vidi-node](https://github.com/vidichain/vidi-node) drži lanac na koji će
anchor biti zabilježen (face čvora još ne poslužuje `models_anchor`, pa `--node`
trenutačno prijavljuje UNANCHORED s tim razlogom; `--anchor` je danas radni
nositelj).

Testnet tokeni nemaju vrijednost.

## Licenca

Apache-2.0 — vidi [`LICENSE`](LICENSE).

**Ako koristite ovaj kod**, Apache-2.0 vam dopušta da ga koristite, mijenjate i
redistribuirate — uključujući u zatvorenim i komercijalnim proizvodima — bez
objavljivanja vlastitih izmjena. Zauzvrat zadržite atribuciju vidljivom:
isporučite [`LICENSE`](LICENSE) uz kod, zadržite obavijesti o autorskim
pravima/SPDX u izvornim datotekama i označite datoteke koje ste izmijenili. Ne
morate navesti VIDI u korisničkom sučelju proizvoda ni u marketingu; obveza se
veže na distribuirani kod. Ne smijete koristiti ime ili logo VIDI kao da je vaš
proizvod služben.
