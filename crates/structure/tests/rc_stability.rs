// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{AnalysisError, RcStabilityInput, RebarLayer, RectangularRcSection, check_rc_stability};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn section() -> RectangularRcSection {
    RectangularRcSection { width: 0.30, height: 0.40, reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.04 }, RebarLayer { area: 0.0004, depth: 0.36 }] }
}

#[test]
fn stocky_column_skips_second_order_and_keeps_imperfection() {
    let input = RcStabilityInput { effective_length: 0.5, ..rc::stability() };
    let result = check_rc_stability(&section(), &rc::materials(), &input, &Ntc2018).expect("valid stocky column");
    let area = 0.30 * 0.40;
    let n = input.axial_compression / (area * 14.17e6);
    let lambda = input.effective_length / (0.40 / 12.0_f64.sqrt());
    assert!((result.slenderness - lambda).abs() < 1.0e-12);
    // NTC 2018 eq. 4.1.41: nu = 1e6/(0.12·14.17e6) = 0.58810, lambda_lim = 25/sqrt(0.58810) = 32.600
    assert!((result.slenderness_limit - 25.0 / n.sqrt()).abs() < 1.0e-12);
    assert!((result.slenderness_limit - 32.599_846_6).abs() < 1.0e-6);
    assert!(!result.second_order_required);
    assert_eq!(result.second_order_moment, 0.0);
    assert!((result.equivalent_first_order_moment - 16_000.0).abs() < 1.0e-9);
    assert!((result.imperfection_moment - 10_000.0).abs() < 1.0e-9);
    // M0e = 0.6·20 + 0.4·10 = 16 kNm, Mi = N·h/300 = 1e6·3/300 = 10 kNm;
    // MEd = max(16 + 10, M02 + Mi = 20 + 10) = 30 kNm (EN 1992-1-1 §5.8.8.2).
    assert!((result.design_moment - 30_000.0).abs() < 1.0e-9);
}

#[test]
fn nominal_curvature_amplification_matches_hand_calculation() {
    // l0 = 4.5 m: lambda = 4.5/(0.40/sqrt(12)) = 38.97 > lambda_lim = 32.60 (eq. 4.1.41).
    let input = RcStabilityInput { effective_length: 4.5, ..rc::stability() };
    let materials = rc::materials();
    let result = check_rc_stability(&section(), &materials, &input, &Ntc2018).expect("valid slender column");
    let area = 0.30 * 0.40;
    let n = input.axial_compression / (area * materials.concrete_design_strength);
    let omega = 0.0008 * materials.steel_design_strength / (area * materials.concrete_design_strength);
    let kr = ((1.0 + omega - n) / (1.0 + omega - 0.4)).min(1.0);
    let lambda = input.effective_length / (0.40 / 12.0_f64.sqrt());
    let beta = 0.35 + input.concrete_characteristic_strength / 200.0e6 - lambda / 150.0;
    let kphi = (1.0 + beta * input.effective_creep_ratio).max(1.0);
    let curvature = kr * kphi * (materials.steel_design_strength / materials.steel_elastic_modulus) / (0.45 * 0.36);
    // kr = 0.760110, kphi = 1 + (0.35 + 0.15 - 38.97/150)·1.2 = 1.288231, 1/r = 0.0118259 1/m,
    // M2 = 1e6·0.0118259·4.5²/10 = 23 947.50 Nm; MEd = 16 000 + 23 947.50 + 10 000 = 49 947.50 Nm.
    let second = input.axial_compression * curvature * input.effective_length.powi(2) / 10.0;
    assert!(result.second_order_required);
    assert!((result.normalized_axial - n).abs() < 1.0e-12);
    assert!((result.mechanical_reinforcement_ratio - omega).abs() < 1.0e-12);
    assert!((result.kr - kr).abs() < 1.0e-12);
    assert!((result.kphi - kphi).abs() < 1.0e-12);
    assert!((result.curvature - curvature).abs() < 1.0e-12);
    assert!((result.second_order_moment - second).abs() < 1.0e-8);
    assert!((result.design_moment - (16_000.0 + second + 10_000.0)).abs() < 1.0e-8);
    assert!((result.design_moment - 49_947.503_161).abs() < 1.0e-3);
    assert!(result.section_check.utilization.is_finite());
}

