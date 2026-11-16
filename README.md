# vidi-models — verifiable model-pack releases

Distribute model weights verifiably. VIDI's mining work is real inference,
so miners download large weight packs — and must be able to prove the pack
they downloaded is the pack that was released. Weights are **never committed
to git**; they ship as release artifacts, and the digest of each pack is
anchored on-chain.

## Commands

| command | what it does |
|---|---|
| `vidi-models pack <dir>` | hash every file under `<dir>` and write `SHA256SUMS` + `manifest.json` |
| `vidi-models verify <dir>` | recompute every hash and compare (exit 1 on missing/unlisted/mismatched files) |
| `vidi-models anchor <dir>` | print the `SHA256SUMS` digest — the value to record on-chain |

```sh
vidi-models pack ./pack-0.6b-int8
vidi-models anchor ./pack-0.6b-int8     # -> 9f2c…  record this on-chain
vidi-models verify ./pack-0.6b-int8     # -> verify OK: 12 files match
```

## Conventions

- `SHA256SUMS` uses the coreutils line format `<64-hex>  <path>` (two
  spaces), sorted by path with forward slashes — byte-stable across machines.
- `manifest.json` records `path` / `bytes` / `sha256` per file plus the
  `SHA256SUMS` digest itself. No timestamps: output is deterministic and
  reproducible.
- Verification is three-way: per-file hashes, exact path-set equality
  (missing and unlisted files both fail), and the overall `SHA256SUMS`
  digest that the on-chain anchor refers to.

## Layout

| path | contents |
|---|---|
| `crates/vidi-models/` | the `vidi-models` CLI |

Companion repos: [`vidi-mine/`](../vidi-mine/) consumes the packs
(`TN_PACK_DIR`), [`vidi-node/`](../vidi-node/) holds the chain the anchor
is recorded on.

Testnet tokens have no value.

## License

Apache-2.0 — see [`LICENSE`](LICENSE).