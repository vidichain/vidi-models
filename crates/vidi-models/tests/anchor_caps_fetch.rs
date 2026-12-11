// Copyright 2026 The VIDI Project Authors
// SPDX-License-Identifier: Apache-2.0
// Licensed under the Apache License, Version 2.0 — see the LICENSE file
// shipped alongside this crate. You may not use this file except in
// compliance with the License.
//! 34zA2 单17 regressions: the models anchor face (M-2), the eval tensor
//! cap/checked arithmetic (M-4) and the pre-open .tmp symlink refusal (M-6).
//!
//! M-2: verify/fetch only prove self-consistency; the SHA256SUMS digest is
//! checked against an anchor obtained OUTSIDE the fetch channel
//! (`--anchor`/VIDI_MODELS_ANCHOR or a node answer). Without one the output
//! says UNANCHORED explicitly and never claims a chain-verified receipt.
//! Covered: unanchored declaration, explicit correct/wrong anchor, an
//! unreachable node degrading loudly, and a scripted node serving
//! correct/wrong/absent `models_anchor`.
//!
//! M-4: a hostile manifest `count` dies typed before any allocation
//! (overflow, cap, file-window, shape/count mismatch).
//!
//! M-6: a pre-planted symlink at `<out>/<rel>.tmp` is refused BEFORE any
//! create/truncate — the external target is never touched.
//!
//! Every process spawned is this crate's own binary; scripted nodes are
//! local loopback listeners with bounded accept loops.

use sha2::{Digest, Sha256};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

fn run_bin(args: &[&str]) -> (i32, String, String) {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_vidi-models"))
        .args(args)
        .env_remove("VIDI_MODELS_ANCHOR")
        .output()
        .expect("spawn vidi-models");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn tempdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "p17models-{}-{}-{}",
        std::process::id(),
        tag,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).expect("tmp dir");
    d
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A signed-off pack produced by `pack`: a single file + SHA256SUMS + the
/// manifest. Returns the dir and the SHA256SUMS digest (the anchor value).
fn packed_dir(tag: &str) -> (PathBuf, String) {
    let d = tempdir(tag);
    fs::write(d.join("model.bin"), b"hello-anchor").unwrap();
    let (code, _out, err) = run_bin(&["pack", d.to_str().unwrap()]);
    assert_eq!(code, 0, "pack: {err}");
    let sums = fs::read(d.join("SHA256SUMS")).unwrap();
    let digest = hex(&Sha256::digest(&sums));
    (d, digest)
}

/// A minimal but fetchable dist source: content + SHA256SUMS + release
/// manifest + chunks.json (single chunk).
fn manual_source(tag: &str, name: &str, content: &[u8]) -> PathBuf {
    let src = tempdir(tag);
    fs::write(src.join(name), content).unwrap();
    let h = hex(&Sha256::digest(content));
    fs::write(src.join("SHA256SUMS"), format!("{h}  {name}\n")).unwrap();
    fs::write(src.join("release-manifest.json"), b"{}").unwrap();
    let chunks = serde_json::json!({
        "chunk_size": content.len() as u64,
        "files": [{
            "path": name,
            "bytes": content.len() as u64,
            "sha256": h,
            "chunks": [{"off": 0u64, "len": content.len() as u64, "sha256": h}],
        }]
    });
    fs::write(src.join("chunks.json"), chunks.to_string()).unwrap();
    src
}

fn sums_digest(src: &Path) -> String {
    hex(&Sha256::digest(fs::read(src.join("SHA256SUMS")).unwrap()))
}

/// A scripted node: every connection drains one request line and answers
/// `answer`, bounded to four connections.
fn scripted_status_node(answer: serde_json::Value) -> String {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = l.local_addr().expect("addr").to_string();
    std::thread::spawn(move || {
        for _ in 0..4 {
            let Ok((mut s, _)) = l.accept() else { break };
            let mut line = String::new();
            let mut r = BufReader::new(&s);
            let _ = r.read_line(&mut line);
            let _ = s.write_all(format!("{answer}\n").as_bytes());
            let _ = s.flush();
        }
    });
    addr
}

// ---------------- M-2: the anchor face ----------------

