# vidi-models — weryfikowalne wydania pakietów modeli

**Języki:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> Podstawa tłumaczenia: zsynchronizowane z [README.md](README.md) w dniu 2026-12-13; kanoniczna wersja angielska jest rozstrzygająca.

**Dystrybuuj wagi modeli w sposób weryfikowalny.** Praca wydobywcza VIDI to
prawdziwa inferencja, więc górnicy pobierają duże pakiety wag — i muszą móc
udowodnić, że pobrany pakiet to pakiet, który został wydany. To repozytorium to
narzędzie, które to umożliwia: haszuje pakiet, publikuje skrót `SHA256SUMS`,
dostarcza zamknięcie środowiska uruchomieniowego w odpornych na przerwanie
fragmentach i sprawdza pobrany pakiet względem **kotwicy uzyskanej poza kanałem
pobierania**. Wagi **nigdy nie są zatwierdzane w gicie**; są dostarczane jako
artefakty wydania.

---

## 1. Problem, który rozwiązuje

Pakiet modelu to katalog tensorów, manifest i kilka plików pobocznych — kilka
gigabajtów. Dwie rzeczy mogą pójść źle:

1. **Uszkodzenie transportu** — bajt przekręcił się w transmisji, przerwane
   pobieranie, wznowiony transfer, który zszył dwa różne pliki w jeden.
2. **Podmiana** — serwer, z którego pobrano, jest przejęty i dostarcza *inny,
   ale spójny wewnętrznie* pakiet.

Sam hasz rozwiązuje (1), ale nie (2): jeśli pliki, lista sum kontrolnych i
tabela fragmentów pochodzą z tego samego kanału, złośliwe źródło może spójnie
przepisać je wszystkie. Rozwiązaniem jest druga, niezależna wartość — **kotwica**
— którą uzyskuje się gdzie indziej (z łańcucha, z eksploratora, z podpisanej
notatki wydania, z terminala innego operatora). `vidi-models` łączy oba sprawdzenia w
jedno polecenie.

### Dwa poziomy zaufania

| poziom | co dowodzi | jak |
|---|---|---|
| spójny wewnętrznie | pliki zgadzają się z sumami kontrolnymi, które przyszły razem z nimi | zawsze sprawdzane |
| autentyczny | te sumy kontrolne to te, które wydano | tylko z pasującą **kotwicą** |

`verify`/`fetch` **nigdy nie twierdzą, że coś jest autentyczne, bez kotwicy**.
Bez kotwicy nadal wykonują każde lokalne sprawdzenie, a następnie wypisują
`UNANCHORED — self-consistent only; <reason>` i kończą z kodem 0. Należy
przeczytać tę linię.

---

## 2. Pojęcia

| termin | znaczenie |
|---|---|
| **pack** | katalog plików do wydania (tensory, `manifest.json`, …) |
| **`SHA256SUMS`** | lista sum kontrolnych: jedna linia `<sha256>  <path>` na plik, posortowana |
| **kotwica** | SHA-256 **samego pliku** `SHA256SUMS` — jedyna wartość, którą trzeba uzyskać poza kanałem |
| **zamknięcie środowiska uruchomieniowego** | podzbiór pakietu, który górnik faktycznie czyta (patrz `dist`) |
| **dist** | wytworzyć dystrybucję zamknięcia środowiska uruchomieniowego (pliki + tabela fragmentów + metadane wydania) |
| **fetch** | pobrać dist we wznowialnych fragmentach, a następnie zweryfikować |
| **`models_anchor`** | pole, które docelowo będzie zawierać odpowiedź `status` węzła (planowane; `--node` zgłasza UNANCHORED, dopóki nie zostanie dostarczone) |

Kotwica to ciąg 64 znaków szesnastkowych. `anchor <dir>` go wypisuje;
`verify --anchor <hex>` i `fetch --anchor <hex>` go sprawdzają.

---

## 3. Szybki start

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

`fetch` konsumuje źródło **w kształcie dist** (potrzebuje `chunks.json` i
`release-manifest.json`, oba tworzone przez `dist`). Należy pobierać do
**świeżego, pustego** katalogu: każdy pozostawiony plik, którego nie ma w
przychodzącym `SHA256SUMS`, powoduje, że końcowa weryfikacja kończy się
niepowodzeniem jako `UNLISTED file`.

