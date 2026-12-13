# vidi-models — release verificabili di pacchetti di modello

**Lingue:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> Base di traduzione: sincronizzata con [README.md](README.md) il 2026-12-13; il testo canonico in inglese è l'autorità.

**Distribuisci pesi di modello in modo verificabile.** Il lavoro di mining di VIDI
è inferenza reale, quindi i miner scaricano grandi pacchetti di pesi — e devono
poter dimostrare che il pacchetto che hanno scaricato è il pacchetto che è stato
pubblicato. Questo repository è lo strumento che lo rende possibile: calcola
l'hash di un pacchetto, pubblica un digest `SHA256SUMS`, distribuisce la chiusura
di runtime in blocchi a prova di interruzione e verifica un pacchetto scaricato
contro un'**àncora ottenuta fuori dal canale di download**. I pesi **non vengono
mai committati in git**; vengono distribuiti come artefatti di release.

---

## 1. Il problema che risolve

Un pacchetto di modello è una directory di tensori, un manifest e alcuni file
accessori — diversi gigabyte. Due cose possono andare storte:

1. **Corruzione del trasporto** — un byte invertito sul filo, un download
   troncato, un trasferimento ripreso che ha ricucito due file diversi.
2. **Sostituzione** — il server da cui hai scaricato è compromesso e serve un
   pacchetto *diverso ma autoconsistente*.

L'hashing da solo corregge (1) ma non (2): se i file, la lista di checksum e la
tabella dei blocchi provengono tutti dallo stesso canale, una fonte malevola può
riscriverli tutti in modo coerente. La soluzione è un secondo valore indipendente
— un'**àncora** — che ottieni altrove (dalla catena, da un explorer, da una nota
di release firmata, dal terminale di un altro operatore). `vidi-models` rende entrambi i
controlli un solo comando.

### Due livelli di fiducia

| livello | cosa dimostra | come |
|---|---|---|
| autoconsistente | i file corrispondono ai checksum arrivati con essi | sempre controllato |
| autentico | quei checksum sono quelli che sono stati pubblicati | solo con un'**àncora** corrispondente |

`verify`/`fetch` **non dichiarano mai l'autenticità senza un'àncora**. Senza
àncora eseguono comunque tutti i controlli locali, poi stampano
`UNANCHORED — self-consistent only; <reason>` ed escono con 0. Leggi quella riga.

---

## 2. Concetti

| termine | significato |
|---|---|
| **pack** | una directory di file da pubblicare (tensori, `manifest.json`, …) |
| **`SHA256SUMS`** | la lista di checksum: una riga `<sha256>  <path>` per file, ordinata |
| **àncora** | lo SHA-256 del **file `SHA256SUMS` stesso** — l'unico valore che devi ottenere fuori banda |
| **chiusura di runtime** | il sottoinsieme di un pacchetto che il miner legge davvero (vedi `dist`) |
| **dist** | produce una distribuzione di chiusura di runtime (file + tabella dei blocchi + metadati di release) |
| **fetch** | scarica una dist in blocchi riprendibili, poi verifica |
| **`models_anchor`** | il campo che la risposta `status` del nodo finirà per portare (pianificato; `--node` segnala UNANCHORED finché non viene rilasciato) |

L'àncora è una stringa di 64 caratteri esadecimali. `anchor <dir>` la stampa;
`verify --anchor <hex>` e `fetch --anchor <hex>` la controllano.

---

## 3. Avvio rapido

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

`fetch` consuma una sorgente **a forma di dist** (gli servono `chunks.json` e
`release-manifest.json`, entrambi prodotti da `dist`). Scarica in una directory
**nuova e vuota**: qualsiasi file residuo che non sia nel `SHA256SUMS` in arrivo fa
fallire la verifica finale come `UNLISTED file`.

---

## 4. Comandi

