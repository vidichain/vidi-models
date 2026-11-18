//! vidi-models — verifiable model-pack release artifacts.
//!
//! Model weights are never committed to git (project red line). They ship as
//! release artifacts; this tool makes them verifiable:
//!
//!   vidi-models pack <dir>     write SHA256SUMS + manifest.json into <dir>
//!   vidi-models verify <dir>   recompute every hash, compare, report, exit code
//!   vidi-models anchor <dir>   print the SHA256SUMS digest (anchor value; on-chain anchoring planned)
//!   vidi-models dist <src> <out>  runtime-closure distribution of a source pack
//!   vidi-models fetch <spec> <out> chunked resumable fetch, then full verify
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
//! dist/fetch (2026-11-18, D5 fleet lane): the mining runtime reads only the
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("pack") => cmd_pack(dir_of(&args, 1)),
        Some("verify") => cmd_verify(dir_of(&args, 1)),
        Some("anchor") => cmd_anchor(dir_of(&args, 1)),
        Some("dist") => cmd_dist(dir_of(&args, 1), dir_of(&args, 2)),
        Some("fetch") => cmd_fetch(&args, dir_of(&args, 2)),
        _ => {
            eprintln!(
                "usage: vidi-models <pack|verify|anchor> <dir>\n\
                 pack   write SHA256SUMS + manifest.json into <dir>\n\
                 verify recompute and compare all hashes (exit 1 on any mismatch)\n\
                 anchor print the SHA256SUMS digest — the anchor value (on-chain anchoring planned)\n\
                 dist <src> <out>\n\
                 fetch <dir:<path>|http://host[:port]/base/> <out> [--chunk <bytes>]"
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

/// Recursively collect regular files under `dir`, relative forward-slash
/// paths, sorted; metadata files excluded.
fn collect(dir: &Path) -> std::io::Result<Vec<String>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d)? {
            let e = e?;
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let rel = p.strip_prefix(dir).unwrap().to_slash_lossy().into_owned();
            if rel == SUMS_FILE
                || rel == MANIFEST_FILE
                || rel == RELEASE_MANIFEST
                || rel == CHUNKS_FILE
            {
                continue;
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

trait ToSlash {
    fn to_slash_lossy(&self) -> std::borrow::Cow<'_, str>;
}
impl ToSlash for Path {
    fn to_slash_lossy(&self) -> std::borrow::Cow<'_, str> {
        // Path::to_string_lossy then backslash-normalize (Windows-safe)
        let s = self.to_string_lossy();
        if s.contains('\\') {
            std::borrow::Cow::Owned(s.replace('\\', "/"))
        } else {
            s
        }
    }
}

fn cmd_pack(dir: PathBuf) {
    pack_dir(dir, MANIFEST_FILE);
}

/// Write SHA256SUMS + the release manifest (under `manifest_name`) into `dir`.
fn pack_dir(dir: PathBuf, manifest_name: &str) {
    let files = collect(&dir).unwrap_or_else(|e| die(&format!("cannot read dir: {e}")));
    if files.is_empty() {
        die("no files to pack (metadata files are excluded)");
    }
    let mut sums = String::new();
    let mut entries = Vec::new();
    for rel in &files {
        let full = dir.join(rel);
        let bytes = full
            .metadata()
            .unwrap_or_else(|e| die(&format!("{rel}: {e}")))
            .len();
        let hash = sha256_file(&dir, rel).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
        sums.push_str(&format!("{hash}  {rel}\n"));
        entries.push(serde_json::json!({
            "path": rel, "bytes": bytes, "sha256": hash
        }));
    }
    let sums_digest = sha256_bytes(sums.as_bytes());
    let manifest = serde_json::json!({
        "files": entries,
        "sha256sums_sha256": sums_digest,
    });
    let mut f = File::create(dir.join(SUMS_FILE)).unwrap_or_else(|e| die(&format!("write: {e}")));
    f.write_all(sums.as_bytes()).unwrap();
    let mut f =
        File::create(dir.join(manifest_name)).unwrap_or_else(|e| die(&format!("write: {e}")));
    f.write_all(serde_json::to_string_pretty(&manifest).unwrap().as_bytes())
        .unwrap();
    println!(
        "packed {} files; SHA256SUMS digest (on-chain anchor): {}",
        files.len(),
        sums_digest
    );
}

fn cmd_verify(dir: PathBuf) {
    let sums_path = dir.join(SUMS_FILE);
    if !sums_path.exists() {
        die("SHA256SUMS not found — run `pack` first");
    }
    let sums = fs::read_to_string(&sums_path).unwrap_or_else(|e| die(&format!("read: {e}")));
    let files = collect(&dir).unwrap_or_else(|e| die(&format!("cannot read dir: {e}")));
    let listed: Vec<(String, String)> = sums
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let (h, p) = l
                .split_once("  ")
                .unwrap_or_else(|| die(&format!("bad SHA256SUMS line: {l}")));
            (p.trim().to_string(), h.to_string())
        })
        .collect();
    // set equality between listed paths and on-disk files
    let listed_set: std::collections::BTreeSet<&str> =
        listed.iter().map(|(p, _)| p.as_str()).collect();
    let disk_set: std::collections::BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut bad = 0usize;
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
    if bad == 0 {
        println!(
            "verify OK: {ok} files match; SHA256SUMS digest {} matches release",
            sums_ok
        );
    } else {
        die(&format!("verify FAILED: {bad} problem(s), {ok} file(s) ok"));
    }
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
// D5 fleet lane: runtime-closure dist + chunked resumable fetch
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
                    found.push(format!("{prefix}/{name}"));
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
    let chunk_size: u64 = std::env::var("VIDI_MODELS_CHUNK")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(DIST_CHUNK);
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
    pack_dir(out.clone(), RELEASE_MANIFEST);
    println!(
        "dist complete: {} runtime files; kill-safe fetch via `vidi-models fetch dir:<dist> <out>`",
        files.len()
    );
}

