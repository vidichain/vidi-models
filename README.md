# vidi-models — verifiable model-pack releases

Distribute model weights verifiably. VIDI's mining work is real inference,
so miners download large weight packs — and must be able to prove the pack
they downloaded is the pack that was released. Weights are **never committed
to git**; they ship as release artifacts with a published `SHA256SUMS`, and
on-chain anchoring of the digest is planned.

## Commands

| command | what it does |
|---|---|
| `vidi-models pack <dir>` | hash every file under `<dir>` and write `SHA256SUMS` + `manifest.json` |
| `vidi-models verify <dir> [--anchor <64hex>] [--node <host:port>]` | recompute every hash and compare (exit 1 on missing/unlisted/mismatched files); the `SHA256SUMS` digest is checked against an anchor from outside the fetch channel, otherwise the output says UNANCHORED |
| `vidi-models anchor <dir>` | print the `SHA256SUMS` digest — the value reserved for on-chain anchoring |
| `vidi-models eval <pack> <dataset> [--config <c>] [--out <f>]` | run the pack's eval runner and emit a result digest as an acta receipt |
| `vidi-models dist <src> <out>` | fleet lane: pack a runtime closure for distribution |
| `vidi-models fetch <spec> <out> [--chunk <bytes>] [--anchor <64hex>] [--node <host:port>]` | fleet lane: fetch with chunked resumable transfer; the final verify carries the anchor disposition |

```sh
vidi-models pack ./pack-0.6b-int8
vidi-models anchor ./pack-0.6b-int8     # -> 9f2c…  the anchor value (anchoring planned)
vidi-models verify ./pack-0.6b-int8     # -> verify OK (UNANCHORED — self-consistent only; …)
vidi-models verify ./pack-0.6b-int8 --anchor <digest-from-the-chain-or-explorer>
                                        # -> verify OK (anchored via explicit --anchor…)
```

## Exit codes

| code | trigger |
|---|---|
| 0 | success (`verify OK` prints and the process returns) |
| 1 | any operational failure — IO/transport, malformed artifacts, a hash mismatch, a corrupted chunk, the transcendental-table fingerprint check, a rejected pack build |
| 2 | usage — unknown command or a missing positional argument |
| 9 | fetch drill hook (`VIDI_FETCH_DIE_AFTER_CHUNKS` — test-only abort after N chunks; a malformed value is ignored) |

## Conventions

- `SHA256SUMS` uses the coreutils line format `<64-hex>  <path>` (two
  spaces), sorted by path with forward slashes — byte-stable across machines.
- `manifest.json` records `path` / `bytes` / `sha256` per file plus the
  `SHA256SUMS` digest itself. No timestamps: output is deterministic and
  reproducible.
- Verification is three-way: per-file hashes, exact path-set equality
  (missing and unlisted files both fail), and the overall `SHA256SUMS`
  digest reserved for on-chain anchoring.
- **Anchor discipline (M-2):** self-consistency is not authenticity —
  `chunks.json`, the files and `SHA256SUMS` all arrive over the same
  (plaintext HTTP or local-dir) channel, so a malicious source can rewrite
  them coherently. `verify`/`fetch` therefore check the `SHA256SUMS` digest
  against an anchor obtained outside that channel: `--anchor <64hex>` (or
  the `VIDI_MODELS_ANCHOR` env, e.g. a value read from the chain/explorer)
  or `--node <host:port>` (querying the node's `status` answer for a
  `models_anchor` field). A mismatch is `ANCHOR MISMATCH` and exit 1. With
  no anchor obtainable the run still passes the local checks but prints
  `UNANCHORED — self-consistent only; <reason>; no chain anchor was
  checked` — it never claims a chain-verified receipt. The node face does
  not yet serve `models_anchor`, so node mode currently reports UNANCHORED
  with that reason; the explicit `--anchor` path is the working anchor
  carrier today.
- `VIDI_MODELS_CHUNK` overrides the dist chunk size (bytes; default 64 MiB;
  a malformed value falls back to the default)
  — the `--chunk` flag on `fetch` sets the same thing per run and must
  match the chunks.json table.

## Layout

| path | contents |
|---|---|
| `crates/vidi-models/` | the `vidi-models` CLI |

Companion repos: [`vidi-mine/`](../vidi-mine/) consumes the packs
(`TN_PACK_DIR`), [`vidi-node/`](../vidi-node/) holds the chain the anchor
will be recorded on.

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
