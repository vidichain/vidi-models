//! vidi-models — verifiable model-pack release artifacts.
//!
//! Model weights are never committed to git (project red line). They ship as
//! release artifacts; this tool makes them verifiable:
//!
//!   vidi-models pack \<dir\>     write SHA256SUMS + manifest.json into \<dir\>
//!   vidi-models verify \<dir\>   recompute every hash, compare, report, exit code
//!   vidi-models anchor \<dir\>   print the SHA256SUMS digest (anchor value; on-chain anchoring planned)
//!   vidi-models dist \<src\> \<out\>  runtime-closure distribution of a source pack
//!   vidi-models fetch \<spec\> \<out\> chunked resumable fetch, then full verify
//!
//! Conventions:
//! - SHA256SUMS lines are `<64-hex>  <relative path>` (two spaces, coreutils
//!   style), sorted by path with forward slashes — byte-stable across machines.
//! - manifest.json records path/bytes/sha256 per file plus the SHA256SUMS
//!   digest itself. No timestamps: the output is deterministic and reproducible.
//! - SHA256SUMS, manifest.json and chunks.json are metadata and excluded from
//!   hashing.
//!
//! The digest printed by `anchor` is the value reserved for on-chain
//! anchoring (planned); the published `SHA256SUMS` already lets anyone
//! prove a downloaded pack is the pack that was released.
//!
//! dist/fetch (2026-11-18): the mining runtime reads only the
//! pre-quantized tensors (expected/pack/*.w8.bin + *.s.bin), the gains and the
//! manifest — the raw float32 weights and the oracle outputs (expected/logits.bin)
//! are build/verification material and dominate the pack size (~39GB vs ~8GB
//! runtime closure). `dist` assembles exactly the runtime closure with rolling
//! hashes; `fetch` transfers it in chunked SHA256 pieces that can be killed at
//! any moment — resume is hash-driven off the partial .tmp itself (no sidecar
//! state), so every resume re-derives what is already there from first
//! principles.

// Copyright 2026 The VIDI Project Authors
// SPDX-License-Identifier: Apache-2.0
// Licensed under the Apache License, Version 2.0 — see the LICENSE file
// shipped alongside this crate. You may not use this file except in
// compliance with the License.
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};

const SUMS_FILE: &str = "SHA256SUMS";
const MANIFEST_FILE: &str = "manifest.json";
/// Release manifest for DIST outputs — the MODEL manifest.json must not be
/// clobbered (the miner reads it), so dist ships release metadata under this name.
const RELEASE_MANIFEST: &str = "release-manifest.json";
const CHUNKS_FILE: &str = "chunks.json";
const CHUNK: usize = 1024 * 1024;
/// Distribution chunk size (64MiB); drills override with `--chunk`.
const DIST_CHUNK: u64 = 64 * 1024 * 1024;
/// Per-tensor allocation cap for the eval loader (4 GiB — above
/// the largest real float32 tensor of the 14B pack, far below a hostile
/// manifest's arbitrary count).
const MAX_TENSOR_BYTES: u64 = 1 << 32;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("pack") => {
            let dir = dir_of(&args, 1);
            if args.len() > 2 {
                usage_exit();
            }
            cmd_pack(dir)
        }
        // verify/fetch keep dir_of's "missing <dir>" face; strict_args below
        // refuses every surplus or unknown token after the positionals.
        Some("verify") => cmd_verify(&args),
        Some("anchor") => {
            let dir = dir_of(&args, 1);
            if args.len() > 2 {
                usage_exit();
            }
            cmd_anchor(dir)
        }
        Some("eval") => cmd_eval(&args[1..]),
        Some("dist") => {
            let src = dir_of(&args, 1);
            let out = dir_of(&args, 2);
            if args.len() > 3 {
                usage_exit();
            }
            cmd_dist(src, out)
        }
        Some("fetch") => cmd_fetch(&args, dir_of(&args, 2)),
        _ => {
            eprintln!(
                "usage: vidi-models <pack|verify|anchor> <dir>\n\
                 pack   write SHA256SUMS + manifest.json into <dir>\n\
                 verify <dir> [--anchor <64hex>] [--node <host:port>]\n\
                        recompute and compare all hashes; the SHA256SUMS digest is\n\
                        checked against an anchor obtained outside the fetch channel\n\
                        (--anchor or VIDI_MODELS_ANCHOR, or the node's answer); without\n\
                        one the output says UNANCHORED (self-consistent only)\n\
                 anchor print the SHA256SUMS digest — the anchor value (on-chain anchoring planned)\n\
                 eval <pack> <dataset> [--config <c>] [--out <f>]\n\
                 dist <src> <out>\n\
                 fetch <dir:<path>|http://host[:port]/base/> <out> [--chunk <bytes>]\n\
                       [--anchor <64hex>] [--node <host:port>]"
            );
            std::process::exit(2);
        }
    }
}

fn dir_of(args: &[String], i: usize) -> PathBuf {
    match args.get(i) {
        Some(d) => PathBuf::from(d),
        None => {
            eprintln!("missing <dir> argument");
            std::process::exit(2);
        }
    }
}

/// A path taken from release metadata (chunks.json / SHA256SUMS) is only
/// trusted after it proves it is a plain relative path: no empty/control
/// bytes, no backslash or request-target characters, no absolute or rooted
/// form, and no `.`/`..`/prefix components. Every join with such a `rel`
/// goes through this gate FIRST. Fetch used to join an
/// unvalidated `path` into the output directory — `../../x` and absolute
/// paths wrote outside it before verification ran.
fn safe_rel(rel: &str) -> Result<(), String> {
    if rel.is_empty() {
        return Err("path is empty".into());
    }
    if rel.bytes().any(|b| {
        b < 0x20 || b == 0x7f || b == b'\\' || b == b'?' || b == b'#' || b == b' '
    }) {
        return Err(format!(
            "path {rel:?} contains a control, separator, or request-target character"
        ));
    }
    if Path::new(rel).is_absolute() {
        return Err(format!("path {rel:?} is absolute"));
    }
    // Raw segment check: Path::components() silently normalizes `.` away
    // (`a/./b` would pass), so the metadata face is judged as written.
    for seg in rel.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(format!(
                "path {rel:?} contains an empty or dot component"
            ));
        }
    }
    use std::path::Component;
    for c in Path::new(rel).components() {
        if !matches!(c, Component::Normal(_)) {
            return Err(format!(
                "path {rel:?} contains a non-normal component (.. / . / root / prefix)"
            ));
        }
    }
    // Windows reserved device names target hardware, not files: a chunk
    // write aimed at "nul" vanishes, "con" echoes to a console. Gate the
    // plain and dotted forms on Windows hosts (on Unix these are
    // ordinary names).
    if cfg!(windows) {
        for seg in rel.split('/') {
            let base = seg.split('.').next().unwrap_or("").to_ascii_lowercase();
            if matches!(
                base.as_str(),
                "con" | "prn" | "aux" | "nul"
                    | "com1" | "com2" | "com3" | "com4" | "com5" | "com6" | "com7"
                    | "com8" | "com9"
                    | "lpt1" | "lpt2" | "lpt3" | "lpt4" | "lpt5" | "lpt6" | "lpt7"
                    | "lpt8" | "lpt9"
            ) {
                return Err(format!(
                    "path {rel:?} uses a Windows reserved device name ({base})"
                ));
            }
        }
    }
    Ok(())
}

/// Recursively collect regular files under `dir`, relative forward-slash
/// paths, sorted; `exclude` (exact rel names) omitted. Symlinks are
/// refused typed: a symlinked DIRECTORY loops the walk forever (a junction
/// back to the root hung pack/verify with no exit) and would record
/// content from outside the tree under this pack's name; a symlinked FILE
/// would hash bytes this pack does not carry. Every collected path is
/// run through `safe_rel` — the consumer gates (verify/fetch) refuse
/// anything wider, so a producer that once accepted e.g. filenames with
/// spaces wrote sums its own verify could never re-check.
fn collect(dir: &Path, exclude: &[&str]) -> std::io::Result<Vec<String>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d)? {
            let e = e?;
            let ft = e.file_type()?;
            let p = e.path();
            if ft.is_symlink() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!(
                        "symlink in pack dir ({}) — packs must be plain trees; \
                         replace the link with real files",
                        p.display()
                    ),
                ));
            }
            if ft.is_dir() {
                stack.push(p);
                continue;
            }
            let rel_os = p.strip_prefix(dir).unwrap();
            // A non-UTF-8 name has no byte-stable SHA256SUMS spelling: the
            // old lossy conversion wrote a sums line for a name that does
            // not exist, so the hash read died as "No such file" (misleading).
            // Refuse it typed at pack time instead.
            let Some(rel_str) = rel_os.to_str() else {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("filename is not valid UTF-8: {}", p.display()),
                ));
            };
            let rel = if cfg!(windows) {
                rel_str.replace('\\', "/")
            } else {
                rel_str.to_string()
            };
            if exclude.contains(&rel.as_str()) {
                continue;
            }
            if let Err(e) = safe_rel(&rel) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("filename not shippable: {e}"),
                ));
            }
            out.push(rel);
        }
    }
    out.sort();
    Ok(out)
}