#[test]
fn verify_without_an_anchor_says_unanchored() {
    let (d, _digest) = packed_dir("v-unanchored");
    let (code, out, err) = run_bin(&["verify", d.to_str().unwrap()]);
    assert_eq!(code, 0, "self-consistent verify still passes: {err}");
    assert!(out.contains("verify OK"), "success prefix kept: {out}");
    assert!(
        out.contains("UNANCHORED") && out.contains("no chain anchor was checked"),
        "the no-anchor face must disclose the degraded state: {out}"
    );
    assert!(
        !out.contains("verified"),
        "no bare verified claim without an anchor: {out}"
    );
}

#[test]
fn verify_checks_an_explicit_anchor() {
    let (d, digest) = packed_dir("v-anchored");
    // the correct anchor turns self-consistency into authenticity
    let (code, out, err) = run_bin(&["verify", d.to_str().unwrap(), "--anchor", &digest]);
    assert_eq!(code, 0, "anchored verify passes: {err}");
    assert!(
        out.contains("anchored via explicit --anchor") && out.contains(&digest),
        "the anchored disposition names the source and digest: {out}"
    );
    // a wrong anchor is a hard failure even though every local hash matches
    let (code, _out, err) = run_bin(&[
        "verify",
        d.to_str().unwrap(),
        "--anchor",
        &"0".repeat(64),
    ]);
    assert_eq!(code, 1, "an anchor mismatch must exit 1");
    assert!(
        err.contains("ANCHOR MISMATCH"),
        "the mismatch is named: {err}"
    );
    // a malformed anchor flag is a typed usage error
    let (code, _out, err) = run_bin(&["verify", d.to_str().unwrap(), "--anchor", "zz"]);
    assert_eq!(code, 1);
    assert!(err.contains("--anchor: expected the 64-hex"), "{err}");
}

#[test]
fn verify_node_unreachable_degrades_loudly() {
    let (d, _digest) = packed_dir("v-node-dead");
    let (code, out, err) = run_bin(&["verify", d.to_str().unwrap(), "--node", "127.0.0.1:1"]);
    assert_eq!(code, 0, "unreachable node is a degraded pass, not a failure: {err}");
    assert!(out.contains("UNANCHORED"), "{out}");
    assert!(
        out.contains("unreachable"),
        "the degraded line names the transport failure: {out}"
    );
    assert!(!out.contains("verified"), "no verified claim: {out}");
}

#[test]
fn verify_node_anchor_answers() {
    let (d, digest) = packed_dir("v-node-ok");
    // the node serves the matching anchor -> anchored
    let node = scripted_status_node(serde_json::json!({"status": {"models_anchor": digest}}));
    let (code, out, err) = run_bin(&["verify", d.to_str().unwrap(), "--node", &node]);
    assert_eq!(code, 0, "node-anchored verify passes: {err}");
    assert!(
        out.contains("anchored via node"),
        "the source is the node: {out}"
    );

    // the node serves a DIFFERENT anchor -> hard mismatch
    let node = scripted_status_node(serde_json::json!({"status": {"models_anchor": "1".repeat(64)}}));
    let (code, _out, err) = run_bin(&["verify", d.to_str().unwrap(), "--node", &node]);
    assert_eq!(code, 1, "a node anchor mismatch exits 1");
    assert!(err.contains("ANCHOR MISMATCH"), "{err}");

    // the node serves an answer without the anchor field -> explicit degraded
    let node = scripted_status_node(serde_json::json!({"status": {"tip_height": 7}}));
    let (code, out, err) = run_bin(&["verify", d.to_str().unwrap(), "--node", &node]);
    assert_eq!(code, 0, "absent anchor field degrades: {err}");
    assert!(
        out.contains("UNANCHORED") && out.contains("models_anchor"),
        "the absent field is named: {out}"
    );
}

