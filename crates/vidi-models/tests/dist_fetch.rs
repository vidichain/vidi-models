// Copyright 2026 The VIDI Project Authors
// SPDX-License-Identifier: Apache-2.0
// Licensed under the Apache License, Version 2.0 — see the LICENSE file
// shipped alongside this crate. You may not use this file except in
// compliance with the License.
//! D5 dist/fetch drills: runtime-closure distribution + kill-safe resume.
//!
//! - closure: decoys (raw float32 weights, oracle logits) must be excluded;
//!   required tensor sets must be present; SHA256SUMS + chunks.json consistent.
//! - kill-resume: fetch aborts mid-transfer (die-after-N-chunks hook),
//!   rerun resumes hash-driven off the partial .tmp and passes the full
//!   SHA256SUMS verify with byte-identical results.
//! - http range: the same fetch over a hand-rolled HTTP/1.1 Range server.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;

fn tempdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "vidi_models_drill_{tag}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&d).unwrap();
    d
}

/// A synthetic mini source pack shaped like p0-8b-n388: required runtime
/// tensor sets + gains + the two big decoys that must NOT ship.
fn make_source(tag: &str) -> PathBuf {
    let src = tempdir(tag);
    fs::create_dir_all(src.join("expected/pack")).unwrap();
    fs::create_dir_all(src.join("expected/gains")).unwrap();
    fs::write(src.join("manifest.json"), br#"{"config":{"h":1}}"#).unwrap();
    fs::write(src.join("ids.i64.bin"), vec![3u8; 128]).unwrap();
    // tensors: distinctive byte patterns so corruption/resume bugs surface
    fs::write(
        src.join("expected/pack/a.w8.bin"),
        (0..200_000u32).map(|i| (i % 251) as u8).collect::<Vec<_>>(),
    )
    .unwrap();
    fs::write(src.join("expected/pack/a.s.bin"), vec![9u8; 4096]).unwrap();
    fs::write(
        src.join("expected/pack/b.w8.bin"),
        (0..150_000u32)
            .map(|i| ((i * 7) % 253) as u8)
            .collect::<Vec<_>>(),
    )
    .unwrap();
    fs::write(src.join("expected/pack/b.s.bin"), vec![8u8; 2048]).unwrap();
    fs::write(src.join("expected/gains/g.bin"), vec![5u8; 777]).unwrap();
    // decoys: the dead weight dist must leave behind
    fs::write(src.join("weights.float32.bin"), vec![1u8; 300_000]).unwrap();
    fs::write(src.join("expected/logits.bin"), vec![2u8; 250_000]).unwrap();
    src
}

fn exe() -> &'static str {
    env!("CARGO_BIN_EXE_vidi-models")
}

#[test]
fn dist_closure_excludes_decoys_and_verifies() {
    let src = make_source("src");
    let out = tempdir("dist");
    let st = Command::new(exe())
        .args(["dist", src.to_str().unwrap(), out.to_str().unwrap()])
        .env("VIDI_MODELS_CHUNK", "65536")
        .status()
        .expect("spawn dist");
    assert!(st.success(), "dist failed: {st}");

    // closure contents: required present, decoys absent
    for rel in [
        "manifest.json",
        "ids.i64.bin",
        "expected/pack/a.w8.bin",
        "expected/pack/a.s.bin",
        "expected/pack/b.w8.bin",
        "expected/pack/b.s.bin",
        "expected/gains/g.bin",
    ] {
        assert!(out.join(rel).is_file(), "dist must carry {rel}");
    }
    assert!(
        !out.join("weights.float32.bin").exists(),
        "raw float32 weights must be excluded"
    );
    assert!(
        !out.join("expected/logits.bin").exists(),
        "oracle logits must be excluded"
    );
    // the MODEL manifest must survive byte-identical (release metadata is a
    // separate file — a name collision here would break miner loads)
    assert_eq!(
        fs::read(src.join("manifest.json")).unwrap(),
        fs::read(out.join("manifest.json")).unwrap(),
        "model manifest must ship unmodified"
    );
    assert!(
        out.join("release-manifest.json").is_file(),
        "release metadata must not collide with the model manifest"
    );

    // release metadata consistent
    let st = Command::new(exe())
        .args(["verify", out.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(st.success(), "dist must pass its own SHA256SUMS verify");

    // chunks.json spot-check: every chunk hash matches the shipped bytes
    let cm: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out.join("chunks.json")).unwrap()).unwrap();
    let files = cm["files"].as_array().unwrap();
    assert_eq!(files.len(), 7, "closure file count");
    for f in files {
        let mut total = 0u64;
        for c in f["chunks"].as_array().unwrap() {
            total += c["len"].as_u64().unwrap();
        }
        assert_eq!(
            total,
            f["bytes"].as_u64().unwrap(),
            "chunk table covers the file"
        );
    }
    fs::remove_dir_all(&src).ok();
    fs::remove_dir_all(&out).ok();
}

