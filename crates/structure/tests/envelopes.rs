// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisError, AnalysisModel, CombinationTerm, CombinedResults, LoadCase, LoadCombination, MemberResult, NodeLoad, Results, Section, Settings, Support,
    envelope, solve, solve_combination,
};
use common::{close, member, node};

fn beam_two_cases() -> AnalysisModel {
    let mut model = AnalysisModel {
        load_cases: vec![LoadCase { name: "Downward".into(), self_weight_factor: 0.0 }, LoadCase { name: "Upward".into(), self_weight_factor: 0.0 }],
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
fn envelopes_cover_cases_and_combinations() {
    let model = beam_two_cases();
    let first = solve(&model, &Settings { load_case: 0, ..Settings::default() }).expect("downward case");
    let second = solve(&model, &Settings { load_case: 1, ..Settings::default() }).expect("upward case");
    let combination = LoadCombination { name: "Amplified upward".into(), terms: vec![CombinationTerm { case: 1, factor: 2.0 }] };
    let combined = solve_combination(&model, &combination, &Settings::default()).expect("valid combination");
    let output = envelope(&[first.clone(), second.clone()], std::slice::from_ref(&combined)).expect("compatible results");

    // Exact statics: reaction FZ is 10 kN downward, -2 kN upward and -4 kN combined.
    close(output.reactions[0][2].minimum, -4_000.0, 1.0e-9);
    close(output.reactions[0][2].maximum, 10_000.0, 1.0e-9);
    close(output.displacements[1][2].minimum, first.displacements[1][2], 1.0e-9);
    close(output.displacements[1][2].maximum, combined.displacements[1][2], 1.0e-9);
    for (component, combined_value) in combined.members[0].local_end_forces.iter().enumerate() {
        assert!(output.members[0].local_end_forces[component].minimum <= *combined_value);
        assert!(output.members[0].local_end_forces[component].maximum >= *combined_value);
    }
}

#[test]
fn envelope_rejects_results_from_a_different_mesh() {
    let first = Results {
        case: 0,
        displacements: vec![[0.0; 6]],
        reactions: vec![[0.0; 6]],
        members: vec![MemberResult::default()],
        shells: Vec::new(),
        relative_residual: 0.0,
    };
    let incompatible = CombinedResults { displacements: Vec::new(), reactions: Vec::new(), members: Vec::new(), shells: Vec::new() };
    assert!(matches!(envelope(&[first], &[incompatible]), Err(AnalysisError::IncompatibleCombination)));
    assert!(matches!(envelope(&[], &[]), Err(AnalysisError::EmptyCombination)));
}

#[test]
fn envelopes_include_shell_resultants() {
    let result = Results {
        case: 0,
        displacements: Vec::new(),
        reactions: Vec::new(),
        members: Vec::new(),
        shells: vec![bimopen_structure::ShellResult {
            membrane_forces: [-2.0, 3.0, -4.0],
            plate_moments: [5.0, -6.0, 7.0],
            transverse_shear: [-8.0, 9.0],
            soil_pressure: [10.0, -11.0, 12.0],
            ..Default::default()
        }],
        relative_residual: 0.0,
    };
    let output = envelope(&[result], &[]).expect("single shell case");
    let shell = &output.shells[0];
    assert_eq!(shell.membrane_forces[0].minimum, -2.0);
    assert_eq!(shell.membrane_forces[0].maximum, -2.0);
    assert_eq!(shell.plate_moments[1].minimum, -6.0);
    assert_eq!(shell.transverse_shear[1].maximum, 9.0);
    assert_eq!(shell.soil_pressure[2].maximum, 12.0);
}
