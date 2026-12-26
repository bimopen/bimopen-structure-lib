// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcJointCrackedInput, check_rc_joint_cracked};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcJointCrackedInput {
    RcJointCrackedInput {
        shear_demand: 400_000.0,
        effective_width: 0.3,
        reinforcement_depth: 0.35,
        joint_depth: 0.3,
        concrete_tensile_strength: 2.0e6,
        concrete_design_strength: 20.0e6,
        normalized_axial_force: 0.2,
        stirrup_area: 100.0e-6,
        stirrup_strength: 400.0e6,
    }
}

#[test]
fn rc_joint_cracked_matches_two_independent_hand_calculations() {
    let first = check_rc_joint_cracked(&input(), &Ntc2018).expect("cracked-joint example");
    assert!((first.shear_stress - 3_809_523.8095238095).abs() < 1.0e-9);
    assert!((first.required_stress - 418_745.2758881333).abs() < 1.0e-8);
    assert!((first.available_stress - 444_444.4444444444).abs() < 1.0e-8);
    assert!((first.utilization - 0.942176870748).abs() < 1.0e-12);
    assert!(first.satisfied);

    let second = check_rc_joint_cracked(&RcJointCrackedInput { shear_demand: 500_000.0, ..input() }, &Ntc2018).expect("higher-shear example");
    assert!((second.required_stress - 1_779_289.493575208).abs() < 1.0e-8);
    assert!((second.utilization - 4.003401360544).abs() < 1.0e-12);
    assert!(!second.satisfied);
}

#[test]
fn rc_joint_cracked_rejects_invalid_domain() {
    assert!(matches!(check_rc_joint_cracked(&RcJointCrackedInput { joint_depth: 0.0, ..input() }, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    assert!(check_rc_joint_cracked(&RcJointCrackedInput { normalized_axial_force: -0.2, ..input() }, &Ntc2018).is_err());
}
