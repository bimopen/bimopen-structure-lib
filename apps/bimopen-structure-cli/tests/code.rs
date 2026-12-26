// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! `--code <file>`: the calculation follows a code of practice loaded from a file.
#[path = "../../../crates/structure-norm-host/tests/common/mod.rs"]
mod common;

use bimopen_structure::{AnalysisModel, project_store};
use bimopen_structure_norm_api::NormPlugin;
use std::path::PathBuf;
use std::process::{Command, Output};

fn file(name: &str, bytes: &[u8]) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("file");
    path
}

fn run(language: &str, options: &[(&str, &PathBuf)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bimopen-structure-cli"));
    options.iter().for_each(|(option, path)| {
        command.arg(option).arg(path);
    });
    command.env("BIMOPEN_LANG", language).output().expect("the program")
}

/// What the program says of a file it does not take.
fn refused(language: &str, name: &str, bytes: &[u8]) -> String {
    let path = file(name, bytes);
    let output = run(language, &[("--code", &path)]);
    std::fs::remove_file(&path).expect("file");
    assert!(!output.status.success() && output.stdout.is_empty(), "{output:?}");
    String::from_utf8(output.stderr).expect("text").trim_end().replace(&*path.to_string_lossy(), "FILE")
}

#[test]
fn the_code_of_a_file_checks_the_project() {
    let code = file("sample.wasm", &common::component("sample"));
    let mut model = AnalysisModel::demo();
    model.project.norm_id = "it.ntc2018".into();
    let project = file("project.json", &project_store::to_bytes(&model).expect("bytes"));
    let cache = file("cache.json", b"");
    let report = |options: &[(&str, &PathBuf)]| {
        let output = run("en", options);
        assert!(output.status.success(), "{output:?}");
        let json = std::fs::read_to_string(&cache).expect("cache");
        (String::from_utf8(output.stdout).expect("text"), bimopen_structure::analysis_cache_from_json(&json).expect("cache").verification)
    };
    let (ours, compiled) = report(&[("--project", &project), ("--cache", &cache)]);
    let (theirs, loaded) = report(&[("--project", &project), ("--cache", &cache), ("--code", &code)]);
    assert!(ours.contains("NTC 2018"), "{ours}");
    assert!(theirs.contains(&common::loaded("sample").descriptor().name) && !theirs.contains("NTC 2018"), "{theirs}");
    assert_ne!(compiled, loaded);
    for path in [code, project, cache] {
        std::fs::remove_file(path).expect("file");
    }
}

#[test]
fn a_wrong_file_is_refused_in_words() {
    assert_eq!(refused("en", "text", b"some text"), "FILE holds no code of practice that can be used: it is not a WebAssembly component");
    let module = common::component("ntc2018");
    let older = common::changed(&module, "@2.0.0", "@1.0.0");
    assert_eq!(refused("it", "older", &older), "FILE non contiene una norma utilizzabile: it is written for version 1.0.0 of the interface, not 2.0.0");
    assert_eq!(refused("en", "twice", &module), "The code of practice it.ntc2018 of FILE is already in the program");
    let missing = run("en", &[("--code", &PathBuf::from("/nowhere/code.wasm"))]);
    assert!(!missing.status.success() && String::from_utf8_lossy(&missing.stderr).starts_with("/nowhere/code.wasm: "), "{missing:?}");
}
