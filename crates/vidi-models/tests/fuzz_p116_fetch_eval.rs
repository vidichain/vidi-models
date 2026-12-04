// Copyright 2026 The VIDI Project Authors
// SPDX-License-Identifier: Apache-2.0
// Licensed under the Apache License, Version 2.0 — see the LICENSE file
// shipped alongside this crate. You may not use this file except in
// compliance with the License.
//! 34zP116 — hostile-input fuzz faces for the fetch/eval inbound surface of
//! vidi-models, per the four-repo fuzz census: the verify face was pinned by
//! 34zP77/P79, but the fetch chunk-table face, the HTTP client face and the
//! eval manifest face had never seen a hostile corpus. Faces covered:
//!   ① fetch spec / --chunk / chunks.json entry gates (main.rs cmd_fetch)
//!   ② HTTP client against hostile responses (http_get_range)
//!   ③ eval manifest gates (weights.index / freqs_q / sqrt_hd_bits) and
//!     the dataset seed-line gate (parse_seed_line)
//!   ④ bad SHA256SUMS line shape (cmd_verify split_once face)
//! Discipline: typed-never-panics — hostile input lands as a labeled die
//! line with exit 1, a typed Err, or an honest refusal; where the current
//! face is a PANIC it is pinned loudly as a FINDING for a ruling, never
//! blessed quietly. LCG corpora carry fixed seeds: one run is
//! representative (C-lane rule).

use sha2::{Digest, Sha256};
use std::io::{Read as _, Write as _};

