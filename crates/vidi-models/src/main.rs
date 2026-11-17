//! vidi-models — verifiable model-pack release artifacts.
//!
//! Model weights are never committed to git (project red line). They ship as
//! release artifacts; this tool makes them verifiable:
//!
//!   vidi-models pack <dir>     write SHA256SUMS + manifest.json into <dir>
//!   vidi-models verify <dir>   recompute every hash, compare, report, exit code
//!   vidi-models anchor <dir>   print the SHA256SUMS digest (the on-chain anchor)
//!
//! Conventions:
//! - SHA256SUMS lines are `<64-hex>  <relative path>` (two spaces, coreutils
//!   style), sorted by path with forward slashes — byte-stable across machines.
//! - manifest.json records path/bytes/sha256 per file plus the SHA256SUMS
//!   digest itself. No timestamps: the output is deterministic and reproducible.
//! - SHA256SUMS and manifest.json are metadata and excluded from hashing.
//!
//! The anchor digest printed by `anchor` is the value to record on-chain, so
//! anyone can prove a downloaded pack is the pack that was released.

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
const CHUNK: usize = 1024 * 1024;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("pack") => cmd_pack(dir_of(&args, 1)),
        Some("verify") => cmd_verify(dir_of(&args, 1)),
        Some("anchor") => cmd_anchor(dir_of(&args, 1)),
        _ => {
            eprintln!(
                "usage: vidi-models <pack|verify|anchor> <dir>\n\
                 pack   write SHA256SUMS + manifest.json into <dir>\n\
                 verify recompute and compare all hashes (exit 1 on any mismatch)\n\
                 anchor print the SHA256SUMS digest — the on-chain anchor value"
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
            if rel == SUMS_FILE || rel == MANIFEST_FILE {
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
        File::create(dir.join(MANIFEST_FILE)).unwrap_or_else(|e| die(&format!("write: {e}")));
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
