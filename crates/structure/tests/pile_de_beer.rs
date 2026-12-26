// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, FoundationCptSoil, PileCptShaftLayer, pile_cpt_shaft_capacity, pile_de_beer_unit_resistance};

#[test]
fn de_beer_matches_hand_calculated_branches_and_feeds_shaft_capacity() {
    let low = pile_de_beer_unit_resistance(10.0e6).expect("below threshold");
    let high = pile_de_beer_unit_resistance(30.0e6).expect("above threshold");
    assert!((low - 66_666.66666666667).abs() < 1.0e-9);
    assert!((high - 150_000.0).abs() < 1.0e-9);
    assert!((pile_de_beer_unit_resistance(20.0e6).expect("threshold") - 100_000.0).abs() < 1.0e-9);

    let shaft = pile_cpt_shaft_capacity(&[
        PileCptShaftLayer { lateral_area: 10.0, unit_resistance: low, soil: FoundationCptSoil::Cohesive },
        PileCptShaftLayer { lateral_area: 8.0, unit_resistance: high, soil: FoundationCptSoil::Cohesionless },
    ])
    .expect("combined De Beer shaft example");
    assert!((shaft - 3_066_666.6666666665).abs() < 1.0e-8);
}

#[test]
fn de_beer_rejects_invalid_tip_resistance() {
    assert!(matches!(pile_de_beer_unit_resistance(0.0), Err(AnalysisError::InvalidProperties { .. })));
    assert!(pile_de_beer_unit_resistance(f64::NAN).is_err());
}
