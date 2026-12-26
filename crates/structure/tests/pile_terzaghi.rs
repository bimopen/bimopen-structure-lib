// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, PileTerzaghiBaseInput, pile_terzaghi_base_capacity};

fn input() -> PileTerzaghiBaseInput {
    PileTerzaghiBaseInput {
        tip_pressure: 200_000.0,
        bearing_factor: 20.0,
        cohesion: 10_000.0,
        unit_weight: 20_000.0,
        diameter: 0.5,
        gamma_factor: 12.0,
        base_area: 0.5,
    }
}

#[test]
fn terzaghi_pile_base_matches_two_independent_hand_calculations() {
    // q = 200 000 * 20 + 1.3 * 10 000 * 9 + 0.3 * 0.5 * 20 000 * 12 = 4 000 000 + 117 000 + 36 000 = 4 153 000 Pa
    // Q = 4 153 000 * 0.5 m² = 2 076 500 N (0.6 * D in the weight term gave 2 094 500 N)
    let first = pile_terzaghi_base_capacity(&input()).expect("full Terzaghi example");
    assert!((first - 2_076_500.0).abs() < 1.0e-8);

    let second = pile_terzaghi_base_capacity(&PileTerzaghiBaseInput { unit_weight: 0.0, ..input() }).expect("zero unit-weight example");
    // gamma = 0: Q = (4 000 000 + 117 000) * 0.5 = 2 058 500 N
    assert!((second - 2_058_500.0).abs() < 1.0e-8);
}

#[test]
fn terzaghi_pile_base_rejects_invalid_data() {
    assert!(matches!(pile_terzaghi_base_capacity(&PileTerzaghiBaseInput { diameter: 0.0, ..input() }), Err(AnalysisError::InvalidProperties { .. })));
    assert!(pile_terzaghi_base_capacity(&PileTerzaghiBaseInput { gamma_factor: f64::NAN, ..input() }).is_err());
}
