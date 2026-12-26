// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, NonlinearFoundationInput, nonlinear_foundation_response};

fn input() -> NonlinearFoundationInput {
    NonlinearFoundationInput { ultimate_force: 100_000.0, initial_stiffness: 1.0e6, settlement: 0.05 }
}

#[test]
fn nonlinear_foundation_matches_two_independent_hand_calculations() {
    let first = nonlinear_foundation_response(&input()).expect("50 mm settlement example");
    assert!((first.force - 33_333.333333333336).abs() < 1.0e-8);
    assert!((first.tangent_stiffness - 444_444.4444444444).abs() < 1.0e-8);

    let second = nonlinear_foundation_response(&NonlinearFoundationInput { settlement: 0.15, ..input() }).expect("150 mm settlement example");
    assert!((second.force - 60_000.0).abs() < 1.0e-8);
    assert!((second.tangent_stiffness - 160_000.0).abs() < 1.0e-8);
}

#[test]
fn nonlinear_foundation_is_odd_in_settlement_and_bounded_in_compression() {
    // z axis upwards: a compressive settlement is negative.
    // Qu = 100 kN, K = 1e6 N/m, s = -0.05 m:
    // F = s / (1/K + |s|/Qu) = -0.05 / (1e-6 + 0.05/1e5) = -0.05 / 1.5e-6 = -33 333.33 N
    // kt = (1/K) / (1.5e-6)^2 = 1e-6 / 2.25e-12 = 444 444.44 N/m
    let compression = nonlinear_foundation_response(&NonlinearFoundationInput { settlement: -0.05, ..input() }).expect("compressive settlement");
    assert!((compression.force + 33_333.333333333336).abs() < 1.0e-8);
    assert!((compression.tangent_stiffness - 444_444.4444444444).abs() < 1.0e-8);
    // s = -0.15 m: F = -0.15 / (1e-6 + 1.5e-6) = -60 000 N; at s = -Qu/K = -0.1 m the signed form diverged,
    // here F = -0.1 / 2e-6 = -50 000 N.
    let deep = nonlinear_foundation_response(&NonlinearFoundationInput { settlement: -0.15, ..input() }).expect("deep settlement");
    assert!((deep.force + 60_000.0).abs() < 1.0e-8);
    let singular = nonlinear_foundation_response(&NonlinearFoundationInput { settlement: -0.1, ..input() }).expect("former singular point");
    assert!((singular.force + 50_000.0).abs() < 1.0e-8);
}

#[test]
fn nonlinear_foundation_handles_zero_settlement_and_invalid_data() {
    let zero = nonlinear_foundation_response(&NonlinearFoundationInput { settlement: 0.0, ..input() }).expect("zero settlement example");
    assert_eq!(zero.force, 0.0);
    assert_eq!(zero.tangent_stiffness, 1.0e6);

    assert!(matches!(
        nonlinear_foundation_response(&NonlinearFoundationInput { ultimate_force: 0.0, ..input() }),
        Err(AnalysisError::InvalidProperties { .. })
    ));
}
