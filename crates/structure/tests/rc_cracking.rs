// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{
    AnalysisError, RcBondType, RcCrackCombination, RcCrackLimit, RcCrackingInput, RcEnvironment, RcReinforcementSensitivity, RcStrainDistribution,
    check_rc_cracking, check_rc_pure_tension_cracking,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn check(input: &RcCrackingInput) -> bimopen_structure::RcCrackingCheck {
    check_rc_cracking(
        input,
        RcBondType::HighBond,
        RcStrainDistribution::Bending,
        RcEnvironment::Ordinary,
        RcReinforcementSensitivity::Sensitive,
        RcCrackCombination::Frequent,
        &Ntc2018,
    )
    .expect("valid cracking check")
}

#[test]
fn effective_concrete_spacing_and_minimum_strain_match_hand_calculation() {
    let input = rc::cracking();
    let result = check(&input);
    let hc = (2.5 * (input.height - input.effective_depth)).min((input.height - input.neutral_axis) / 3.0).min(input.height / 2.0);
    let rho = input.reinforcement_area / (input.width * hc);
    let spacing = 3.4 * input.cover + 0.8 * 0.5 * 0.425 * input.bar_diameter / rho;
    assert!((result.effective_concrete_height - hc).abs() < 1.0e-12);
    assert!((result.effective_reinforcement_ratio - rho).abs() < 1.0e-12);
    assert!((result.maximum_crack_spacing - spacing).abs() < 1.0e-12);
    assert_eq!(result.strain_difference, 0.6 * input.steel_stress / input.steel_elastic_modulus);
    assert!((result.crack_width - spacing * result.strain_difference).abs() < 1.0e-12);
}

#[test]
fn pure_tension_uses_full_concrete_area_and_unit_k2() {
    let input = rc::cracking();
    let result = check_rc_pure_tension_cracking(
        &input,
        RcBondType::HighBond,
        RcEnvironment::Ordinary,
        RcReinforcementSensitivity::Sensitive,
        RcCrackCombination::Frequent,
        &Ntc2018,
    )
    .expect("pure tension cracking");
    let area = input.width * input.height;
    let rho = input.reinforcement_area / area;
    let spacing = 3.4 * input.cover + 0.8 * 0.425 * input.bar_diameter / rho;
    assert_eq!(result.effective_concrete_height, input.height);
    assert_eq!(result.effective_concrete_area, area);
    assert!((result.effective_reinforcement_ratio - rho).abs() < 1.0e-12);
    assert!((result.maximum_crack_spacing - spacing).abs() < 1.0e-12);
    assert!((result.crack_width - spacing * result.strain_difference).abs() < 1.0e-12);
}

#[test]
fn tension_stiffening_and_bar_coefficients_match_hand_calculation() {
    let mut input = RcCrackingInput { steel_stress: 500.0e6, ..rc::cracking() };
    let result = check_rc_cracking(
        &input,
        RcBondType::Plain,
        RcStrainDistribution::PureTension,
        RcEnvironment::Ordinary,
        RcReinforcementSensitivity::Sensitive,
        RcCrackCombination::Frequent,
        &Ntc2018,
    )
    .expect("valid high-stress check");
    let rho = result.effective_reinforcement_ratio;
    let spacing = 3.4 * input.cover + 1.6 * 0.425 * input.bar_diameter / rho;
    let strain = (input.steel_stress - 0.4 * input.concrete_mean_tensile_strength / rho * (1.0 + input.modular_ratio * rho)) / input.steel_elastic_modulus;
    assert!(strain > 0.6 * input.steel_stress / input.steel_elastic_modulus);
    assert!((result.maximum_crack_spacing - spacing).abs() < 1.0e-12);
    assert!((result.strain_difference - strain).abs() < 1.0e-12);
    assert!((result.crack_width - spacing * strain).abs() < 1.0e-12);
    input.concrete_mean_tensile_strength = -1.0;
    assert!(
        check_rc_cracking(
            &input,
            RcBondType::Plain,
            RcStrainDistribution::PureTension,
            RcEnvironment::Ordinary,
            RcReinforcementSensitivity::Sensitive,
            RcCrackCombination::Frequent,
            &Ntc2018
        )
        .is_err()
    );
}

#[test]
fn environmental_table_covers_every_limit_state() {
    use RcCrackCombination::{Frequent, QuasiPermanent};
    use RcEnvironment::{Aggressive, Ordinary, VeryAggressive};
    use RcReinforcementSensitivity::{LessSensitive, Sensitive};
    let cases = [
        (Ordinary, Sensitive, Frequent, RcCrackLimit::Width(0.0003)),
        (Ordinary, Sensitive, QuasiPermanent, RcCrackLimit::Width(0.0002)),
        (Ordinary, LessSensitive, Frequent, RcCrackLimit::Width(0.0004)),
        (Ordinary, LessSensitive, QuasiPermanent, RcCrackLimit::Width(0.0003)),
        (Aggressive, Sensitive, Frequent, RcCrackLimit::Width(0.0002)),
        (Aggressive, Sensitive, QuasiPermanent, RcCrackLimit::Decompression),
        (Aggressive, LessSensitive, Frequent, RcCrackLimit::Width(0.0003)),
        (Aggressive, LessSensitive, QuasiPermanent, RcCrackLimit::Width(0.0002)),
        (VeryAggressive, Sensitive, Frequent, RcCrackLimit::CrackFormation),
        (VeryAggressive, Sensitive, QuasiPermanent, RcCrackLimit::Decompression),
        (VeryAggressive, LessSensitive, Frequent, RcCrackLimit::Width(0.0002)),
        (VeryAggressive, LessSensitive, QuasiPermanent, RcCrackLimit::Width(0.0002)),
    ];
    for (environment, sensitivity, combination, expected) in cases {
        let result = check_rc_cracking(&rc::cracking(), RcBondType::HighBond, RcStrainDistribution::Bending, environment, sensitivity, combination, &Ntc2018)
            .expect("valid table case");
        assert_eq!(result.limit, expected);
        assert!(result.satisfied);
    }
}

