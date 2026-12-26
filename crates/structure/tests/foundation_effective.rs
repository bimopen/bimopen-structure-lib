// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, FoundationEffectiveInput, foundation_effective_dimensions};

fn input() -> FoundationEffectiveInput {
    FoundationEffectiveInput { width: 2.0, length: 4.0, eccentricity_width: 0.2, eccentricity_length: -0.5 }
}

#[test]
fn effective_dimensions_match_two_independent_hand_calculations() {
    let first = foundation_effective_dimensions(&input()).expect("eccentric foundation example");
    assert!((first.width - 1.6).abs() < 1.0e-12);
    assert!((first.length - 3.0).abs() < 1.0e-12);
    assert!((first.area - 4.8).abs() < 1.0e-12);

    let second = foundation_effective_dimensions(&FoundationEffectiveInput { eccentricity_width: 0.0, eccentricity_length: 0.0, ..input() })
        .expect("centred foundation example");
    assert!((second.width - 2.0).abs() < 1.0e-12);
    assert!((second.length - 4.0).abs() < 1.0e-12);
    assert!((second.area - 8.0).abs() < 1.0e-12);
}

#[test]
fn effective_dimensions_reject_excess_eccentricity_and_invalid_data() {
    assert!(matches!(
        foundation_effective_dimensions(&FoundationEffectiveInput { eccentricity_width: 1.0, ..input() }),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(foundation_effective_dimensions(&FoundationEffectiveInput { width: 0.0, ..input() }).is_err());
}
