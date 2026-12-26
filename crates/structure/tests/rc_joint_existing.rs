// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcJointExistingInput, check_rc_joint_existing};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcJointExistingInput {
    RcJointExistingInput {
        effective_width: 0.3,
        reinforcement_depth: 0.35,
        joint_depth: 0.3,
        concrete_tensile_strength: 2.0e6,
        concrete_design_strength: 20.0e6,
        normalized_axial_force: 0.2,
        normal_reinforcement_force: 50_000.0,
        shear_demand: 400_000.0,
    }
}

#[test]
fn rc_joint_existing_matches_two_independent_hand_calculations() {
    let first = check_rc_joint_existing(&input(), &Ntc2018).expect("first existing-joint example");
    assert!((first.normal_stress - 555_555.5555555556).abs() < 1.0e-9);
    assert!((first.capacity - 411_156.904356476).abs() < 1.0e-8);
    assert!((first.utilization - 0.972864606581).abs() < 1.0e-12);
    assert!(first.satisfied);

    let second = check_rc_joint_existing(&RcJointExistingInput { normalized_axial_force: 0.1, shear_demand: 350_000.0, ..input() }, &Ntc2018)
        .expect("reduced axial-force example");
    assert!((second.capacity - 335_708.206631890).abs() < 1.0e-8);
    assert!((second.utilization - 1.042572070285).abs() < 1.0e-12);
    assert!(!second.satisfied);
}

#[test]
fn rc_joint_existing_rejects_invalid_data() {
    assert!(matches!(check_rc_joint_existing(&RcJointExistingInput { joint_depth: 0.0, ..input() }, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    assert!(check_rc_joint_existing(&RcJointExistingInput { normalized_axial_force: -0.2, ..input() }, &Ntc2018).is_err());
}

#[test]
fn a_heavily_compressed_joint_is_limited_by_the_diagonal_strut() {
    // Circolare 2019 [C8.7.2.12]: fc = 20 MPa, N/Aj = 8 MPa, Aj = 0.105 m²: Vj = Aj·√(10·(10 − 8)) = 469.6 kN;
    // the tension side alone, √((2 + 0.556)·(2 + 8)) = 5.055 MPa, would allow 530.8 kN.
    let check = check_rc_joint_existing(&RcJointExistingInput { normalized_axial_force: 0.4, shear_demand: 500_000.0, ..input() }, &Ntc2018).expect("joint");
    assert!((check.capacity - 0.105e6 * 20.0_f64.sqrt()).abs() < 1.0e-6);
    assert!(!check.satisfied);
}
