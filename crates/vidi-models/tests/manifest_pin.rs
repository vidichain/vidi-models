// Copyright 2026 The VIDI Project Authors
// SPDX-License-Identifier: Apache-2.0
// Licensed under the Apache License, Version 2.0 — see the LICENSE file
// shipped alongside this crate. You may not use this file except in
// compliance with the License.
//! 34zP77 — manifest pin tests: the 052cbca lesson (pack order pin must
//! equal disk order) institutionalized as executable red lines.
//!
//! The incident class: a dual-order face (manifest order vs file order on
//! disk) that silently diverges misaligns EVERY downstream consumer — the
//! pack looks intact, the bytes land in the wrong slots. These tests pin:
//!   1. ORDER — manifest.files[].path == SHA256SUMS line order == the real
//!      sorted walk of the tree, element-wise (the self-assertion the
//!      generator must never lose)
//!   2. INTEGRITY — every entry's sha256/bytes recomputed from the bytes;
//!      the SHA256SUMS digest matches the manifest's anchor field and the
//!      `anchor` stdout (three faces, one number)
//!   3. DUPLICATES — the generator never emits a repeated path in either
//!      face; ANY post-pack duplicate/reorder edit breaks the anchor digest
//!      and is detectable offline
//!   4. DETERMINISM — packing two identical trees yields byte-identical
//!      SHA256SUMS and manifest (no timestamps)
//!
//! plus the verify refusal faces (tamper/missing/unlisted) and the metadata
//! exclusion pins.
//!
//! Small synthetic fixtures only — big packs are release artifacts, never
//! committed to git, and never forged here.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn tempdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "vidi_models_pin_{tag}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&d).unwrap();
    d
}

fn exe() -> &'static str {
    env!("CARGO_BIN_EXE_vidi-models")
}

fn sha256_bytes(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}

fn sha256_file(p: &Path) -> String {
    sha256_bytes(&fs::read(p).unwrap_or_else(|e| panic!("read {}: {e}", p.display())))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The metadata files `collect` excludes from hashing — mirrored here; a
/// drift between this list and the tool's is itself a pin failure.
const METADATA: [&str; 4] = [
    "SHA256SUMS",
    "manifest.json",
    "release-manifest.json",
    "chunks.json",
];

/// The test's own walk of the tree: recursive, forward-slash rel paths,
/// metadata excluded, sorted — the DISK ORDER the pins compare against.
fn walk(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).unwrap_or_else(|e| panic!("read_dir {}: {e}", d.display())) {
            let e = e.unwrap();
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let rel = p
                .strip_prefix(dir)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if METADATA.contains(&rel.as_str()) {
                continue;
            }
            out.push(rel);
        }
    }
    out.sort();
    out
}

/// A sort-tricky synthetic tree: nested dirs, a bare file, names that sort
/// between dir boundaries, a zero-byte edge file, bytes distinctive per file.
fn make_tree(tag: &str) -> PathBuf {
    let d = tempdir(tag);
    fs::create_dir_all(d.join("a")).unwrap();
    fs::create_dir_all(d.join("b/c")).unwrap();
    fs::write(d.join("a/layer.bin"), vec![0xA0; 4096]).unwrap();
    fs::write(d.join("b/c/deep.bin"), vec![0xB1; 1024]).unwrap();
    fs::write(d.join("ztop.bin"), vec![0xC2; 333]).unwrap();
    fs::write(d.join("mid"), vec![0xD3; 7]).unwrap();
    fs::write(d.join("a/empty.bin"), b"").unwrap();
    d
}

fn sums_lines(dir: &Path) -> Vec<(String, String)> {
    let text = fs::read_to_string(dir.join("SHA256SUMS")).expect("read SHA256SUMS");
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let (h, p) = l
                .split_once("  ")
                .unwrap_or_else(|| panic!("sums line lacks the two-space separator: {l}"));
            (p.trim().to_string(), h.to_string())
        })
        .collect()
}

fn manifest(dir: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(dir.join("manifest.json")).expect("read manifest"))
        .expect("manifest json")
}

