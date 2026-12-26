// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, foundation_bearing_factors};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn bearing_factors_match_two_independent_hand_calculations() {
    let factors = foundation_bearing_factors(std::f64::consts::FRAC_PI_6, &Ntc2018).expect("30-degree factors");
    assert!((factors.nq - 18.401122218709).abs() < 1.0e-12);
    assert!((factors.nc - 30.139627791519).abs() < 1.0e-12);
    // Ngamma = 2 (Nq - 1) tan30° = 2 * 17.401122 * 0.577350 = 20.093085 (EN 1997-1 Annex D)
    assert!((factors.n_gamma - 20.093085194346).abs() < 1.0e-12);

    let zero = foundation_bearing_factors(0.0, &Ntc2018).expect("zero-friction limit");
    assert!((zero.nq - 1.0).abs() < 1.0e-12);
    assert!((zero.nc - std::f64::consts::PI - 2.0).abs() < 1.0e-12);
    assert_eq!(zero.n_gamma, 0.0);
}

#[test]
fn bearing_factors_reject_invalid_angles() {
    assert!(matches!(foundation_bearing_factors(-0.1, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    assert!(foundation_bearing_factors(std::f64::consts::FRAC_PI_2, &Ntc2018).is_err());
}
