// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The modules of the folder `modules`, compiled as components.
#![allow(dead_code)]

use bimopen_structure_norm_host::LoadedNorm;
use std::path::PathBuf;
use std::process::Command;

/// The component of `modules/<name>`.
pub fn component(name: &str) -> Vec<u8> {
    let package = format!("bimopen-structure-norm-{name}-module");
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("components");
    let built = Command::new(env!("CARGO"))
        .args(["build", "--release", "--offline", "--target", "wasm32-wasip2", "--package", &package])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .env("CARGO_TARGET_DIR", &folder)
        .output()
        .expect("cargo");
    assert!(built.status.success(), "{package}, for the target wasm32-wasip2:\n{}", String::from_utf8_lossy(&built.stderr));
    std::fs::read(folder.join("wasm32-wasip2/release").join(package.replace('-', "_") + ".wasm")).expect("component")
}

/// The bytes with a text in place of another as long.
pub fn changed(module: &[u8], from: &str, to: &str) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut module = module.to_vec();
    let places: Vec<usize> = module.windows(from.len()).enumerate().filter(|(_, bytes)| *bytes == from.as_bytes()).map(|(place, _)| place).collect();
    assert!(!places.is_empty(), "{from}");
    places.into_iter().for_each(|place| module[place..place + to.len()].copy_from_slice(to.as_bytes()));
    module
}

pub fn loaded(name: &str) -> LoadedNorm {
    LoadedNorm::load(name, &component(name)).unwrap_or_else(|refusal| panic!("{refusal}"))
}
