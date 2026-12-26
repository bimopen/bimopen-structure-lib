// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, PileBowlesBaseInput, pile_bowles_base_capacity};

fn input() -> PileBowlesBaseInput {
    PileBowlesBaseInput {
        tip_pressure: 100_000.0,
        cohesion: 10_000.0,
        cohesion_factor: 8.0,
        base_area: 0.4,
        friction_angle: std::f64::consts::FRAC_PI_6,
        length_to_diameter: 5.0,
    }
}

#[test]
fn bowles_base_matches_two_independent_hand_calculations() {
    let example = pile_bowles_base_capacity(&input()).expect("30-degree example");
    assert!((example.bearing_factor - 18.401122218709).abs() < 1.0e-12);
    assert!((example.shape_factor - 1.577350269190).abs() < 1.0e-12);
    assert!((example.depth_factor - 1.396466651250).abs() < 1.0e-12);
    assert!((example.capacity - 1_653_298.624733759).abs() < 1.0e-8);

    let zero_friction = pile_bowles_base_capacity(&PileBowlesBaseInput { tip_pressure: 200_000.0, base_area: 0.5, friction_angle: 0.0, ..input() })
        .expect("zero-friction example");
    assert!((zero_friction.bearing_factor - 1.0).abs() < 1.0e-12);
    assert!((zero_friction.shape_factor - 1.0).abs() < 1.0e-12);
    assert!((zero_friction.depth_factor - 1.0).abs() < 1.0e-12);
    assert!((zero_friction.capacity - 140_000.0).abs() < 1.0e-8);
}

#[test]
fn bowles_base_rejects_invalid_data() {
    assert!(matches!(
        pile_bowles_base_capacity(&PileBowlesBaseInput { friction_angle: std::f64::consts::FRAC_PI_2, ..input() }),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(pile_bowles_base_capacity(&PileBowlesBaseInput { cohesion_factor: 10.0, ..input() }).is_err());
    assert!(pile_bowles_base_capacity(&PileBowlesBaseInput { length_to_diameter: 0.0, ..input() }).is_err());
}