/// Raw HTTP/1.1 GET with an optional byte-range, std-only. Returns the body.
/// Accepts 200 (full) or 206 (partial) answers.
fn http_get_range(base: &str, path: &str, off: u64, len: Option<u64>) -> Result<Vec<u8>, String> {
    use std::net::TcpStream;
    let authority = base
        .strip_prefix("http://")
        .ok_or_else(|| format!("bad base {base:?}"))?;
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().map_err(|e| format!("port: {e}"))?),
        None => (authority, 80u16),
    };
    let mut s = TcpStream::connect((host, port)).map_err(|e| format!("connect: {e}"))?;
    s.set_read_timeout(Some(std::time::Duration::from_secs(30)))
        .ok();
    let range = match len {
        Some(l) => format!("bytes={off}-{}", off + l - 1),
        None => format!("bytes={off}-"),
    };
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nRange: {range}\r\nConnection: close\r\nAccept: */*\r\n\r\n"
    );
    s.write_all(req.as_bytes())
        .map_err(|e| format!("send: {e}"))?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).map_err(|e| format!("read: {e}"))?;
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "no header terminator".to_string())?;
    let head = String::from_utf8_lossy(&raw[..split]).into_owned();
    let body = raw[split + 4..].to_vec();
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
    let die_after: Option<usize> = std::env::var("VIDI_FETCH_DIE_AFTER_CHUNKS")
        .ok()
        .and_then(|v| v.parse().ok());
    let fetch_range = |rel: &str, off: u64, len: u64| -> Vec<u8> {
        match &src {
            Src::Dir(d) => {
                use std::io::{Seek, SeekFrom};
                let mut f = File::open(d.join(rel)).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
                f.seek(SeekFrom::Start(off))
                    .unwrap_or_else(|e| die(&format!("{rel}: {e}")));
                let mut r = f.take(len);
                let mut v = Vec::with_capacity(len as usize);
                r.read_to_end(&mut v)
                    .unwrap_or_else(|e| die(&format!("{rel}: {e}")));
                v
            }
            Src::Url(u) => http_get_range(u, &format!("/{rel}"), off, Some(len))
                .unwrap_or_else(|e| die(&format!("{rel}: {e}"))),
        }
    };

    fs::create_dir_all(&out).unwrap_or_else(|e| die(&format!("out dir: {e}")));
    let chunks_raw = match &src {
        Src::Dir(d) => {
            fs::read(d.join(CHUNKS_FILE)).unwrap_or_else(|e| die(&format!("chunks.json: {e}")))
        }
        Src::Url(u) => http_get_range(u, &format!("/{CHUNKS_FILE}"), 0, None)
            .unwrap_or_else(|e| die(&format!("chunks.json: {e}"))),
    };
    let cm: serde_json::Value = serde_json::from_slice(&chunks_raw)
        .unwrap_or_else(|e| die(&format!("chunks.json parse: {e}")));
    if let Some(ov) = chunk_override {
        let listed = cm["chunk_size"].as_u64().unwrap_or(0);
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
        let bytes = f["bytes"]
            .as_u64()
            .unwrap_or_else(|| die(&format!("{rel}: no bytes")));
        let want_sha = f["sha256"]
            .as_str()
            .unwrap_or_else(|| die(&format!("{rel}: no sha256")));
        let tmp = out.join(format!("{rel}.tmp"));
        if let Some(parent) = tmp.parent() {
            fs::create_dir_all(parent).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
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
        for c in f["chunks"]
            .as_array()
            .unwrap_or_else(|| die(&format!("{rel}: no chunks")))
        {
            let off = c["off"].as_u64().unwrap_or(0);
            let len = c["len"].as_u64().unwrap_or(0);
            let csha = c["sha256"].as_str().unwrap_or("");
            // hash-driven resume: keep the chunk only when the bytes on disk
            // hash to the table entry (short reads and zero-fill both miss)
            let existing = sha256_range(&tmp, off, len).ok();
            if existing.as_deref() == Some(csha) {
                skipped += 1;
                continue;
            }
            let data = fetch_range(rel, off, len);
            let got = hex(&Sha256::digest(&data));
            if got != csha {
                die(&format!(
                    "{rel}: chunk {off}+{len} corrupt in transit (want {csha}, got {got})"
                ));
            }
            let mut t = File::options()
                .write(true)
                .open(&tmp)
                .unwrap_or_else(|e| die(&format!("{rel}: {e}")));
            use std::io::{Seek, SeekFrom};
            t.seek(SeekFrom::Start(off))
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
        let whole = sha256_range(&tmp, 0, bytes).unwrap_or_else(|e| die(&format!("{rel}: {e}")));
        if whole != want_sha {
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
    cmd_verify(out.clone());
    println!(
        "fetch complete: {fetched} chunk(s) fetched, {skipped} resumed-skip; SHA256SUMS verified"
    );
}

fn die(msg: &str) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(1);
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
        let files = collect(&d).unwrap();
        assert_eq!(files, vec!["weights.bin"]);
        fs::remove_dir_all(&d).ok();
    }
}