fn sha256_file(dir: &Path, rel: &str) -> std::io::Result<String> {
    let f = File::open(dir.join(rel))?;
    let mut r = BufReader::with_capacity(CHUNK, f);
    let mut h = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn sha256_bytes(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}

fn usage_exit() -> ! {
    eprintln!(
        "usage: vidi-models <pack|verify|anchor|eval|dist|fetch> … (see README for the full table)"
    );
    std::process::exit(2);
}

/// Refuse any token shape the command does not understand: an unknown
/// `--flag` (a typo such as `--anchro` used to degrade verify to UNANCHORED
/// and still exit 0) or a surplus positional. Each allowed flag consumes the
/// next token as its value.
fn strict_args(args: &[String], allowed_flags: &[&str]) {
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a.starts_with("--") {
            if !allowed_flags.contains(&a.as_str()) {
                eprintln!("error: unknown flag {a}");
                std::process::exit(2);
            }
            // a trailing flag's missing value is the command's own parser's
            // face (it names the flag); this gate only rejects unknowns
            i += 2;
        } else {
            eprintln!("error: unexpected argument {a:?}");
            std::process::exit(2);
        }
    }
}

fn cmd_pack(dir: PathBuf) {
    // Model-face guard: an existing manifest.json carrying model keys
    // (weights/config/freqs_q/tied) is the MINER'S manifest — the pack face
    // used to overwrite it with the files face, silently destroying
    // weights.index/config/freqs_q (the next eval dies "manifest
    // weights.index"; the miner refuses to boot). Model packs are not in
    // git — those bytes were unrecoverable. In the model-face case pack
    // lists manifest.json IN the sums (the face the real shipped packs
    // carry) and leaves the file byte-identical.
    //
    // An existing manifest that is NEITHER face is refused: a truncated
    // model manifest no longer parses as a model face, and the old silent
    // "not model -> overwrite" path destroyed exactly that file.
    let man_path = dir.join(MANIFEST_FILE);
    let face = if man_path.exists() {
        manifest_face(&man_path)
    } else {
        ManifestFace::Files
    };
    if matches!(face, ManifestFace::Unknown) {
        die(&format!(
            "{} exists but is neither a model manifest nor this tool's files face — \
             refusing to overwrite it; move it aside and re-run pack",
            man_path.display()
        ));
    }
    let model = matches!(face, ManifestFace::Model);
    let exclude: &[&str] = if model {
        &[SUMS_FILE, CHUNKS_FILE, RELEASE_MANIFEST]
    } else {
        &[SUMS_FILE, CHUNKS_FILE, RELEASE_MANIFEST, MANIFEST_FILE]
    };
    let (digest, entries) = write_sums(dir.clone(), exclude);
    if model {
        println!(
            "model-face manifest.json left untouched; SHA256SUMS lists it — \
             SHA256SUMS digest (on-chain anchor): {digest}"
        );
    } else {
        write_files_manifest(dir.clone(), MANIFEST_FILE, digest.clone(), entries.clone());
        println!(
            "packed {} files; SHA256SUMS digest (on-chain anchor): {digest}",
            entries.len()
        );
    }
}

/// The three shapes an existing manifest.json can have. Only `Files` is
/// this tool's to rewrite; `Model` is payload it must list and leave alone;
/// `Unknown` (unparseable, or a JSON object that is neither face) must be
/// refused rather than clobbered.
enum ManifestFace {
    Model,
    Files,
    Unknown,
}

/// True when `path` parses as JSON and carries at least one MODEL-face key
/// (weights/config/freqs_q/tied). Unparseable or absent → Unknown (the file
/// is not protecting model semantics, but it is also not provably ours).
fn manifest_face(path: &Path) -> ManifestFace {
    let Ok(text) = fs::read_to_string(path) else {
        return ManifestFace::Unknown;
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return ManifestFace::Unknown;
    };
    if ["weights", "config", "freqs_q", "tied"]
        .iter()
        .any(|k| v.get(k).is_some())
    {
        ManifestFace::Model
    } else if v.get("files").map(|f| f.is_array()).unwrap_or(false)
        && v.get("sha256sums_sha256").is_some()
    {
        ManifestFace::Files
    } else {
        ManifestFace::Unknown
    }
}

/// Compute and write SHA256SUMS over `collect(dir, exclude)`, sorted by
/// path — byte-stable across machines. Returns the sums digest (the
/// on-chain anchor value) and the per-file (path, bytes, hash) entries so
/// the files-face manifest never re-hashes the pack.
fn write_sums(dir: PathBuf, exclude: &[&str]) -> (String, Vec<(String, u64, String)>) {
    let files = collect(&dir, exclude).unwrap_or_else(|e| die(&format!("{e}")));
    if files.is_empty() {
        die("no files to pack (metadata files are excluded)");
    }
    let mut sums = String::new();
    let mut entries = Vec::new();
    for rel in &files {
        let bytes = dir
            .join(rel)
            .metadata()
            .unwrap_or_else(|e| die(&format!("{rel}: {e}")))
            .len();
        let hash = sha256_file(&dir, rel).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
        sums.push_str(&format!("{hash}  {rel}\n"));
        entries.push((rel.clone(), bytes, hash));
    }
    let mut f = File::create(dir.join(SUMS_FILE)).unwrap_or_else(|e| die(&format!("write: {e}")));
    f.write_all(sums.as_bytes())
        .unwrap_or_else(|e| die(&format!("write: {e}")));
    (sha256_bytes(sums.as_bytes()), entries)
}

/// Write the files-face release manifest (`{files:[{path,bytes,sha256}],
/// sha256sums_sha256}`) under `name` into `dir`, from the entries the sums
/// pass already computed.
fn write_files_manifest(
    dir: PathBuf,
    name: &str,
    sums_digest: String,
    entries: Vec<(String, u64, String)>,
) {
    let files: Vec<serde_json::Value> = entries
        .into_iter()
        .map(|(rel, bytes, hash)| serde_json::json!({"path": rel, "bytes": bytes, "sha256": hash}))
        .collect();
    let manifest = serde_json::json!({
        "files": files,
        "sha256sums_sha256": sums_digest,
    });
    let mut f = File::create(dir.join(name)).unwrap_or_else(|e| die(&format!("write: {e}")));
    f.write_all(serde_json::to_string_pretty(&manifest).unwrap().as_bytes())
        .unwrap_or_else(|e| die(&format!("write: {e}")));
}

/// The expected-anchor face for fetch/verify. The local checks
/// prove only SELF-CONSISTENCY — chunks.json, the files and SHA256SUMS all
/// arrive from the same channel, so a malicious or hijacked source can
/// rewrite all three coherently and pass. Checking the SHA256SUMS digest
/// against an anchor obtained OUTSIDE that channel (an explicit `--anchor`,
/// `VIDI_MODELS_ANCHOR`, or the node's answer) turns self-consistency into
/// authenticity. With no anchor obtainable the run still succeeds but MUST
/// disclose the degraded state — it never claims a chain-verified receipt.
enum AnchorState {
    /// an expected digest was obtained from outside the fetch channel
    Expected { digest: String, source: String },
    /// no digest could be obtained; the run may proceed but says so
    Unanchored { reason: String },
}

struct AnchorArgs {
    explicit: Option<String>,
    node: Option<String>,
}

fn parse_anchor_args(args: &[String]) -> AnchorArgs {
    let mut a = AnchorArgs {
        explicit: None,
        node: None,
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--anchor" => {
                let v = args
                    .get(i + 1)
                    .unwrap_or_else(|| die("--anchor needs a 64-hex SHA256SUMS digest"));
                a.explicit = Some(parse_anchor_hex(v));
                i += 2;
            }
            "--node" => {
                let v = args.get(i + 1).unwrap_or_else(|| die("--node needs host:port"));
                a.node = Some(v.clone());
                i += 2;
            }
            _ => i += 1,
        }
    }
    if a.explicit.is_none() {
        if let Ok(v) = std::env::var("VIDI_MODELS_ANCHOR") {
            if !v.is_empty() {
                a.explicit = Some(parse_anchor_hex(&v));
            }
        }
    }
    a
}

fn parse_anchor_hex(s: &str) -> String {
    if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        die(&format!(
            "--anchor: expected the 64-hex SHA256SUMS digest, got {} char(s)",
            s.len()
        ));
    }
    s.to_ascii_lowercase()
}

/// One newline-JSON RPC call to the node (read-only, bounded line).
fn node_rpc(addr: &str, req: &serde_json::Value) -> Result<serde_json::Value, String> {
    use std::io::{BufRead, BufReader};
    use std::net::TcpStream;
    let s = TcpStream::connect(addr).map_err(|e| format!("connect {addr}: {e}"))?;
    s.set_read_timeout(Some(std::time::Duration::from_secs(8)))
        .ok();
    s.set_write_timeout(Some(std::time::Duration::from_secs(8)))
        .ok();
    let mut w = s.try_clone().map_err(|e| format!("clone: {e}"))?;
    w.write_all(req.to_string().as_bytes())
        .map_err(|e| format!("send: {e}"))?;
    w.write_all(b"\n").map_err(|e| format!("send: {e}"))?;
    let r = BufReader::new(s);
    let mut line = String::new();
    r.take(2 * 1024 * 1024)
        .read_line(&mut line)
        .map_err(|e| format!("read: {e}"))?;
    if line.is_empty() {
        return Err("empty answer".into());
    }
    serde_json::from_str(line.trim()).map_err(|e| format!("json: {e}"))
}

