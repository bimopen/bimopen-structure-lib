// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, FoundationEffectiveBearingInput, check_foundation_effective_bearing};

fn input() -> FoundationEffectiveBearingInput {
    FoundationEffectiveBearingInput { axial_force: 1.0e6, width: 2.0, length: 4.0, moment_width: 100_000.0, moment_length: 0.0, capacity_pressure: 150_000.0 }
}

#[test]
fn effective_bearing_matches_two_independent_hand_calculations() {
    let first = check_foundation_effective_bearing(&input()).expect("effective-area example");
    assert!((first.effective_width - 1.8).abs() < 1.0e-12);
    assert!((first.effective_length - 4.0).abs() < 1.0e-12);
    assert!((first.effective_area - 7.2).abs() < 1.0e-12);
    assert!((first.average_pressure - 138_888.8888888889).abs() < 1.0e-8);
    assert!((first.utilization - 0.9259259259259259).abs() < 1.0e-12);
    assert!(first.satisfied);

    let second =
        check_foundation_effective_bearing(&FoundationEffectiveBearingInput { capacity_pressure: 120_000.0, ..input() }).expect("reduced-capacity example");
    assert!((second.utilization - 1.1574074074074074).abs() < 1.0e-12);
    assert!(!second.satisfied);
}

#[test]
fn effective_bearing_rejects_invalid_data() {
    assert!(matches!(
        check_foundation_effective_bearing(&FoundationEffectiveBearingInput { moment_width: 1.0e6, ..input() }),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(check_foundation_effective_bearing(&FoundationEffectiveBearingInput { capacity_pressure: 0.0, ..input() }).is_err());
}
