# vidi-models — verifizierbare Modellpaket-Releases

**Sprachen:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> Übersetzungsbasis: abgeglichen mit [README.md](README.md) am 2026-12-13; der englische Originaltext ist maßgeblich.

**Modellgewichte verifizierbar verteilen.** Die Mining-Arbeit von VIDI ist echte
Inferenz, deshalb laden Miner große Gewichtspakete herunter — und müssen beweisen
können, dass das heruntergeladene Paket genau das veröffentlichte Paket ist.
Dieses Repository ist das Werkzeug, das dies ermöglicht: Es hasht ein Paket,
veröffentlicht einen `SHA256SUMS`-Digest, liefert die Laufzeit-Closure in
absturzsicheren Chunks und prüft ein heruntergeladenes Paket gegen einen
**Anchor, den Sie außerhalb des Download-Kanals beschaffen**. Gewichte werden
**niemals in git committet**; sie werden als Release-Artefakte ausgeliefert.

---

## 1. Das Problem, das es löst

Ein Modellpaket ist ein Verzeichnis aus Tensoren, einem Manifest und einigen
Nebendateien — mehrere Gigabyte. Zwei Dinge können schiefgehen:

1. **Transportkorruption** — ein Bit kippt auf der Leitung, ein abgebrochener
   Download, ein fortgesetzter Transfer, der zwei verschiedene Dateien
   aneinandergeklebt hat.
2. **Substitution** — der Server, von dem Sie heruntergeladen haben, ist
   kompromittiert und liefert ein *anderes, aber selbstkonsistentes* Paket.

Hashing allein behebt (1), aber nicht (2): Wenn die Dateien, die
Prüfsummenliste und die Chunk-Tabelle alle aus demselben Kanal stammen, kann
eine bösartige Quelle sie alle kohärent umschreiben. Die Lösung ist ein zweiter,
unabhängiger Wert — ein **Anchor** —, den Sie woanders beschaffen (aus der
Chain, von einem Explorer, aus einer signierten Release-Notiz, vom Terminal
eines anderen Operators). `vidi-models` macht beide Prüfungen zu einem einzigen Befehl.

### Zwei Vertrauensstufen

| Stufe | was sie beweist | wie |
|---|---|---|
| selbstkonsistent | die Dateien passen zu den Prüfsummen, die mit ihnen ankamen | immer geprüft |
| authentisch | diese Prüfsummen sind die veröffentlichten | nur mit einem passenden **Anchor** |

`verify`/`fetch` **behaupten niemals Authentizität ohne Anchor**. Ohne Anchor
führen sie dennoch jede lokale Prüfung aus und geben dann
`UNANCHORED — self-consistent only; <reason>` aus, Exit 0. Lesen Sie diese Zeile.

---

## 2. Konzepte

| Begriff | Bedeutung |
|---|---|
| **pack** | ein Verzeichnis von Dateien, das veröffentlicht werden soll (Tensoren, `manifest.json`, …) |
| **`SHA256SUMS`** | die Prüfsummenliste: eine Zeile `<sha256>  <path>` pro Datei, sortiert |
| **anchor** | der SHA-256 der `SHA256SUMS`-**Datei selbst** — der eine Wert, den Sie außerhalb des Bandes beschaffen müssen |
| **Laufzeit-Closure** | die Teilmenge eines Pakets, die der Miner tatsächlich liest (siehe `dist`) |
| **dist** | eine Laufzeit-Closure-Distribution erzeugen (Dateien + Chunk-Tabelle + Release-Metadaten) |
| **fetch** | eine dist in wiederaufnehmbaren Chunks herunterladen und dann verifizieren |
| **`models_anchor`** | das Feld, das die `status`-Antwort des Knotens schließlich tragen wird (geplant; `--node` meldet UNANCHORED, bis es ausgeliefert wird) |

Der Anchor ist ein Hex-String mit 64 Zeichen. `anchor <dir>` gibt ihn aus;
`verify --anchor <hex>` und `fetch --anchor <hex>` prüfen ihn.

---

## 3. Schnellstart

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

`fetch` verbraucht eine **dist-förmige** Quelle (es braucht `chunks.json` und
`release-manifest.json`, beide von `dist` erzeugt). Fetchen Sie in ein
**frisches, leeres** Verzeichnis: Jede übrig gebliebene Datei, die nicht in den
eingehenden `SHA256SUMS` steht, lässt die abschließende Verifikation als
`UNLISTED file` scheitern.

---

## 4. Befehle