fn resolve_anchor(a: &AnchorArgs) -> AnchorState {
    if let Some(d) = &a.explicit {
        return AnchorState::Expected {
            digest: d.clone(),
            source: "explicit --anchor/VIDI_MODELS_ANCHOR".into(),
        };
    }
    match &a.node {
        Some(node) => match node_rpc(node, &serde_json::json!({"status": null})) {
            Err(e) => AnchorState::Unanchored {
                reason: format!("node {node} unreachable ({e})"),
            },
            Ok(ans) => {
                match ans
                    .pointer("/status/models_anchor")
                    .and_then(|v| v.as_str())
                {
                    Some(s) if s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()) => {
                        AnchorState::Expected {
                            digest: s.to_ascii_lowercase(),
                            source: format!("node {node}"),
                        }
                    }
                    Some(s) => AnchorState::Unanchored {
                        reason: format!("node {node} served a malformed models_anchor ({s:?})"),
                    },
                    None => AnchorState::Unanchored {
                        reason: format!(
                            "node {node} serves no models manifest anchor (status.models_anchor \
                             absent; on-chain anchoring is still planned on the node face)"
                        ),
                    },
                }
            }
        },
        None => AnchorState::Unanchored {
            reason: "no --anchor or --node supplied".into(),
        },
    }
}

fn cmd_verify(args: &[String]) {
    let dir = dir_of(args, 1);
    strict_args(&args[2..], &["--anchor", "--node"]);
    let anchor = resolve_anchor(&parse_anchor_args(&args[2..]));
    verify_dir(dir, &anchor);
}

fn verify_dir(dir: PathBuf, anchor: &AnchorState) {
    let sums_path = dir.join(SUMS_FILE);
    if !sums_path.exists() {
        die("SHA256SUMS not found — run `pack` first");
    }
    let sums = fs::read_to_string(&sums_path).unwrap_or_else(|e| die(&format!("read: {e}")));
    // Both coreutils faces parse: text mode `hash␣␣path` (what this tool
    // writes) and binary mode `hash␣*path` (what the shipped packs carry —
    // the old parser died "bad SHA256SUMS line" on the REAL artifacts). A
    // leading `*` marker on the path is stripped; the modes hash
    // identically, so verification is mode-blind.
    let listed: Vec<(String, String)> = sums
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let l = l.trim_end();
            let (h, p) = l
                .split_once("  ")
                .or_else(|| l.split_once(" *"))
                .unwrap_or_else(|| die(&format!("bad SHA256SUMS line: {l}")));
            // Windows-built coreutils prefixes the hash with `\` in binary
            // mode (`\hash *path`) — strip it; the digest bytes are the same
            let h = h.strip_prefix('\\').unwrap_or(h).trim();
            let p = p.strip_prefix('*').unwrap_or(p).trim();
            // A listed path may not point outside the pack; the
            // old shape compared strings first and hashed through
            // `dir.join(p)` — validate before any read.
            if let Err(e) = safe_rel(p) {
                die(&format!("SHA256SUMS path refused: {e}"));
            }
            (p.to_string(), h.to_string())
        })
        .collect();
    // set equality between listed paths and on-disk files — and duplicate
    // SHA256SUMS lines are refused outright: a repeated path means the sums
    // file was hand-edited or a pack step ran twice, and the anchor digest
    // covers the raw bytes, so silence here would bless a file whose bytes
    // nobody pinned.
    let listed_set: std::collections::BTreeSet<&str> =
        listed.iter().map(|(p, _)| p.as_str()).collect();
    let disk_all =
        collect(&dir, &[SUMS_FILE, CHUNKS_FILE, RELEASE_MANIFEST])
            .unwrap_or_else(|e| die(&format!("cannot read dir: {e}")));
    // manifest.json rides the disk set only when the sums LIST it: on the
    // pack face it is this tool's own output (excluded), on the dist and
    // real-pack faces it is payload the miner reads (covered by the sums —
    // the old unconditionally-excluded face left the miner's load config
    // verifiable by no check at all).
    let listed_has_manifest = listed_set.contains(MANIFEST_FILE);
    let disk_set: std::collections::BTreeSet<&str> = disk_all
        .iter()
        .map(String::as_str)
        .filter(|r| *r != MANIFEST_FILE || listed_has_manifest)
        .collect();
    let mut bad = 0usize;
    if listed.len() != listed_set.len() {
        let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
        for (p, _) in &listed {
            *counts.entry(p.as_str()).or_insert(0) += 1;
        }
        for (p, n) in counts.into_iter().filter(|(_, n)| *n > 1) {
            eprintln!("DUPLICATE SUMS LINE: {p} (listed {n} times)");
            bad += 1;
        }
    }
    for p in listed_set.difference(&disk_set) {
        eprintln!("MISSING on disk: {p}");
        bad += 1;
    }
    for p in disk_set.difference(&listed_set) {
        eprintln!("UNLISTED file: {p}");
        bad += 1;
    }
    let mut ok = 0usize;
    for (p, h) in &listed {
        if !disk_set.contains(p.as_str()) {
            continue;
        }
        let actual = sha256_file(&dir, p).unwrap_or_else(|e| die(&format!("{p}: {e}")));
        if &actual == h {
            ok += 1;
        } else {
            eprintln!("HASH MISMATCH: {p} (listed {h}, actual {actual})");
            bad += 1;
        }
    }
    let sums_ok = sha256_bytes(sums.as_bytes());
    // cross-check the sums digest against the release pin. On the dist
    // face (release-manifest.json present) that file is the authoritative
    // release metadata — it used to be write-only, checked by nothing,
    // while the model manifest's pin belongs to the SOURCE pack (a dist
    // dir can never match it; the whole dist→fetch→verify chain died
    // there). On the pack face (no release manifest) the files-face
    // manifest.json pin is checked, as before. A manifest-less dir has
    // nothing to cross against; the digest still prints.
    let release_path = dir.join(RELEASE_MANIFEST);
    let manifest_path = dir.join(MANIFEST_FILE);
    let mut cross_checked = false;
    if release_path.is_file() {
        let release: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&release_path)
                .unwrap_or_else(|e| die(&format!("read release manifest: {e}"))),
        )
        .unwrap_or_else(|e| die(&format!("parse release manifest: {e}")));
        match release.get("sha256sums_sha256").and_then(|v| v.as_str()) {
            Some(pinned) if pinned == sums_ok => cross_checked = true,
            Some(pinned) => {
                eprintln!(
                    "SUMS-DIGEST MISMATCH vs release-manifest: sums {sums_ok}, release pins {pinned}"
                );
                bad += 1;
            }
            None => eprintln!(
                "release-manifest has no sha256sums_sha256 field — cross-check skipped"
            ),
        }
    } else if manifest_path.is_file() {
        let manifest: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&manifest_path)
                .unwrap_or_else(|e| die(&format!("read manifest: {e}"))),
        )
        .unwrap_or_else(|e| die(&format!("parse manifest: {e}")));
        match manifest.get("sha256sums_sha256").and_then(|v| v.as_str()) {
            Some(pinned) if pinned == sums_ok => cross_checked = true,
            Some(pinned) => {
                eprintln!("SUMS-DIGEST MISMATCH vs manifest: sums {sums_ok}, manifest pins {pinned}");
                bad += 1;
            }
            None => eprintln!("manifest has no sha256sums_sha256 field — cross-check skipped"),
        }
    }
    if bad != 0 {
        die(&format!("verify FAILED: {bad} problem(s), {ok} file(s) ok"));
    }
    // Self-consistency is proven above; authenticity needs an
    // anchor from OUTSIDE the fetch channel. No anchor → the success line
    // says UNANCHORED explicitly (never a bare "verified").
    let disposition = match anchor {
        AnchorState::Expected { digest, source } => {
            if &sums_ok != digest {
                die(&format!(
                    "ANCHOR MISMATCH: local SHA256SUMS digest {sums_ok} != expected {digest} \
                     ({source}) — the artifact is self-consistent but NOT the anchored release"
                ));
            }
            format!("anchored via {source}: {digest}")
        }
        AnchorState::Unanchored { reason } => format!(
            "UNANCHORED — self-consistent only; {reason}; no chain anchor was checked"
        ),
    };
    let cross = if cross_checked {
        " matches the pinned release metadata"
    } else {
        ""
    };
    println!("verify OK ({disposition}): {ok} files match; SHA256SUMS digest {sums_ok}{cross}");
}

fn cmd_anchor(dir: PathBuf) {
    let sums_path = dir.join(SUMS_FILE);
    if !sums_path.exists() {
        die("SHA256SUMS not found — run `pack` first");
    }
    let sums = fs::read_to_string(&sums_path).unwrap_or_else(|e| die(&format!("read: {e}")));
    println!("{}", sha256_bytes(sums.as_bytes()));
}