---

## 4. Polecenia

| polecenie | co robi |
|---|---|
| `pack <dir>` | haszuje każdy plik w `<dir>`, zapisuje `SHA256SUMS` + `manifest.json` |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | przelicza każdy hasz i porównuje; sprawdza skrót sum względem zewnętrznej kotwicy; kończy z kodem 1 przy każdym niepowodzeniu |
| `anchor <dir>` | wypisuje skrót `SHA256SUMS` (wartość zarezerwowaną do zakotwiczenia w łańcuchu) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | uruchamia runner eval pakietu na zbiorze seedów i wypisuje pokwitowanie skrótu wyniku |
| `dist <src> <out>` | składa zamknięcie środowiska uruchomieniowego `<src>` w `<out>` z tabelą fragmentów |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | fragmentowe, wznowialne pobieranie (z `dir:` lub `http://`), a następnie pełna weryfikacja |

Uwagi:

- `pack` chroni istniejący `manifest.json` **model-face** (taki, który niesie
  `weights`/`config`/`freqs_q`/`tied`): pozostawia plik identyczny bajtowo i
  wymienia go w sumach. W przypadku zwykłego pakietu plików `manifest.json` jest
  własnym wyjściem tego narzędzia i jest wyłączony z haszowania, a następnie
  przepisywany.
- `verify` akceptuje oba tryby linii coreutils — tekstowy (`hash␣␣path`, to, co
  zapisuje `pack`) i binarny (`hash␣*path`, to, co niosą niektóre opublikowane
  pakiety, opcjonalnie z wiodącym `\` z kompilacji Windows). Bajty skrótu są
  takie same.
- `--chunk` w `fetch` musi być równy `chunk_size` zapisanemu w `chunks.json`;
  niezgodność jest odrzucana przed jakimkolwiek transferem (tabela jest
  rozstrzygająca).
- Zbiór danych `eval` to jeden seed na linię: 64 znaki szesnastkowe (bez
  rozróżniania wielkości liter) lub dziesiętny `u64`; puste linie i komentarze
  `#` są pomijane. `--config` jest haszowany do pokwitowania jako zamknięcie
  ponownego uruchomienia; `--out` zapisuje pokwitowanie do pliku.

---

## 5. Jak `verify` decyduje

1. Odczytaj `SHA256SUMS`; odrzuć każdą linię, której ścieżka nie jest zwykłą
   ścieżką względną (bez `..`, bezwzględna, bajty sterujące, `\`, spacje,
   `?`/`#`), i odrzuć zduplikowane linie (powtórzona ścieżka oznacza ręczną
   edycję lub podwójny pack).
2. Porównaj wymieniony zbiór ścieżek z plikami na dysku — **brakujące i
   niewymienione pliki oba kończą się niepowodzeniem**.
3. Przelicz SHA-256 każdego wymienionego pliku i porównaj.
4. Sprawdź krzyżowo skrót `SHA256SUMS` względem autorytatywnych metadanych, jeśli
   są obecne: `release-manifest.json` na fejsie dist, w przeciwnym razie
   `manifest.json` na fejsie plików.
5. Jeśli podano kotwicę (`--anchor`, `VIDI_MODELS_ANCHOR` lub
   `status.models_anchor` węzła), wymagaj, aby skrót sum był jej równy —
   `ANCHOR MISMATCH` kończy z kodem 1. W przeciwnym razie wypisz dyspozycję
   UNANCHORED.

Tylko krok 5 zamienia „pobranie jest wewnętrznie spójne" w „to jest wydanie".
Wszystko przed nim może zostać sfałszowane przez kanał.

---

## 6. Formaty plików

`SHA256SUMS` (stabilny bajtowo, kotwica obejmuje dokładnie te bajty):

```
<64 lowercase hex>  <relative/path>\n
```

posortowany według ścieżki (ukośniki w przód), jedna linia na plik, zakończenia
linii `\n`. Ponieważ kotwica to SHA-256 bajtów tego pliku, **zakończenia linii i
kolejność są częścią kotwicy**: plik sum zmieniony na CRLF już nie pasuje.

`manifest.json` (fejs plików, zapisywany przez `pack`):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — ten sam kształt, zapisywany przez `dist`. `chunks.json`
(tylko dist) zapisuje `chunk_size` oraz, dla każdego pliku, jego `bytes`/`sha256`
plus `{off, len, sha256}` na fragment. `chunks.json` to metadane transferu: nie
jest częścią sum, ale każdy opisany przez niego fragment jest bramkowany haszem
podczas `fetch`, a końcowa weryfikacja ponownie sprawdza wszystko względem
zakotwiczonego `SHA256SUMS`.

Pełny kontrakt na poziomie bajtów (układ katalogów, reguły pól, model wznawiania
i drzewo decyzyjne weryfikacji) znajduje się w
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md).

