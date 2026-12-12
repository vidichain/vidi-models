// Copyright 2026 The VIDI Project Authors
// SPDX-License-Identifier: Apache-2.0
//! Audit regression pins — the faces the adversarial audit found broken,
//! each pinned end-to-end through the real binary:
//!
//!   1. THE FLOW: pack → dist → fetch(dir:) → verify must complete on a
//!      source whose model manifest carries the pack face's sha256sums
//!      pin — the old cross-check compared the dist sums digest against
//!      the SOURCE pack's pin and died on every real fetch.
//!   2. dist sums cover manifest.json: the miner's load config must be
//!      inside the anchor's transitive coverage (it used to be pinned
//!      only by chunks.json, i.e. by the fetch channel itself).
//!   3. binary-mode SHA256SUMS (`hash *path`, what the shipped packs
//!      carry) verifies — the old parser died "bad SHA256SUMS line" on
//!      the real artifacts; and a listed manifest.json is hashed.
//!   4. pack onto a model-face dir leaves manifest.json byte-identical
//!      and lists it in the sums (the old face CLOBBERED it).
//!   5. dist src==out (and nesting) refuses typed; the source survives.
//!   6. VIDI_MODELS_CHUNK=0 refuses typed instead of spinning forever.
//!   7. hostile chunk tables (off+len past the file, huge len, malformed
//!      hash shape) die typed before any transfer.
//!   8. a filename outside the shippable shape refuses AT PACK TIME
//!      (the old producer/consumer gate mismatch wrote sums verify could
//!      never re-check).
//!
//! No network: every fetch runs over dir:. Keys/values never appear here.

use std::path::{Path, PathBuf};
use std::process::Command;

fn exe() -> &'static str {
    env!("CARGO_BIN_EXE_vidi-models")
}

