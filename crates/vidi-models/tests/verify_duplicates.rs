// Copyright 2026 The VIDI Project Authors
// SPDX-License-Identifier: Apache-2.0
// Licensed under the Apache License, Version 2.0 — see the LICENSE file
// shipped alongside this crate.

//! 34zP79 — `vidi-models verify` must refuse tampered sum faces loudly:
//! a duplicated SHA256SUMS line (the pack was hand-edited or a pack step
//! ran twice) and a sums digest that disagrees with the release manifest
//! are both typed exit-1 banners, never a silent "matches release".
//! Process-level pins (cmd_verify is bin-private) against a freshly
//! packed fixture dir.

use std::path::{Path, PathBuf};
use std::process::Command;

fn tempdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "p79models-{}-{}",
        tag,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

fn exe() -> &'static str {
    env!("CARGO_BIN_EXE_vidi-models")
}

fn run_verify(dir: &Path) -> (std::process::ExitStatus, String, String) {
    let out = Command::new(exe())
        .arg("verify")
        .arg(dir)
        .output()
        .expect("spawn vidi-models verify");
    (
        out.status,
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn pack(dir: &Path, payloads: &[(&str, &[u8])]) {
    for (name, body) in payloads {
        std::fs::write(dir.join(name), body).unwrap();
    }
    let st = Command::new(exe())
        .arg("pack")
        .arg(dir)
        .output()
        .expect("spawn vidi-models pack");
    assert!(
        st.status.success(),
        "pack failed: {}",
        String::from_utf8_lossy(&st.stderr)
    );
}

/// Overwrite the manifest's pinned digest via serde_json parse+serialize —
/// zero pretty-format assumptions (the line-rewrite variant of this fixture
/// produced an invalid trailing comma on a foreign environment; a fixture
/// must never itself be malformed).
fn rewrite_manifest_field(dir: &Path, new_digest: &str) {
    let manifest_path = dir.join("manifest.json");
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    let mut m = manifest;
    m["sha256sums_sha256"] = serde_json::Value::String(new_digest.to_string());
    std::fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&m).unwrap() + "\n",
    )
    .unwrap();
}

/// A clean pack verifies clean — the baseline the two refusal pins stand on.
#[test]
fn clean_pack_verifies_clean() {
    let dir = tempdir("clean");
    pack(&dir, &[("payload-a.bin", b"alpha"), ("payload-b.bin", b"beta")]);
    let (status, stdout, stderr) = run_verify(&dir);
    assert!(status.success(), "clean verify must pass: {stderr}");
    assert!(stdout.contains("verify OK"), "stdout: {stdout}");
    assert!(stdout.contains("2 files match"), "stdout: {stdout}");
}

/// A duplicated SHA256SUMS line is a typed exit-1 refusal — before the fix
/// the BTreeSet dedup made repeats invisible and verify still printed
/// "matches release" (34zP77 finding).
#[test]
fn duplicate_sums_line_refused() {
    let dir = tempdir("dup");
    pack(&dir, &[("payload-a.bin", b"alpha")]);

    let sums_path = dir.join("SHA256SUMS");
    let mut sums = std::fs::read_to_string(&sums_path).unwrap();
    let first = sums.lines().next().expect("non-empty sums").to_string();
    if !sums.ends_with('\n') {
        sums.push('\n');
    }
    sums.push_str(&first); // exact duplicate line
    std::fs::write(&sums_path, &sums).unwrap();

    let (status, _stdout, stderr) = run_verify(&dir);
    assert!(!status.success(), "duplicate line must fail the verify");
    assert!(
        stderr.contains("DUPLICATE SUMS LINE"),
        "typed banner expected, stderr: {stderr}"
    );
}

/// A sums digest that disagrees with the manifest's pinned
/// `sha256sums_sha256` is a typed exit-1 refusal; a manifest without the
/// field is skip-with-note (old-pack compatibility), not a failure.
#[test]
fn sums_digest_crosscheck_faces() {
    let dir = tempdir("digest");
    pack(&dir, &[("payload-a.bin", b"alpha")]);

    // face 1: field absent (renamed) — skip-with-note, still exit 0
    let manifest_path = dir.join("manifest.json");
    let manifest = std::fs::read_to_string(&manifest_path).unwrap();
    let renamed = manifest.replace("sha256sums_sha256", "sha256sums_sha256_legacy");
    std::fs::write(&manifest_path, &renamed).unwrap();
    let (status, _stdout, stderr) = run_verify(&dir);
    assert!(
        status.success(),
        "absent field = skip-with-note, not fail: {stderr}"
    );
    assert!(
        stderr.contains("no sha256sums_sha256"),
        "note expected, stderr: {stderr}"
    );

    // face 2: field present but WRONG — typed exit-1 refusal
    // (restore the original name first — face 1 renamed it on disk)
    std::fs::write(&manifest_path, &manifest).unwrap();
    rewrite_manifest_field(&dir, &"0".repeat(64));
    let (status, _stdout, stderr) = run_verify(&dir);
    assert!(!status.success(), "wrong pinned digest must fail the verify");
    assert!(
        stderr.contains("SUMS-DIGEST MISMATCH"),
        "typed banner expected, stderr: {stderr}"
    );

    // face 3: a MALFORMED manifest is a typed parse rejection — the strict
    // parser refuses to bless a dir whose manifest is not valid JSON
    // (34zP79 rerun: this face IS the correct behavior; pin it explicitly).
    std::fs::write(&manifest_path, "{ not json at all").unwrap();
    let (status, _stdout, stderr) = run_verify(&dir);
    assert!(!status.success(), "malformed manifest must fail the verify");
    assert!(
        stderr.contains("parse manifest"),
        "typed parse-rejection banner expected, stderr: {stderr}"
    );
}
