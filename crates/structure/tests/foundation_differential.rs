// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, FoundationDifferentialInput, check_foundation_differential};

fn input() -> FoundationDifferentialInput {
    FoundationDifferentialInput { settlements: vec![0.012, 0.008], distance: 4.0, limit: 0.002 }
}

#[test]
fn foundation_differential_matches_two_independent_hand_calculations() {
    let first = check_foundation_differential(&input()).expect("differential example");
    assert!((first.maximum - 0.012).abs() < 1.0e-12);
    assert!((first.minimum - 0.008).abs() < 1.0e-12);
    assert!((first.differential - 0.004).abs() < 1.0e-12);
    assert!((first.rotation - 0.001).abs() < 1.0e-12);
    assert!((first.utilization - 0.5).abs() < 1.0e-12);
    assert!(first.satisfied);

    let second = check_foundation_differential(&FoundationDifferentialInput { limit: 0.0005, ..input() }).expect("reduced-limit example");
    assert!((second.utilization - 2.0).abs() < 1.0e-12);
    assert!(!second.satisfied);
}

#[test]
fn foundation_differential_rejects_invalid_data() {
    assert!(matches!(
        check_foundation_differential(&FoundationDifferentialInput { settlements: Vec::new(), ..input() }),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(check_foundation_differential(&FoundationDifferentialInput { distance: 0.0, ..input() }).is_err());
}