fn run(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(exe())
        .args(args)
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
        "vidi_models_audit_{tag}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A source pack that looks like a REAL model pack: model-face manifest
/// (weights/config/freqs_q/tied) pinned by the pack face, plus tensors,
/// gains, and decoys the dist must leave behind.
fn make_real_source(tag: &str) -> PathBuf {
    let src = tempdir(tag);
    std::fs::create_dir_all(src.join("expected/pack")).unwrap();
    std::fs::create_dir_all(src.join("expected/gains")).unwrap();
    std::fs::write(src.join("weights.float32.bin"), b"float32-weights").unwrap();
    std::fs::write(src.join("expected/pack/t0.w8.bin"), vec![1u8; 4096]).unwrap();
    std::fs::write(src.join("expected/pack/t0.s.bin"), vec![2u8; 128]).unwrap();
    std::fs::write(src.join("expected/gains/g0.bin"), vec![3u8; 64]).unwrap();
    // decoy: verification material the runtime closure excludes
    std::fs::write(src.join("expected/logits.bin"), vec![9u8; 512]).unwrap();
    // every case needs the model manifest present (runtime_closure gates
    // on it); the flow case overwrites it with its own richer face
    std::fs::write(
        src.join("manifest.json"),
        br#"{"tied":true,"config":{"h":1},"weights":{"index":{}},"freqs_q":[]}"#,
    )
    .unwrap();
    src
}

/// Pin 1 + 2: the full flow over a pinned model face, and the sums'
/// transitive coverage of manifest.json.
#[test]
fn pack_dist_fetch_verify_completes_on_a_pinned_model_face() {
    let src = make_real_source("flow");
    // hand-write the MODEL manifest (the miner's face — weights.index etc.)
    std::fs::write(
        src.join("manifest.json"),
        br#"{"tied":true,"config":{"h":1},"weights":{"index":{"model.embed_tokens.weight":{"offset":0,"count":4,"shape":[2,2]}}},"freqs_q":[0]}"#,
    )
    .unwrap();
    // pack pins the SHA256SUMS digest INTO the sums-adjacent face: the
    // pack face on a model dir writes sums incl. manifest.json and does
    // NOT touch it — the pin face (files-face manifest) is for non-model
    // dirs. For THIS pin the model manifest deliberately carries NO pin:
    // the real packs' manifests don't, and the dist face must work
    // regardless. (The old killer was a pinned manifest.json from a full
    // pack — covered by pin 4's face + the pack-on-release-metadata test.)
    let (code, _o, err) = run(&["pack", src.to_str().unwrap()]);
    assert_eq!(code, 0, "pack failed: {err}");

    let dist = tempdir("flow-dist");
    let (code, _o, err) = run(&["dist", src.to_str().unwrap(), dist.to_str().unwrap()]);
    assert_eq!(code, 0, "dist failed: {err}");

    // the dist SHA256SUMS must list manifest.json (anchor coverage)
    let sums = std::fs::read_to_string(dist.join("SHA256SUMS")).unwrap();
    assert!(
        sums.lines().any(|l| l.ends_with("manifest.json")),
        "dist sums must list manifest.json (miner load config inside anchor coverage): {sums}"
    );
    assert!(
        !sums.lines().any(|l| l.ends_with("expected/logits.bin")),
        "decoys must stay out of the closure sums: {sums}"
    );

    let out = tempdir("flow-fetch");
    let (code, _o, err) = run(&["fetch", &format!("dir:{}", dist.display()), out.to_str().unwrap()]);
    assert_eq!(
        code, 0,
        "THE FLOW: fetch of a genuinely packed source must complete (err: {err})"
    );
    let (code, out2, err) = run(&["verify", out.to_str().unwrap()]);
    assert_eq!(code, 0, "verify of the fetched dir must pass (err: {err})");
    assert!(out2.contains("verify OK"), "success face: {out2}");
    // the model manifest survived byte-identical
    assert_eq!(
        std::fs::read(src.join("manifest.json")).unwrap(),
        std::fs::read(out.join("manifest.json")).unwrap(),
        "model manifest must ship unmodified through dist+fetch"
    );
}

/// Pin 3: binary-mode sums (coreutils `hash *path`) verify; the listed
/// manifest.json is hashed; a tampered payload dies.
#[test]
fn binary_mode_sums_verify_and_hash_the_listed_manifest() {
    let dir = tempdir("binmode");
    std::fs::write(dir.join("a.bin"), vec![7u8; 100]).unwrap();
    std::fs::write(dir.join("manifest.json"), br#"{"config":{"h":1}}"#).unwrap();
    // hand-write sums in the binary-mode face the real packs use
    let hash = |p: &Path, rel: &str| -> String {
        let out = Command::new("sha256sum")
            .arg(p.join(rel))
            .output()
            .expect("sha256sum");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap()
            .to_string()
    };
    let sums = format!(
        "{} *a.bin\n{} *manifest.json\n",
        hash(&dir, "a.bin"),
        hash(&dir, "manifest.json")
    );
    std::fs::write(dir.join("SHA256SUMS"), &sums).unwrap();
    let (code, out, err) = run(&["verify", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "binary-mode sums must verify (err: {err})");
    assert!(out.contains("verify OK"), "success face: {out}");

    // tamper the payload -> typed failure
    std::fs::write(dir.join("a.bin"), vec![8u8; 100]).unwrap();
    let (code, _o, err) = run(&["verify", dir.to_str().unwrap()]);
    assert_eq!(code, 1, "tampered payload must fail");
    assert!(err.contains("HASH MISMATCH"), "named face: {err}");
}

/// Pin 4: pack onto a model-face dir leaves manifest.json byte-identical
/// and LISTS it in the sums.
#[test]
fn pack_leaves_a_model_manifest_untouched_and_lists_it() {
    let dir = make_real_source("modelface");
    let manifest = br#"{"tied":true,"config":{"h":2},"weights":{"index":{}},"freqs_q":[]}"#;
    std::fs::write(dir.join("manifest.json"), manifest).unwrap();
    let (code, out, err) = run(&["pack", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "pack failed: {err}");
    assert!(
        out.contains("left untouched"),
        "the model-face note must print (stdout: {out})"
    );
    assert_eq!(
        std::fs::read(dir.join("manifest.json")).unwrap(),
        manifest.to_vec(),
        "the model manifest must be byte-identical after pack"
    );
    let sums = std::fs::read_to_string(dir.join("SHA256SUMS")).unwrap();
    assert!(
        sums.lines().any(|l| l.ends_with("manifest.json")),
        "model-face sums must list manifest.json: {sums}"
    );
    // and the pack verifies with the file present (no MISSING/UNLISTED)
    let (code, _o, err) = run(&["verify", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "the packed model dir must verify (err: {err})");
}

/// Pin 5: dist into its own source (or a nested tree) refuses typed and
/// the source survives byte-identical.
#[test]
fn dist_alias_and_nesting_refuse_and_preserve_the_source() {
    let src = make_real_source("alias");
    let before = std::fs::read(src.join("weights.float32.bin")).unwrap();
    let (code, _o, err) = run(&["dist", src.to_str().unwrap(), src.to_str().unwrap()]);
    assert_eq!(code, 1, "dist src src must refuse");
    assert!(err.contains("disjoint"), "the guard names the face: {err}");
    assert_eq!(
        std::fs::read(src.join("weights.float32.bin")).unwrap(),
        before,
        "the source must survive the refused dist byte-identical"
    );
    // nesting: out inside src
    let nested = src.join("nested-out");
    let (code, _o, err) = run(&["dist", src.to_str().unwrap(), nested.to_str().unwrap()]);
    assert_eq!(code, 1, "nested out must refuse");
    assert!(err.contains("disjoint"), "the guard names the face: {err}");
}

/// Pin 6: VIDI_MODELS_CHUNK=0 must die typed (the old face spun forever).
#[test]
fn zero_chunk_env_refuses_typed() {
    let src = make_real_source("chunk0");
    let out = tempdir("chunk0-out");
    let mut cmd = Command::new(exe());
    cmd.args(["dist", src.to_str().unwrap(), out.to_str().unwrap()])
        .env("VIDI_MODELS_CHUNK", "0");
    let st = cmd.output().expect("spawn dist");
    assert_eq!(
        st.status.code(),
        Some(1),
        "chunk_size 0 must die typed, exit 1 (stdout: {})",
        String::from_utf8_lossy(&st.stdout)
    );
    let err = String::from_utf8_lossy(&st.stderr).into_owned();
    assert!(
        err.contains("positive integer"),
        "the refusal names the env face: {err}"
    );
}

/// Pin 7: hostile chunk tables die typed BEFORE any transfer — a chunk
/// past the declared file, a huge len (the old with_capacity abort face),
/// and a malformed hash shape.
#[test]
fn hostile_chunk_tables_die_typed() {
    // build a legal dist, then mutate its chunks.json per case
    let src = make_real_source("hostile");
    let (code, _o, err) = run(&["pack", src.to_str().unwrap()]);
    assert_eq!(code, 0, "pack failed: {err}");
    let dist = tempdir("hostile-dist");
    let (code, _o, err) = run(&["dist", src.to_str().unwrap(), dist.to_str().unwrap()]);
    assert_eq!(code, 0, "dist failed: {err}");

    let original = std::fs::read_to_string(dist.join("chunks.json")).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&original).unwrap();
    // pick the smallest file's chunk entry to mutate
    {
        let files = v["files"].as_array_mut().unwrap();
        let f = files
            .iter_mut()
            .find(|f| f["path"].as_str() == Some("expected/gains/g0.bin"))
            .expect("gains file in closure");
        f["chunks"] = serde_json::json!([
            {"off": 0, "len": 65, "sha256": "00".repeat(32)}
        ]);
    }
    std::fs::write(
        dist.join("chunks.json"),
        serde_json::to_string(&v).unwrap(),
    )
    .unwrap();
    let out = tempdir("hostile-out1");
    let (code, _o, err) = run(&["fetch", &format!("dir:{}", dist.display()), out.to_str().unwrap()]);
    assert_eq!(code, 1, "chunk past EOF must die typed");
    assert!(
        err.contains("exceeds the declared file"),
        "named face: {err}"
    );

    // restore, then huge len (the old with_capacity capacity-abort face)
    let mut v: serde_json::Value = serde_json::from_str(&original).unwrap();
    {
        let files = v["files"].as_array_mut().unwrap();
        let f = files
            .iter_mut()
            .find(|f| f["path"].as_str() == Some("expected/gains/g0.bin"))
            .expect("gains file in closure");
        f["chunks"] = serde_json::json!([
            {"off": 0, "len": 1099511627776u64, "sha256": "00".repeat(32)}
        ]);
    }
    std::fs::write(
        dist.join("chunks.json"),
        serde_json::to_string(&v).unwrap(),
    )
    .unwrap();
    let out = tempdir("hostile-out2");
    let (code, _o, err) = run(&["fetch", &format!("dir:{}", dist.display()), out.to_str().unwrap()]);
    assert_eq!(code, 1, "huge len must die typed, never abort");
    assert!(err.contains("cap") || err.contains("exceeds"), "named face: {err}");

    // restore, then malformed hash shape
    let mut v: serde_json::Value = serde_json::from_str(&original).unwrap();
    {
        let files = v["files"].as_array_mut().unwrap();
        let f = files
            .iter_mut()
            .find(|f| f["path"].as_str() == Some("expected/gains/g0.bin"))
            .expect("gains file in closure");
        f["chunks"] = serde_json::json!([
            {"off": 0, "len": 64, "sha256": "zz-not-hex"}
        ]);
    }
    std::fs::write(
        dist.join("chunks.json"),
        serde_json::to_string(&v).unwrap(),
    )
    .unwrap();
    let out = tempdir("hostile-out3");
    let (code, _o, err) = run(&["fetch", &format!("dir:{}", dist.display()), out.to_str().unwrap()]);
    assert_eq!(code, 1, "malformed hash shape must die typed");
    assert!(err.contains("64-hex"), "named face: {err}");
}

/// Pin 8: a filename outside the shippable shape refuses AT PACK TIME —
/// the producer must never write sums its own verify would refuse.
#[test]
fn unshippable_filename_refuses_at_pack_time() {
    let dir = tempdir("space");
    std::fs::write(dir.join("my model.bin"), b"data").unwrap();
    let (code, _o, err) = run(&["pack", dir.to_str().unwrap()]);
    assert_eq!(code, 1, "a space-named file must refuse at pack");
    assert!(
        err.contains("not shippable"),
        "the refusal names the gate: {err}"
    );
    // no sums were left behind claiming success
    assert!(
        !dir.join("SHA256SUMS").exists(),
        "a refused pack must not ship sums"
    );
}

/// Pin 9: an unknown flag is a usage error, not a silently ignored token —
/// a typo such as `--anchro` used to degrade verify to UNANCHORED and still
/// exit 0, so automation reading only the exit code treated it as verified.
#[test]
fn unknown_flags_refuse_instead_of_degrading() {
    let dir = tempdir("flag");
    std::fs::write(dir.join("a.txt"), b"x").unwrap();
    let anchor = "ab".repeat(32);
    let (code, _o, err) = run(&["verify", dir.to_str().unwrap(), "--anchro", &anchor]);
    assert_eq!(code, 2, "unknown flag is a usage error: {err}");
    assert!(err.contains("unknown flag"), "{err}");
    // a surplus positional on a one-dir command is the same usage face
    let (code, _o, _e) = run(&["pack", dir.to_str().unwrap(), "extra"]);
    assert_eq!(code, 2, "surplus positional refuses");
}

/// Pin 10: a dist chunk larger than the fetch cap refuses at build time
/// (the old face shipped a distribution fetch could never consume).
#[test]
fn dist_chunk_over_the_fetch_cap_refuses() {
    let src = make_real_source("bigchunk");
    let out = tempdir("bigchunk-out");
    let mut cmd = Command::new(exe());
    cmd.args(["dist", src.to_str().unwrap(), out.to_str().unwrap()])
        .env("VIDI_MODELS_CHUNK", "1073741825"); // 1 GiB + 1
    let st = cmd.output().expect("spawn dist");
    assert_eq!(st.status.code(), Some(1), "over-cap chunk must die typed");
    let err = String::from_utf8_lossy(&st.stderr).into_owned();
    assert!(err.contains("chunk cap"), "{err}");
}

/// Pin 11: an existing manifest.json that is neither face is refused, never
/// overwritten — a truncated model manifest used to be clobbered by pack.
#[test]
fn unknown_manifest_face_refuses_pack() {
    let dir = tempdir("unknown-manifest");
    std::fs::write(dir.join("manifest.json"), b"{\"weights\":").unwrap(); // truncated JSON
    std::fs::write(dir.join("a.bin"), b"data").unwrap();
    let (code, _o, err) = run(&["pack", dir.to_str().unwrap()]);
    assert_eq!(code, 1, "unknown manifest face must refuse: {err}");
    assert!(err.contains("neither a model manifest"), "{err}");
    assert_eq!(
        std::fs::read(dir.join("manifest.json")).unwrap(),
        b"{\"weights\":",
        "the existing bytes survive the refusal"
    );
}

/// Pin 12: fetching a dir source into itself refuses before any write (the
/// dist alias guard's sibling; the old fetch face renamed files over their
/// own source).
#[test]
fn fetch_dir_source_into_itself_refuses() {
    let src = tempdir("selfetch");
    std::fs::write(src.join("a.bin"), b"data").unwrap();
    let spec = format!("dir:{}", src.to_str().unwrap());
    let (code, _o, err) = run(&["fetch", &spec, src.to_str().unwrap()]);
    assert_eq!(code, 1, "fetch into itself must refuse");
    assert!(err.contains("disjoint trees"), "{err}");
}