| Befehl | was er tut |
|---|---|
| `pack <dir>` | jede Datei unter `<dir>` hashen, `SHA256SUMS` + `manifest.json` schreiben |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | jeden Hash neu berechnen und vergleichen; den Summen-Digest gegen einen externen Anchor prüfen; bei jedem Fehler mit Exit 1 beenden |
| `anchor <dir>` | den `SHA256SUMS`-Digest ausgeben (der für die On-Chain-Verankerung reservierte Wert) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | den Eval-Runner des Pakets auf einem Seed-Datensatz ausführen und einen Ergebnis-Digest-Beleg ausgeben |
| `dist <src> <out>` | die Laufzeit-Closure von `<src>` mit einer Chunk-Tabelle in `<out>` zusammenbauen |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | chunkweiser, wiederaufnehmbarer Fetch (aus `dir:` oder `http://`), dann vollständige Verifikation |

Anmerkungen:

- `pack` schützt ein vorhandenes **Modell-Face**-`manifest.json` (eines, das
  `weights`/`config`/`freqs_q`/`tied` trägt): Es lässt die Datei byte-identisch
  und listet sie in den Summen auf. Bei einem einfachen Dateipaket ist
  `manifest.json` die eigene Ausgabe dieses Werkzeugs und wird vom Hashing
  ausgeschlossen und dann neu geschrieben.
- `verify` akzeptiert beide Coreutils-Zeilenmodi — Text (`hash␣␣path`, was `pack`
  schreibt) und Binär (`hash␣*path`, was einige veröffentlichte Pakete tragen,
  optional mit einem führenden `\` aus Windows-Builds). Die Digest-Bytes sind
  dieselben.
- `--chunk` bei `fetch` muss gleich der in `chunks.json` aufgezeichneten
  `chunk_size` sein; eine Abweichung wird vor jedem Transfer abgelehnt (die
  Tabelle ist maßgeblich).
- Der Datensatz von `eval` ist ein Seed pro Zeile: 64 Hex-Zeichen
  (Groß-/Kleinschreibung egal) oder ein dezimales `u64`; Leerzeilen und
  `#`-Kommentare werden übersprungen. `--config` wird als Re-Run-Closure in den
  Beleg gehasht; `--out` schreibt den Beleg in eine Datei.

---

## 5. Wie `verify` entscheidet

1. `SHA256SUMS` lesen; jede Zeile ablehnen, deren Pfad kein einfacher relativer
   Pfad ist (kein `..`, kein absoluter Pfad, keine Steuerbytes, kein `\`, keine
   Leerzeichen, kein `?`/`#`), und doppelte Zeilen ablehnen (ein wiederholter
   Pfad bedeutet Handbearbeitung oder ein doppeltes Pack).
2. Die gelistete Pfadmenge mit den Dateien auf der Platte vergleichen —
   **fehlende und nicht gelistete Dateien scheitern beide**.
3. Den SHA-256 jeder gelisteten Datei neu berechnen und vergleichen.
4. Den `SHA256SUMS`-Digest gegen maßgebliche Metadaten gegenprüfen, wenn
   vorhanden: `release-manifest.json` bei einem dist-Face, sonst
   `manifest.json` bei einem Datei-Face.
5. Wenn ein Anchor geliefert wurde (`--anchor`, `VIDI_MODELS_ANCHOR` oder das
   `status.models_anchor` des Knotens), muss der Summen-Digest gleich diesem
   sein — `ANCHOR MISMATCH` beendet mit Exit 1. Andernfalls die
   UNANCHORED-Disposition ausgeben.

Nur Schritt 5 verwandelt „der Download ist intern konsistent" in „das ist das
Release". Alles davor kann vom Kanal gefälscht werden.

---

## 6. Dateiformate

`SHA256SUMS` (byte-stabil, der Anchor deckt genau diese Bytes ab):

```
<64 lowercase hex>  <relative/path>\n
```

sortiert nach Pfad (Vorwärtsschrägstriche), eine Zeile pro Datei,
`\n`-Zeilenenden. Weil der Anchor der SHA-256 der Bytes dieser Datei ist, **sind
Zeilenenden und Reihenfolge Teil des Anchors**: eine auf CRLF geänderte
Summendatei passt nicht mehr.

`manifest.json` (Datei-Face, von `pack` geschrieben):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — dieselbe Form, von `dist` geschrieben. `chunks.json`
(nur dist) zeichnet `chunk_size` auf und pro Datei deren `bytes`/`sha256` plus
`{off, len, sha256}` pro Chunk. `chunks.json` sind Transfer-Metadaten: Sie sind
nicht Teil der Summen, aber jeder Chunk, den sie beschreibt, wird während
`fetch` hash-geprüft, und die abschließende Verifikation prüft alles erneut
gegen die verankerten `SHA256SUMS`.

Der vollständige Byte-Vertrag (Verzeichnislayout, Feldregeln, Resume-Modell und
der Verifikations-Entscheidungsbaum) steht in
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md).