#[test]
fn double_curvature_uses_equivalent_moment_lower_bound() {
    let input = RcStabilityInput { end_moment_1: -20_000.0, end_moment_2: 20_000.0, ..rc::stability() };
    let result = check_rc_stability(&section(), &rc::materials(), &input, &Ntc2018).expect("valid double curvature");
    assert_eq!(result.equivalent_first_order_moment, 8_000.0);
    // l0 = 3 m: lambda = 25.98 < 32.60, M2 = 0. M0e = max(0.6·20 - 0.4·20, 0.4·20) = 8 kNm, Mi = 10 kNm;
    // EN 1992-1-1 §5.8.8.2: MEd = max(8 + 0 + 10, M02 + Mi = 20 + 10) = 30 kNm (the end moment governs).
    assert!(!result.second_order_required);
    assert!((result.design_moment - 30_000.0).abs() < 1.0e-9);
    // Slender, l0 = 4.5 m: M2 = 23 947.50 Nm -> MEd = max(8 000 + 23 947.50 + 10 000, 30 000) = 41 947.50 Nm.
    let slender =
        check_rc_stability(&section(), &rc::materials(), &RcStabilityInput { effective_length: 4.5, ..input }, &Ntc2018).expect("slender double curvature");
    assert!((slender.design_moment - 41_947.503_161).abs() < 1.0e-3);
}

#[test]
fn curvature_factors_respect_their_caps() {
    let input = RcStabilityInput { axial_compression: 100_000.0, effective_creep_ratio: 0.0, ..rc::stability() };
    let result = check_rc_stability(&section(), &rc::materials(), &input, &Ntc2018).expect("valid factor caps");
    assert_eq!(result.kr, 1.0);
    assert_eq!(result.kphi, 1.0);
    assert!(!result.second_order_required);
}

#[test]
fn invalid_stability_data_returns_a_typed_error() {
    let input = RcStabilityInput { axial_compression: 0.0, ..rc::stability() };
    assert!(matches!(check_rc_stability(&section(), &rc::materials(), &input, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn stability_matches_two_independent_numeric_examples() {
    let materials = rc::materials();
    // l0 = 4.5 m: lambda = 4.5·sqrt(12)/0.40 = 38.971143 > 25/sqrt(0.588097) = 32.599847.
    // omega = 8e-4·391.3/(0.12·14.17) = 0.184098; kr = (1 + 0.184098 - 0.588097)/(1 + 0.184098 - 0.4) = 0.760110
    // beta = 0.35 + 30/200 - 38.971143/150 = 0.240192; kphi = 1 + 0.240192·1.2 = 1.288231
    // 1/r = 0.760110·1.288231·(391.3/200 000)/(0.45·0.36) = 0.011825927 1/m
    // M2 = 1e6·0.011825927·4.5²/10 = 23 947.503 Nm; MEd = 16 000 + 23 947.503 + 10 000 = 49 947.503 Nm
    let slender =
        check_rc_stability(&section(), &materials, &RcStabilityInput { effective_length: 4.5, ..rc::stability() }, &Ntc2018).expect("slender example");
    assert!((slender.slenderness - 38.971143170300).abs() < 1.0e-9);
    assert!((slender.kr - 0.760110404416).abs() < 1.0e-9);
    assert!((slender.kphi - 1.288230854638).abs() < 1.0e-9);
    assert!((slender.curvature - 0.011825927487).abs() < 1.0e-9);
    assert!((slender.second_order_moment - 23_947.503161229).abs() < 1.0e-6);
    assert!((slender.design_moment - 49_947.503161229).abs() < 1.0e-6);

    let stocky = check_rc_stability(&section(), &materials, &RcStabilityInput { effective_length: 0.5, ..rc::stability() }, &Ntc2018).expect("stocky example");
    assert!(!stocky.second_order_required);
    assert_eq!(stocky.second_order_moment, 0.0);
    assert_eq!(stocky.equivalent_first_order_moment, 16_000.0);
    assert_eq!(stocky.imperfection_moment, 10_000.0);
    // MEd = max(16 000 + 10 000, 20 000 + 10 000) = 30 000 Nm
    assert_eq!(stocky.design_moment, 30_000.0);
}
