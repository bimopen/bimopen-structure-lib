// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisError, AnalysisModel, Material, NodeLoad, PDeltaModel, PDeltaSettings, Section, Settings, Support, V3, solve, solve_p_delta};
use common::{member, node};

const COMPRESSION: f64 = 1.0e6;
const E: f64 = 210.0e9;
const I: f64 = 1.0e-4;
const LENGTH: f64 = 3.0;

fn column(compression: f64) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::steel("Steel"));
    model.sections.push(Section { name: "Constant EI".into(), area: 0.01, iy: I, iz: I, it: I, ..Default::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 0.0, LENGTH], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.load_cases[0].self_weight_factor = 0.0;
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(1_000.0, 0.0, -compression), moment: V3::ZERO });
    model
}

#[test]
fn chord_p_delta_matches_the_analytical_geometric_series() {
    let model = column(COMPRESSION);
    let linear = solve(&model, &Settings::default()).expect("linear column");
    let linear_drift = linear.displacements[1][0];
    let expected_ratio = 1.0 / (1.0 - COMPRESSION * LENGTH * LENGTH / (3.0 * E * I));
    let result = solve_p_delta(&model, &PDeltaSettings { displacement_tolerance: 1.0e-9, ..Default::default() }).expect("P-Delta column");
    assert!(result.iterations > 1);
    assert!(result.displacement_increment <= 1.0e-9);
    let actual = result.results.displacements[1][0];
    let expected = linear_drift * expected_ratio;
    assert!((actual - expected).abs() < 1.0e-10, "actual={actual}, expected={expected}, linear={linear_drift}, ratio={expected_ratio}");
    let expected_global_amplification = result.results.max_translation() / linear.max_translation();
    assert!((result.translation_amplification - expected_global_amplification).abs() < 1.0e-12);
    assert!(result.results.displacements[1][0].abs() > linear_drift.abs());
}

#[test]
fn frame_p_delta_matches_direct_elastic_minus_geometric_stiffness() {
    let model = column(COMPRESSION);
    let result = solve_p_delta(&model, &PDeltaSettings { formulation: PDeltaModel::Frame, displacement_tolerance: 1.0e-9, ..Default::default() })
        .expect("frame P-Delta");
    let elastic_a = 12.0 * E * I / LENGTH.powi(3);
    let elastic_b = -6.0 * E * I / LENGTH.powi(2);
    let elastic_c = 4.0 * E * I / LENGTH;
    let geometric_a = 6.0 * COMPRESSION / (5.0 * LENGTH);
    let geometric_b = -COMPRESSION / 10.0;
    let geometric_c = 2.0 * COMPRESSION * LENGTH / 15.0;
    let a = elastic_a - geometric_a;
    let b = elastic_b - geometric_b;
    let c = elastic_c - geometric_c;
    let expected = 1_000.0 * c / (a * c - b * b);
    let actual = result.results.displacements[1][0];
    assert!((actual - expected).abs() < 1.0e-10, "actual={actual}, expected={expected}");
    let chord = solve_p_delta(&model, &PDeltaSettings::default()).expect("chord comparison");
    assert!((actual - chord.results.displacements[1][0]).abs() > 1.0e-8);
}

#[test]
fn zero_axial_force_returns_the_linear_result_without_iterations() {
    let model = column(0.0);
    let linear = solve(&model, &Settings::default()).expect("linear column");
    let result = solve_p_delta(&model, &PDeltaSettings::default()).expect("zero axial P-Delta");
    assert_eq!(result.iterations, 0);
    assert_eq!(result.translation_amplification, 1.0);
    assert_eq!(result.results.displacements, linear.displacements);
}

#[test]
fn p_delta_reports_nonconvergence_and_invalid_settings() {
    let model = column(COMPRESSION);
    let settings = PDeltaSettings { displacement_tolerance: 1.0e-12, max_iterations: 1, ..Default::default() };
    assert!(matches!(solve_p_delta(&model, &settings), Err(AnalysisError::NotConverged { iterations: 1 })));
    assert!(matches!(
        solve_p_delta(&model, &PDeltaSettings { displacement_tolerance: 0.0, ..Default::default() }),
        Err(AnalysisError::InvalidProperties { .. })
    ));
}
