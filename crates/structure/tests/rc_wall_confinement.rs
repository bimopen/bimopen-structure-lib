// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcDuctilityClass, RcWallConfinementInput, check_rc_wall_confinement};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcWallConfinementInput {
    RcWallConfinementInput {
        curvature_demand: 10.0,
        normalized_axial_force: 0.2,
        vertical_ratio: 0.01,
        vertical_strength: 450.0e6,
        transverse_strength: 450.0e6,
        concrete_design_strength: 20.0e6,
        gross_width: 0.3,
        core_width: 0.25,
        yield_strain: 0.002,
        confinement_effectiveness: 0.8,
        mechanical_ratio: 0.4,
        ductility_class: RcDuctilityClass::High,
    }
}

#[test]
fn rc_wall_confinement_matches_two_independent_hand_calculations() {
    let first = check_rc_wall_confinement(&input(), &Ntc2018).expect("confinement demand example");
    assert!((first.vertical_mechanical_ratio - 0.225).abs() < 1.0e-12);
    assert!((first.required_ratio - 0.271).abs() < 1.0e-12);
    assert!((first.governing_required_ratio - 0.271).abs() < 1.0e-12);
    assert!((first.capacity - 0.32).abs() < 1.0e-12);
    assert!((first.utilization - 0.846875).abs() < 1.0e-12);
    assert!(first.satisfied);

    // μφ = 5: 30 · 5 · (0.2 + 0.225) · 0.002 · 0.3 / 0.25 - 0.035 = 0.118
    // CD"A" minimum ωwd ≥ 0.12 (NTC 2018 §7.4.6.2.2) as α·ωwd,min = 0.8 · 0.12 = 0.096 < 0.118
    // capacity α·ωwd = 0.8 · 0.1 = 0.08 -> 0.118 / 0.08 = 1.475
    let minimum = check_rc_wall_confinement(&RcWallConfinementInput { curvature_demand: 5.0, mechanical_ratio: 0.1, ..input() }, &Ntc2018)
        .expect("class A minimum example");
    assert!((minimum.required_ratio - 0.118).abs() < 1.0e-12);
    assert!((minimum.governing_required_ratio - 0.118).abs() < 1.0e-12);
    assert!((minimum.capacity - 0.08).abs() < 1.0e-12);
    assert!((minimum.utilization - 1.475).abs() < 1.0e-12);
    assert!(!minimum.satisfied);
}

#[test]
fn rc_wall_confinement_minimum_bounds_omega_wd_not_alpha_omega_wd() {
    // μφ = 1: 30 · 1 · (0.2 + 0.225) · 0.002 · 0.3 / 0.25 - 0.035 = 0.0306 - 0.035 = -0.0044 (no demand)
    // CD"A", α = 0.6, ωwd = 0.15 ≥ 0.12: NTC 2018 §7.4.6.2.2 is met.
    //   governing = max(-0.0044, 0.6 · 0.12) = 0.072; capacity = 0.6 · 0.15 = 0.09 -> 0.072 / 0.09 = 0.8
    let class_a = check_rc_wall_confinement(
        &RcWallConfinementInput { curvature_demand: 1.0, confinement_effectiveness: 0.6, mechanical_ratio: 0.15, ..input() },
        &Ntc2018,
    )
    .expect("class A minimum on omega");
    assert!((class_a.required_ratio + 0.0044).abs() < 1.0e-12);
    assert!((class_a.governing_required_ratio - 0.072).abs() < 1.0e-12);
    assert!((class_a.utilization - 0.8).abs() < 1.0e-12);
    assert!(class_a.satisfied);
}

#[test]
fn rc_wall_confinement_class_b_requires_omega_wd_at_least_0_08() {
    // NTC 2018 §7.4.6.2.2 ("in ogni caso ... ωwd non minore di 0,08"), applied to boundary elements by §7.4.6.2.4.
    // μφ = 1 -> required -0.0044; α = 0.8, ωwd = 0.05:
    //   governing = max(-0.0044, 0.8 · 0.08) = 0.064; capacity = 0.8 · 0.05 = 0.04 -> 0.064 / 0.04 = 1.6
    let class_b = check_rc_wall_confinement(
        &RcWallConfinementInput { curvature_demand: 1.0, mechanical_ratio: 0.05, ductility_class: RcDuctilityClass::Medium, ..input() },
        &Ntc2018,
    )
    .expect("class B minimum");
    assert!((class_b.governing_required_ratio - 0.064).abs() < 1.0e-12);
    assert!((class_b.utilization - 1.6).abs() < 1.0e-12);
    assert!(!class_b.satisfied);
}

#[test]
fn rc_wall_confinement_handles_zero_capacity_and_invalid_data() {
    let zero = check_rc_wall_confinement(&RcWallConfinementInput { mechanical_ratio: 0.0, ..input() }, &Ntc2018).expect("zero confinement example");
    assert!(zero.utilization.is_infinite());
    assert!(!zero.satisfied);

    assert!(matches!(
        check_rc_wall_confinement(&RcWallConfinementInput { core_width: 0.0, ..input() }, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(check_rc_wall_confinement(&RcWallConfinementInput { core_width: 0.31, ..input() }, &Ntc2018).is_err());
    assert!(check_rc_wall_confinement(&RcWallConfinementInput { core_width: 0.30, ..input() }, &Ntc2018).is_ok());
}
