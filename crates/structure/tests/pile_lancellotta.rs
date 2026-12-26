// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{
    AnalysisError, PileAxialAction, PileAxialInput, PileLancellottaBaseInput, PileLancellottaShaftLayer, check_pile_axial_capacity,
    pile_lancellotta_base_capacity, pile_lancellotta_shaft_capacity,
};

fn base_input() -> PileLancellottaBaseInput {
    PileLancellottaBaseInput { tip_pressure: 200_000.0, bearing_factor: 20.0, cohesion: 10_000.0, base_area: 0.5 }
}

fn layers() -> Vec<PileLancellottaShaftLayer> {
    vec![
        PileLancellottaShaftLayer {
            lateral_area: 10.0,
            cohesion: 5_000.0,
            vertical_stress: 50_000.0,
            adhesion_factor: 0.6,
            horizontal_coefficient: 0.8,
            friction_angle: std::f64::consts::FRAC_PI_4,
        },
        PileLancellottaShaftLayer {
            lateral_area: 12.0,
            cohesion: 0.0,
            vertical_stress: 80_000.0,
            adhesion_factor: 0.5,
            horizontal_coefficient: 1.0,
            friction_angle: std::f64::consts::FRAC_PI_4,
        },
    ]
}

#[test]
fn lancellotta_components_match_hand_calculation_and_feed_axial_check() {
    let base = pile_lancellotta_base_capacity(&base_input()).expect("base example");
    let shaft = pile_lancellotta_shaft_capacity(&layers()).expect("shaft example");
    assert!((base - 2_045_000.0).abs() < 1.0e-8);
    assert!((shaft - 1_390_000.0).abs() < 1.0e-8);

    let axial = check_pile_axial_capacity(&PileAxialInput {
        base_capacity: base,
        shaft_capacity: shaft,
        self_weight: 435_000.0,
        demand: 2_700_000.0,
        action: PileAxialAction::Compression,
    })
    .expect("combined axial example");
    assert!((axial.capacity - 3_000_000.0).abs() < 1.0e-8);
    assert!((axial.utilization - 0.9).abs() < 1.0e-12);
    assert!(axial.satisfied);
}

#[test]
fn lancellotta_components_validate_parameters() {
    assert!(matches!(
        pile_lancellotta_base_capacity(&PileLancellottaBaseInput { base_area: 0.0, ..base_input() }),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    let mut invalid_layers = layers();
    invalid_layers[0].adhesion_factor = 1.0;
    assert!(pile_lancellotta_shaft_capacity(&invalid_layers).is_err());
    assert!(pile_lancellotta_shaft_capacity(&[]).expect("no shaft layers") == 0.0);
}
