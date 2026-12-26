// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Whatever goes wrong in a module is a refusal with its name, never a panic nor a wait without end.
mod common;

use bimopen_structure_norm_api::{ActionRules, NormPlugin, Refusal, SteelRules, TimberRules};
use bimopen_structure_norm_host::LoadedNorm;
use bimopen_structure_norm_ntc2018::Ntc2018;

/// The reason of a failure of the module `name`.
fn why<T: std::fmt::Debug>(name: &str, answer: Result<T, Refusal>) -> String {
    match answer {
        Err(Refusal::Failed { module, why }) if module == name => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_module_that_fails_is_refused_by_name_and_goes_on_answering() {
    let code = common::loaded("faulty");
    assert_eq!(code.descriptor().id, "zz.faulty");
    // Panic, endless loop, memory, file, clock, network, random numbers, environment, endless recursion.
    let reasons = ["wasi:", "fuel", "memory", "wasi:", "wasi:clocks", "wasi:", "wasi:random", "wasi:cli/environment", "stack"];
    let answers: Vec<String> = (1..=9).map(|way| why("Faulty", code.steel_weld_factor(f64::from(way)))).collect();
    assert!(answers.iter().zip(reasons).all(|(answer, reason)| answer.contains(reason)), "{answers:#?}");
    assert_eq!(code.steel_weld_factor(235.0), Ok(0.8));
}

#[test]
fn the_failure_is_written_in_the_refusal() {
    let refusal = common::loaded("faulty").steel_weld_factor(2.0).expect_err("endless");
    assert!(refusal.to_string().starts_with("the module Faulty failed: "), "{refusal}");
}

#[test]
fn what_is_not_a_module_of_this_version_is_not_loaded() {
    let load = |module: &[u8]| why("somebody", LoadedNorm::load("somebody", module).map(|code| code.descriptor()));
    assert_eq!(load(b""), "it is not a WebAssembly component");
    load(b"\0asm\x0d\0\x01\0 and then nothing that makes sense");
    // An empty component.
    assert_eq!(load(b"\0asm\x0d\0\x01\0"), "it is not a code of practice");
    let older = common::changed(&common::component("faulty"), "@2.0.0", "@1.0.0");
    assert_eq!(load(&older), "it is written for version 1.0.0 of the interface, not 2.0.0");
}

/// Here the module has the timber under a name that the interface does not know.
#[test]
fn a_subject_left_out_is_not_covered() {
    let module = common::changed(&common::component("ntc2018"), "structure-norm/timber-rules@", "structure-norm/tinder-rules@");
    let code = LoadedNorm::load("without timber", &module).expect("loaded");
    assert_eq!(code.timber_bracing_parameters(), Err(Refusal::not_covered("bracing of timber members")));
    assert!(code.timber_service_classes().is_empty());
    assert_eq!(code.snow_zones(), Ntc2018.snow_zones());
}

#[test]
fn many_threads_ask_together() {
    let code = common::loaded("ntc2018");
    std::thread::scope(|scope| {
        for start in 0..8_u32 {
            let code = &code;
            scope.spawn(move || {
                for step in 0..200_u32 {
                    let strength = f64::from(200 + start * 200 + step) * 1.0e6;
                    assert_eq!(code.steel_weld_factor(strength), Ntc2018.steel_weld_factor(strength));
                }
            });
        }
    });
}

#[test]
fn an_instance_goes_back_to_rest_after_every_answer_but_a_failure() {
    let module = common::changed(&common::component("faulty"), "structure-norm/timber-rules@", "structure-norm/tinder-rules@");
    let code = LoadedNorm::load("faulty", &module).expect("loaded");
    assert_eq!(code.resting(), 1);
    assert_eq!(code.steel_weld_factor(235.0), Ok(0.8));
    assert_eq!(code.resting(), 1);
    assert_eq!(code.timber_bracing_parameters(), Err(Refusal::not_covered("bracing of timber members")));
    assert_eq!(code.resting(), 1, "after a subject left out");
    assert!(matches!(code.steel_weld_factor(2.0), Err(Refusal::Failed { .. })));
    assert_eq!(code.resting(), 0, "after a failure");
}
