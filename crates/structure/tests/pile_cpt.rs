// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{
    AnalysisError, FoundationCptSoil, PileAxialAction, PileAxialInput, PileCptBaseInput, PileCptShaftLayer, check_pile_axial_capacity, pile_cpt_base_capacity,
    pile_cpt_shaft_capacity,
};

fn layers() -> Vec<PileCptShaftLayer> {
    vec![
        PileCptShaftLayer { lateral_area: 10.0, unit_resistance: 30_000.0, soil: FoundationCptSoil::Cohesive },
        PileCptShaftLayer { lateral_area: 8.0, unit_resistance: 20_000.0, soil: FoundationCptSoil::Cohesionless },
    ]
}

#[test]
fn meyerhof_cpt_matches_hand_calculation_and_feeds_axial_check() {
    let base = pile_cpt_base_capacity(&PileCptBaseInput { base_area: 0.4, tip_resistance: 5.0e6 }).expect("CPT base example");
    let shaft = pile_cpt_shaft_capacity(&layers()).expect("CPT shaft example");
    assert!((base - 2_000_000.0).abs() < 1.0e-8);
    assert!((shaft - 620_000.0).abs() < 1.0e-8);

    let axial = check_pile_axial_capacity(&PileAxialInput {
        base_capacity: base,
        shaft_capacity: shaft,
        self_weight: 120_000.0,
        demand: 2_000_000.0,
        action: PileAxialAction::Compression,
    })
    .expect("combined CPT axial example");
    assert!((axial.capacity - 2_500_000.0).abs() < 1.0e-8);
    assert!((axial.utilization - 0.8).abs() < 1.0e-12);
    assert!(axial.satisfied);
}

#[test]
fn meyerhof_cpt_validates_parameters() {
    assert!(matches!(pile_cpt_base_capacity(&PileCptBaseInput { base_area: 0.0, tip_resistance: 5.0e6 }), Err(AnalysisError::InvalidProperties { .. })));
    let mut invalid_layers = layers();
    invalid_layers[0].unit_resistance = f64::NAN;
    assert!(pile_cpt_shaft_capacity(&invalid_layers).is_err());
    assert_eq!(pile_cpt_shaft_capacity(&[]).expect("no shaft layers"), 0.0);
}