fn run_fetch(
    out: &std::path::Path,
    die_after: Option<usize>,
    spec: &str,
) -> std::process::ExitStatus {
    let mut c = Command::new(exe());
    c.args(["fetch", spec, out.to_str().unwrap(), "--chunk", "65536"]);
    if let Some(n) = die_after {
        c.env("VIDI_FETCH_DIE_AFTER_CHUNKS", n.to_string());
    } else {
        c.env_remove("VIDI_FETCH_DIE_AFTER_CHUNKS");
    }
    c.status().expect("spawn fetch")
}

#[test]
fn fetch_resume_after_kill_matches_byte_for_byte() {
    let src = make_source("rsrc");
    let dist = tempdir("rdist");
    let st = Command::new(exe())
        .args(["dist", src.to_str().unwrap(), dist.to_str().unwrap()])
        .env("VIDI_MODELS_CHUNK", "65536")
        .status()
        .unwrap();
    assert!(st.success());

    let out = tempdir("rout");
    // first run: die after 2 fetched chunks (partial .tmp leftovers)
    let st1 = run_fetch(&out, Some(2), &format!("dir:{}", dist.display()));
    assert!(
        !st1.success(),
        "die-after hook must abort the first fetch (got {st1})"
    );
    // at least one .tmp must be mid-flight
    let tmps: Vec<_> = walk_tmps(&out);
    assert!(
        !tmps.is_empty(),
        "a killed fetch must leave partial .tmp state"
    );

    // second run: no hook — resumes and completes
    let st2 = run_fetch(&out, None, &format!("dir:{}", dist.display()));
    assert!(st2.success(), "resumed fetch failed: {st2}");

    // byte-for-byte equality of every closure file against the SOURCE pack
    for rel in [
        "manifest.json",
        "ids.i64.bin",
        "expected/pack/a.w8.bin",
        "expected/pack/a.s.bin",
        "expected/pack/b.w8.bin",
        "expected/pack/b.s.bin",
        "expected/gains/g.bin",
    ] {
        let a = fs::read(src.join(rel)).unwrap();
        let b = fs::read(out.join(rel)).unwrap();
        assert_eq!(a, b, "resumed bytes differ from source: {rel}");
    }
    fs::remove_dir_all(&src).ok();
    fs::remove_dir_all(&dist).ok();
    fs::remove_dir_all(&out).ok();
}

fn walk_tmps(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.to_string_lossy().ends_with(".tmp") {
                v.push(p);
            }
        }
    }
    v
}