// ---------------------------------------------------------------------------
// Runtime-closure dist + chunked resumable fetch
// ---------------------------------------------------------------------------

/// Runtime closure of a mining pack: exactly the files the miner reads
/// (manifest + pre-quantized tensors + gains + ids). Fail-closed on empty
/// required sets. The raw float32 weights and the oracle logits are
/// build/verification material — deliberately excluded.
fn runtime_closure(src: &Path) -> Vec<String> {
    if !src.join(MANIFEST_FILE).is_file() {
        die("source pack is missing manifest.json");
    }
    let mut out = vec![MANIFEST_FILE.to_string()];
    if src.join("ids.i64.bin").is_file() {
        out.push("ids.i64.bin".to_string());
    }
    let add_glob = |prefix: &str, suffix: &str, out: &mut Vec<String>| {
        let mut found = Vec::new();
        if let Ok(rd) = fs::read_dir(src.join(prefix)) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.ends_with(suffix) {
                    let rel = format!("{prefix}/{name}");
                    if let Err(err) = safe_rel(&rel) {
                        die(&format!("runtime closure: {err}"));
                    }
                    found.push(rel);
                }
            }
        }
        if found.is_empty() {
            die(&format!(
                "runtime closure: no {prefix}/*{suffix} in the source pack"
            ));
        }
        out.append(&mut found);
    };
    add_glob("expected/pack", ".w8.bin", &mut out);
    add_glob("expected/pack", ".s.bin", &mut out);
    add_glob("expected/gains", ".bin", &mut out);
    out.sort();
    out.dedup();
    out
}

/// Streaming copy with a rolling source-side sha256.
fn copy_hashed(src_path: &Path, dst_path: &Path) -> std::io::Result<String> {
    let mut r = BufReader::with_capacity(CHUNK, File::open(src_path)?);
    let mut w = File::create(dst_path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        w.write_all(&buf[..n])?;
    }
    Ok(hex(&h.finalize()))
}

/// sha256 over `[off, off+len)` of a file.
fn sha256_range(path: &Path, off: u64, len: u64) -> std::io::Result<String> {
    let mut f = File::open(path)?;
    use std::io::{Seek, SeekFrom};
    f.seek(SeekFrom::Start(off))?;
    let mut r = f.take(len);
    let mut h = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

/// Assemble the runtime-closure distribution: rolling-hash copy of every
/// closure file, a chunks.json transfer table (per-chunk sha256), then the
/// standard SHA256SUMS + manifest release metadata on top.
fn cmd_dist(src: PathBuf, out: PathBuf) {
    let files = runtime_closure(&src);
    fs::create_dir_all(&out).unwrap_or_else(|e| die(&format!("out dir: {e}")));
    // Alias/nesting guard: `dist src src` used to open each source file
    // for reading and then truncate it for writing — every closure file
    // (manifest.json, all tensors) zeroed, then packed as empty, exit 0.
    // A source worth GBs is not re-obtainable; the guard refuses alias and
    // both nesting directions before any copy.
    let src_c = fs::canonicalize(&src).unwrap_or_else(|e| die(&format!("src dir: {e}")));
    let out_c = fs::canonicalize(&out).unwrap_or_else(|e| die(&format!("out dir: {e}")));
    if out_c == src_c || out_c.starts_with(&src_c) || src_c.starts_with(&out_c) {
        die(&format!(
            "src and out must be disjoint trees (src {}, out {})",
            src_c.display(),
            out_c.display()
        ));
    }
    let chunk_size: u64 = match std::env::var("VIDI_MODELS_CHUNK") {
        Ok(v) => v
            .parse()
            .ok()
            .filter(|c| *c >= 1)
            .unwrap_or_else(|| die(&format!("VIDI_MODELS_CHUNK must be a positive integer, got {v:?}"))),
        Err(_) => DIST_CHUNK,
    };
    // fetch refuses a chunk larger than MAX_CHUNK_BYTES; producing one here
    // would ship a distribution nobody can consume.
    if chunk_size > MAX_CHUNK_BYTES {
        die(&format!(
            "VIDI_MODELS_CHUNK {chunk_size} exceeds the {MAX_CHUNK_BYTES}-byte chunk cap — fetch would refuse the table"
        ));
    }
    let mut entries = Vec::new();
    for rel in &files {
        let dst_rel = out.join(rel);
        if let Some(parent) = dst_rel.parent() {
            fs::create_dir_all(parent).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
        }
        let hash =
            copy_hashed(&src.join(rel), &dst_rel).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
        let bytes = fs::metadata(&dst_rel)
            .unwrap_or_else(|e| die(&format!("{rel}: {e}")))
            .len();
        println!(
            "dist: {rel} ({} bytes, sha16 {})",
            bytes,
            &hash[..16.min(hash.len())]
        );
        let mut chunks = Vec::new();
        let mut off = 0u64;
        while off < bytes {
            let len = chunk_size.min(bytes - off);
            let csha =
                sha256_range(&dst_rel, off, len).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
            chunks.push(serde_json::json!({"off": off, "len": len, "sha256": csha}));
            off += len;
        }
        entries.push(serde_json::json!({
            "path": rel, "bytes": bytes, "sha256": hash, "chunks": chunks
        }));
    }
    let chunks_manifest = serde_json::json!({"chunk_size": chunk_size, "files": entries});
    fs::write(
        out.join(CHUNKS_FILE),
        serde_json::to_string_pretty(&chunks_manifest).unwrap(),
    )
    .unwrap_or_else(|e| die(&format!("write chunks: {e}")));
    // The dist sums cover manifest.json: on this face it is PAYLOAD the
    // miner loads, not this tool's metadata — listing it is what puts the
    // miner's load config inside the anchor's transitive coverage (the old
    // exclusion left it pinned only by chunks.json, i.e. by the very
    // channel a hijacker controls).
    let (digest, sum_entries) = write_sums(out.clone(), &[SUMS_FILE, CHUNKS_FILE, RELEASE_MANIFEST]);
    write_files_manifest(out.clone(), RELEASE_MANIFEST, digest.clone(), sum_entries);
    println!(
        "dist complete: {} runtime files; SHA256SUMS digest {digest}; kill-safe fetch via `vidi-models fetch dir:<dist> <out>`",
        files.len()
    );
}

/// Upper bound for a metadata body fetched WITHOUT an explicit length
/// (chunks.json / SHA256SUMS / release-manifest.json): the old read was
/// unbounded, so a broken or hostile endpoint streaming without end grew
/// the buffer until OOM. Real metadata is orders of magnitude below this.
const METADATA_CAP: usize = 64 * 1024 * 1024;
/// Upper bound for a single chunk the table may demand (the dist face
/// chunks at 64 MiB; anything near this is a hostile table, not a chunk).
const MAX_CHUNK_BYTES: u64 = 1 << 30;

/// Raw HTTP/1.1 GET with an optional byte-range, std-only. Returns the body.
/// Accepts 200 (full) or 206 (partial) answers. `base` is
/// `http://host[:port][/base/path]` — the documented base-path form used to
/// be parsed apart (the path component glued itself to the port or the
/// host, so every base-with-path spec died before sending a packet); the
/// authority is split from the base path here and every request target is
/// prefixed with it. IPv6 literals (`http://[::1]:8080/`) are supported.
fn http_get_range(base: &str, path: &str, off: u64, len: Option<u64>) -> Result<Vec<u8>, String> {
    use std::net::TcpStream;
    use std::io::BufRead;
    let rest = base
        .strip_prefix("http://")
        .ok_or_else(|| format!("bad base {base:?}"))?;
    let (authority, base_path_raw) = rest.split_once('/').unwrap_or((rest, ""));
    let base_path = if base_path_raw.is_empty() {
        String::new()
    } else {
        format!("/{}", base_path_raw.trim_end_matches('/'))
    };
    let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
        let (h, after) = v6
            .split_once(']')
            .ok_or_else(|| format!("bad IPv6 literal in base {base:?}"))?;
        let p = match after.strip_prefix(':') {
            Some(p) => p.parse::<u16>().map_err(|e| format!("port: {e}"))?,
            None => 80u16,
        };
        (h.to_string(), p)
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (
                h.to_string(),
                p.parse::<u16>().map_err(|e| format!("port: {e}"))?,
            ),
            None => (authority.to_string(), 80u16),
        }
    };
    let mut s = TcpStream::connect((host.as_str(), port)).map_err(|e| format!("connect: {e}"))?;
    s.set_read_timeout(Some(std::time::Duration::from_secs(30)))
        .ok();
    s.set_write_timeout(Some(std::time::Duration::from_secs(30)))
        .ok();
    let range = match len {
        Some(l) => {
            let end = off
                .checked_add(l)
                .filter(|e| *e >= 1)
                .ok_or_else(|| format!("range {off}+{l} overflows"))?;
            format!("bytes={off}-{}", end - 1)
        }
        None => format!("bytes={off}-"),
    };
    let req = format!(
        "GET {base_path}{path} HTTP/1.1\r\nHost: {host}:{port}\r\nRange: {range}\r\nConnection: close\r\nAccept: */*\r\n\r\n"
    );
    s.write_all(req.as_bytes())
        .map_err(|e| format!("send: {e}"))?;
    // Two-phase read: headers first (bounded — a hostile endpoint streaming
    // a never-ending header dies typed), then the body under the length
    // bound. Reading the whole response under take(len) would cap the
    // headers too — a small chunk request could swallow its own header
    // terminator.
    let mut reader = std::io::BufReader::new(&mut s);
    const HEADER_CAP: usize = 64 * 1024;
    let mut head_buf = Vec::new();
    loop {
        let mut line = Vec::new();
        reader
            .read_until(b'\n', &mut line)
            .map_err(|e| format!("read: {e}"))?;
        if line.is_empty() {
            return Err("connection closed before header terminator".to_string());
        }
        head_buf.extend_from_slice(&line);
        if head_buf.ends_with(b"\r\n\r\n") {
            break;
        }
        if head_buf.len() > HEADER_CAP {
            return Err(format!("response headers exceed the {HEADER_CAP}-byte cap"));
        }
    }
    let mut body = Vec::new();
    let bound: u64 = match len {
        Some(l) => l,
        None => (METADATA_CAP + 1) as u64,
    };
    reader
        .take(bound)
        .read_to_end(&mut body)
        .map_err(|e| format!("read: {e}"))?;
    if len.is_none() && body.len() > METADATA_CAP {
        return Err(format!(
            "metadata body exceeds the {METADATA_CAP}-byte cap — the source is broken or hostile"
        ));
    }
    let head = String::from_utf8_lossy(&head_buf).into_owned();
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .ok_or_else(|| format!("bad status line: {head:?}"))?;
    if status != 200 && status != 206 {
        return Err(format!("HTTP {status} for {path}"));
    }
    if let Some(l) = len {
        if body.len() as u64 != l {
            return Err(format!("range {off}+{l}: got {} bytes", body.len()));
        }
    }
    Ok(body)
}

