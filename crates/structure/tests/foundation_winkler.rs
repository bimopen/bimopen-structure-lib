// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, FoundationWinklerInput, foundation_winkler_modulus};

fn input() -> FoundationWinklerInput {
    FoundationWinklerInput { soil_modulus: 50.0e6, poisson_ratio: 0.25, diameter: 0.5, pile_modulus: 30.0e9, pile_inertia: 0.01 }
}

#[test]
fn winkler_modulus_matches_two_independent_hand_calculations() {
    let first = foundation_winkler_modulus(&input()).expect("first Winkler example");
    assert!((first.stiffness_ratio - 0.010416666666666666).abs() < 1.0e-12);
    assert!((first.horizontal_modulus - 72_918_790.12330867).abs() < 1.0e-6);

    let second = foundation_winkler_modulus(&FoundationWinklerInput { soil_modulus: 25.0e6, ..input() }).expect("reduced-soil-modulus example");
    assert!((second.stiffness_ratio - 0.005208333333333333).abs() < 1.0e-12);
    assert!((second.horizontal_modulus - 34_413_086.45460932).abs() < 1.0e-6);
}

#[test]
fn winkler_modulus_rejects_invalid_data() {
    assert!(matches!(foundation_winkler_modulus(&FoundationWinklerInput { poisson_ratio: 1.0, ..input() }), Err(AnalysisError::InvalidProperties { .. })));
    assert!(foundation_winkler_modulus(&FoundationWinklerInput { pile_inertia: 0.0, ..input() }).is_err());
}
