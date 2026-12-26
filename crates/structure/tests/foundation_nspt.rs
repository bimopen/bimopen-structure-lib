// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, FoundationNsptInput, check_foundation_nspt};

fn input() -> FoundationNsptInput {
    FoundationNsptInput { width: 2.0, depth: 2.0, blow_count: 30.0, demand_pressure: 180_000.0 }
}

#[test]
fn nspt_bearing_matches_two_independent_hand_calculations() {
    // Unit 0.020394 kg/cm² = 0.020394 * 98 066.5 = 1999.968 Pa.
    // B = 2 m > 1.2 m, D = 2 m, N = 30: Kd = min(1 + 0.33 * 2/2, 1.33) = 1.33
    // q = 1999.968 * (2.3/2)^2 * 30/0.6 * 1.33 = 1999.968 * 1.3225 * 50 * 1.33 = 175 889.70 Pa
    // utilization = 180 000 / 175 889.70 = 1.023369
    let wide = check_foundation_nspt(&input()).expect("wide-foundation example");
    assert!((wide.depth_factor - 1.33).abs() < 1.0e-12);
    assert!((wide.capacity - 175_889.703397196).abs() < 1.0e-6);
    assert!((wide.utilization - 1.023368602729).abs() < 1.0e-12);
    assert!(!wide.satisfied);

    let narrow =
        check_foundation_nspt(&FoundationNsptInput { width: 0.6, depth: 0.0, blow_count: 10.0, demand_pressure: 90_000.0 }).expect("narrow-foundation example");
    assert!((narrow.depth_factor - 1.0).abs() < 1.0e-12);
    // B = 0.6 m <= 1.2 m, D = 0, N = 10: Kd = 1; q = 1999.968 * 10/0.4 = 49 999.21 Pa (no width term)
    // utilization = 90 000 / 49 999.21 = 1.800029
    assert!((narrow.capacity - 49_999.205025).abs() < 1.0e-6);
    assert!((narrow.utilization - 1.800028619555).abs() < 1.0e-12);
    assert!(!narrow.satisfied);
}

#[test]
fn nspt_width_term_applies_only_to_wide_foundations() {
    // Narrow footings: q independent of B (N/F1). Wide footings: q decreases with B towards N/F2.
    let at = |width: f64| check_foundation_nspt(&FoundationNsptInput { width, depth: 0.0, blow_count: 30.0, demand_pressure: 0.0 }).expect("example").capacity;
    assert!((at(0.5) - at(1.0)).abs() < 1.0e-9);
    assert!(at(2.0) > at(4.0) && at(4.0) > at(10.0));
    // B = 10 m: q = 1999.968 * (10.3/10)^2 * 30/0.6 = 106 088.31 Pa
    assert!((at(10.0) - 106_088.313222045).abs() < 1.0e-6);
}

#[test]
fn nspt_bearing_rejects_invalid_data() {
    assert!(matches!(check_foundation_nspt(&FoundationNsptInput { width: 0.0, ..input() }), Err(AnalysisError::InvalidProperties { .. })));
    assert!(check_foundation_nspt(&FoundationNsptInput { blow_count: f64::NAN, ..input() }).is_err());
    assert!(check_foundation_nspt(&FoundationNsptInput { demand_pressure: -1.0, ..input() }).is_err());
}
