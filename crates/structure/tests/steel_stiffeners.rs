// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/steel.rs"]
mod steel;

use bimopen_structure::{
    AnalysisError, SteelShearPanel, SteelShearPanelDemand, check_steel_shear_panel, longitudinal_shear_buckling_coefficient,
    transverse_shear_buckling_coefficient,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn transverse_buckling_coefficient_matches_both_hand_calculated_branches() {
    let wide = transverse_shear_buckling_coefficient(0.30, 0.60, &Ntc2018).expect("wide panel");
    assert!((wide - (5.34 + 4.0 * 0.5_f64.powi(2))).abs() < 1.0e-12);
    let narrow = transverse_shear_buckling_coefficient(0.30, 0.15, &Ntc2018).expect("narrow panel");
    assert!((narrow - (4.0 + 5.34 * 2.0_f64.powi(2))).abs() < 1.0e-12);
}

#[test]
fn stiffened_panel_uses_its_own_verification_threshold() {
    let mut section = SteelShearPanel { web_thickness: 0.004, buckling_coefficient: 6.34, stiffened: true, ..steel::steel_shear_panel() };
    let check = check_steel_shear_panel(&section, &steel::steel_material(), SteelShearPanelDemand::default(), &Ntc2018).expect("stiffened panel");
    assert_eq!(section.web_height / section.web_thickness, 75.0);
    assert!(!check.required);
    section.stiffened = false;
    let unstiffened = check_steel_shear_panel(&section, &steel::steel_material(), SteelShearPanelDemand::default(), &Ntc2018).expect("unstiffened panel");
    assert!(unstiffened.required);
}

#[test]
fn invalid_stiffener_spacing_returns_a_typed_error() {
    assert!(matches!(transverse_shear_buckling_coefficient(0.30, 0.0, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn one_or_two_longitudinal_stiffeners_match_c4256() {
    let (height, thickness, width, inertia) = (0.30_f64, 0.005_f64, 0.60, 2.0e-6);
    let alpha = width / height;
    let dimensionless_inertia = inertia / (thickness.powi(3) * height);
    let expected = 4.1 + (6.3 + 0.18 * dimensionless_inertia) / alpha.powi(2) + 2.2 * dimensionless_inertia.cbrt();
    let actual = longitudinal_shear_buckling_coefficient(height, thickness, width, 1, inertia, &Ntc2018).expect("one stiffener");
    assert!((actual - expected).abs() < 1.0e-12);
    let two = longitudinal_shear_buckling_coefficient(height, thickness, width, 2, inertia, &Ntc2018).expect("two stiffeners");
    assert!((two - expected).abs() < 1.0e-12);
}

#[test]
fn multiple_longitudinal_stiffeners_add_c4255_to_both_panel_branches() {
    let (height, thickness, inertia) = (0.30_f64, 0.005_f64, 2.0e-6);
    for width in [0.60, 0.15] {
        let alpha = width / height;
        let dimensionless_inertia = inertia / (thickness.powi(3) * height);
        let first = (3.0 / alpha).powi(2) * dimensionless_inertia.powf(0.75);
        let second = 2.1 / thickness * (inertia / height).cbrt();
        let base = transverse_shear_buckling_coefficient(height, width, &Ntc2018).expect("panel coefficient");
        let actual = longitudinal_shear_buckling_coefficient(height, thickness, width, 3, inertia, &Ntc2018).expect("three stiffeners");
        assert!((actual - (base + first.max(second))).abs() < 1.0e-12);
    }
}

#[test]
fn two_stiffeners_with_alpha_three_use_c4254_instead_of_c4256() {
    let actual = longitudinal_shear_buckling_coefficient(0.30, 0.005, 0.90, 2, 2.0e-6, &Ntc2018).expect("alpha three");
    let base = transverse_shear_buckling_coefficient(0.30, 0.90, &Ntc2018).expect("panel coefficient");
    let dimensionless_inertia = 2.0e-6 / (0.005_f64.powi(3) * 0.30);
    let first = dimensionless_inertia.powf(0.75);
    let second = 2.1 / 0.005_f64 * (2.0e-6_f64 / 0.30_f64).cbrt();
    assert!((actual - (base + first.max(second))).abs() < 1.0e-12);
}

#[test]
fn invalid_longitudinal_stiffener_data_returns_a_typed_error() {
    assert!(matches!(longitudinal_shear_buckling_coefficient(0.30, 0.005, 0.60, 0, 2.0e-6, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    assert!(matches!(longitudinal_shear_buckling_coefficient(0.30, 0.005, 0.60, 1, 0.0, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn stiffener_coefficients_match_independent_numeric_examples() {
    let wide = transverse_shear_buckling_coefficient(0.30, 0.60, &Ntc2018).expect("wide numeric panel");
    assert!((wide - 6.34).abs() < 1.0e-12);
    let narrow = transverse_shear_buckling_coefficient(0.30, 0.15, &Ntc2018).expect("narrow numeric panel");
    assert!((narrow - 25.36).abs() < 1.0e-12);
    let longitudinal = longitudinal_shear_buckling_coefficient(0.30, 0.005, 0.60, 1, 2.0e-6, &Ntc2018).expect("longitudinal numeric example");
    assert!((longitudinal - 16.356117054153).abs() < 1.0e-12);
}
