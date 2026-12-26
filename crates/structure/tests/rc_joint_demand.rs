// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcDuctilityClass, RcJointDemandInput, RcJointLocation, rc_joint_shear_demand};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcJointDemandInput {
    RcJointDemandInput {
        upper_beam_area: 300.0e-6,
        lower_beam_area: 200.0e-6,
        longitudinal_strength: 450.0e6,
        column_shear: 20_000.0,
        location: RcJointLocation::Interior,
        ductility_class: RcDuctilityClass::High,
    }
}

#[test]
fn rc_joint_demand_matches_interior_and_exterior_hand_calculations() {
    let interior = rc_joint_shear_demand(&input(), &Ntc2018).expect("interior demand example");
    assert!((interior.signed_shear - 250_000.0).abs() < 1.0e-8);
    assert!((interior.shear - 250_000.0).abs() < 1.0e-8);

    let exterior = rc_joint_shear_demand(&RcJointDemandInput { location: RcJointLocation::Exterior, ..input() }, &Ntc2018).expect("exterior demand example");
    assert!((exterior.signed_shear - 142_000.0).abs() < 1.0e-8);
    assert!((exterior.shear - 142_000.0).abs() < 1.0e-8);

    let reversed = rc_joint_shear_demand(&RcJointDemandInput { column_shear: 300_000.0, ..input() }, &Ntc2018).expect("negative signed demand example");
    assert!((reversed.signed_shear + 30_000.0).abs() < 1.0e-8);
    assert!((reversed.shear - 30_000.0).abs() < 1.0e-8);
}

#[test]
fn rc_joint_demand_rejects_invalid_data() {
    assert!(matches!(
        rc_joint_shear_demand(&RcJointDemandInput { upper_beam_area: 0.0, location: RcJointLocation::Exterior, ..input() }, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(rc_joint_shear_demand(&RcJointDemandInput { column_shear: f64::NAN, ..input() }, &Ntc2018).is_err());
}
