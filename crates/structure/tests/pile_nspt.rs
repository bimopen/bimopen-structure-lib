// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{
    AnalysisError, PileAxialAction, PileAxialInput, PileNsptBaseInput, PileNsptShaftLayer, check_pile_axial_capacity, pile_nspt_base_capacity,
    pile_nspt_shaft_capacity,
};

fn layers() -> Vec<PileNsptShaftLayer> {
    vec![PileNsptShaftLayer { lateral_area: 10.0, blow_count: 20.0 }, PileNsptShaftLayer { lateral_area: 8.0, blow_count: 25.0 }]
}

#[test]
fn meyerhof_nspt_matches_hand_calculation_and_feeds_axial_check() {
    // Base, Meyerhof 1976: L/D = 5, N = 30: qp = min(40 * 30 * 5, 400 * 30) = min(6000, 12 000) = 6000 kPa
    // Qp = 6 000 000 Pa * 0.4 m² = 2 400 000 N
    let base = pile_nspt_base_capacity(&PileNsptBaseInput { base_area: 0.4, blow_count: 30.0, length_to_diameter: 5.0 }).expect("NSPT base example");
    // Shaft: fs = 2 N kPa: 10 m² * 2 * 20 kPa + 8 m² * 2 * 25 kPa = 400 000 + 400 000 = 800 000 N
    let shaft = pile_nspt_shaft_capacity(&layers()).expect("NSPT shaft example");
    assert!((base - 2_400_000.0).abs() < 1.0e-6);
    assert!((shaft - 800_000.0).abs() < 1.0e-6);

    let axial = check_pile_axial_capacity(&PileAxialInput {
        base_capacity: base,
        shaft_capacity: shaft,
        self_weight: 60_000.0,
        demand: 450_000.0,
        action: PileAxialAction::Compression,
    })
    .expect("combined NSPT axial example");
    assert!((axial.capacity - 3_140_000.0).abs() < 1.0e-6);
    assert!((axial.utilization - 450_000.0 / 3_140_000.0).abs() < 1.0e-12);
    assert!(axial.satisfied);
}

#[test]
fn meyerhof_nspt_base_is_capped_at_400_n_kpa() {
    // L/D = 20, N = 30: 40 * 30 * 20 = 24 000 kPa > 400 * 30 = 12 000 kPa -> Qp = 12 000 000 * 0.4 = 4 800 000 N
    let base = pile_nspt_base_capacity(&PileNsptBaseInput { base_area: 0.4, blow_count: 30.0, length_to_diameter: 20.0 }).expect("capped base");
    assert!((base - 4_800_000.0).abs() < 1.0e-6);
}

#[test]
fn meyerhof_nspt_validates_parameters() {
    assert!(matches!(
        pile_nspt_base_capacity(&PileNsptBaseInput { base_area: 0.4, blow_count: 0.0, length_to_diameter: 5.0 }),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(pile_nspt_base_capacity(&PileNsptBaseInput { base_area: 0.4, blow_count: 30.0, length_to_diameter: 0.0 }).is_err());
    let mut invalid_layers = layers();
    invalid_layers[0].lateral_area = 0.0;
    assert!(pile_nspt_shaft_capacity(&invalid_layers).is_err());
    assert_eq!(pile_nspt_shaft_capacity(&[]).expect("no shaft layers"), 0.0);
}