#[test]
fn fetch_carries_the_anchor_disposition() {
    let src = manual_source("f-anchor", "a.bin", b"four");
    let digest = sums_digest(&src);

    let out1 = tempdir("f-plain");
    let (code, stdout, err) = run_bin(&[
        "fetch",
        &format!("dir:{}", src.display()),
        out1.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "fetch: {err}");
    assert!(
        stdout.contains("UNANCHORED"),
        "the fetch completion line carries the degraded declaration: {stdout}"
    );
    assert!(
        !stdout.contains("SHA256SUMS verified"),
        "the old bare claim is gone: {stdout}"
    );

    let out2 = tempdir("f-anchored");
    let (code, stdout, err) = run_bin(&[
        "fetch",
        &format!("dir:{}", src.display()),
        out2.to_str().unwrap(),
        "--anchor",
        &digest,
    ]);
    assert_eq!(code, 0, "anchored fetch: {err}");
    assert!(
        stdout.contains("anchored via explicit --anchor"),
        "the anchored disposition is carried: {stdout}"
    );
}

// ---------------- M-4: eval tensor cap ----------------

fn eval_manifest(d: &Path, count: serde_json::Value, shape: serde_json::Value) {
    let man = serde_json::json!({
        "tied": true,
        "weights": {"index": {"w": {"offset": 0u64, "count": count, "shape": shape}}},
        "freqs_q": [],
        "sqrt_hd_bits": "0000000000000000",
        "config": {"h": 1, "l": 1, "nh": 1, "kvh": 1},
    });
    fs::write(d.join("manifest.json"), man.to_string()).unwrap();
    fs::write(d.join("weights.float32.bin"), vec![0u8; 32]).unwrap();
    fs::write(d.join("seeds.txt"), b"7\n").unwrap();
}

#[test]
fn eval_tensor_count_is_capped_and_checked() {
    // u64::MAX: count*4 overflows before any allocation
    let d = tempdir("e-overflow");
    eval_manifest(&d, serde_json::json!(u64::MAX), serde_json::json!([1, 1]));
    let (code, _out, err) = run_bin(&[
        "eval",
        d.to_str().unwrap(),
        d.join("seeds.txt").to_str().unwrap(),
    ]);
    assert_eq!(code, 1, "a huge count must die typed");
    assert!(err.contains("overflows count*4"), "the overflow is named: {err}");

    // just past the per-tensor cap: refused before the allocation
    let d = tempdir("e-cap");
    let past_cap = (1u64 << 32) / 4 + 1; // 4 GiB + 4 bytes
    eval_manifest(&d, serde_json::json!(past_cap), serde_json::json!([past_cap, 1]));
    let (code, _out, err) = run_bin(&[
        "eval",
        d.to_str().unwrap(),
        d.join("seeds.txt").to_str().unwrap(),
    ]);
    assert_eq!(code, 1);
    assert!(err.contains("byte cap"), "the cap is named: {err}");

    // a small count whose window runs past the weights file: refused
    let d = tempdir("e-window");
    eval_manifest(&d, serde_json::json!(100), serde_json::json!([10, 10]));
    let (code, _out, err) = run_bin(&[
        "eval",
        d.to_str().unwrap(),
        d.join("seeds.txt").to_str().unwrap(),
    ]);
    assert_eq!(code, 1);
    assert!(
        err.contains("exceeds the weights file"),
        "the file window is named: {err}"
    );

    // shape/count disagreement: refused before the engine sees it
    let d = tempdir("e-shape");
    eval_manifest(&d, serde_json::json!(4), serde_json::json!([3, 2]));
    let (code, _out, err) = run_bin(&[
        "eval",
        d.to_str().unwrap(),
        d.join("seeds.txt").to_str().unwrap(),
    ]);
    assert_eq!(code, 1);
    assert!(
        err.contains("does not match count"),
        "the shape mismatch is named: {err}"
    );
}

// ---------------- M-6: pre-planted .tmp symlink ----------------

#[cfg(windows)]
fn plant_symlink(link: &Path, target: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(target, link)
}
#[cfg(unix)]
fn plant_symlink(link: &Path, target: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[test]
fn fetch_refuses_a_pre_planted_symlink_before_any_write() {
    let src = manual_source("m6", "a.bin", b"four");
    let out = tempdir("m6-out");
    let external = tempdir("m6-ext").join("victim.bin");
    fs::write(&external, b"DO-NOT-TOUCH").unwrap();
    let link = out.join("a.bin.tmp");
    if plant_symlink(&link, &external).is_err() {
        eprintln!("SKIP: symlink creation unavailable on this host");
        return;
    }
    let (code, _out, err) = run_bin(&[
        "fetch",
        &format!("dir:{}", src.display()),
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 1, "a pre-planted symlink is refused");
    assert!(
        err.contains("pre-existing symlink"),
        "the refusal names the symlink: {err}"
    );
    assert_eq!(
        fs::read(&external).unwrap(),
        b"DO-NOT-TOUCH",
        "the external symlink target must never be created/truncated/touched"
    );
    assert!(
        !out.join("a.bin").exists(),
        "no fetched file was renamed into place"
    );
    println!("==== 单17 REPORT [m6-symlink] external target untouched, typed refusal ====");
}