#[test]
fn width_decompression_and_formation_failures_are_independent() {
    let mut input = RcCrackingInput { steel_stress: 500.0e6, concrete_tensile_stress: 1.0e6, ..rc::cracking() };
    let width = check_rc_cracking(
        &input,
        RcBondType::HighBond,
        RcStrainDistribution::Bending,
        RcEnvironment::Aggressive,
        RcReinforcementSensitivity::Sensitive,
        RcCrackCombination::Frequent,
        &Ntc2018,
    )
    .expect("width case");
    assert!(!width.satisfied);
    let decompression = check_rc_cracking(
        &input,
        RcBondType::HighBond,
        RcStrainDistribution::Bending,
        RcEnvironment::Aggressive,
        RcReinforcementSensitivity::Sensitive,
        RcCrackCombination::QuasiPermanent,
        &Ntc2018,
    )
    .expect("decompression case");
    assert!(!decompression.satisfied);
    input.concrete_tensile_stress = 4.0e6;
    let formation = check_rc_cracking(
        &input,
        RcBondType::HighBond,
        RcStrainDistribution::Bending,
        RcEnvironment::VeryAggressive,
        RcReinforcementSensitivity::Sensitive,
        RcCrackCombination::Frequent,
        &Ntc2018,
    )
    .expect("formation case");
    assert!(!formation.satisfied);
}

#[test]
fn crack_formation_limit_is_fctm_over_1_2() {
    // NTC 2018 eq. 4.1.13: sigma_t <= fctm/1.2. fctm = 2.9 MPa -> limit 2.4167 MPa.
    // sigma_t = 2.6 MPa: 2.6/2.4167 = 1.0759 > 1, not satisfied (the former fctm limit accepted it);
    // sigma_t = 2.4 MPa: 2.4/2.4167 = 0.9931, satisfied.
    let formation = |stress: f64| {
        check_rc_cracking(
            &RcCrackingInput { concrete_mean_tensile_strength: 2.9e6, concrete_tensile_stress: stress, ..rc::cracking() },
            RcBondType::HighBond,
            RcStrainDistribution::Bending,
            RcEnvironment::VeryAggressive,
            RcReinforcementSensitivity::Sensitive,
            RcCrackCombination::Frequent,
            &Ntc2018,
        )
        .expect("formation case")
    };
    let above = formation(2.6e6);
    assert_eq!(above.limit, RcCrackLimit::CrackFormation);
    assert!(!above.satisfied);
    assert!((above.utilization - 2.6 * 1.2 / 2.9).abs() < 1.0e-12);
    let below = formation(2.4e6);
    assert!(below.satisfied);
    assert!((below.utilization - 2.4 * 1.2 / 2.9).abs() < 1.0e-12);
}

#[test]
fn invalid_effective_geometry_returns_a_typed_error() {
    let input = RcCrackingInput { neutral_axis: 0.40, ..rc::cracking() };
    assert!(matches!(
        check_rc_cracking(
            &input,
            RcBondType::HighBond,
            RcStrainDistribution::Bending,
            RcEnvironment::Ordinary,
            RcReinforcementSensitivity::Sensitive,
            RcCrackCombination::Frequent,
            &Ntc2018
        ),
        Err(AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn cracking_matches_two_independent_numeric_examples() {
    let first = check(&rc::cracking());
    assert!((first.effective_concrete_height - 0.086666666667).abs() < 1.0e-12);
    assert!((first.effective_reinforcement_ratio - 0.015384615385).abs() < 1.0e-12);
    assert!((first.maximum_crack_spacing - 0.3128).abs() < 1.0e-12);
    assert!((first.strain_difference - 0.0006).abs() < 1.0e-12);
    assert!((first.crack_width - 0.00018768).abs() < 1.0e-12);
    assert!((first.utilization - 0.6256).abs() < 1.0e-12);
    assert!(first.satisfied);

    let second = check_rc_cracking(
        &RcCrackingInput { steel_stress: 500.0e6, ..rc::cracking() },
        RcBondType::Plain,
        RcStrainDistribution::PureTension,
        RcEnvironment::Ordinary,
        RcReinforcementSensitivity::Sensitive,
        RcCrackCombination::Frequent,
        &Ntc2018,
    )
    .expect("high stress example");
    assert!((second.maximum_crack_spacing - 0.8432).abs() < 1.0e-12);
    assert!((second.strain_difference - 0.002036).abs() < 1.0e-12);
    assert!((second.crack_width - 0.0017167552).abs() < 1.0e-12);
    assert!((second.utilization - 5.722517333333).abs() < 1.0e-12);
    assert!(!second.satisfied);
}