---

## 7. Wie der Code organisiert ist (`crates/vidi-models/src/main.rs`)

| Bereich | Anker | Verantwortung |
|---|---|---|
| CLI-Dispatch | `main`, `dir_of` | Verb-Routing; Usage-Face beendet mit Exit 2 |
| Pfadsicherheit | `safe_rel` | ein Gate für jeden Metadatenpfad: nur relativ, kein Traversal/Absolut/Steuerzeichen/Separatoren/Windows-Gerätenamen |
| pack/verify-Kern | `collect`, `sha256_file`, `write_sums`, `verify_dir` | Walk (Symlinks abgelehnt), Hashing, Drei-Wege-Vergleich, Gegenprüfungen |
| anchor | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | Anchor-Beschaffung explizit/ENV/Knoten; UNANCHORED-Offenlegung |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | Closure-Zusammenbau, Chunk-Tabelle, begrenzter HTTP-Range-GET, hash-getriebener Resume |
| eval-Runner | `hex32`, `parse_seed_line`, `cmd_eval` | typisierte Manifest-Gates, CPU-Referenz-Forward, Ergebnis-Digest |
| gemeinsam | `die`, `hex`, Tests | typisiertes Exit-1-Face; Unit-Pins |

Der Transferpfad ist bewusst **nur-stdlib** (keine HTTP-Client-Crate): eine
kleine begrenzte Anfrage, zweiphasiges Header/Body-Lesen und eine Chunk-Tabelle,
die validiert wird, bevor sich ein Byte bewegt.

---

## 8. Exit-Codes

| Code | Auslöser |
|---|---|
| 0 | Erfolg — `verify OK` ausgegeben (möglicherweise mit der UNANCHORED-Disposition) |
| 1 | jeder operative Fehler: IO/Transport, fehlerhafte Artefakte, Hash-/Anchor-Mismatch, korrupter Chunk, Tabellenverletzung, Fingerprint der Transzendental-Tabelle, abgelehnter Paket-Build |
| 2 | Usage — unbekannter Befehl, fehlendes Positionsargument |
| 9 | Drill-Hook `VIDI_FETCH_DIE_AFTER_CHUNKS` (nur Debug-Builds; fehlerhafter Wert wird ignoriert) |

## 9. Umgebungsvariablen

| Var | Wirkung |
|---|---|
| `VIDI_MODELS_ANCHOR` | Standard-Anchor für `verify`/`fetch`, wenn `--anchor` fehlt; muss 64 Hex sein, sonst stirbt der Lauf |
| `VIDI_MODELS_CHUNK` | `dist`-Chunkgröße in Bytes (Standard 64 MiB). **Nicht gesetzt** → Standard; **gesetzt, aber keine positive Ganzzahl** → typisierter Exit 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | nur Debug-Drill: nach N gefetchten Chunks abbrechen (Exit 9) |

---

## 10. Randbedingungen und bekannte Einschränkungen

Lesen Sie dies, bevor Sie Automatisierung darauf aufbauen:

- **Dateinamen**: Pfade mit Leerzeichen, Backslashes, `?`, `#`, Steuerzeichen,
  absoluten Formen oder `..`-Segmenten werden zur Pack-Zeit abgelehnt (und
  erneut bei verify/fetch). Windows-reservierte Gerätenamen (`con`, `nul`,
  `com1`, …) werden unter Windows abgelehnt. Nicht-UTF-8-Dateinamen werden zur
  Pack-Zeit mit einem typisierten Fehler abgelehnt.
- **Symlinks** in einem Paket werden abgelehnt: Ein symlinktes Verzeichnis würde
  den Walk in eine Schleife führen, und eine symlinkte Datei würde Bytes hashen,
  die das Paket nicht trägt.
- **Chunk-Größe**: `dist` lehnt einen Chunk größer als 1 GiB ab, und `fetch`
  lehnt eine solche Tabelle ab — beide Faces teilen dieselbe Obergrenze
  (Standard 64 MiB).
