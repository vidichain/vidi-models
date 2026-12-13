# Security policy

## Reporting a vulnerability

Report suspected vulnerabilities to **dev@vidichain.com** (or open a GitHub
security advisory on this repository). Include the affected verb, a minimal
reproduction (a pack directory or a URL is enough), and the commit you tested
against. Please do not open a public issue for an unpatched vulnerability.

## Scope

- The verification gate: a `verify`/`fetch` that prints `verify OK` for a
  tampered, truncated or substituted pack is the defect this tool exists to
  prevent. The duplicate-line refusal, the missing/unlisted file comparison,
  the sums-to-manifest cross-check and the anchor comparison are load-bearing.
- The path-safety gate: one gate (`safe_rel`) filters every metadata path —
  traversal, absolute forms, separators, control bytes and Windows device
  names must die typed before anything is opened or written.
- The transfer path: the chunk table is validated in full before any byte
  moves; metadata bodies and response headers are size-capped; resume state
  is derived from the hashed bytes on disk, never from the network's word.
- The anchor discipline: the tool must never claim authenticity without an
  anchor obtained outside the download channel — an unanchored run prints
  `UNANCHORED` loudly or it is a defect.
- The eval gates: a hostile manifest or dataset dies with a typed refusal,
  never a panic, before the engine is built.

Out of scope: the node (`vidi-node`), the miner (`vidi-mine`), the engine
math in `vidi-kernels`, denial of service of public endpoints, and plain
`http://` transfer exposure (documented: `fetch` speaks no TLS by design;
carry the anchor out-of-band).

## What this tool will never do

The tool talks only to the fetch URL and the optional `--node` endpoint its
caller configures. It never phones home and never uploads; the only network
traffic is the byte-range GETs the caller directed. Key material never
touches this tool.
