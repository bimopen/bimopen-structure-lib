// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcDuctilityClass, RcJointLocation, RcJointTensionInput, check_rc_joint_tension};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcJointTensionInput {
    RcJointTensionInput {
        stirrup_area: 800.0e-6,
        stirrup_strength: 400.0e6,
        upper_beam_area: 300.0e-6,
        lower_beam_area: 200.0e-6,
        longitudinal_strength: 450.0e6,
        normalized_axial_force: 0.2,
        location: RcJointLocation::Interior,
        ductility_class: RcDuctilityClass::High,
    }
}

#[test]
fn rc_joint_tension_matches_interior_and_exterior_hand_calculations() {
    let interior = check_rc_joint_tension(&input(), &Ntc2018).expect("interior tension example");
    assert!((interior.capacity - 320_000.0).abs() < 1.0e-8);
    assert!((interior.required - 226_800.0).abs() < 1.0e-8);
    assert!((interior.utilization - 0.70875).abs() < 1.0e-12);
    assert!(interior.satisfied);

    let exterior = check_rc_joint_tension(
        &RcJointTensionInput { stirrup_area: 100.0e-6, location: RcJointLocation::Exterior, ductility_class: RcDuctilityClass::Medium, ..input() },
        &Ntc2018,
    )
    .expect("exterior tension example");
    // NTC 2018 [7.4.12] with γRd = 1.10 for CD"B" joints (Tab. 7.2.I):
    //   Ash·fywd = 100e-6 · 400e6 = 40 000 N
    //   γRd · As2 · fyd · (1 - 0.8 νd) = 1.10 · 200e-6 · 450e6 · (1 - 0.16) = 83 160 N -> 83 160 / 40 000 = 2.079
    assert!((exterior.capacity - 40_000.0).abs() < 1.0e-8);
    assert!((exterior.required - 83_160.0).abs() < 1.0e-8);
    assert!((exterior.utilization - 2.079).abs() < 1.0e-12);
    assert!(!exterior.satisfied);
}

#[test]
fn rc_joint_tension_class_b_uses_overstrength_1_10() {
    // Interior joint, CD"B": 1.10 · (300e-6 + 200e-6) · 450e6 · (1 - 0.8 · 0.2) = 207 900 N.
    // Ash = 0.52e-3 m²: Ash·fywd = 0.52e-3 · 400e6 = 208 000 N >= 207 900 N.
    // With γRd = 1.0 the requirement would drop to 189 000 N.
    let check = check_rc_joint_tension(&RcJointTensionInput { stirrup_area: 0.52e-3, ductility_class: RcDuctilityClass::Medium, ..input() }, &Ntc2018)
        .expect("class B interior");
    assert!((check.required - 207_900.0).abs() < 1.0e-8);
    assert!(check.satisfied);
    let short = check_rc_joint_tension(&RcJointTensionInput { stirrup_area: 0.50e-3, ductility_class: RcDuctilityClass::Medium, ..input() }, &Ntc2018)
        .expect("class B interior, short");
    // 0.50e-3 · 400e6 = 200 000 N < 207 900 N (it passed with γRd = 1.0: 200 000 >= 189 000).
    assert!(!short.satisfied);
}

#[test]
fn rc_joint_tension_rejects_invalid_domain() {
    assert!(matches!(
        check_rc_joint_tension(&RcJointTensionInput { normalized_axial_force: 1.5, ..input() }, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(check_rc_joint_tension(&RcJointTensionInput { lower_beam_area: 0.0, location: RcJointLocation::Exterior, ..input() }, &Ntc2018).is_err());
}
