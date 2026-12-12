# Pack and distribution format

This document describes the on-disk contract between a released model pack, the
`dist` distribution, `fetch`, and `verify`. It is the reference a learner or an
interoperating tool needs; the CLI reference is in the [README](../README.md).

Nothing here is a security guarantee by itself — see the anchor discipline in
the README. This document specifies the byte-level format only.

## 1. A model pack

A model pack is a plain directory tree. The files the miner reads (the *runtime
closure*) are:

```
manifest.json                 model face: weights index, config, freqs_q, tied, sqrt_hd_bits
expected/pack/<name>.w8.bin   pre-quantized int8 tensors
expected/pack/<name>.s.bin    per-row scales
expected/gains/<name>.bin     gains vectors
ids.i64.bin                   optional prompt/token id table
```

Build/verification material that `dist` deliberately excludes: the raw float32
weights blob (`weights.float32.bin`) and oracle outputs (`expected/logits.bin`).

## 2. `SHA256SUMS`

Byte-exact text, LF line endings, one line per file, sorted by path
(forward slashes):

```
<64 lowercase hex>  <relative/path>\n
```

`pack` writes exactly this. `verify` additionally accepts the coreutils binary
mode `<hash> *<path>` (and a Windows-built `\<hash> *<path>`), stripping the
markers before comparison; the hash bytes are identical in both modes.

Because the **anchor** is the SHA-256 of this file's raw bytes, any edit to the
file — a re-order, a CRLF conversion, a re-hash — produces a different anchor.
Treat it as a sealed byte string, not as a text file.

Paths must be plain relative paths. Refused at both produce and consume time:
empty segments, `.`, `..`, absolute paths, drive/UNC prefixes, backslashes,
spaces, `?`, `#`, and control bytes (`< 0x20`, `0x7f`). Windows reserved device
names (`con`, `prn`, `aux`, `nul`, `com1`–`com9`, `lpt1`–`lpt9`) are refused on
Windows. Duplicate lines are refused by `verify`.

## 3. `manifest.json` — two faces

**Model face** (produced by the model build, never rewritten by this tool): any
object carrying at least one of `weights` / `config` / `freqs_q` / `tied`.
`pack` detects it, leaves the file untouched, and lists it in `SHA256SUMS` so it
falls under the anchor.

**Files face** (produced by `pack` for a plain pack):

```json
{
  "files": [
    { "path": "expected/pack/block0.w8.bin", "bytes": 1234, "sha256": "…" }
  ],
  "sha256sums_sha256": "…"
}
```

No timestamps: the output is deterministic across machines and re-packs.

## 4. `release-manifest.json` and `chunks.json` (dist output)

`dist` copies the runtime closure into a new tree and writes:

`release-manifest.json` — the same files-face shape, with
`sha256sums_sha256` pinning the dist's own `SHA256SUMS`.

`chunks.json` — transfer metadata:

```json
{
  "chunk_size": 67108864,
  "files": [
    {
      "path": "expected/pack/block0.w8.bin",
      "bytes": 104857600,
      "sha256": "<whole-file sha256>",
      "chunks": [
        { "off": 0, "len": 67108864, "sha256": "<chunk sha256>" },
        { "off": 67108864, "len": 37748736, "sha256": "<chunk sha256>" }
      ]
    }
  ]
}
```

Rules a consumer enforces before moving a byte:

- `chunk_size` must be a positive integer; `fetch --chunk`, when given, must
  equal it (the table is authoritative);
- each file's `bytes`, whole-file `sha256` (64 hex) are required;
- each chunk has non-zero `len`, `len <= 1 GiB`, `off + len <= bytes`, and a
  64-hex `sha256`;
- every `path` passes the same relative-path gate as `SHA256SUMS`.

`chunks.json` is not covered by `SHA256SUMS` (it is transfer metadata), but its
hashes gate the transfer and the closing `verify` re-checks all payload against
the anchored `SHA256SUMS`, so a tampered table cannot produce a passing result.

## 5. How `dist` selects files

`dist` fails closed on an empty selection. It copies, in this order, then sorts
and de-duplicates:

1. `manifest.json` (required);
2. `ids.i64.bin` (optional);
3. every file under `expected/pack/` whose name ends in `.w8.bin`;
4. every file under `expected/pack/` whose name ends in `.s.bin`;
5. every file under `expected/gains/` whose name ends in `.bin`.

Missing `expected/pack` or `expected/gains` content is an error. `src` and `out`
must be disjoint trees (alias and either nesting direction are refused before
any copy — the guard exists because an aliased `dist` once truncated every
source file to zero and then packed it as empty).

## 6. `fetch` resume model

Resume is hash-driven off the partial `<path>.tmp` files themselves — there is
no sidecar state. On every run, each chunk already on disk is kept only if its
bytes hash to the `chunks.json` entry; everything else is re-fetched over a
byte-range GET (`fetch` accepts HTTP 200 or 206). The whole-file hash gates the
rename onto the final name. Kill the process at any moment and rerun: the result
is byte-identical.

A pre-existing symlink at a `.tmp` path is refused before any open/create. The
output directory must be clean of unrelated files; leftovers fail the closing
`verify` as `UNLISTED file`.

## 7. Verification decision tree

```
SHA256SUMS present?            no  → exit 1 ("run pack first")
parse lines + path gate        bad → exit 1
listed set == on-disk set?      no → exit 1 (MISSING / UNLISTED, duplicate lines)
per-file hash == listed?        no → exit 1 (HASH MISMATCH)
sums digest == release/manifest pin? (when present) no → exit 1
anchor supplied?                no → "UNANCHORED — self-consistent only"
  anchor == sums digest?       no → exit 1 (ANCHOR MISMATCH)
                              yes → "verify OK (anchored via …)"
```

Only the anchor step distinguishes "internally consistent" from "the released
pack". Every earlier check is reproducible by anyone who controls the channel.