| comando | cosa fa |
|---|---|
| `pack <dir>` | calcola l'hash di ogni file sotto `<dir>`, scrive `SHA256SUMS` + `manifest.json` |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | ricalcola ogni hash e confronta; controlla il digest dei checksum contro un'àncora esterna; esce con 1 a qualsiasi fallimento |
| `anchor <dir>` | stampa il digest di `SHA256SUMS` (il valore riservato all'ancoraggio on-chain) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | esegue il runner di eval del pacchetto su un dataset di seed e stampa una ricevuta con il digest del risultato |
| `dist <src> <out>` | assembla la chiusura di runtime di `<src>` in `<out>` con una tabella dei blocchi |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | download riprendibile a blocchi (da `dir:` o `http://`), poi verifica completa |

Note:

- `pack` protegge un `manifest.json` di **faccia modello** esistente (uno che
  porta `weights`/`config`/`freqs_q`/`tied`): lascia il file identico byte per byte
  e lo elenca nei checksum. Su un pacchetto di soli file, `manifest.json` è
  l'output di questo strumento stesso ed è escluso dall'hashing, poi riscritto.
- `verify` accetta entrambe le modalità di riga di coreutils — testo
  (`hash␣␣path`, ciò che scrive `pack`) e binario (`hash␣*path`, ciò che portano
  alcuni pacchetti pubblicati, opzionalmente con un `\` iniziale dei build
  Windows). I byte del digest sono gli stessi.
- `--chunk` su `fetch` deve essere uguale al `chunk_size` registrato in
  `chunks.json`; una discrepanza viene rifiutata prima di qualsiasi trasferimento
  (la tabella fa fede).
- Il dataset di `eval` è un seed per riga: 64 caratteri esadecimali (senza
  distinzione tra maiuscole e minuscole) o un `u64` decimale; le righe vuote e i
  commenti `#` vengono saltati. `--config` viene incluso nell'hash della ricevuta
  come chiusura di riesecuzione; `--out` scrive la ricevuta su un file.

---

## 5. Come decide `verify`

1. Legge `SHA256SUMS`; rifiuta qualsiasi riga il cui percorso non sia un percorso
   relativo semplice (niente `..`, assoluto, byte di controllo, `\`, spazi,
   `?`/`#`), e rifiuta le righe duplicate (un percorso ripetuto significa modifica
   manuale o doppio pack).
2. Confronta l'insieme dei percorsi elencati con i file su disco — **sia i file
   mancanti sia quelli non elencati falliscono**.
3. Ricalcola lo SHA-256 di ogni file elencato e confronta.
4. Incrocia il digest di `SHA256SUMS` con i metadati autorevoli quando presenti:
   `release-manifest.json` su una faccia dist, altrimenti `manifest.json` su una
   faccia file.
5. Se è stata fornita un'àncora (`--anchor`, `VIDI_MODELS_ANCHOR`, o lo
   `status.models_anchor` del nodo), richiede che il digest dei checksum sia uguale
   ad essa — `ANCHOR MISMATCH` esce con 1. Altrimenti stampa la disposizione
   UNANCHORED.

Solo il passo 5 trasforma «il download è internamente coerente» in «questa è la
release». Tutto ciò che lo precede può essere falsificato dal canale.

---

## 6. Formati dei file

`SHA256SUMS` (stabile a livello di byte, l'àncora copre questi byte esatti):

```
<64 lowercase hex>  <relative/path>\n
```

ordinato per percorso (barre in avanti), una riga per file, fine riga `\n`. Poiché
l'àncora è lo SHA-256 dei byte di questo file, **i fine riga e l'ordine fanno parte
dell'àncora**: un file di checksum modificato in CRLF non corrisponde più.

`manifest.json` (faccia file, scritto da `pack`):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — la stessa forma, scritto da `dist`. `chunks.json` (solo
dist) registra `chunk_size` e, per file, i suoi `bytes`/`sha256` più
`{off, len, sha256}` per blocco. `chunks.json` è metadato di trasferimento: non fa
parte dei checksum, ma ogni blocco che descrive è controllato tramite hash durante
`fetch`, e la verifica finale ricontrolla tutto contro il `SHA256SUMS` ancorato.

Il contratto completo a livello di byte (layout della directory, regole dei campi,
modello di ripresa e l'albero decisionale di verifica) è in
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md).

---

## 7. Come è organizzato il codice (`crates/vidi-models/src/main.rs`)

| area | ancore | responsabilità |
|---|---|---|
| dispatch CLI | `main`, `dir_of` | instradamento dei verbi; la faccia d'uso esce con 2 |
| sicurezza dei percorsi | `safe_rel` | un unico cancello per ogni percorso di metadati: solo relativo, niente traversal/assoluto/controllo/separatori/nomi di dispositivo Windows |
| nucleo pack/verify | `collect`, `sha256_file`, `write_sums`, `verify_dir` | scansione (link simbolici rifiutati), hash, confronto triplo, incroci |
| àncora | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | acquisizione dell'àncora esplicita/ENV/nodo; divulgazione UNANCHORED |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | assemblaggio della chiusura, tabella dei blocchi, GET HTTP a range limitato, ripresa guidata dall'hash |
| runner eval | `hex32`, `parse_seed_line`, `cmd_eval` | cancelli del manifest tipizzati, forward di riferimento su CPU, digest del risultato |
| condiviso | `die`, `hex`, test | faccia tipizzata di uscita 1; pin unitari |

Il percorso di trasferimento è deliberatamente **solo stdlib** (nessun crate client
HTTP): una piccola richiesta limitata, lettura intestazione/corpo in due fasi e una
tabella dei blocchi validata prima che si muova qualsiasi byte.

---

## 8. Codici di uscita

| codice | innesco |
|---|---|
| 0 | successo — `verify OK` stampato (possibilmente con la disposizione UNANCHORED) |
| 1 | qualsiasi fallimento operativo: IO/trasporto, artefatti malformati, discrepanza di hash/àncora, blocco corrotto, violazione della tabella, impronta della tabella trascendentale, build del pacchetto rifiutata |
| 2 | uso — comando sconosciuto, argomento posizionale mancante |
| 9 | hook di drill `VIDI_FETCH_DIE_AFTER_CHUNKS` (solo build di debug; valore malformato ignorato) |

## 9. Variabili d'ambiente

| var | effetto |
|---|---|
| `VIDI_MODELS_ANCHOR` | àncora predefinita per `verify`/`fetch` quando manca `--anchor`; deve essere 64 hex o l'esecuzione muore |
| `VIDI_MODELS_CHUNK` | dimensione del blocco di `dist` in byte (predefinita 64 MiB). **Non impostata** → predefinita; **impostata ma non un intero positivo** → uscita tipizzata 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | drill solo debug: interrompe dopo N blocchi scaricati (uscita 9) |

---

## 10. Condizioni al contorno e limitazioni note

Leggi questo prima di scrivere automazione sopra:

- **Nomi dei file**: percorsi con spazi, barre rovesciate, `?`, `#`, caratteri di
  controllo, forme assolute o segmenti `..` vengono rifiutati al momento del pack
  (e di nuovo in verify/fetch). I nomi di dispositivo riservati di Windows (`con`,
  `nul`, `com1`, …) vengono rifiutati su Windows. I nomi di file non UTF-8
  vengono rifiutati al momento del pack con un errore tipizzato.
- **Link simbolici** in un pacchetto vengono rifiutati: una directory con link
  simbolico manderebbe in loop la scansione e un file con link simbolico
  calcolerebbe l'hash di byte che il pacchetto non porta.
- **Dimensione del blocco**: `dist` rifiuta un blocco più grande di 1 GiB, e
  `fetch` rifiuta una tale tabella — le due facce condividono lo stesso tetto
  (64 MiB predefiniti).
- **Endpoint**: `fetch` parla solo `http://` semplice — niente TLS, niente
  redirect — e costruisce i target delle richieste dai nomi dei file senza codifica
  percentuale. I nomi che contengono `%` possono richiedere un server HTTP che
  tolleri i target grezzi.
- **Tetti dei metadati**: i corpi di `chunks.json`/`SHA256SUMS` scaricati senza
  lunghezza sono limitati a 64 MiB; le intestazioni delle risposte sono limitate a
  64 KiB.
- **Tensori di eval**: ogni finestra di tensore è limitata a 4 GiB;
  offset/count/shape (incluso il count di un vettore 1-D) e le dimensioni della
  config sono tutti controllati per tipo prima che il motore venga costruito. Eval
  carica il file dei pesi in memoria — dimensiona la macchina di conseguenza.
- **I flag sconosciuti e gli argomenti in eccesso vengono rifiutati** da ogni verbo
  (uscita 2), quindi un refuso come `--anchro` è un errore invece di un'esecuzione
  UNANCHORED silenziosa.
- **`fetch` necessita di una directory di output pulita** e di una sorgente a forma
  di dist (vedi Avvio rapido); una sorgente `dir:` non può essere la directory di
  output stessa né annidarsi con essa.
- **`pack` non sovrascrive mai un manifest sconosciuto**: un `manifest.json`
  esistente che non sia né un manifest di modello né la faccia file di questo
  strumento viene rifiutato (un manifest di modello troncato veniva distrutto
  esattamente da questo percorso).

---

## 11. Compilazione e test

`cargo build --release` in un checkout di questo repository. Il runner di eval
dipende da due crate del repository gemello
[vidi-kernels](https://github.com/vidichain/vidi-kernels) — `vidi-kernels-ref`
(motore di riferimento su CPU) e `pow2-pcg64` (derivazione seed→prompt) — risolti
come dipendenze di percorso locali in questo albero sorgente; una build autonoma li risolve allo stesso modo quando il checkout del repository gemello è accanto a questo repository (il ci lo recupera bloccato sul suo tag di rilascio).

`cargo test -p vidi-models` esegue i pin unitari più le famiglie di integrazione:
determinismo del pack, uguaglianza degli insiemi di percorsi, rifiuto delle righe
duplicate, disposizioni dell'àncora, checksum in modalità binaria, tabelle di
blocchi ostili, pre-piantagione di link simbolici, risposte HTTP ostili e cancelli
di manifest/dataset di eval.

---

## 12. Repository complementari

[vidi-mine](https://github.com/vidichain/vidi-mine) consuma i pacchetti — il suo
`TN_PACK_DIR` punta a una directory di pacchetto prodotta dal `dist`/`fetch` di
questo strumento. [vidi-node](https://github.com/vidichain/vidi-node) detiene la
catena su cui verrà registrata l'àncora (la faccia nodo non serve ancora
`models_anchor`, quindi `--node` attualmente segnala UNANCHORED con quel motivo;
`--anchor` è il vettore che funziona oggi).

I token del testnet non hanno valore.

## Licenza

Apache-2.0 — vedi [`LICENSE`](LICENSE).

**Se usi questo codice**, Apache-2.0 ti consente di usarlo, modificarlo e
ridistribuirlo — anche in prodotti closed-source e commerciali — senza pubblicare
le tue modifiche. In cambio, mantieni visibile l'attribuzione: distribuisci il
[`LICENSE`](LICENSE) insieme al codice, conserva gli avvisi di copyright/SPDX nei
file sorgente e contrassegna i file che hai modificato. Non devi accreditare VIDI
nell'interfaccia o nel marketing del tuo prodotto; l'obbligo si applica al codice
distribuito. Non puoi usare il nome o il logo VIDI come se il tuo prodotto fosse
ufficiale.
