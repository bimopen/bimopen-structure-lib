// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/other_code.rs"]
mod other_code;
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{AnalysisError, RcDeformationInput, RcServiceCombination, RebarLayer, RectangularRcSection, check_rc_deformation, check_rc_service};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn section() -> RectangularRcSection {
    RectangularRcSection { width: 0.30, height: 0.40, reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.36 }] }
}

fn deformation_input(moments: Vec<f64>) -> RcDeformationInput {
    RcDeformationInput { moments, ..rc::deformation() }
}

#[test]
fn uncracked_cantilever_matches_gross_section_hand_calculation() {
    let input = deformation_input(vec![10_000.0; 20]);
    let result = check_rc_deformation(&section(), &rc::service_materials(), &input, &Ntc2018).expect("valid deformation check");
    let inertia = 0.30 * 0.40_f64.powi(3) / 12.0;
    let curvature = 10_000.0 / (30.0e9 * inertia);
    let expected_tip = -curvature * input.span.powi(2) / 2.0;
    assert!((result.gross_inertia - inertia).abs() < 1.0e-12);
    assert!(result.stations.iter().all(|station| station.interpolation_coefficient == 0.0));
    assert!(result.stations.iter().all(|station| (station.effective_curvature - curvature).abs() < 1.0e-12));
    assert_eq!(result.deflections.len(), 21);
    assert!((result.deflections[20] - expected_tip).abs() < 1.0e-12);
    assert!((result.maximum_absolute_deflection - expected_tip.abs()).abs() < 1.0e-12);
}

#[test]
fn cracked_interpolation_and_duration_coefficient_match_hand_calculation() {
    let materials = rc::service_materials();
    let service = check_rc_service(&section(), &materials, RcServiceCombination::Characteristic, 50_000.0, &Ntc2018).expect("valid cracked section");
    let mut input = deformation_input(vec![50_000.0]);
    input.tension_stiffening_coefficient = 0.5;
    let result = check_rc_deformation(&section(), &materials, &input, &Ntc2018).expect("valid cracked deformation");
    let station = result.stations[0];
    let gross = 50_000.0 / (30.0e9 * result.gross_inertia);
    let cracked = service.concrete_stress / (30.0e9 * service.neutral_axis);
    let zeta = 1.0 - 0.5 * (20_000.0_f64 / 50_000.0).powi(2);
    assert!((station.gross_curvature - gross).abs() < 1.0e-12);
    assert!((station.cracked_curvature - cracked).abs() < 1.0e-12);
    assert!((station.interpolation_coefficient - zeta).abs() < 1.0e-12);
    assert!((station.effective_curvature - ((1.0 - zeta) * gross + zeta * cracked)).abs() < 1.0e-12);
    assert!((result.deflections[1] + station.effective_curvature * input.span.powi(2) / 2.0).abs() < 1.0e-12);
}

#[test]
fn simply_supported_beam_deflection_matches_analytical_integration() {
    let span = 6.0;
    let load = 12_000.0;
    let count = 1_000;
    let dx = span / count as f64;
    let moments = (0..count)
        .map(|index| {
            let x = (index as f64 + 0.5) * dx;
            load * x * (span - x) / 2.0
        })
        .collect();
    let mut input = deformation_input(moments);
    input.cracking_moment = 1.0e9;
    let inertia = 0.30 * 0.40_f64.powi(3) / 12.0;
    let stiffness = 30.0e9 * inertia;
    input.initial_rotation = load * span.powi(3) / (24.0 * stiffness);
    let result = check_rc_deformation(&section(), &rc::service_materials(), &input, &Ntc2018).expect("valid integration");
    let midpoint = result.deflections[count / 2];
    let expected = 5.0 * load * span.powi(4) / (384.0 * stiffness);
    assert!((midpoint - expected).abs() / expected < 2.0e-6);
    assert!(result.deflections[count].abs() / expected < 2.0e-6);
}

#[test]
fn invalid_deformation_data_returns_a_typed_error() {
    let mut input = deformation_input(Vec::new());
    assert!(matches!(check_rc_deformation(&section(), &rc::service_materials(), &input, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    input = deformation_input(vec![50_000.0]);
    input.tension_stiffening_coefficient = 1.1;
    assert!(matches!(check_rc_deformation(&section(), &rc::service_materials(), &input, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn deformation_matches_independent_numeric_examples() {
    let cantilever = check_rc_deformation(&section(), &rc::service_materials(), &deformation_input(vec![10_000.0; 20]), &Ntc2018).expect("cantilever example");
    assert!((cantilever.gross_inertia - 0.0016).abs() < 1.0e-12);
    assert!((cantilever.stations[0].effective_curvature - 1.0 / 4_800.0).abs() < 1.0e-12);
    assert!((cantilever.deflections[20] + 0.00375).abs() < 1.0e-12);
    assert!((cantilever.maximum_absolute_deflection - 0.00375).abs() < 1.0e-12);

    let span = 6.0;
    let load = 12_000.0;
    let count = 1_000;
    let dx = span / count as f64;
    let moments = (0..count).map(|index| {
        let x = (index as f64 + 0.5) * dx;
        load * x * (span - x) / 2.0
    });
    let mut input = deformation_input(moments.collect());
    input.cracking_moment = 1.0e9;
    input.initial_rotation = load * span.powi(3) / (24.0 * 30.0e9 * 0.0016);
    let supported = check_rc_deformation(&section(), &rc::service_materials(), &input, &Ntc2018).expect("simply supported example");
    assert!((supported.deflections[count / 2] - 0.00421875).abs() < 2.0e-6);
    assert!(supported.deflections[count].abs() < 2.0e-6);
}

/// Another code goes between the stiffnesses, with a share of 0.25: 1/κ = 0.75/κI + 0.25/κII.
#[test]
fn another_code_goes_between_the_two_curvatures_its_own_way() {
    let input = deformation_input(vec![50_000.0]);
    let station = check_rc_deformation(&section(), &rc::service_materials(), &input, &other_code::OtherMembers).expect("covered").stations[0];
    let expected = 1.0 / (0.75 / station.gross_curvature + 0.25 / station.cracked_curvature);
    assert!((station.effective_curvature / expected - 1.0).abs() < 1.0e-12);
    assert!(station.cracked_curvature > 2.0 * station.gross_curvature);
    let silent = check_rc_deformation(&section(), &rc::service_materials(), &input, &bimopen_structure_norm_sample::SampleCode);
    assert!(matches!(silent, Err(AnalysisError::Norm { .. })));
}
