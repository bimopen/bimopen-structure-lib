// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, PileMeyerhofBaseInput, pile_meyerhof_base_capacity};

fn input() -> PileMeyerhofBaseInput {
    PileMeyerhofBaseInput { tip_pressure: 100_000.0, cohesion: 10_000.0, base_area: 0.4, friction_angle: std::f64::consts::FRAC_PI_6, length_to_diameter: 5.0 }
}

#[test]
fn meyerhof_base_matches_two_independent_hand_calculations() {
    // phi = 30°: Kp = tan²(60°) = 3, sqrt(Kp) = 1.7320508; Nq = e^(pi tan30°) Kp = 18.401122; Nc = (Nq - 1)/tan30° = 30.139628
    // sq = 1 + 0.1 * 3 = 1.3; dq = 1 + 0.1 * 1.7320508 * 5 = 1.8660254; sc = 1 + 0.2 * 3 = 1.6
    // dc = 1 + 0.2 * 1.7320508 * 5 = 2.7320508 (Meyerhof 1963)
    // Q = (100 000 * 18.401122 * 1.3 * 1.8660254 + 10 000 * 30.139628 * 1.6 * 2.7320508) * 0.4
    //   = (4 463 805.0 + 1 317 487.9) * 0.4 = 2 312 517.16 N
    let example = pile_meyerhof_base_capacity(&input()).expect("30-degree example");
    assert!((example.bearing_factor - 18.401122218709).abs() < 1.0e-12);
    assert!((example.cohesion_factor - 30.139627791519).abs() < 1.0e-12);
    assert!((example.bearing_shape_factor - 1.3).abs() < 1.0e-12);
    assert!((example.bearing_depth_factor - 1.866025403784).abs() < 1.0e-12);
    assert!((example.cohesion_shape_factor - 1.6).abs() < 1.0e-12);
    assert!((example.cohesion_depth_factor - 2.732050807569).abs() < 1.0e-12);
    assert!((example.capacity - 2_312_517.163414066).abs() < 1.0e-6);

    let zero_friction = pile_meyerhof_base_capacity(&PileMeyerhofBaseInput { tip_pressure: 200_000.0, base_area: 0.5, friction_angle: 0.0, ..input() })
        .expect("zero-friction limit example");
    // phi = 0: Kp = 1, Nq = 1, Nc = pi + 2 = 5.141593; sq = dq = 1; sc = 1.2; dc = 1 + 0.2 * 1 * 5 = 2
    // Q = (200 000 * 1 + 10 000 * 5.141593 * 1.2 * 2) * 0.5 = (200 000 + 123 398.2) * 0.5 = 161 699.11 N
    // (the former sq = 1.1 and dq = 1.5 at phi = 0 gave 222 822.37 N)
    assert!((zero_friction.bearing_factor - 1.0).abs() < 1.0e-12);
    assert!((zero_friction.cohesion_factor - std::f64::consts::PI - 2.0).abs() < 1.0e-12);
    assert_eq!(zero_friction.bearing_shape_factor, 1.0);
    assert_eq!(zero_friction.bearing_depth_factor, 1.0);
    assert!((zero_friction.cohesion_depth_factor - 2.0).abs() < 1.0e-12);
    assert!((zero_friction.capacity - 161_699.111843078).abs() < 1.0e-6);
}

#[test]
fn meyerhof_base_rejects_invalid_data() {
    assert!(matches!(pile_meyerhof_base_capacity(&PileMeyerhofBaseInput { friction_angle: -0.1, ..input() }), Err(AnalysisError::InvalidProperties { .. })));
    assert!(pile_meyerhof_base_capacity(&PileMeyerhofBaseInput { base_area: 0.0, ..input() }).is_err());
}
