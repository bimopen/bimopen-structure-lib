// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisError, AnalysisModel, CombinationTerm, LoadCase, LoadCombination, NodeLoad, Section, Settings, Support, combine_results, member_forces_at,
    member_forces_at_combined, solve, solve_combination,
};
use common::{close, member, node};

fn beam_two_cases() -> AnalysisModel {
    let mut model = AnalysisModel {
        load_cases: vec![LoadCase { name: "Case 1".into(), self_weight_factor: 0.0 }, LoadCase { name: "Case 2".into(), self_weight_factor: 0.0 }],
        ..Default::default()
    };
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [4.0, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(0.0, 0.0, -10_000.0), moment: V3::ZERO });
    model.node_loads.push(NodeLoad { case: 1, node: 1, force: V3::new(0.0, 0.0, 2_000.0), moment: V3::ZERO });
    model
}

#[test]
fn load_combination_is_a_linear_superposition() {
    let model = beam_two_cases();
    let combination =
        LoadCombination { name: "Combined".into(), terms: vec![CombinationTerm { case: 0, factor: 1.0 }, CombinationTerm { case: 1, factor: 0.5 }] };
    let combined = solve_combination(&model, &combination, &Settings::default()).expect("valid combination");
    let base = solve(&model, &Settings::default()).expect("base case");
    close(combined.displacements[1][2], base.displacements[1][2] * 0.9, 1.0e-9);
    close(combined.reactions[0][2], 9_000.0, 1.0e-9);
}

#[test]
fn combined_member_forces_include_each_case_load_pattern() {
    let model = beam_two_cases();
    let combination =
        LoadCombination { name: "Combined".into(), terms: vec![CombinationTerm { case: 0, factor: 1.0 }, CombinationTerm { case: 1, factor: 0.5 }] };
    let first = solve(&model, &Settings::default()).expect("first case");
    let second = solve(&model, &Settings { load_case: 1, ..Settings::default() }).expect("second case");
    let midpoint = member_forces_at_combined(&model, &combination, &[(0, first), (1, second)], 0, 2.0).expect("combined sample");
    close(midpoint.shear_z, -9_000.0, 1.0e-9);
    close(midpoint.moment_y, -18_000.0, 1.0e-9);
}

#[test]
fn member_forces_can_be_sampled_along_the_axis() {
    let model = beam_two_cases();
    let results = solve(&model, &Settings::default()).expect("cantilever");
    let tip = member_forces_at(&model, &results, 0, 4.0).expect("member end");
    assert!(tip.axial.abs() < 1.0e-6);
    assert!(tip.moment_y.abs() < 1.0e-6);
    close(tip.shear_z, -10_000.0, 1.0e-9);
    let base = member_forces_at(&model, &results, 0, 0.0).expect("member start");
    close(base.moment_y.abs(), 40_000.0, 1.0e-9);
}

#[test]
fn empty_and_non_finite_combinations_return_typed_errors() {
    let model = beam_two_cases();
    for terms in [Vec::new(), vec![CombinationTerm { case: 0, factor: f64::NAN }], vec![CombinationTerm { case: 0, factor: f64::INFINITY }]] {
        let combination = LoadCombination { name: "Invalid".into(), terms };
        assert!(matches!(solve_combination(&model, &combination, &Settings::default()), Err(AnalysisError::EmptyCombination)));
    }
}

#[test]
fn incompatible_result_models_return_a_typed_error() {
    let model = beam_two_cases();
    let first = solve(&model, &Settings::default()).expect("first case");
    let mut incompatible = solve(&model, &Settings { load_case: 1, ..Settings::default() }).expect("second case");
    incompatible.displacements.pop();
    let combination =
        LoadCombination { name: "Incompatible".into(), terms: vec![CombinationTerm { case: 0, factor: 1.0 }, CombinationTerm { case: 1, factor: 1.0 }] };
    assert!(matches!(combine_results(&combination, &[(0, first), (1, incompatible)]), Err(AnalysisError::IncompatibleCombination)));
}

#[test]
fn named_combinations_survive_model_serialization() {
    let mut model = beam_two_cases();
    model.combinations.push(LoadCombination {
        name: "SLU fondamentale".into(),
        terms: vec![CombinationTerm { case: 0, factor: 1.3 }, CombinationTerm { case: 1, factor: 1.5 }],
    });
    let text = serde_json::to_string(&model).expect("serialize model");
    let reopened: AnalysisModel = serde_json::from_str(&text).expect("deserialize model");
    assert_eq!(reopened.combinations, model.combinations);
}
