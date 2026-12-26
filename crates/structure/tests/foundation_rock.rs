// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, FoundationRockInput, check_foundation_rock};

fn input() -> FoundationRockInput {
    FoundationRockInput { intact_capacity: 2.0e6, rqd: 0.8, demand_pressure: 1.0e6 }
}

#[test]
fn rock_bearing_matches_two_independent_hand_calculations() {
    let first = check_foundation_rock(&input()).expect("RQD 80 percent example");
    assert!((first.reduction_factor - 0.64).abs() < 1.0e-12);
    assert!((first.capacity - 1.28e6).abs() < 1.0e-8);
    assert!((first.utilization - 0.78125).abs() < 1.0e-12);
    assert!(first.satisfied);

    let second = check_foundation_rock(&FoundationRockInput { rqd: 0.5, demand_pressure: 750_000.0, ..input() }).expect("RQD 50 percent example");
    assert!((second.reduction_factor - 0.25).abs() < 1.0e-12);
    assert!((second.capacity - 500_000.0).abs() < 1.0e-8);
    assert!((second.utilization - 1.5).abs() < 1.0e-12);
    assert!(!second.satisfied);
}

#[test]
fn rock_bearing_validates_rqd_and_zero_capacity() {
    let zero = check_foundation_rock(&FoundationRockInput { rqd: 0.0, ..input() }).expect("zero-RQD example");
    assert_eq!(zero.capacity, 0.0);
    assert!(zero.utilization.is_infinite());
    assert!(!zero.satisfied);

    assert!(matches!(check_foundation_rock(&FoundationRockInput { rqd: 80.0, ..input() }), Err(AnalysisError::InvalidProperties { .. })));
    assert!(check_foundation_rock(&FoundationRockInput { intact_capacity: -1.0, ..input() }).is_err());
}