/// Chunked resumable fetch. Resume is hash-driven off the partial .tmp files
/// themselves — no sidecar state, kill-safe at any moment: every existing
/// chunk is accepted only if its bytes hash to the chunks.json entry, so a
/// rerun re-derives from first principles whatever the previous run left
/// behind. Whole-file sha256 gates every rename; the full SHA256SUMS verify
/// closes the run (dies on any mismatch).
fn cmd_fetch(args: &[String], out: PathBuf) {
    let spec = args
        .get(1)
        .map(String::as_str)
        .unwrap_or_else(|| die("missing <spec> (dir:<path> or http://host[:port]/base/)"));
    strict_args(&args[3..], &["--chunk", "--anchor", "--node"]);
    let mut chunk_override: Option<u64> = None;
    let mut ai = 3;
    while ai < args.len() {
        if args[ai] == "--chunk" {
            chunk_override = Some(
                args.get(ai + 1)
                    .and_then(|v| v.parse().ok())
                    .unwrap_or_else(|| die("--chunk needs a byte count")),
            );
            ai += 2;
        } else {
            ai += 1;
        }
    }
    enum Src {
        Dir(PathBuf),
        Url(String),
    }
    let src = if let Some(d) = spec.strip_prefix("dir:") {
        Src::Dir(PathBuf::from(d))
    } else if spec.starts_with("http://") {
        Src::Url(spec.trim_end_matches('/').to_string())
    } else {
        die("spec must be dir:<path> or http://host[:port]/base/");
    };
    let die_after: Option<usize> = if cfg!(debug_assertions) {
        std::env::var("VIDI_FETCH_DIE_AFTER_CHUNKS")
            .ok()
            .and_then(|v| v.parse().ok())
    } else {
        // the kill-safe drill hook must not be inheritable by a production
        // run: a leftover export in an operator shell used to abort any
        // release fetch mid-flight with exit 9
        None
    };
    let fetch_range = |rel: &str, off: u64, len: u64| -> Vec<u8> {
        match &src {
            Src::Dir(d) => {
                use std::io::{Seek, SeekFrom};
                let mut f = File::open(d.join(rel)).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
                f.seek(SeekFrom::Start(off))
                    .unwrap_or_else(|e| die(&format!("{rel}: {e}")));
                // no with_capacity: the table is channel data and a hostile
                // len must not become an up-front allocation of that size
                let mut v = Vec::new();
                let mut r = f.take(len);
                r.read_to_end(&mut v)
                    .unwrap_or_else(|e| die(&format!("{rel}: {e}")));
                if v.len() as u64 != len {
                    die(&format!(
                        "{rel}: short read at {off}+{len} (got {} bytes)",
                        v.len()
                    ));
                }
                v
            }
            Src::Url(u) => http_get_range(u, &format!("/{rel}"), off, Some(len))
                .unwrap_or_else(|e| die(&format!("{rel}: {e}"))),
        }
    };

    fs::create_dir_all(&out).unwrap_or_else(|e| die(&format!("out dir: {e}")));
    // Every write below is boundary-checked against this
    // canonical root — metadata paths may not leave it lexically or via a
    // pre-planted symlink.
    let out_c = fs::canonicalize(&out).unwrap_or_else(|e| die(&format!("out dir: {e}")));
    // Same disjoint-tree rule as dist: fetching a dir source into itself (or
    // a nesting pair) renames every file over its own source. Refuse before
    // any write.
    if let Src::Dir(d) = &src {
        if let Ok(src_c) = fs::canonicalize(d) {
            if src_c == out_c || out_c.starts_with(&src_c) || src_c.starts_with(&out_c) {
                die(&format!(
                    "src and out must be disjoint trees (src {}, out {})",
                    src_c.display(),
                    out_c.display()
                ));
            }
        }
    }
    let chunks_raw = match &src {
        Src::Dir(d) => {
            fs::read(d.join(CHUNKS_FILE)).unwrap_or_else(|e| die(&format!("chunks.json: {e}")))
        }
        Src::Url(u) => http_get_range(u, &format!("/{CHUNKS_FILE}"), 0, None)
            .unwrap_or_else(|e| die(&format!("chunks.json: {e}"))),
    };
    let cm: serde_json::Value = serde_json::from_slice(&chunks_raw)
        .unwrap_or_else(|e| die(&format!("chunks.json parse: {e}")));
    let listed = cm["chunk_size"].as_u64().unwrap_or_else(|| {
        die("chunks.json has no usable chunk_size — the table is malformed (the old face read it as 0, so --chunk 0 passed)")
    });
    if let Some(ov) = chunk_override {
        if ov != listed {
            die(&format!(
                "--chunk {ov} does not match the chunks.json chunk_size {listed} — the chunk table is authoritative"
            ));
        }
    }
    let files = cm["files"]
        .as_array()
        .unwrap_or_else(|| die("chunks.json has no files array"));

    let mut fetched = 0usize;
    let mut skipped = 0usize;
    for f in files {
        let rel = f["path"]
            .as_str()
            .unwrap_or_else(|| die("chunk entry without path"));
        // Refuse traversal/absolute paths BEFORE any join,
        // directory creation, write or rename.
        if let Err(e) = safe_rel(rel) {
            die(&format!("chunks.json path refused: {e}"));
        }
        let bytes = f["bytes"]
            .as_u64()
            .unwrap_or_else(|| die(&format!("{rel}: no bytes")));
        let want_sha = f["sha256"]
            .as_str()
            .unwrap_or_else(|| die(&format!("{rel}: no sha256")));
        if !(want_sha.len() == 64 && want_sha.bytes().all(|b| b.is_ascii_hexdigit())) {
            die(&format!("{rel}: sha256 is not 64-hex — malformed chunk table"));
        }
        // Validate the whole chunk table BEFORE any transfer: off/len must
        // fit the declared file, hashes must be well-shaped 64-hex. The old
        // face trusted these fields into arithmetic (`off + l - 1` overflow)
        // and up-front allocations sized by a hostile len.
        let mut table: Vec<(u64, u64, String)> = Vec::new();
        for c in f["chunks"]
            .as_array()
            .unwrap_or_else(|| die(&format!("{rel}: no chunks")))
        {
            let off = c["off"]
                .as_u64()
                .unwrap_or_else(|| die(&format!("{rel}: chunk without off")));
            let len = c["len"]
                .as_u64()
                .unwrap_or_else(|| die(&format!("{rel}: chunk without len")));
            let csha = c["sha256"]
                .as_str()
                .unwrap_or_else(|| die(&format!("{rel}: chunk without sha256")));
            if len == 0 {
                die(&format!("{rel}: zero-length chunk at {off}"));
            }
            if len > MAX_CHUNK_BYTES {
                die(&format!(
                    "{rel}: chunk len {len} exceeds the {MAX_CHUNK_BYTES}-byte cap"
                ));
            }
            if off.checked_add(len).map_or(true, |e| e > bytes) {
                die(&format!(
                    "{rel}: chunk {off}+{len} exceeds the declared file ({bytes} bytes)"
                ));
            }
            if !(csha.len() == 64 && csha.bytes().all(|b| b.is_ascii_hexdigit())) {
                die(&format!("{rel}: chunk hash at {off} is not 64-hex"));
            }
            table.push((off, len, csha.to_ascii_lowercase()));
        }
        let tmp = out.join(format!("{rel}.tmp"));
        if let Some(parent) = tmp.parent() {
            fs::create_dir_all(parent).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
            let pc =
                fs::canonicalize(parent).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
            if !pc.starts_with(&out_c) {
                die(&format!("{rel}: path escapes the output directory"));
            }
        }
        // Resolve the .tmp name BEFORE opening it. A pre-planted
        // symlink at the .tmp name (even a DANGLING one — open would create
        // its target) must be refused before File::create / append / set_len
        // can touch anything: the old order created + truncated an external
        // file and only then canonicalized.
        match fs::symlink_metadata(&tmp) {
            Ok(md) if md.file_type().is_symlink() => die(&format!(
                "{rel}: partial file is a pre-existing symlink — refused before any create/truncate"
            )),
            Ok(_) => {
                let tmp_c =
                    fs::canonicalize(&tmp).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
                if !tmp_c.starts_with(&out_c) {
                    die(&format!("{rel}: partial file escapes the output directory"));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => die(&format!("{rel}: {e}")),
        }
        {
            let mut t = if tmp.exists() {
                File::options()
                    .append(true)
                    .open(&tmp)
                    .unwrap_or_else(|e| die(&format!("{rel}: {e}")))
            } else {
                File::create(&tmp).unwrap_or_else(|e| die(&format!("{rel}: {e}")))
            };
            use std::io::{Seek, SeekFrom};
            let cur = t
                .seek(SeekFrom::End(0))
                .unwrap_or_else(|e| die(&format!("{rel}: {e}")));
            // truncate oversized leftovers too — a renamed file must carry
            // exactly `bytes` (the whole-file hash gate reads [0, bytes))
            if cur != bytes {
                t.set_len(bytes)
                    .unwrap_or_else(|e| die(&format!("{rel}: {e}")));
            }
        }
        for (off, len, csha) in &table {
            // hash-driven resume: keep the chunk only when the bytes on disk
            // hash to the table entry (short reads and zero-fill both miss)
            let existing = sha256_range(&tmp, *off, *len).ok();
            if existing.as_deref() == Some(csha.as_str()) {
                skipped += 1;
                continue;
            }
            let data = fetch_range(rel, *off, *len);
            let got = hex(&Sha256::digest(&data));
            if &got != csha {
                die(&format!(
                    "{rel}: chunk {off}+{len} corrupt in transit (want {csha}, got {got})"
                ));
            }
            let mut t = File::options()
                .write(true)
                .open(&tmp)
                .unwrap_or_else(|e| die(&format!("{rel}: {e}")));
            use std::io::{Seek, SeekFrom};
            t.seek(SeekFrom::Start(*off))
                .unwrap_or_else(|e| die(&format!("{rel}: {e}")));
            t.write_all(&data)
                .unwrap_or_else(|e| die(&format!("{rel}: {e}")));
            fetched += 1;
            if let Some(n) = die_after {
                if fetched >= n {
                    eprintln!("FETCH-DIE hook: aborting after {n} chunks (drill)");
                    std::process::exit(9);
                }
            }
        }
        // pin the length before the whole-file gate: a table entry that
        // wrote past `bytes` (hostile, since the validation above bounds
        // every chunk — this is the belt to the validation's braces) must
        // not ship a longer file under a prefix-matching hash
        {
            let t = File::options()
                .write(true)
                .open(&tmp)
                .unwrap_or_else(|e| die(&format!("{rel}: {e}")));
            t.set_len(bytes).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
        }
        let whole = sha256_range(&tmp, 0, bytes).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
        if whole != want_sha.to_ascii_lowercase() {
            die(&format!(
                "{rel}: whole-file sha mismatch after fetch (want {want_sha}, got {whole})"
            ));
        }
        fs::rename(&tmp, out.join(rel)).unwrap_or_else(|e| die(&format!("{rel}: rename: {e}")));
        println!("fetch: {rel} complete ({} bytes)", bytes);
    }
    // release metadata travels whole (small); they gate the final verify
    for m in [SUMS_FILE, RELEASE_MANIFEST] {
        let data = match &src {
            Src::Dir(d) => fs::read(d.join(m)).unwrap_or_else(|e| die(&format!("{m}: {e}"))),
            Src::Url(u) => http_get_range(u, &format!("/{m}"), 0, None)
                .unwrap_or_else(|e| die(&format!("{m}: {e}"))),
        };
        fs::write(out.join(m), &data).unwrap_or_else(|e| die(&format!("{m}: {e}")));
    }
    // The metadata chain above is only as trustworthy as its
    // channel; the anchor check is what makes the result authentic.
    let anchor = resolve_anchor(&parse_anchor_args(&args[3..]));
    verify_dir(out.clone(), &anchor);
    let disposition = match &anchor {
        AnchorState::Expected { source, .. } => format!("anchored via {source}"),
        AnchorState::Unanchored { reason } => {
            format!("self-consistent only (UNANCHORED — {reason})")
        }
    };
    println!(
        "fetch complete: {fetched} chunk(s) fetched, {skipped} resumed-skip; SHA256SUMS {disposition}"
    );
}

fn die(msg: &str) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(1);
}

// ---------------------------------------------------------------------------
// The eval runner. Loads a chain-native pack with the CPU
// reference engine, runs a forward per seed line, derives each example's
// logits digest with the ONE kernels-ref implementation, and folds them into a
// result digest (N in the preimage, dataset line order). The result digest is
// what an `eval.run` acta receipt binds; signing is a companion tooling CLI
// step over the digests printed here.
// ---------------------------------------------------------------------------

/// Decode 64 hex chars into 32 bytes. Every malformed shape is a typed
/// Err — the old `to_digit(16).unwrap_or(0)` silently turned a non-hex
/// character into a zero byte, so a corrupted digest could bind a wrong
/// result while looking fine.
fn hex32(s: &str) -> Result<[u8; 32], String> {
    let b = s.as_bytes();
    if b.len() != 64 {
        return Err(format!(
            "hex32: expected 64 hex chars, got {} byte(s)",
            b.len()
        ));
    }
    let mut out = [0u8; 32];
    for i in 0..32 {
        let hi = (b[2 * i] as char)
            .to_digit(16)
            .ok_or_else(|| format!("hex32: non-hex byte {:#04x} at offset {}", b[2 * i], 2 * i))?;
        let lo = (b[2 * i + 1] as char)
            .to_digit(16)
            .ok_or_else(|| {
                format!("hex32: non-hex byte {:#04x} at offset {}", b[2 * i + 1], 2 * i + 1)
            })?;
        out[i] = ((hi << 4) | lo) as u8;
    }
    Ok(out)
}

fn hexs32(b: &[u8; 32]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// v1 dataset line type = a seed: 64 lowercase hex, or a decimal u64
/// (LE-padded into 32 bytes). (Tokenizer support not landed; text datasets deferred.)
fn parse_seed_line(l: &str) -> [u8; 32] {
    if l.len() == 64 && l.bytes().all(|c| c.is_ascii_hexdigit()) {
        hex32(l).unwrap_or_else(|e| die(&e))
    } else if let Ok(v) = l.parse::<u64>() {
        let mut s = [0u8; 32];
        s[..8].copy_from_slice(&v.to_le_bytes());
        s
    } else {
        die(&format!("eval seed line: not 64-hex and not a u64: {l:?}"))
    }
}

fn cmd_eval(args: &[String]) {
    let pack_dir = dir_of(args, 0);
    let dataset = dir_of(args, 1);
    let mut i = 2;
    let mut config_path: Option<PathBuf> = None;
    let mut out_path: Option<PathBuf> = None;
    while i < args.len() {
        match args[i].as_str() {
            "--config" => {
                config_path = Some(PathBuf::from(
                    args.get(i + 1).cloned().unwrap_or_else(|| die("--config needs a path")),
                ));
                i += 2;
            }
            "--out" => {
                out_path = Some(PathBuf::from(
                    args.get(i + 1).cloned().unwrap_or_else(|| die("--out needs a path")),
                ));
                i += 2;
            }
            other => die(&format!("unknown eval arg: {other}")),
        }
    }

    // ---- load the pack via the CPU reference engine (kernels-ref recipe)
    let man: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(pack_dir.join("manifest.json"))
            .unwrap_or_else(|e| die(&format!("manifest: {e}"))),
    )
    .unwrap_or_else(|e| die(&format!("manifest json: {e}")));
    vidi_kernels_ref::tables::verify_tables().unwrap_or_else(|e| die(&e));
    // `tied` is semantic (untied embedding vs lm_head) — the old silent
    // default of false fed the engine a semantics the manifest never chose.
    let tied = man["tied"]
        .as_bool()
        .unwrap_or_else(|| die("manifest tied: missing or not a bool"));
    // The eval input is the weights blob: when the pack carries SHA256SUMS,
    // its weights entry is hashed and compared BEFORE any forward pass — an
    // eval receipt used to bind digests computed over unverified bytes with
    // a self-reported model_anchor.
    let wpath = pack_dir.join("weights.float32.bin");
    {
        let sums_p = pack_dir.join("SHA256SUMS");
        if sums_p.is_file() {
            let sums = fs::read_to_string(&sums_p).unwrap_or_else(|e| die(&format!("read sums: {e}")));
            let mut found: Option<String> = None;
            for l in sums.lines().filter(|l| !l.trim().is_empty()) {
                let l = l.trim_end();
                if let Some((h, p)) = l.split_once("  ").or_else(|| l.split_once(" *")) {
                    let p = p.strip_prefix('*').unwrap_or(p).trim();
                    if p == "weights.float32.bin" {
                        found = Some(h.to_string());
                    }
                }
            }
            if let Some(want) = found {
                let actual =
                    sha256_file(&pack_dir, "weights.float32.bin").unwrap_or_else(|e| die(&format!("weights: {e}")));
                if actual != want.to_ascii_lowercase() {
                    die(&format!(
                        "weights.float32.bin: hash mismatch vs SHA256SUMS (listed {want}, actual {actual}) — refusing to eval unverified weights"
                    ));
                }
            } else {
                eprintln!("(SHA256SUMS does not list weights.float32.bin: weights hash check skipped)");
            }
        }
    }

    use std::io::{Seek, SeekFrom};
    let mut raw2d: Vec<vidi_kernels_ref::pack::RawTensor> = Vec::new();
    let mut gains_raw: Vec<(String, Vec<f64>)> = Vec::new();
    {
        let index = man["weights"]["index"]
            .as_object()
            .unwrap_or_else(|| die("manifest weights.index"));
        let mut f = File::open(&wpath).unwrap_or_else(|e| die(&format!("open weights: {e}")));
        let wlen = f
            .metadata()
            .map(|m| m.len())
            .unwrap_or_else(|e| die(&format!("weights metadata: {e}")));
        for (name, ent) in index.iter() {
            // offset/count are semantic (where each tensor lives): the old
            // silent defaults (offset 0, count 0) decoded a hostile/mistyped
            // manifest into plausible-looking garbage digests
            let off = ent["offset"]
                .as_u64()
                .unwrap_or_else(|| die(&format!("{name}: offset missing or not u64")));
            // Count is a u64 all the way; `count * 4` and the
            // allocation are checked against a hard cap AND the weights
            // file's own length — the old `count as usize` + unchecked `* 4`
            // overflowed (debug panic / release wrap) and allocated without
            // any bound on a hostile manifest.
            let count = ent["count"]
                .as_u64()
                .unwrap_or_else(|| die(&format!("{name}: count missing or not u64")));
            if count == 0 {
                die(&format!("{name}: zero-count tensor"));
            }
            let nbytes = count
                .checked_mul(4)
                .unwrap_or_else(|| die(&format!("{name}: count {count} overflows count*4")));
            if nbytes > MAX_TENSOR_BYTES {
                die(&format!(
                    "{name}: tensor byte size {nbytes} exceeds the {MAX_TENSOR_BYTES}-byte cap (count {count})"
                ));
            }
            if off
                .checked_add(nbytes)
                .map_or(true, |end| end > wlen)
            {
                die(&format!(
                    "{name}: tensor window {off}+{nbytes} exceeds the weights file ({wlen} bytes)"
                ));
            }
            let nbytes = usize::try_from(nbytes)
                .unwrap_or_else(|_| die(&format!("{name}: tensor size does not fit this platform")));
            // shape is semantic (2-D = weight matrix, else gains vector):
            // a missing/empty shape used to silently reclassify a 2-D
            // weight as a gains vector
            let shape: Vec<usize> = match ent["shape"].as_array() {
                Some(a) => {
                    if a.is_empty() || a.len() > 2 {
                        die(&format!(
                            "{name}: shape must have 1 or 2 entries, got {}",
                            a.len()
                        ));
                    }
                    a.iter()
                        .map(|v| {
                            let n = v.as_u64().unwrap_or_else(|| {
                                die(&format!("{name}: shape entry missing or not u64"))
                            });
                            usize::try_from(n).unwrap_or_else(|_| {
                                die(&format!("{name}: shape entry {n} does not fit this platform"))
                            })
                        })
                        .collect()
                }
                None => die(&format!("{name}: shape missing or not an array")),
            };
            if shape.len() == 2 {
                let area = (shape[0] as u64).checked_mul(shape[1] as u64);
                if area != Some(count) {
                    die(&format!(
                        "{name}: shape {:?} does not match count {count}",
                        shape
                    ));
                }
            } else if shape[0] as u64 != count {
                // a 1-D gains vector must match its count too; the 2-D face
                // always checked this, the 1-D face left it to the engine
                die(&format!(
                    "{name}: 1-D shape {:?} does not match count {count}",
                    shape
                ));
            }
            let mut raw = vec![0u8; nbytes];
            f.seek(SeekFrom::Start(off)).unwrap_or_else(|e| die(&format!("seek: {e}")));
            f.read_exact(&mut raw).unwrap_or_else(|e| die(&format!("read tensor: {e}")));
            let data: Vec<f64> = raw
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c) as f64)
                .collect();
            drop(raw);
            if shape.len() == 2 {
                raw2d.push(vidi_kernels_ref::pack::RawTensor {
                    name: name.clone(),
                    rows: shape[0],
                    cols: shape[1],
                    data,
                });
            } else {
                gains_raw.push((name.clone(), data));
            }
        }
    }
    let freqs: Vec<i64> = man["freqs_q"]
        .as_array()
        .unwrap_or_else(|| die("manifest freqs_q"))
        .iter()
        .map(|v| {
            v.as_i64()
                .unwrap_or_else(|| die("manifest freqs_q: entry missing or not i64"))
        })
        .collect();
    let hexs = man["sqrt_hd_bits"].as_str().unwrap_or_else(|| die("manifest sqrt_hd_bits"));
    // fail-closed decode: the string must be even-length
    // ASCII hex — the old decode sliced the STRING by bytes, so a multibyte
    // value panicked on a non-char-boundary (found by the hostile corpus).
    // The charset/length check runs BEFORE any slicing: hostile shapes die
    // typed, never panic. Uppercase stays accepted (from_str_radix took it
    // before — the acceptance surface is unchanged).
    let raw = hexs.as_bytes();
    if !raw.len().is_multiple_of(2) || !raw.iter().all(|b| b.is_ascii_hexdigit()) {
        die(&format!(
            "sqrt_hd_bits: expected even-length ASCII hex, got {} bytes with non-hex content",
            raw.len()
        ));
    }
    let hd_bytes: Vec<u8> = (0..raw.len() / 2)
        .map(|k| u8::from_str_radix(&hexs[2 * k..2 * k + 2], 16).unwrap_or(0))
        .collect();
    let sqrt_hd_bits =
        u64::from_le_bytes(hd_bytes.try_into().unwrap_or_else(|_| die("sqrt_hd_bits length")));
    // ---- gate the dataset BEFORE any engine construction: a hostile seed
    // line dies typed, before any forward pass (typed-never-panics; the
    // engine constructor refuses degenerate dims outright). The dataset is
    // read ONCE — the old face parsed the seeds from one read and hashed a
    // second read into the receipt, so a file swapped between the two reads
    // bound a dataset_sha256 describing bytes that never produced the
    // printed result.
    let dataset_bytes =
        fs::read(&dataset).unwrap_or_else(|e| die(&format!("dataset: {e}")));
    let text = String::from_utf8(dataset_bytes.clone())
        .map_err(|_| die("dataset: not valid UTF-8"))
        .unwrap_or_default();
    let mut seeds: Vec<[u8; 32]> = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        seeds.push(parse_seed_line(l));
    }
    if seeds.is_empty() {
        die("eval dataset has no seed lines");
    }

    // ---- config and dims BEFORE any build: every hostile shape dies typed
    let cfg = &man["config"];
    let dims = vidi_kernels_ref::engine::Dims {
        h: cfg["h"].as_u64().unwrap_or(0) as usize,
        l: cfg["l"].as_u64().unwrap_or(0) as usize,
        nh: cfg["nh"].as_u64().unwrap_or(0) as usize,
        kvh: cfg["kvh"].as_u64().unwrap_or(0) as usize,
        hd: cfg["hd"].as_u64().unwrap_or(0) as usize,
        rep: cfg["rep"].as_u64().unwrap_or(0) as usize,
        vocab: cfg["vocab"].as_u64().unwrap_or(0) as usize,
        inter: cfg["inter"].as_u64().unwrap_or(0) as usize,
    };
    let vocab = dims.vocab;
    // the engine constructor asserts degenerate dims and an odd hd — hostile
    // config shapes die typed here instead of panicking inside the engine
    if dims.h == 0
        || dims.l == 0
        || dims.nh == 0
        || dims.kvh == 0
        || dims.hd == 0
        || dims.rep == 0
        || dims.vocab == 0
        || dims.inter == 0
    {
        die("eval config: every dim must be non-zero (manifest config missing or degenerate)");
    }
    if dims.hd % 2 != 0 {
        die(&format!(
            "eval config: hd must be even (rope half), got {}",
            dims.hd
        ));
    }
    // Engine-relation gates the constructor only ASSERTs (an assert here is
    // an exit-101 panic face, not a typed refusal): GQA head arithmetic and
    // the rope-table length are checked typed, before any build.
    if dims.kvh.saturating_mul(dims.rep) != dims.nh {
        die(&format!(
            "eval config: kvh*rep ({}) must equal nh ({})",
            dims.kvh * dims.rep,
            dims.nh
        ));
    }
    if freqs.len() != dims.hd / 2 {
        die(&format!(
            "eval config: freqs_q has {} entries, hd/2 is {}",
            freqs.len(),
            dims.hd / 2
        ));
    }
    // Any residual constructor assert (tensor presence/kind/row relations)
    // is converted to the typed face: the panic payload rides the error,
    // the hook stays silent, and the exit code is the family gate.
    let silenced = {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        prev
    };
    let build = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        vidi_kernels_ref::pack::Pack::build(&raw2d, &gains_raw, tied, &freqs, sqrt_hd_bits, true)
    }));
    // the closure returns Pack::build's own Result — unwrap the typed layer
    // here, the panic layer in the match below
    let pack = match build {
        Ok(Ok(p)) => p,
        Ok(Err(e)) => die(&format!("pack build refused: {e}")),
        Err(payload) => {
            std::panic::set_hook(silenced);
            die(&format!(
                "pack build refused: {}",
                payload
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_string())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "constructor panic (see manifest)".to_string())
            ))
        }
    };
    drop(raw2d);
    drop(gains_raw);
    let engine = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        vidi_kernels_ref::engine::Engine::new(&pack, dims)
    })) {
        Ok(e) => e,
        Err(payload) => {
            std::panic::set_hook(silenced);
            die(&format!(
                "engine construction refused: {}",
                payload
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_string())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "constructor panic (see config)".to_string())
            ))
        }
    };
    std::panic::set_hook(silenced);

    // ---- run each seed line
    let mut per: Vec<([u8; 32], String)> = Vec::new();
    for seed in &seeds {
        let ids = pow2_pcg64::prompt_from_seed(seed, vocab as u64, 384);
        let (_tape, logits) = engine.forward(&ids).unwrap_or_else(|e| die(&e));
        let n = ids.len();
        let ld = vidi_kernels_ref::digest::logits_digest(&logits, n, vocab);
        per.push((*seed, ld));
    }

    // ---- result digest: domain ‖ N(le) ‖ per-line(seed32 ‖ digest32) in
    // dataset order. N guards against truncation ambiguity.
    let result = {
        let mut h = Sha256::new();
        h.update(b"vidi/test/v0/eval/v1|");
        h.update((per.len() as u64).to_le_bytes());
        for (seed, ld) in &per {
            h.update(seed);
            h.update(hex32(ld).unwrap_or_else(|e| die(&format!("logits digest: {e}"))));
        }
        h.finalize().iter().map(|x| format!("{x:02x}")).collect::<String>()
    };

    // digest of the SAME bytes the seeds were parsed from (no re-read, no
    // TOCTOU window between computation and receipt)
    let dataset_digest = {
        let mut h = Sha256::new();
        h.update(&dataset_bytes);
        h.finalize().iter().map(|x| format!("{x:02x}")).collect::<String>()
    };
    let config_digest = match &config_path {
        Some(c) => {
            let b = fs::read(c).unwrap_or_else(|e| die(&format!("config read: {e}")));
            let mut h = Sha256::new();
            h.update(&b);
            h.finalize().iter().map(|x| format!("{x:02x}")).collect::<String>()
        }
        None => {
            eprintln!("(no --config: config ref omitted; the re-run closure is not pinned)");
            String::new()
        }
    };
    let model_anchor = {
        let p = pack_dir.join("SHA256SUMS");
        if p.exists() {
            // a silent default here hashed the EMPTY byte string into the
            // receipt when the file vanished mid-run — a read error is a
            // typed death, never a fake anchor
            let b = fs::read(&p).unwrap_or_else(|e| die(&format!("read SHA256SUMS: {e}")));
            let mut h = Sha256::new();
            h.update(&b);
            h.finalize().iter().map(|x| format!("{x:02x}")).collect::<String>()
        } else {
            eprintln!("(no SHA256SUMS in pack dir: model ref omitted — run `pack` first)");
            String::new()
        }
    };

    let mut body = String::new();
    body.push_str(&format!("result_digest {result}\n"));
    body.push_str(&format!("dataset_sha256 {dataset_digest}\n"));
    if !config_digest.is_empty() {
        body.push_str(&format!("config_sha256 {config_digest}\n"));
    }
    if !model_anchor.is_empty() {
        body.push_str(&format!("model_anchor {model_anchor}\n"));
    }
    body.push_str(&format!("examples {}\n", per.len()));
    for (seed, ld) in &per {
        body.push_str(&format!("example {} {}\n", hexs32(seed), ld));
    }
    if let Some(out) = &out_path {
        fs::write(out, &body).unwrap_or_else(|e| die(&format!("write out: {e}")));
    }
    print!("{body}");
    eprintln!(
        "(eval.run receipt: sign these digests with the companion tooling CLI — \
         sign-v2 <key> --domain … --action eval.run \
         --object dataset:sha256:{dataset_digest} --ref model|model|-|{model_anchor} \
         --ref config|config|-|{config_digest} --ref result|result|-|{result})"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "vidi_models_test_{tag}_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(d.join("sub")).unwrap();
        d
    }

    #[test]
    fn pack_verify_roundtrip_and_tamper() {
        let d = tempdir("round");
        fs::write(d.join("a.txt"), b"hello").unwrap();
        fs::write(d.join("sub").join("b.bin"), vec![7u8; 5000]).unwrap();
        cmd_pack(d.clone());
        // verify passes untouched
        let sums = fs::read_to_string(d.join(SUMS_FILE)).unwrap();
        assert!(sums.contains("a.txt") && sums.contains("sub/b.bin"));
        // determinism: re-pack produces byte-identical SHA256SUMS
        let sums_before = fs::read_to_string(d.join(SUMS_FILE)).unwrap().clone();
        cmd_pack(d.clone());
        let sums_after = fs::read_to_string(d.join(SUMS_FILE)).unwrap();
        assert_eq!(sums_before, sums_after);
        // anchor = sha256 of the SHA256SUMS bytes
        let expected = sha256_bytes(sums_after.as_bytes());
        let manifest: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(d.join(MANIFEST_FILE)).unwrap()).unwrap();
        assert_eq!(manifest["sha256sums_sha256"].as_str().unwrap(), expected);
        // tamper detection
        fs::write(d.join("a.txt"), b"hellO").unwrap();
        // cmd_verify exits the process; assert the hash mismatch manually instead
        let line = sums_after.lines().find(|l| l.ends_with("a.txt")).unwrap();
        let listed = line.split_once("  ").unwrap().0;
        let actual = sha256_file(&d, "a.txt").unwrap();
        assert_ne!(listed, actual);
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn metadata_files_excluded() {
        let d = tempdir("meta");
        fs::write(d.join("weights.bin"), vec![1u8; 100]).unwrap();
        cmd_pack(d.clone());
        let files = collect(&d, &[SUMS_FILE, MANIFEST_FILE]).unwrap();
        assert_eq!(files, vec!["weights.bin"]);
        fs::remove_dir_all(&d).ok();
    }

    /// Release-metadata paths are relative and normal, or
    /// refused. Both published traversal variants (relative `..`, absolute)
    /// and the request-target/Windows-separator smuggles are pinned here.
    #[test]
    fn safe_rel_refuses_every_escape_shape() {
        for rel in [
            "", ".", "..", "a/../b", "../victim/pwned.txt", "a/./b",
            "/abs/path", "a\\b", "a b", "a?b", "a#b",
            "a\nb", "a\rb", "a\tb", "\u{7f}",
        ] {
            assert!(safe_rel(rel).is_err(), "must refuse {rel:?}");
        }
        // Windows prefix shapes are only meaningful on Windows hosts
        // (on Unix "C:/x" is an ordinary relative name).
        if cfg!(windows) {
            for rel in ["C:/abs/win", "C:rel", "\\\\server\\share\\x"] {
                assert!(safe_rel(rel).is_err(), "must refuse {rel:?}");
            }
        }
        for rel in [
            "ids.i64.bin",
            "expected/pack/a.w8.bin",
            "expected/gains/g.bin",
            "manifest.json",
        ] {
            assert!(safe_rel(rel).is_ok(), "must accept {rel:?}");
        }
    }

    /// Hex32 is typed on every malformed shape — a non-hex byte
    /// is a named error, never a silently zeroed byte of the digest.
    #[test]
    fn hex32_refuses_malformed_hex_instead_of_zeroing() {
        let ok = "ab".repeat(32);
        let got = hex32(&ok).expect("well-formed hex decodes");
        assert_eq!(got[0], 0xab);
        assert_eq!(got[31], 0xab);
        assert!(hex32(&"zz".repeat(32)).is_err(), "non-hex is typed");
        assert!(hex32(&("ab".repeat(32) + "00")).is_err(), "65 chars is typed");
        assert!(hex32("").is_err(), "empty is typed");
        let mut bad = "00".repeat(32);
        bad.replace_range(10..12, "0g");
        let e = hex32(&bad).unwrap_err();
        assert!(
            e.contains("offset 11"),
            "the error names the offending offset: {e}"
        );
    }
}
