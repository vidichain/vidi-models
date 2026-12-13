# vidi-models — lanzamientos verificables de paquetes de modelo

**Idiomas:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

> Línea base de traducción: sincronizada con [README.md](README.md) el 2026-12-13; el texto canónico en inglés es la autoridad.

**Distribuye pesos de modelo de forma verificable.** El trabajo de minería de
VIDI es inferencia real, así que los mineros descargan grandes paquetes de pesos
— y deben poder demostrar que el paquete que descargaron es el paquete que se
publicó. Este repositorio es la herramienta que lo hace posible: calcula el hash
de un paquete, publica un digest `SHA256SUMS`, entrega el cierre de runtime en
fragmentos a prueba de interrupciones y comprueba un paquete descargado contra un
**ancla obtenida fuera del canal de descarga**. Los pesos **nunca se confirman
en git**; se distribuyen como artefactos de release.

---

## 1. El problema que resuelve

Un paquete de modelo es un directorio de tensores, un manifiesto y algunos
archivos auxiliares — varios gigabytes. Dos cosas pueden salir mal:

1. **Corrupción en el transporte** — un byte volteado en el cable, una descarga
   truncada, una transferencia reanudada que empalmó dos archivos distintos.
2. **Sustitución** — el servidor del que descargaste está comprometido y sirve un
   paquete *distinto pero autoconsistente*.

El hashing por sí solo corrige (1) pero no (2): si los archivos, la lista de
sumas de comprobación y la tabla de fragmentos provienen todos del mismo canal,
una fuente maliciosa puede reescribirlos todos de forma coherente. La solución
es un segundo valor independiente — un **ancla** — que obtienes en otro sitio
(de la cadena, de un explorador, de una nota de release firmada, de la terminal
de otro operador). `vidi-models` convierte ambas comprobaciones en un solo comando.

### Dos niveles de confianza

| nivel | qué demuestra | cómo |
|---|---|---|
| autoconsistente | los archivos coinciden con las sumas que llegaron con ellos | siempre se comprueba |
| auténtico | esas sumas son las que se publicaron | solo con un **ancla** coincidente |

`verify`/`fetch` **nunca afirman autenticidad sin un ancla**. Sin ancla siguen
ejecutando todas las comprobaciones locales, luego imprimen
`UNANCHORED — self-consistent only; <reason>` y salen con 0. Lee esa línea.

---

## 2. Conceptos

| término | significado |
|---|---|
| **pack** | un directorio de archivos a publicar (tensores, `manifest.json`, …) |
| **`SHA256SUMS`** | la lista de sumas de comprobación: una línea `<sha256>  <path>` por archivo, ordenada |
| **ancla** | el SHA-256 del **propio archivo** `SHA256SUMS` — el único valor que debes obtener fuera de banda |
| **cierre de runtime** | el subconjunto de un paquete que el minero realmente lee (ver `dist`) |
| **dist** | produce una distribución de cierre de runtime (archivos + tabla de fragmentos + metadatos de release) |
| **fetch** | descarga una dist en fragmentos reanudables y luego verifica |
| **`models_anchor`** | el campo que la respuesta `status` del nodo acabará llevando (planificado; `--node` informa UNANCHORED hasta que se publique) |

El ancla es una cadena de 64 caracteres hexadecimales. `anchor <dir>` la imprime;
`verify --anchor <hex>` y `fetch --anchor <hex>` la comprueban.

---

## 3. Inicio rápido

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

`fetch` consume una fuente **con forma de dist** (necesita `chunks.json` y
`release-manifest.json`, ambos producidos por `dist`). Descarga en un directorio
**nuevo y vacío**: cualquier archivo sobrante que no esté en el `SHA256SUMS`
entrante hace que la verificación final falle como `UNLISTED file`.

---

## 4. Comandos

| comando | qué hace |
|---|---|
| `pack <dir>` | calcula el hash de cada archivo bajo `<dir>`, escribe `SHA256SUMS` + `manifest.json` |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | recalcula cada hash y lo compara; comprueba el digest de las sumas contra un ancla externa; sale con 1 ante cualquier fallo |
| `anchor <dir>` | imprime el digest de `SHA256SUMS` (el valor reservado para el anclaje en cadena) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | ejecuta el runner de eval del paquete sobre un dataset de semillas e imprime un recibo con el digest del resultado |
| `dist <src> <out>` | ensambla el cierre de runtime de `<src>` en `<out>` con una tabla de fragmentos |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | descarga reanudable por fragmentos (desde `dir:` o `http://`), luego verificación completa |

Notas:

- `pack` protege un `manifest.json` de **cara de modelo** existente (uno que
  lleva `weights`/`config`/`freqs_q`/`tied`): deja el archivo byte a byte
  idéntico y lo lista en las sumas. En un paquete de archivos simple,
  `manifest.json` es la propia salida de esta herramienta y se excluye del
  hashing, y luego se reescribe.
