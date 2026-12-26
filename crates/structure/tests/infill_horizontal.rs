// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, InfillHorizontalInput, check_infill_horizontal_load};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> InfillHorizontalInput {
    InfillHorizontalInput {
        height: 3.0,
        length: 2.0,
        connected_thickness: 0.2,
        weight: 100_000.0,
        masonry_strength: 5.0e6,
        horizontal_line_load: 7_500.0,
        load_height: 1.2,
    }
}

#[test]
fn horizontal_load_matches_two_independent_hand_calculations() {
    let first = check_infill_horizontal_load(&input(), &Ntc2018).expect("first horizontal-load example");
    assert!((first.base_stress - 250_000.0).abs() < 1.0e-9);
    assert!((first.middle_stress - 150_000.0).abs() < 1.0e-9);
    assert!((first.base_moment - 9_411.764705882355).abs() < 1.0e-9);
    assert!((first.middle_moment - 5_788.235294117648).abs() < 1.0e-9);
    assert!((first.force_capacity - 15_882.352941176476).abs() < 1.0e-9);
    assert!((first.horizontal_demand - 15_000.0).abs() < 1.0e-9);
    assert!((first.utilization - 0.9444444444444444).abs() < 1.0e-12);
    assert!(first.satisfied);

    let second = check_infill_horizontal_load(&InfillHorizontalInput { weight: 50_000.0, horizontal_line_load: 5_000.0, ..input() }, &Ntc2018)
        .expect("reduced-weight horizontal-load example");
    assert!((second.base_moment - 4_852.941176470589).abs() < 1.0e-9);
    assert!((second.middle_moment - 2_947.058823529412).abs() < 1.0e-9);
    assert!((second.force_capacity - 8_137.254901960786).abs() < 1.0e-9);
    assert!((second.horizontal_demand - 10_000.0).abs() < 1.0e-9);
    assert!((second.utilization - 1.2289156626506024).abs() < 1.0e-12);
    assert!(!second.satisfied);
}

#[test]
fn horizontal_load_handles_zero_capacity_and_invalid_geometry() {
    let zero = check_infill_horizontal_load(&InfillHorizontalInput { weight: 0.0, ..input() }, &Ntc2018).expect("zero-weight example");
    assert_eq!(zero.force_capacity, 0.0);
    assert!(zero.utilization.is_infinite());
    assert!(!zero.satisfied);

    assert!(matches!(
        check_infill_horizontal_load(&InfillHorizontalInput { load_height: 3.0, ..input() }, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(check_infill_horizontal_load(&InfillHorizontalInput { horizontal_line_load: -1.0, ..input() }, &Ntc2018).is_err());
}