fn run_bin(args: &[&str]) -> (i32, String, String) {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_vidi-models"))
        .args(args)
        .output()
        .expect("spawn vidi-models");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn tmp_dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("p116models-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("tmp dir");
    d
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn sha256(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}

// ---- ① fetch: spec / --chunk / chunks.json entry gates -------------------

#[test]
fn fetch_spec_chunk_and_chunksjson_gates_die_typed() {
    // missing <dir> argument is the usage face, exit 2
    let (code, _, err) = run_bin(&["fetch"]);
    assert_eq!(code, 2, "missing out dir is the usage face");
    assert!(err.contains("missing <dir> argument"), "got: {err}");

    let dir = tmp_dir("spec");

    // hostile specs: neither dir: nor http:// — typed die, exit 1
    for spec in ["ftp://host/x", "dir", "HTTPS://host/", ""] {
        let out = dir.join("out1");
        let (code, _, err) = run_bin(&["fetch", spec, out.to_string_lossy().as_ref()]);
        assert_eq!(code, 1, "spec {spec:?} must die typed");
        assert!(
            err.contains("spec must be dir:<path> or http://"),
            "spec {spec:?}: {err}"
        );
    }

    // --chunk gate: missing value and non-numeric both die by name
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    let out = dir.join("out2");
    let (code, _, err) = run_bin(&["fetch", &format!("dir:{}", src.to_string_lossy()), out.to_string_lossy().as_ref(), "--chunk"]);
    assert_eq!(code, 1);
    assert!(err.contains("--chunk needs a byte count"), "got: {err}");
    let (code, _, err) = run_bin(&["fetch", &format!("dir:{}", src.to_string_lossy()), out.to_string_lossy().as_ref(), "--chunk", "abc"]);
    assert_eq!(code, 1);
    assert!(err.contains("--chunk needs a byte count"), "got: {err}");

    // --chunk mismatch against the authoritative table dies by name
    std::fs::write(src.join("chunks.json"), r#"{"chunk_size":100,"files":[]}"#).unwrap();
    let (code, _, err) = run_bin(&["fetch", &format!("dir:{}", src.to_string_lossy()), out.to_string_lossy().as_ref(), "--chunk", "999"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("--chunk 999 does not match the chunks.json chunk_size 100"),
        "got: {err}"
    );

    // chunks.json content gates, each die by name, exit 1
    let cases: Vec<(&str, &str, &str)> = vec![
        ("parse", "{not json", "chunks.json parse:"),
        ("nofiles", "{}", "chunks.json has no files array"),
        ("nopath", r#"{"chunk_size":100,"files":[{}]}"#, "chunk entry without path"),
        ("nobytes", r#"{"chunk_size":100,"files":[{"path":"a.bin"}]}"#, "a.bin: no bytes"),
        (
            "nosha",
            r#"{"chunk_size":100,"files":[{"path":"a.bin","bytes":4}]}"#,
            "a.bin: no sha256",
        ),
        (
            "nochunks",
            r#"{"chunk_size":100,"files":[{"path":"a.bin","bytes":4,"sha256":"x"}]}"#,
            "a.bin: no chunks",
        ),
    ];
    for (tag, body, needle) in cases {
        std::fs::write(src.join("chunks.json"), body).unwrap();
        let out = dir.join(format!("out-{tag}"));
        let (code, _, err) = run_bin(&["fetch", &format!("dir:{}", src.to_string_lossy()), out.to_string_lossy().as_ref()]);
        assert_eq!(code, 1, "case {tag} must die typed");
        assert!(err.contains(needle), "case {tag}: wanted {needle:?} in {err}");
    }

    // junk chunk FIELDS (off/len/sha256 with wrong types) fall back to the
    // silent defaults (0/0/"") — and the hash-driven gate turns that into a
    // loud corrupt-in-transit death, never a silent skip: the resume face
    // accepts a chunk only when its bytes hash to the table entry. (The
    // source file must exist: the fetch reads the real bytes.)
    std::fs::write(src.join("a.bin"), b"abcd").unwrap();
    std::fs::write(src.join("chunks.json"),
        r#"{"chunk_size":100,"files":[{"path":"a.bin","bytes":4,"sha256":"deadbeef","chunks":[{"off":"x","len":null,"sha256":""}]}]}"#).unwrap();
    let out = dir.join("out-junk");
    let (code, _, err) = run_bin(&["fetch", &format!("dir:{}", src.to_string_lossy()), out.to_string_lossy().as_ref()]);
    assert_eq!(code, 1, "junk chunk fields must die on the hash gate");
    assert!(
        err.contains("corrupt in transit"),
        "silent defaults must be neutralized by the hash gate: {err}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

// ---- ② HTTP client against hostile responses ------------------------------

/// One-shot fake HTTP server answering `responses` in order (a request is
/// read crudely, the canned bytes go out, the connection drops — the client
/// reads to EOF).
fn fake_server(responses: Vec<Vec<u8>>) -> u16 {
    use std::net::TcpListener;
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for resp in responses {
            let (mut s, _) = match l.accept() {
                Ok(x) => x,
                Err(_) => return,
            };
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf);
            let _ = s.write_all(&resp);
            // dropping s closes the socket: the client's read_to_end sees EOF
        }
    });
    port
}

fn http_ok(body: &str) -> Vec<u8> {
    format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body)
        .into_bytes()
}

#[test]
fn http_hostile_responses_die_typed() {
    let dir = tmp_dir("http");
    let out = dir.join("out");

    // (a) no header terminator: raw garbage, connection closes
    let port = fake_server(vec![b"garbage, not http at all\n".to_vec()]);
    let (code, _, err) = run_bin(&["fetch", &format!("http://127.0.0.1:{port}/"), out.to_string_lossy().as_ref()]);
    assert_eq!(code, 1);
    assert!(err.contains("chunks.json: no header terminator"), "got: {err}");

    // (b) junk status line: the code slot does not parse as u16
    let port = fake_server(vec![b"HTTP/1.1 junk status\r\n\r\n".to_vec()]);
    let (code, _, err) = run_bin(&["fetch", &format!("http://127.0.0.1:{port}/"), out.to_string_lossy().as_ref()]);
    assert_eq!(code, 1);
    assert!(err.contains("chunks.json: bad status line"), "got: {err}");

    // (c) honest HTTP, wrong code: 404 named with the path
    let port = fake_server(vec![b"HTTP/1.1 404 Not Found\r\n\r\n".to_vec()]);
    let (code, _, err) = run_bin(&["fetch", &format!("http://127.0.0.1:{port}/"), out.to_string_lossy().as_ref()]);
    assert_eq!(code, 1);
    assert!(err.contains("HTTP 404 for /chunks.json"), "got: {err}");

    // (d) 200 with a short chunk body: the range-length gate fires by name.
    // The server must first serve a VALID chunks.json (chunk table:
    // one file, one 10-byte chunk), then answer the chunk request short.
    let blob = b"aaaaaaaaaa"; // 10 bytes
    let csha = sha256(blob);
    let cj = format!(
        r#"{{"chunk_size":100,"files":[{{"path":"a.bin","bytes":10,"sha256":"{csha}","chunks":[{{"off":0,"len":10,"sha256":"{csha}"}}]}}]}}"#
    );
    let port = fake_server(vec![http_ok(&cj), b"HTTP/1.1 200 OK\r\n\r\nXXXXX".to_vec()]);
    let (code, _, err) = run_bin(&["fetch", &format!("http://127.0.0.1:{port}/"), out.to_string_lossy().as_ref()]);
    assert_eq!(code, 1);
    assert!(err.contains("a.bin: range 0+10: got 5 bytes"), "got: {err}");

    let _ = std::fs::remove_dir_all(&dir);
}

// ---- ③ eval manifest gates + dataset seed-line gate -----------------------

/// Minimal eval pack skeleton: empty weights file + a manifest with the
/// given JSON text + an empty dataset. The gates under test all fire before
/// any tensor work.
fn eval_pack(tag: &str, manifest: &str, dataset: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = tmp_dir(tag);
    let pack = dir.join("pack");
    std::fs::create_dir_all(&pack).unwrap();
    std::fs::write(pack.join("weights.float32.bin"), b"").unwrap();
    std::fs::write(pack.join("manifest.json"), manifest).unwrap();
    let ds = dir.join("dataset.txt");
    std::fs::write(&ds, dataset).unwrap();
    (pack, ds)
}

fn run_eval(pack: &std::path::Path, ds: &std::path::Path) -> (i32, String, String) {
    run_bin(&["eval", pack.to_string_lossy().as_ref(), ds.to_string_lossy().as_ref()])
}

#[test]
fn eval_manifest_gates_die_typed() {
    // weights.index missing -> named gate
    let (pack, ds) = eval_pack("ev1", r#"{"tied":false}"#, "1\n");
    let (code, _, err) = run_eval(&pack, &ds);
    assert_eq!(code, 1);
    assert!(err.contains("manifest weights.index"), "got: {err}");

    // weights file missing (index present but empty still opens the file)
    let dir = tmp_dir("ev2");
    let pack = dir.join("pack");
    std::fs::create_dir_all(&pack).unwrap();
    std::fs::write(pack.join("manifest.json"), r#"{"weights":{"index":{}},"freqs_q":[]}"#).unwrap();
    let ds = dir.join("ds.txt");
    std::fs::write(&ds, "1\n").unwrap();
    let (code, _, err) = run_eval(&pack, &ds);
    assert_eq!(code, 1);
    assert!(err.contains("open weights:"), "got: {err}");

    // freqs_q missing -> named gate (weights file exists this time)
    let (pack, ds) = eval_pack(
        "ev3",
        r#"{"weights":{"index":{}}}"#,
        "1\n",
    );
    std::fs::write(pack.join("weights.float32.bin"), b"").unwrap();
    let (code, _, err) = run_eval(&pack, &ds);
    assert_eq!(code, 1);
    assert!(err.contains("manifest freqs_q"), "got: {err}");

    // sqrt_hd_bits missing -> named gate
    let (pack, ds) = eval_pack(
        "ev4",
        r#"{"weights":{"index":{}},"freqs_q":[]}"#,
        "1\n",
    );
    let (code, _, err) = run_eval(&pack, &ds);
    assert_eq!(code, 1);
    assert!(err.contains("manifest sqrt_hd_bits"), "got: {err}");

    // even-length but wrong byte count -> the length gate, typed
    let (pack, ds) = eval_pack(
        "ev5",
        r#"{"weights":{"index":{}},"freqs_q":[],"sqrt_hd_bits":"0102"}"#,
        "1\n",
    );
    let (code, _, err) = run_eval(&pack, &ds);
    assert_eq!(code, 1);
    assert!(err.contains("sqrt_hd_bits length"), "got: {err}");
}

#[test]
fn sqrt_hd_bits_hostile_shapes_their_actual_faces() {
    // Census face, pinned precisely (34zP116): the sqrt_hd_bits decode
    // slices the manifest STRING by bytes — `&hexs[2k..2k+2]` — and the two
    // hostile shapes land on DIFFERENT faces:
    //   - odd ASCII length: every slice stays on a char boundary, the
    //     non-hex bytes fall to unwrap_or(0), and the byte-count gate dies
    //     typed ("sqrt_hd_bits length", exit 1).
    //   - MULTIBYTE value: the byte index 2k lands inside a multi-byte char
    //     (a non-boundary) and the string slice PANICS — exit 101. Found by
    //     this census; pinned LOUDLY as the current face, fix pending a
    //     ruling (tests-only unit).
    let (pack, ds) = eval_pack(
        "evsq-odd",
        r#"{"weights":{"index":{}},"freqs_q":[],"sqrt_hd_bits":"xyz"}"#,
        "1\n",
    );
    let (code, _, err) = run_eval(&pack, &ds);
    assert_eq!(code, 1, "odd ASCII length dies typed at the length gate");
    assert!(err.contains("sqrt_hd_bits length"), "got: {err}");

    let (pack, ds) = eval_pack(
        "evsq-mb",
        r#"{"weights":{"index":{}},"freqs_q":[],"sqrt_hd_bits":"中"}"#,
        "1\n",
    );
    let (code, _, _) = run_eval(&pack, &ds);
    assert_eq!(
        code, 101,
        "FINDING: a multibyte sqrt_hd_bits currently panics (non-boundary byte slice), got exit {code}"
    );
}

#[test]
fn eval_dataset_seed_line_gate_die_typed() {
    // past the manifest gates (tied model: no lm_head gate; empty index,
    // empty freqs, an 8-byte sqrt_hd_bits): a hostile seed line dies by
    // name before any forward pass
    let (pack, ds) = eval_pack(
        "evseed",
        r#"{"tied":true,"weights":{"index":{}},"freqs_q":[],"sqrt_hd_bits":"0000000000000000"}"#,
        "zzz\n",
    );
    let (code, _, err) = run_eval(&pack, &ds);
    assert_eq!(code, 1);
    assert!(
        err.contains(r#"eval seed line: not 64-hex and not a u64: "zzz""#),
        "got: {err}"
    );
}

// ---- ④ bad SHA256SUMS line shape ------------------------------------------

#[test]
fn bad_sums_line_shape_dies_typed() {
    let dir = tmp_dir("sums");
    // a line with NO two-space separator: split_once fails, die names the line
    std::fs::write(dir.join("SHA256SUMS"), "nothex nospace\n").unwrap();
    let (code, _, err) = run_bin(&["verify", dir.to_string_lossy().as_ref()]);
    assert_eq!(code, 1);
    assert!(err.contains("bad SHA256SUMS line: nothex nospace"), "got: {err}");

    // single-space separator is also refused (the format is `<hex>  <path>`)
    std::fs::write(dir.join("SHA256SUMS"), format!("{}  x\n{} x\n", sha256(b"a"), sha256(b"b"))).unwrap();
    let (code, _, err) = run_bin(&["verify", dir.to_string_lossy().as_ref()]);
    assert_eq!(code, 1);
    assert!(err.contains("bad SHA256SUMS line:"), "got: {err}");

    let _ = std::fs::remove_dir_all(&dir);
}

// ---- dispatch face ---------------------------------------------------------

#[test]
fn unknown_command_is_the_usage_face_exit_2() {
    let (code, _, err) = run_bin(&["bogus"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("usage: vidi-models"), "got: {err}");
}
