// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, PileHansenBaseInput, pile_hansen_base_capacity};

fn input() -> PileHansenBaseInput {
    PileHansenBaseInput { tip_pressure: 100_000.0, cohesion: 10_000.0, base_area: 0.4, friction_angle: std::f64::consts::FRAC_PI_6, length_to_diameter: 5.0 }
}

#[test]
fn hansen_base_matches_two_independent_hand_calculations() {
    // phi = 30°: Nq = 18.401122, Nc = 30.139628; sq = 1 + sin30° = 1.5 (Hansen 1970)
    // dq = 1 + 2 tan30° (1 - sin30°)² atan(5) = 1 + 2 * 0.577350 * 0.25 * 1.373401 = 1.396467
    // sc = 1 + Nq/Nc = 1.610529; dc = 1 + 0.4 atan(5) = 1.549360
    // Q = (100 000 * 18.401122 * 1.5 * 1.396467 + 10 000 * 30.139628 * 1.610529 * 1.549360) * 0.4
    //   = (3 854 483.0 + 752 071.1) * 0.4 = 1 842 621.66 N
    let example = pile_hansen_base_capacity(&input()).expect("30-degree example");
    assert!((example.bearing_factor - 18.401122218709).abs() < 1.0e-12);
    assert!((example.cohesion_factor - 30.139627791519).abs() < 1.0e-12);
    assert!((example.bearing_shape_factor - 1.5).abs() < 1.0e-12);
    assert!((example.bearing_depth_factor - 1.396466651250).abs() < 1.0e-12);
    assert!((example.cohesion_shape_factor - 1.610529179258).abs() < 1.0e-12);
    assert!((example.cohesion_depth_factor - 1.549360306778).abs() < 1.0e-12);
    assert!((example.capacity - 1_842_621.656748969).abs() < 1.0e-6);

    let zero_friction = pile_hansen_base_capacity(&PileHansenBaseInput { tip_pressure: 200_000.0, base_area: 0.5, friction_angle: 0.0, ..input() })
        .expect("zero-friction limit example");
    assert!((zero_friction.bearing_factor - 1.0).abs() < 1.0e-12);
    assert!((zero_friction.cohesion_factor - std::f64::consts::PI - 2.0).abs() < 1.0e-12);
    assert!((zero_friction.cohesion_shape_factor - 1.194492264824).abs() < 1.0e-12);
    assert!((zero_friction.capacity - 147_577.699389357).abs() < 1.0e-8);
}

#[test]
fn hansen_base_rejects_invalid_data() {
    assert!(matches!(
        pile_hansen_base_capacity(&PileHansenBaseInput { friction_angle: std::f64::consts::FRAC_PI_2, ..input() }),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(pile_hansen_base_capacity(&PileHansenBaseInput { length_to_diameter: f64::NAN, ..input() }).is_err());
}