fn run(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(exe()).args(args).output().expect("spawn vidi-models");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// PIN 1+2+3: the order pin, the per-entry integrity pins, the no-duplicate
/// pin, and the three-faces-one-anchor pin — on one freshly packed tree.
#[test]
fn pack_order_integrity_and_no_duplicates_hold() {
    let dir = make_tree("pin");
    let (code, _out, err) = run(&["pack", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "pack failed: {err}");

    let disk = walk(&dir);
    assert_eq!(disk.len(), 5, "the tree has 5 hashable files");

    // PIN 1 — ORDER: disk walk == sums line order == manifest entry order,
    // element-wise. This is the 052cbca red line itself.
    let sums = sums_lines(&dir);
    let sums_paths: Vec<&str> = sums.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(
        sums_paths,
        disk.iter().map(String::as_str).collect::<Vec<_>>(),
        "SHA256SUMS line order must equal the sorted disk order"
    );
    let entries = manifest(&dir)["files"].as_array().expect("manifest files array").clone();
    let manifest_paths: Vec<&str> = entries.iter().map(|e| e["path"].as_str().expect("path")).collect();
    assert_eq!(
        manifest_paths,
        disk.iter().map(String::as_str).collect::<Vec<_>>(),
        "manifest entry order must equal the sorted disk order"
    );

    // PIN 3 — DUPLICATES: the generator never emits a repeated path
    for (face, paths) in [("SHA256SUMS", sums_paths.clone()), ("manifest", manifest_paths.clone())] {
        let mut uniq = paths.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), paths.len(), "{face} carries a duplicate path");
    }

    // PIN 2 — INTEGRITY: every entry's sha256/bytes recomputed from bytes
    for e in &entries {
        let p = e["path"].as_str().expect("path");
        let full = dir.join(p);
        assert_eq!(
            e["sha256"].as_str().expect("sha256"),
            sha256_file(&full),
            "manifest sha256 must match the file bytes: {p}"
        );
        assert_eq!(
            e["bytes"].as_u64().expect("bytes"),
            full.metadata().expect("meta").len(),
            "manifest byte count must match: {p}"
        );
    }
    // the sums face carries the same per-file digests the manifest claims
    for (p, h) in &sums {
        assert_eq!(*h, sha256_file(&dir.join(p)), "sums digest must match the file bytes: {p}");
        assert_eq!(h.len(), 64, "digests are 64 hex");
        assert!(!p.contains('\\'), "sums paths are forward-slash: {p}");
    }
    // the zero-byte edge file hashes to the canonical empty digest
    let empty = entries.iter().find(|e| e["path"] == "a/empty.bin").expect("empty entry");
    assert_eq!(
        empty["sha256"].as_str().unwrap(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        "the empty file's digest is the canonical sha256(b\"\")"
    );

    // PIN 2b — THREE FACES, ONE ANCHOR: sha256(SHA256SUMS bytes) is
    // simultaneously (a) the manifest's anchor field and (b) the `anchor`
    // stdout. Any order/dup/content edit to the sums breaks both.
    let sums_bytes = fs::read(dir.join("SHA256SUMS")).expect("read sums");
    let anchor = sha256_bytes(&sums_bytes);
    assert_eq!(
        manifest(&dir)["sha256sums_sha256"].as_str().expect("anchor field"),
        anchor,
        "manifest anchor field == sha256 of the sums bytes"
    );
    let (code, out, _) = run(&["anchor", dir.to_str().unwrap()]);
    assert_eq!(code, 0);
    assert_eq!(
        out.trim(),
        anchor,
        "anchor stdout == the same digest — the on-chain pin face"
    );
    fs::remove_dir_all(&dir).ok();
}

/// PIN 4 — DETERMINISM: packing two byte-identical trees yields
/// byte-identical SHA256SUMS and manifest (no timestamps anywhere).
#[test]
fn pack_is_byte_deterministic_across_repacks() {
    let a = make_tree("det_a");
    let b = make_tree("det_b");
    let (c1, _, e1) = run(&["pack", a.to_str().unwrap()]);
    let (c2, _, e2) = run(&["pack", b.to_str().unwrap()]);
    assert_eq!((c1, c2), (0, 0), "packs failed: {e1} / {e2}");
    assert_eq!(
        fs::read(a.join("SHA256SUMS")).unwrap(),
        fs::read(b.join("SHA256SUMS")).unwrap(),
        "SHA256SUMS must be byte-identical across repacks"
    );
    assert_eq!(
        fs::read(a.join("manifest.json")).unwrap(),
        fs::read(b.join("manifest.json")).unwrap(),
        "manifest.json must be byte-identical across repacks (no timestamps)"
    );
    fs::remove_dir_all(&a).ok();
    fs::remove_dir_all(&b).ok();
}

/// The verify refusal faces: pristine passes; a flipped byte, a missing
/// file, an unlisted file each fail with the typed banner and exit 1.
#[test]
fn verify_refuses_tamper_missing_and_unlisted() {
    let dir = make_tree("ver");
    let (code, _out, err) = run(&["pack", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "pack failed: {err}");

    // pristine: verify OK
    let (code, out, err) = run(&["verify", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "pristine verify failed: {err}");
    assert!(out.contains("verify OK"), "pristine verify print (stdout: {out})");

    // tampered byte: HASH MISMATCH, exit 1
    let victim = dir.join("a/layer.bin");
    let mut bytes = fs::read(&victim).unwrap();
    bytes[0] ^= 0xFF;
    fs::write(&victim, &bytes).unwrap();
    let (code, _, err) = run(&["verify", dir.to_str().unwrap()]);
    assert_eq!(code, 1, "a tampered file must fail verify");
    assert!(err.contains("HASH MISMATCH"), "typed banner (stderr: {err})");
    // restore
    bytes[0] ^= 0xFF;
    fs::write(&victim, &bytes).unwrap();

    // missing file: MISSING on disk, exit 1
    fs::remove_file(dir.join("mid")).unwrap();
    let (code, _, err) = run(&["verify", dir.to_str().unwrap()]);
    assert_eq!(code, 1, "a missing file must fail verify");
    assert!(err.contains("MISSING on disk"), "typed banner (stderr: {err})");
    fs::write(dir.join("mid"), vec![0xD3; 7]).unwrap();

    // unlisted file: UNLISTED file, exit 1
    fs::write(dir.join("stowaway.bin"), vec![0xEE; 16]).unwrap();
    let (code, _, err) = run(&["verify", dir.to_str().unwrap()]);
    assert_eq!(code, 1, "an unlisted file must fail verify");
    assert!(err.contains("UNLISTED file"), "typed banner (stderr: {err})");
    fs::remove_file(dir.join("stowaway.bin")).unwrap();

    // and clean again
    let (code, _, err) = run(&["verify", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "restored tree must verify: {err}");
    fs::remove_dir_all(&dir).ok();
}

/// PIN 5 — the 052cbca detection face: ANY post-pack edit to SHA256SUMS
/// (duplicate line, reordered lines, edited digest) breaks sha256(sums) and
/// is detectable offline against the manifest's anchor field — the pack can
/// never silently pass a misalignment through the anchored face.
#[test]
fn sums_edits_are_detectable_through_the_anchor_digest() {
    let dir = make_tree("dup");
    let (code, _, err) = run(&["pack", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "pack failed: {err}");
    let anchor = manifest(&dir)["sha256sums_sha256"].as_str().expect("anchor").to_string();

    // duplicate a line — the 052cbca misalignment shape
    let sums = fs::read_to_string(dir.join("SHA256SUMS")).unwrap();
    let first_line = sums.lines().next().expect("non-empty sums").to_string();
    fs::write(dir.join("SHA256SUMS"), format!("{sums}{first_line}\n")).unwrap();
    let edited = sha256_file(&dir.join("SHA256SUMS"));
    assert_ne!(
        edited, anchor,
        "a duplicated sums line must change the anchor digest (detectable)"
    );

    // reorder lines — the other misalignment shape
    let mut lines: Vec<&str> = sums.lines().collect();
    lines.reverse();
    fs::write(dir.join("SHA256SUMS"), lines.join("\n") + "\n").unwrap();
    assert_ne!(
        sha256_file(&dir.join("SHA256SUMS")),
        anchor,
        "a reordered sums file must change the anchor digest (detectable)"
    );

    // a single edited digest character — the subtle corruption shape
    let mut lines: Vec<String> = sums.lines().map(String::from).collect();
    let last = lines.len() - 1;
    let ch = if lines[last].starts_with('a') { 'b' } else { 'a' };
    lines[last].replace_range(0..1, &ch.to_string());
    fs::write(dir.join("SHA256SUMS"), lines.join("\n") + "\n").unwrap();
    assert_ne!(
        sha256_file(&dir.join("SHA256SUMS")),
        anchor,
        "an edited digest must change the anchor digest (detectable)"
    );
    fs::remove_dir_all(&dir).ok();
}

/// The metadata exclusion pins: pre-placed metadata files are hashed by
/// nobody and listed by no face; pack ignores them and verify does not
/// demand them.
#[test]
fn metadata_files_are_excluded_from_both_faces() {
    let dir = make_tree("meta");
    // pre-place every metadata name BEFORE pack (chunks.json/release-manifest
    // belong to dist but the pack face must exclude them regardless)
    fs::write(dir.join("chunks.json"), b"{\"files\":[]}").unwrap();
    fs::write(dir.join("release-manifest.json"), b"{\"stub\":true}").unwrap();
    let (code, out, err) = run(&["pack", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "pack failed: {err}");
    assert!(out.contains("packed 5 files"), "only the 5 payload files pack (stdout: {out})");

    let disk = walk(&dir);
    let sums = sums_lines(&dir);
    let sums_paths: Vec<&str> = sums.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(sums_paths, disk.iter().map(String::as_str).collect::<Vec<_>>());
    for m in METADATA {
        assert!(
            !sums_paths.contains(&m),
            "metadata {m} must never be listed in SHA256SUMS"
        );
    }
    // verify passes with the metadata files present (they are not "unlisted")
    let (code, _, err) = run(&["verify", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "verify must not demand metadata files: {err}");
    fs::remove_dir_all(&dir).ok();
}
