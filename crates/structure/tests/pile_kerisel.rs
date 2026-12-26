// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{
    AnalysisError, PileAxialAction, PileAxialInput, PileKeriselBaseInput, PileKeriselShaftLayer, check_pile_axial_capacity, pile_kerisel_base_capacity,
    pile_kerisel_shaft_capacity,
};

fn base_input() -> PileKeriselBaseInput {
    PileKeriselBaseInput { tip_pressure: 150_000.0, bearing_factor: 15.0, cohesion: 20_000.0, cohesion_factor: 8.0, base_area: 0.4 }
}

fn layers() -> Vec<PileKeriselShaftLayer> {
    vec![
        PileKeriselShaftLayer {
            lateral_area: 8.0,
            cohesion: 4_000.0,
            vertical_stress: 40_000.0,
            horizontal_coefficient: 0.75,
            friction_angle: std::f64::consts::FRAC_PI_4,
        },
        PileKeriselShaftLayer {
            lateral_area: 10.0,
            cohesion: 2_000.0,
            vertical_stress: 60_000.0,
            horizontal_coefficient: 0.5,
            friction_angle: std::f64::consts::FRAC_PI_4,
        },
    ]
}

#[test]
fn kerisel_components_match_hand_calculation_and_feed_axial_check() {
    let base = pile_kerisel_base_capacity(&base_input()).expect("base example");
    let shaft = pile_kerisel_shaft_capacity(&layers()).expect("shaft example");
    assert!((base - 964_000.0).abs() < 1.0e-8);
    assert!((shaft - 592_000.0).abs() < 1.0e-8);

    let axial = check_pile_axial_capacity(&PileAxialInput {
        base_capacity: base,
        shaft_capacity: shaft,
        self_weight: 56_000.0,
        demand: 1_350_000.0,
        action: PileAxialAction::Compression,
    })
    .expect("combined axial example");
    assert!((axial.capacity - 1_500_000.0).abs() < 1.0e-8);
    assert!((axial.utilization - 0.9).abs() < 1.0e-12);
    assert!(axial.satisfied);
}

#[test]
fn kerisel_components_validate_parameters() {
    assert!(matches!(pile_kerisel_base_capacity(&PileKeriselBaseInput { cohesion_factor: 6.0, ..base_input() }), Err(AnalysisError::InvalidProperties { .. })));
    let mut invalid_layers = layers();
    invalid_layers[0].friction_angle = std::f64::consts::FRAC_PI_2;
    assert!(pile_kerisel_shaft_capacity(&invalid_layers).is_err());
    assert_eq!(pile_kerisel_shaft_capacity(&[]).expect("no shaft layers"), 0.0);
}