- **Endpunkte**: `fetch` spricht nur reines `http://` — kein TLS, keine
  Redirects — und baut Anfrageziele aus Dateinamen ohne Prozent-Encoding. Namen
  mit `%` brauchen möglicherweise einen HTTP-Server, der rohe Ziele toleriert.
- **Metadaten-Obergrenzen**: ohne Länge gefetchte `chunks.json`/`SHA256SUMS`-Bodies
  werden auf 64 MiB begrenzt; Antwort-Header werden auf 64 KiB begrenzt.
- **Eval-Tensoren**: Jedes Tensor-Fenster ist auf 4 GiB begrenzt;
  Offset/Count/Shape (einschließlich des Count eines 1-D-Vektors) und die
  Config-Dimensionen werden alle typgeprüft, bevor die Engine gebaut wird. Eval
  lädt die Gewichtsdatei in den Speicher — dimensionieren Sie die Maschine
  entsprechend.
- **Unbekannte Flags und überzählige Argumente werden abgelehnt** von jedem
  Verb (Exit 2), sodass ein Tippfehler wie `--anchro` ein Fehler ist statt eines
  stillen UNANCHORED-Laufs.
- **`fetch` braucht ein sauberes Ausgabeverzeichnis** und eine dist-förmige
  Quelle (siehe Schnellstart); eine `dir:`-Quelle darf nicht das
  Ausgabeverzeichnis selbst sein oder mit ihm verschachtelt sein.
- **`pack` überschreibt niemals ein unbekanntes Manifest**: Ein vorhandenes
  `manifest.json`, das weder ein Modell-Manifest noch das Datei-Face dieses
  Werkzeugs ist, wird abgelehnt (ein abgeschnittenes Modell-Manifest wurde früher
  genau durch diesen Pfad zerstört).

---

## 11. Bauen und Testen

`cargo build --release` in einem Checkout dieses Repos. Der Eval-Runner hängt
von zwei Crates aus dem Schwester-Repository
[vidi-kernels](https://github.com/vidichain/vidi-kernels) ab — `vidi-kernels-ref`
(CPU-Referenz-Engine) und `pow2-pcg64` (Seed→Prompt-Ableitung) —, die in diesem
Quellbaum als lokale Pfadabhängigkeiten aufgelöst werden; ein eigenständiger Build löst sie genauso auf, wenn der Schwester-Checkout neben diesem Repository liegt (die ci klont ihn beim freigegebenen Release-Tag).

`cargo test -p vidi-models` führt die Unit-Pins plus die Integration-Familien
aus: Pack-Determinismus, Pfadmengen-Gleichheit, Ablehnung doppelter Zeilen,
Anchor-Dispositionen, Summen im Binärmodus, feindliche Chunk-Tabellen,
Symlink-Vorauspflanzung, feindliche HTTP-Antworten und Eval-Manifest-/Datensatz-Gates.

---

## 12. Begleitende Repos

[vidi-mine](https://github.com/vidichain/vidi-mine) verbraucht die Pakete — sein
`TN_PACK_DIR` zeigt auf ein Paketverzeichnis, das von `dist`/`fetch` dieses
Werkzeugs erzeugt wurde. [vidi-node](https://github.com/vidichain/vidi-node)
hält die Chain, auf der der Anchor aufgezeichnet werden wird (das Knoten-Face
liefert `models_anchor` noch nicht aus, daher meldet `--node` derzeit UNANCHORED
mit diesem Grund; `--anchor` ist heute der funktionierende Träger).

Testnet-Token haben keinen Wert.

## Lizenz

Apache-2.0 — siehe [`LICENSE`](LICENSE).

**Wenn Sie diesen Code verwenden**, erlaubt Ihnen Apache-2.0, ihn zu nutzen, zu
ändern und weiterzuverbreiten — auch in Closed-Source- und kommerziellen
Produkten —, ohne Ihre eigenen Änderungen zu veröffentlichen. Im Gegenzug halten
Sie die Attribution sichtbar: Liefern Sie die [`LICENSE`](LICENSE) zusammen mit
dem Code aus, behalten Sie die Copyright-/SPDX-Hinweise in den Quelldateien bei
und markieren Sie geänderte Dateien. Sie müssen VIDI nicht in Ihrer Produkt-UI
oder Ihrem Marketing nennen; die Verpflichtung haftet am verteilten Code. Sie
dürfen den Namen oder das Logo von VIDI nicht so verwenden, als wäre Ihr Produkt
offiziell.
