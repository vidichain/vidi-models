# vidi-models — verifiable model-pack releases

**Languages:** [English](README.md) · [العربية](README.ar.md) · [Deutsch](README.de.md) · [Ελληνικά](README.el.md) · [Español](README.es.md) · [Français](README.fr.md) · [עברית](README.he.md) · [Hrvatski](README.hr.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Română](README.ro.md) · [Русский](README.ru.md) · [Slovenčina](README.sk.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [简体中文](README.zh.md)

**Distribute model weights verifiably.** VIDI's mining work is real inference, so
miners download large weight packs — and must be able to prove that the pack
they downloaded is the pack that was released. This repository is the tool that
makes that possible: it hashes a pack, publishes a `SHA256SUMS` digest, ships
the runtime closure in kill-safe chunks, and checks a downloaded pack against an
**anchor obtained outside the download channel**. Weights are **never committed
to git**; they ship as release artifacts.

---

## 1. The problem it solves

A model pack is a directory of tensors, a manifest and some side files — several
gigabytes. Two things can go wrong:

1. **Transport corruption** — a byte flipped on the wire, a truncated download,
   a resumed transfer that stitched two different files together.
2. **Substitution** — the server you downloaded from is compromised and serves a
   *different but self-consistent* pack.

Hashing alone fixes (1) but not (2): if the files, the checksum list and the
chunk table all come from the same channel, a malicious source can rewrite all
of them coherently. The fix is a second, independent value — an **anchor** — that
you obtain somewhere else (from the chain, an explorer, a signed release note,
another operator's terminal). `vidi-models` makes both checks one command.

### Two levels of trust

| level | what it proves | how |
|---|---|---|
| self-consistent | the files match the checksums that arrived with them | always checked |
| authentic | those checksums are the ones that were released | only with a matching **anchor** |

`verify`/`fetch` **never claim authenticity without an anchor**. With no anchor
they still run every local check, then print
`UNANCHORED — self-consistent only; <reason>` and exit 0. Read that line.

---

## 2. Concepts

| term | meaning |
|---|---|
| **pack** | a directory of files to be released (tensors, `manifest.json`, …) |
| **`SHA256SUMS`** | the checksum list: one `<sha256>  <path>` line per file, sorted |
| **anchor** | the SHA-256 of the `SHA256SUMS` **file itself** — the one value you must obtain out-of-band |
| **runtime closure** | the subset of a pack the miner actually reads (see `dist`) |
| **dist** | produce a runtime-closure distribution (files + chunk table + release metadata) |
| **fetch** | download a dist in resumable chunks, then verify |
| **`models_anchor`** | the field the node's `status` answer will eventually carry (planned; `--node` reports UNANCHORED until it ships) |

The anchor is a 64-hex string. `anchor <dir>` prints it; `verify --anchor <hex>`
and `fetch --anchor <hex>` check it.

---

## 3. Quickstart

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

`fetch` consumes a **dist-shaped** source (it needs `chunks.json` and
`release-manifest.json`, both produced by `dist`). Fetch into a **fresh, empty**
directory: any leftover file that is not in the incoming `SHA256SUMS` makes the
closing verify fail as `UNLISTED file`.

---

## 4. Commands

| command | what it does |
|---|---|
| `pack <dir>` | hash every file under `<dir>`, write `SHA256SUMS` + `manifest.json` |
| `verify <dir> [--anchor <64hex>] [--node <host:port>]` | recompute every hash and compare; check the sums digest against an external anchor; exit 1 on any failure |
| `anchor <dir>` | print the `SHA256SUMS` digest (the value reserved for on-chain anchoring) |
| `eval <pack> <dataset> [--config <c>] [--out <f>]` | run the pack's eval runner on a seed dataset and print a result digest receipt |
| `dist <src> <out>` | assemble the runtime closure of `<src>` into `<out>` with a chunk table |
| `fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | chunked resumable fetch (from `dir:` or `http://`), then full verify |

Notes:

- `pack` protects an existing **model-face** `manifest.json` (one carrying
  `weights`/`config`/`freqs_q`/`tied`): it leaves the file byte-identical and
  lists it in the sums. On a plain files pack, `manifest.json` is this tool's
  own output and is excluded from hashing, then rewritten.
- `verify` accepts both coreutils line modes — text (`hash␣␣path`, what `pack`
  writes) and binary (`hash␣*path`, what some published packs carry, optionally
  with a leading `\` from Windows builds). The digest bytes are the same.
- `--chunk` on `fetch` must equal the `chunk_size` recorded in `chunks.json`;
  a mismatch is refused before any transfer (the table is authoritative).
- `eval`'s dataset is one seed per line: 64 hex chars (case-insensitive) or a
  decimal `u64`; blank lines and `#` comments are skipped. `--config` is hashed
  into the receipt as a re-run closure; `--out` writes the receipt to a file.

---

## 5. How `verify` decides

1. Read `SHA256SUMS`; refuse any line whose path is not a plain relative path
   (no `..`, absolute, control bytes, `\`, spaces, `?`/`#`), and refuse duplicate
   lines (a repeated path means hand-editing or a double pack).
2. Compare the listed path set with the files on disk — **missing and unlisted
   files both fail**.
3. Recompute each listed file's SHA-256 and compare.
4. Cross-check the `SHA256SUMS` digest against authoritative metadata when
   present: `release-manifest.json` on a dist face, else `manifest.json` on a
   files face.
5. If an anchor was supplied (`--anchor`, `VIDI_MODELS_ANCHOR`, or the node's
   `status.models_anchor`), require the sums digest to equal it —
   `ANCHOR MISMATCH` exits 1. Otherwise print the UNANCHORED disposition.

Only step 5 turns "the download is internally consistent" into "this is the
release". Everything before it can be forged by the channel.

---

## 6. File formats

`SHA256SUMS` (byte-stable, the anchor covers these exact bytes):

```
<64 lowercase hex>  <relative/path>\n
```

sorted by path (forward slashes), one line per file, `\n` line endings. Because
the anchor is the SHA-256 of this file's bytes, **line endings and ordering are
part of the anchor**: a sums file edited to CRLF no longer matches.

`manifest.json` (files face, written by `pack`):

```json
{ "files": [ { "path": "...", "bytes": 123, "sha256": "..." } ],
  "sha256sums_sha256": "<the anchor>" }
```

`release-manifest.json` — the same shape, written by `dist`. `chunks.json` (dist
only) records `chunk_size` and, per file, its `bytes`/`sha256` plus
`{off, len, sha256}` per chunk. `chunks.json` is transfer metadata: it is not
part of the sums, but every chunk it describes is hash-gated during `fetch`, and
the closing verify re-checks everything against the anchored `SHA256SUMS`.

The full byte-level contract (directory layout, field rules, resume model and
the verification decision tree) is in [`docs/PACK-FORMAT.md`](docs/PACK-FORMAT.md).

---

## 7. How the code is organized (`crates/vidi-models/src/main.rs`)

| area | anchors | responsibility |
|---|---|---|
| CLI dispatch | `main`, `dir_of` | verb routing; usage face exits 2 |
| path safety | `safe_rel` | one gate for every metadata path: relative-only, no traversal/absolute/control/separators/Windows device names |
| pack/verify core | `collect`, `sha256_file`, `write_sums`, `verify_dir` | walk (symlinks refused), hash, three-way compare, cross-checks |
| anchor | `parse_anchor_args`, `resolve_anchor`, `node_rpc` | explicit/ENV/node anchor acquisition; UNANCHORED disclosure |
| dist/fetch | `runtime_closure`, `cmd_dist`, `http_get_range`, `cmd_fetch` | closure assembly, chunk table, bounded HTTP range GET, hash-driven resume |
| eval runner | `hex32`, `parse_seed_line`, `cmd_eval` | typed manifest gates, CPU-reference forward, result digest |
| shared | `die`, `hex`, tests | typed exit-1 face; unit pins |

The transfer path is deliberately **stdlib-only** (no HTTP client crate): a
small bounded request, two-phase header/body read, and a chunk table validated
before any byte moves.

---

## 8. Exit codes

| code | trigger |
|---|---|
| 0 | success — `verify OK` printed (possibly with the UNANCHORED disposition) |
| 1 | any operational failure: IO/transport, malformed artifacts, hash/anchor mismatch, corrupt chunk, table violation, transcendental-table fingerprint, rejected pack build |
| 2 | usage — unknown command, missing positional argument |
| 9 | drill hook `VIDI_FETCH_DIE_AFTER_CHUNKS` (debug builds only; malformed value ignored) |

## 9. Environment variables

| var | effect |
|---|---|
| `VIDI_MODELS_ANCHOR` | default anchor for `verify`/`fetch` when `--anchor` is absent; must be 64 hex or the run dies |
| `VIDI_MODELS_CHUNK` | `dist` chunk size in bytes (default 64 MiB). **Unset** → default; **set but not a positive integer** → typed exit 1 |
| `VIDI_FETCH_DIE_AFTER_CHUNKS` | debug-only drill: abort after N fetched chunks (exit 9) |

---

## 10. Boundary conditions and known limitations

Read this before writing automation on top:

- **File names**: paths with spaces, backslashes, `?`, `#`, control characters,
  absolute forms or `..` segments are refused at pack time (and again on
  verify/fetch). Windows reserved device names (`con`, `nul`, `com1`, …) are
  refused on Windows. Non-UTF-8 file names are refused at pack time with a
  typed error.
- **Symlinks** in a pack are refused: a symlinked directory would loop the walk
  and a symlinked file would hash bytes the pack does not carry.
- **Chunk size**: `dist` refuses a chunk larger than 1 GiB, and `fetch` refuses
  such a table — the two faces share the same cap (default 64 MiB).
- **Endpoints**: `fetch` speaks plain `http://` only — no TLS, no redirects —
  and builds request targets from file names without percent-encoding. Names
  containing `%` may need an HTTP server that tolerates raw targets.
- **Metadata caps**: `chunks.json`/`SHA256SUMS` bodies fetched without a length
  are capped at 64 MiB; response headers are capped at 64 KiB.
- **Eval tensors**: each tensor window is capped at 4 GiB; offset/count/shape
  (including a 1-D vector's count) and the config dims are all type-checked
  before the engine is built. Eval loads the weights file into memory — size
  the machine accordingly.
- **Unknown flags and surplus arguments are refused** by every verb (exit 2),
  so a typo such as `--anchro` is an error rather than a silent UNANCHORED run.
- **`fetch` needs a clean output dir** and a dist-shaped source (see Quickstart);
  a `dir:` source may not be the output dir itself or nest with it.
- **`pack` never overwrites an unknown manifest**: an existing `manifest.json`
  that is neither a model manifest nor this tool's files face is refused (a
  truncated model manifest used to be destroyed by exactly this path).

---

## 11. Building and testing

`cargo build --release` in a checkout of this repo. The eval runner depends on
two crates from the sibling [vidi-kernels](https://github.com/vidichain/vidi-kernels)
repository — `vidi-kernels-ref` (CPU reference engine) and `pow2-pcg64`
(seed→prompt derivation) — resolved as local path dependencies (valid within
this monorepo, or standalone with the sibling checkout beside this repository;
the ci fetches the sibling pinned at its released tag).

`cargo test -p vidi-models` runs the unit pins plus the integration families:
pack determinism, path-set equality, duplicate-line refusal, anchor dispositions,
binary-mode sums, hostile chunk tables, symlink pre-planting, HTTP hostile
responses, and eval manifest/dataset gates.

---

## 12. Companion repos

[vidi-mine](https://github.com/vidichain/vidi-mine) consumes the packs — its
`TN_PACK_DIR` points at a pack directory produced by this tool's `dist`/`fetch`.
[vidi-node](https://github.com/vidichain/vidi-node) holds the chain the anchor
will be recorded on (the node face does not serve `models_anchor` yet, so
`--node` currently reports UNANCHORED with that reason; `--anchor` is the
working carrier today).

Testnet tokens have no value.

## License

Apache-2.0 — see [`LICENSE`](LICENSE).

**If you use this code**, Apache-2.0 lets you use, modify and redistribute it
— including in closed-source and commercial products — without publishing your
own changes. In return, keep the attribution visible: ship the
[`LICENSE`](LICENSE) alongside the code, keep the copyright/SPDX notices in the
source files, and mark files you changed. You do
not have to credit VIDI in your product UI or marketing; the obligation
attaches to the distributed code. You may not use the VIDI name or logo as if
your product were official.