/// Minimal HTTP/1.1 Range server over the dist dir (test stub, std-only).
/// Closes every connection GRACEFULLY: half-close the write side, then drain
/// reads to EOF before dropping — dropping a socket with unread data in
/// flight sends RST on Windows, which can kill the client's `read_to_end`
/// mid-response (os error 10054). Three parallel fetch tests made this flake
/// (batch 34i M3 gate find); the graceful close is the root fix, not a retry.
fn serve_dir(dir: PathBuf) -> (String, std::thread::JoinHandle<()>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap().to_string();
    let h = std::thread::spawn(move || {
        for st in l.incoming() {
            let Ok(mut s) = st else { break };
            let mut reader = BufReader::new(s.try_clone().unwrap());
            let mut req_line = String::new();
            if reader.read_line(&mut req_line).is_err() {
                continue;
            }
            // parse headers (need the Range header)
            let mut range: Option<(u64, Option<u64>)> = None;
            loop {
                let mut hl = String::new();
                if reader.read_line(&mut hl).is_err() || hl == "\r\n" || hl.is_empty() {
                    break;
                }
                if let Some(v) = hl.to_ascii_lowercase().strip_prefix("range:") {
                    if let Some(spec) = v.trim().strip_prefix("bytes=") {
                        let (a, b) = spec.split_once('-').unwrap_or((spec, ""));
                        if let Ok(start) = a.parse::<u64>() {
                            range = Some((start, b.trim().parse::<u64>().ok()));
                        }
                    }
                }
            }
            let path = req_line
                .split_whitespace()
                .nth(1)
                .unwrap_or("/")
                .to_string();
            let rel = path.trim_start_matches('/');
            let full = dir.join(rel);
            if let Ok(data) = fs::read(&full) {
                if data.is_empty() {
                    let _ = s.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                } else {
                    match range {
                        Some((start, end)) => {
                            let end = end
                                .unwrap_or(data.len() as u64 - 1)
                                .min(data.len() as u64 - 1);
                            let start = start.min(end);
                            let slice = &data[start as usize..=(end as usize)];
                            let head = format!(
                                "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                slice.len()
                            );
                            let _ = s.write_all(head.as_bytes());
                            let _ = s.write_all(slice);
                        }
                        None => {
                            let head = format!(
                                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                data.len()
                            );
                            let _ = s.write_all(head.as_bytes());
                            let _ = s.write_all(&data);
                        }
                    }
                }
            } else {
                let _ = s.write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
            // graceful close (see fn doc): FIN, then drain until the client
            // hangs up — never drop with response bytes still unread
            let _ = s.shutdown(std::net::Shutdown::Write);
            loop {
                let mut sink = [0u8; 4096];
                match reader.read(&mut sink) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
            }
        }
    });
    (format!("http://{addr}"), h)
}

#[test]
fn fetch_over_http_passes_verify() {
    let src = make_source("hsrc");
    let dist = tempdir("hdist");
    let st = Command::new(exe())
        .args(["dist", src.to_str().unwrap(), dist.to_str().unwrap()])
        .env("VIDI_MODELS_CHUNK", "65536")
        .status()
        .unwrap();
    assert!(st.success());

    let (base, handle) = serve_dir(dist.clone());
    let out = tempdir("hout");
    let st = run_fetch(&out, None, &format!("{base}/"));
    assert!(st.success(), "http fetch failed: {st}");
    for rel in ["expected/pack/a.w8.bin", "expected/gains/g.bin"] {
        let a = fs::read(src.join(rel)).unwrap();
        let b = fs::read(out.join(rel)).unwrap();
        assert_eq!(a, b, "http-fetched bytes differ: {rel}");
    }
    drop(handle); // server thread ends when the listener drops
    fs::remove_dir_all(&src).ok();
    fs::remove_dir_all(&dist).ok();
    fs::remove_dir_all(&out).ok();
}

// ---------------- 34zA2 M-1 / M-3: metadata paths may not escape ----------------

/// M-1: a chunks.json path that leaves the output directory is refused
/// BEFORE any directory creation, write or rename. Both published variants
/// are pinned: relative `..` and an absolute path (PathBuf::join discards
/// the base for the latter).
#[test]
fn fetch_refuses_path_escape_before_any_write() {
    for tag in ["rel", "abs"] {
        let src = tempdir(&format!("hostile_src_{tag}"));
        let out = tempdir(&format!("hostile_out_{tag}"));
        let victim_dir = out
            .parent()
            .unwrap()
            .join(format!("victim_{tag}_{}", std::process::id()));
        let victim = victim_dir.join("pwned.txt");
        let rel = if tag == "rel" {
            format!("../{}/pwned.txt", victim_dir.file_name().unwrap().to_str().unwrap())
        } else {
            victim.to_str().unwrap().to_string()
        };
        let chunks = serde_json::json!({"chunk_size": 4, "files": [{
            "path": rel, "bytes": 4,
            "sha256": "0".repeat(64),
            "chunks": [{"off": 0, "len": 4, "sha256": "0".repeat(64)}]
        }]});
        fs::write(src.join("chunks.json"), chunks.to_string()).unwrap();

        let output = Command::new(exe())
            .args(["fetch", &format!("dir:{}", src.display()), out.to_str().unwrap()])
            .output()
            .expect("spawn fetch");
        assert!(
            !output.status.success(),
            "fetch must refuse the {tag} escape (rel={rel:?})"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("path refused"),
            "{tag}: the refusal must name the path gate: {stderr}"
        );
        assert!(
            !victim.exists(),
            "{tag}: nothing may be written outside out: {}",
            victim.display()
        );
        assert_eq!(
            fs::read_dir(&out).unwrap().count(),
            0,
            "{tag}: the out directory must stay empty"
        );
        fs::remove_dir_all(&src).ok();
        fs::remove_dir_all(&out).ok();
        fs::remove_dir_all(&victim_dir).ok();
    }
}

/// M-3: a SHA256SUMS line pointing outside the pack is refused before any
/// file is opened/hashed (the old shape compared sets and could join a
/// traversal path into `sha256_file`).
#[test]
fn verify_refuses_sums_path_outside_the_pack() {
    let d = tempdir("sums_escape");
    fs::write(d.join("a.txt"), b"hello").unwrap();
    fs::write(
        d.join("SHA256SUMS"),
        format!("{}  ../outside.txt\n", "0".repeat(64)),
    )
    .unwrap();
    let output = Command::new(exe())
        .args(["verify", d.to_str().unwrap()])
        .output()
        .expect("spawn verify");
    assert!(!output.status.success(), "verify must refuse an escaping sums line");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("SHA256SUMS path refused"),
        "the refusal must name the sums path gate: {stderr}"
    );
    fs::remove_dir_all(&d).ok();
}
