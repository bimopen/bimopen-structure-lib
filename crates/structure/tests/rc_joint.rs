// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcJointCompressionInput, RcJointLocation, check_rc_joint_compression};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcJointCompressionInput {
    RcJointCompressionInput {
        shear_demand: 800_000.0,
        concrete_design_strength: 20.0e6,
        concrete_characteristic_strength: 30.0e6,
        column_width: 0.3,
        beam_width: 0.25,
        column_depth: 0.4,
        reinforcement_depth: 0.35,
        normalized_axial_force: 0.2,
        location: RcJointLocation::Interior,
    }
}

#[test]
fn rc_joint_compression_matches_interior_and_exterior_hand_calculations() {
    let interior = check_rc_joint_compression(&input(), &Ntc2018).expect("interior joint example");
    assert!((interior.eta - 0.528).abs() < 1.0e-12);
    assert!((interior.effective_width - 0.3).abs() < 1.0e-12);
    assert!((interior.capacity - 873_923.017204605).abs() < 1.0e-8);
    assert!((interior.utilization - 0.915412438225).abs() < 1.0e-12);
    assert!(interior.satisfied);

    let exterior = check_rc_joint_compression(&RcJointCompressionInput { shear_demand: 700_000.0, location: RcJointLocation::Exterior, ..input() }, &Ntc2018)
        .expect("exterior joint example");
    assert!((exterior.eta - 0.4224).abs() < 1.0e-12);
    assert!((exterior.capacity - 643_648.321368121).abs() < 1.0e-8);
    assert!((exterior.utilization - 1.087550416526).abs() < 1.0e-12);
    assert!(!exterior.satisfied);
}

#[test]
fn rc_joint_compression_rejects_invalid_domain() {
    assert!(matches!(
        check_rc_joint_compression(&RcJointCompressionInput { normalized_axial_force: 0.6, ..input() }, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(check_rc_joint_compression(&RcJointCompressionInput { concrete_characteristic_strength: 250.0e6, ..input() }, &Ntc2018).is_err());
}