---

## 7. Jak zorganizowany jest kod (`crates/vidi-models/src/main.rs`)

| obszar | kotwice | odpowiedzialność |
|---|---|---|
| dispatch CLI | `main`, `dir_of` | routing czasowników; fejs usage kończy z kodem 2 |
| bezpieczeństwo ścieżek | `safe_rel` | jedna bramka dla każdej ścieżki metadanych: tylko względna, bez traversal/absolutnej/sterujących/separatorów/nazw urządzeń Windows |
| rdzeń pack/verify | `collect`, `sha256_file`, `write_sums`, `verify_dir` | przejście (symlinki odrzucane), haszowanie, porównanie trójdrożne, kontrole krzyżowe |
| kotwica | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | pozyskiwanie kotwicy jawnie/ENV/węzeł; ujawnienie UNANCHORED |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | składanie zamknięcia, tabela fragmentów, ograniczony HTTP range GET, wznawianie sterowane haszem |
| runner eval | `hex32`, `parse_seed_line`, `cmd_eval` | typowane bramki manifestu, forward referencyjny CPU, skrót wyniku |
| wspólne | `die`, `hex`, testy | typowany fejs exit-1; piny jednostkowe |

Ścieżka transferu jest celowo **tylko-stdlib** (bez crate'a klienta HTTP): małe
ograniczone żądanie, dwufazowy odczyt nagłówka/ciała i tabela fragmentów
walidowana, zanim przesunie się jakikolwiek bajt.

---

## 8. Kody wyjścia

| kod | wyzwalacz |
|---|---|
| 0 | sukces — wypisano `verify OK` (możliwie z dyspozycją UNANCHORED) |
| 1 | każde niepowodzenie operacyjne: IO/transport, zniekształcone artefakty, niezgodność haszu/kotwicy, uszkodzony fragment, naruszenie tabeli, odcisk tabeli transcendentalnej, odrzucona kompilacja pakietu |
| 2 | usage — nieznane polecenie, brakujący argument pozycyjny |
| 9 | hook drill `VIDI_FETCH_DIE_AFTER_CHUNKS` (tylko kompilacje debug; zniekształcona wartość ignorowana) |

## 9. Zmienne środowiskowe

| zmienna | efekt |
|---|---|
| `VIDI_MODELS_ANCHOR` | domyślna kotwica dla `verify`/`fetch`, gdy brak `--anchor`; musi być 64 hex, inaczej przebieg kończy się śmiercią |
| `VIDI_MODELS_CHUNK` | rozmiar fragmentu `dist` w bajtach (domyślnie 64 MiB). **Nieustawiona** → domyślnie; **ustawiona, ale nie dodatnia liczba całkowita** → typowany exit 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | drill tylko w debug: przerwij po N pobranych fragmentach (exit 9) |

---

## 10. Warunki brzegowe i znane ograniczenia

Należy to przeczytać przed zbudowaniem na tym automatyzacji:

- **Nazwy plików**: ścieżki ze spacjami, ukośnikami wstecznymi, `?`, `#`,
  znakami sterującymi, formami bezwzględnymi lub segmentami `..` są odrzucane w
  czasie pack (i ponownie przy verify/fetch). Zarezerwowane nazwy urządzeń
  Windows (`con`, `nul`, `com1`, …) są odrzucane w Windows. Nazwy plików
  niebędące UTF-8 są odrzucane w czasie pack z typowanym błędem.
- **Symlinki** w pakiecie są odrzucane: zlinkowany katalog zapętliłby przejście,
  a zlinkowany plik haszowałby bajty, których pakiet nie niesie.
- **Rozmiar fragmentu**: `dist` odrzuca fragment większy niż 1 GiB, a `fetch`
  odrzuca taką tabelę — oba fejsy dzielą ten sam limit (domyślnie 64 MiB).
- **Punkty końcowe**: `fetch` mówi tylko zwykłym `http://` — bez TLS, bez
  przekierowań — i buduje cele żądań z nazw plików bez kodowania procentowego.
  Nazwy zawierające `%` mogą wymagać serwera HTTP, który toleruje surowe cele.
- **Limity metadanych**: ciała `chunks.json`/`SHA256SUMS` pobierane bez długości
  są ograniczone do 64 MiB; nagłówki odpowiedzi są ograniczone do 64 KiB.
- **Tensory eval**: każde okno tensora jest ograniczone do 4 GiB;
  offset/count/shape (w tym count wektora 1-D) oraz wymiary konfiguracji są
  wszystkie sprawdzane typowo, zanim silnik zostanie zbudowany. Eval ładuje
  plik wag do pamięci — należy dobrać maszynę odpowiednio.
- **Nieznane flagi i nadmiarowe argumenty są odrzucane** przez każdy czasownik
  (exit 2), więc literówka taka jak `--anchro` jest błędem, a nie cichym
  przebiegiem UNANCHORED.
- **`fetch` wymaga czystego katalogu wyjściowego** i źródła w kształcie dist
  (patrz Szybki start); źródło `dir:` nie może być samym katalogiem wyjściowym
  ani się z nim zagnieżdżać.
- **`pack` nigdy nie nadpisuje nieznanego manifestu**: istniejący
  `manifest.json`, który nie jest ani manifestem modelu, ani fejsem plików tego
  narzędzia, jest odrzucany (obcięty manifest modelu był kiedyś niszczony
  dokładnie tą ścieżką).

---

## 11. Budowanie i testowanie

`cargo build --release` w klonie tego repozytorium. Runner eval zależy od dwóch
crate'ów z siostrzanego repozytorium
[vidi-kernels](https://github.com/vidichain/vidi-kernels) — `vidi-kernels-ref`
(silnik referencyjny CPU) i `pow2-pcg64` (wyprowadzanie seed→prompt) —
rozwiązywanych jako lokalne zależności ścieżkowe w tym drzewie źródeł;
samodzielna kompilacja rozwiązuje je tak samo, gdy checkout repozytorium siostrzanego znajduje się obok tego repozytorium (ci pobiera je przypięte do taga wydania).

`cargo test -p vidi-models` uruchamia piny jednostkowe oraz rodziny integracyjne:
determinizm pack, równość zbioru ścieżek, odrzucanie zduplikowanych linii,
dyspozycje kotwicy, sumy w trybie binarnym, wrogie tabele fragmentów, wstępne
zasadzanie symlinków, wrogie odpowiedzi HTTP oraz bramki manifestu/zbioru danych
eval.

---

## 12. Repozytoria towarzyszące

[vidi-mine](https://github.com/vidichain/vidi-mine) konsumuje pakiety — jego
`TN_PACK_DIR` wskazuje katalog pakietu utworzony przez `dist`/`fetch` tego
narzędzia. [vidi-node](https://github.com/vidichain/vidi-node) przechowuje
łańcuch, na którym kotwica będzie zapisywana (fejs węzła nie serwuje jeszcze
`models_anchor`, więc `--node` obecnie zgłasza UNANCHORED z tego powodu;
`--anchor` jest dziś działającym nośnikiem).

Tokeny testnetowe nie mają wartości.

## Licencja

Apache-2.0 — patrz [`LICENSE`](LICENSE).

**Jeśli używają Państwo tego kodu**, Apache-2.0 pozwala go używać, modyfikować i
redystrybuować — także w produktach zamkniętoźródłowych i komercyjnych — bez
publikowania własnych zmian. W zamian należy utrzymywać widoczne oznaczenie
autorstwa: dostarczać [`LICENSE`](LICENSE) razem z kodem, zachowywać noty praw
autorskich/SPDX w plikach źródłowych i oznaczać zmienione pliki. Nie ma potrzeby
wymieniać VIDI w interfejsie produktu ani w marketingu; obowiązek wiąże się z
dystrybuowanym kodem. Nie wolno używać nazwy ani logo VIDI tak, jakby produkt
był oficjalny.