- `verify` acepta ambos modos de línea de coreutils — texto (`hash␣␣path`, lo que
  escribe `pack`) y binario (`hash␣*path`, lo que llevan algunos paquetes
  publicados, opcionalmente con una `\` inicial de las compilaciones de Windows).
  Los bytes del digest son los mismos.
- `--chunk` en `fetch` debe ser igual al `chunk_size` registrado en `chunks.json`;
  una discrepancia se rechaza antes de cualquier transferencia (la tabla es la
  autoridad).
- El dataset de `eval` es una semilla por línea: 64 caracteres hex (sin
  distinguir mayúsculas) o un `u64` decimal; las líneas en blanco y los
  comentarios `#` se omiten. `--config` se incluye en el hash del recibo como
  cierre de reejecución; `--out` escribe el recibo en un archivo.

---

## 5. Cómo decide `verify`

1. Lee `SHA256SUMS`; rechaza cualquier línea cuya ruta no sea una ruta relativa
   simple (sin `..`, absolutas, bytes de control, `\`, espacios, `?`/`#`), y
   rechaza las líneas duplicadas (una ruta repetida significa edición manual o un
   doble empaquetado).
2. Compara el conjunto de rutas listadas con los archivos en disco — **tanto los
   archivos faltantes como los no listados fallan**.
3. Recalcula el SHA-256 de cada archivo listado y lo compara.
4. Contrasta el digest de `SHA256SUMS` con los metadatos autoritativos cuando
   estén presentes: `release-manifest.json` en una cara dist, si no
   `manifest.json` en una cara de archivos.
5. Si se proporcionó un ancla (`--anchor`, `VIDI_MODELS_ANCHOR`, o el
   `status.models_anchor` del nodo), exige que el digest de las sumas sea igual a
   ella — `ANCHOR MISMATCH` sale con 1. En caso contrario, imprime la disposición
   UNANCHORED.

Solo el paso 5 convierte «la descarga es internamente consistente» en «este es
el release». Todo lo anterior puede ser falsificado por el canal.

---

## 6. Formatos de archivo

`SHA256SUMS` (estable a nivel de byte, el ancla cubre estos bytes exactos):

```
<64 lowercase hex>  <relative/path>\n
```

ordenado por ruta (barras inclinadas), una línea por archivo, finales de línea
`\n`. Como el ancla es el SHA-256 de los bytes de este archivo, **los finales de
línea y el orden forman parte del ancla**: un archivo de sumas editado a CRLF ya
no coincide.

`manifest.json` (cara de archivos, escrito por `pack`):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — la misma forma, escrito por `dist`. `chunks.json` (solo
dist) registra `chunk_size` y, por archivo, sus `bytes`/`sha256` más
`{off, len, sha256}` por fragmento. `chunks.json` son metadatos de transferencia:
no forma parte de las sumas, pero cada fragmento que describe está controlado por
hash durante `fetch`, y la verificación final lo recomprueba todo contra el
`SHA256SUMS` anclado.

El contrato completo a nivel de byte (disposición del directorio, reglas de
campos, modelo de reanudación y el árbol de decisión de verificación) está en
[`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md).

---

## 7. Cómo está organizado el código (`crates/vidi-models/src/main.rs`)

| área | anclas | responsabilidad |
|---|---|---|
| despacho de CLI | `main`, `dir_of` | enrutado de verbos; la cara de uso sale con 2 |
| seguridad de rutas | `safe_rel` | una única puerta para cada ruta de metadatos: solo relativa, sin traversal/absoluta/control/separadores/nombres de dispositivo de Windows |
| núcleo pack/verify | `collect`, `sha256_file`, `write_sums`, `verify_dir` | recorrido (enlaces simbólicos rechazados), hash, comparación triple, contrastes |
| ancla | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | adquisición de ancla explícita/ENV/nodo; divulgación UNANCHORED |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | ensamblaje del cierre, tabla de fragmentos, GET HTTP por rangos acotado, reanudación guiada por hash |
| runner de eval | `hex32`, `parse_seed_line`, `cmd_eval` | puertas de manifiesto tipadas, forward de referencia en CPU, digest del resultado |
| compartido | `die`, `hex`, pruebas | cara tipada de salida 1; pins unitarios |

La ruta de transferencia es deliberadamente **solo stdlib** (sin crate de cliente
HTTP): una petición pequeña y acotada, lectura de cabecera/cuerpo en dos fases y
una tabla de fragmentos validada antes de que se mueva ningún byte.

---

## 8. Códigos de salida

| código | disparador |
|---|---|
| 0 | éxito — se imprime `verify OK` (posiblemente con la disposición UNANCHORED) |
| 1 | cualquier fallo operativo: IO/transporte, artefactos malformados, discrepancia de hash/ancla, fragmento corrupto, violación de tabla, huella de tabla trascendental, construcción de paquete rechazada |
| 2 | uso — comando desconocido, argumento posicional faltante |
| 9 | hook de drill `VIDI_FETCH_DIE_AFTER_CHUNKS` (solo compilaciones de depuración; valor malformado ignorado) |

## 9. Variables de entorno

| var | efecto |
|---|---|
| `VIDI_MODELS_ANCHOR` | ancla por defecto para `verify`/`fetch` cuando falta `--anchor`; debe ser 64 hex o la ejecución muere |
| `VIDI_MODELS_CHUNK` | tamaño de fragmento de `dist` en bytes (por defecto 64 MiB). **Sin definir** → por defecto; **definido pero no un entero positivo** → salida tipada 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | drill solo de depuración: aborta tras N fragmentos descargados (salida 9) |

---

## 10. Condiciones límite y limitaciones conocidas

Lee esto antes de escribir automatización encima:

- **Nombres de archivo**: las rutas con espacios, barras invertidas, `?`, `#`,
  caracteres de control, formas absolutas o segmentos `..` se rechazan en el
  momento de empaquetar (y de nuevo en verify/fetch). Los nombres de dispositivo
  reservados de Windows (`con`, `nul`, `com1`, …) se rechazan en Windows. Los
  nombres de archivo no UTF-8 se rechazan en el momento de empaquetar con un
  error tipado.
- **Enlaces simbólicos** en un paquete se rechazan: un directorio con enlace
  simbólico haría un bucle en el recorrido y un archivo con enlace simbólico
  haría hash de bytes que el paquete no contiene.
- **Tamaño de fragmento**: `dist` rechaza un fragmento mayor de 1 GiB, y `fetch`
  rechaza una tabla así — ambas caras comparten el mismo límite (64 MiB por
  defecto).
- **Endpoints**: `fetch` habla solo `http://` simple — sin TLS, sin redirecciones
  — y construye los objetivos de petición a partir de los nombres de archivo sin
  codificación por ciento. Los nombres que contienen `%` pueden necesitar un
  servidor HTTP que tolere objetivos en bruto.
- **Límites de metadatos**: los cuerpos de `chunks.json`/`SHA256SUMS` descargados
  sin longitud están limitados a 64 MiB; las cabeceras de respuesta están
  limitadas a 64 KiB.
- **Tensores de eval**: cada ventana de tensor está limitada a 4 GiB;
  offset/count/shape (incluido el count de un vector 1-D) y las dimensiones de la
  config se comprueban de tipo antes de construir el motor. Eval carga el archivo
  de pesos en memoria — dimensiona la máquina en consecuencia.
- **Las banderas desconocidas y los argumentos sobrantes se rechazan** en todos
  los verbos (salida 2), así que un error tipográfico como `--anchro` es un error
  en vez de una ejecución UNANCHORED silenciosa.
- **`fetch` necesita un directorio de salida limpio** y una fuente con forma de
  dist (ver Inicio rápido); una fuente `dir:` no puede ser el propio directorio de
  salida ni anidarse con él.
- **`pack` nunca sobrescribe un manifiesto desconocido**: un `manifest.json`
  existente que no sea ni un manifiesto de modelo ni la cara de archivos de esta
  herramienta se rechaza (un manifiesto de modelo truncado era destruido
  exactamente por esta ruta).

---

## 11. Compilación y pruebas

`cargo build --release` en una copia de este repositorio. El runner de eval
depende de dos crates del repositorio hermano
[vidi-kernels](https://github.com/vidichain/vidi-kernels) — `vidi-kernels-ref`
(motor de referencia en CPU) y `pow2-pcg64` (derivación seed→prompt) — resueltos
como dependencias de ruta locales en este árbol fuente; una compilación autónoma los resuelve igual cuando el checkout del hermano está junto a este repositorio (el ci lo obtiene fijado a su etiqueta de versión).

`cargo test -p vidi-models` ejecuta los pins unitarios más las familias de
integración: determinismo de pack, igualdad de conjuntos de rutas, rechazo de
líneas duplicadas, disposiciones de ancla, sumas en modo binario, tablas de
fragmentos hostiles, preplantado de enlaces simbólicos, respuestas HTTP hostiles
y puertas de manifiesto/dataset de eval.

---

## 12. Repositorios complementarios

[vidi-mine](https://github.com/vidichain/vidi-mine) consume los paquetes — su
`TN_PACK_DIR` apunta a un directorio de paquete producido por el `dist`/`fetch` de
esta herramienta. [vidi-node](https://github.com/vidichain/vidi-node) contiene la
cadena en la que se registrará el ancla (la cara del nodo aún no sirve
`models_anchor`, así que `--node` informa actualmente UNANCHORED con ese motivo;
`--anchor` es el portador que funciona hoy).

Los tokens del testnet no tienen valor.

## Licencia

Apache-2.0 — ver [`LICENSE`](LICENSE).

**Si usas este código**, Apache-2.0 te permite usarlo, modificarlo y
redistribuirlo — incluso en productos de código cerrado y comerciales — sin
publicar tus propios cambios. A cambio, mantén la atribución visible: distribuye
el [`LICENSE`](LICENSE) junto con el código, conserva los avisos de
copyright/SPDX en los archivos fuente y marca los archivos que cambiaste. No
tienes que acreditar a VIDI en la interfaz o el marketing de tu producto; la
obligación recae sobre el código distribuido. No puedes usar el nombre o el logo
de VIDI como si tu producto fuera oficial.
