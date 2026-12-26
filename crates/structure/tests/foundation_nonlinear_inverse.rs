// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, nonlinear_foundation_settlement};

#[test]
fn nonlinear_inverse_matches_two_independent_hand_calculations() {
    let first = nonlinear_foundation_settlement(50_000.0, 100_000.0, 1.0e6).expect("50 kN example");
    assert!((first - 0.1).abs() < 1.0e-12);

    let second = nonlinear_foundation_settlement(25_000.0, 100_000.0, 1.0e6).expect("25 kN example");
    assert!((second - 0.03333333333333333).abs() < 1.0e-12);
}

#[test]
fn nonlinear_inverse_is_odd_in_force() {
    // F = -30 kN, Qu = 100 kN, K = 1e6 N/m: s = F / (K (1 - |F|/Qu)) = -30 000 / (1e6 * 0.7) = -0.042857 m
    let compression = nonlinear_foundation_settlement(-30_000.0, 100_000.0, 1.0e6).expect("compressive force");
    assert!((compression + 0.04285714285714286).abs() < 1.0e-12);
}

#[test]
fn nonlinear_inverse_enforces_ultimate_force_domain() {
    assert!(matches!(nonlinear_foundation_settlement(100_000.0, 100_000.0, 1.0e6), Err(AnalysisError::InvalidProperties { .. })));
    assert!(nonlinear_foundation_settlement(50_000.0, 100_000.0, 0.0).is_err());
}
