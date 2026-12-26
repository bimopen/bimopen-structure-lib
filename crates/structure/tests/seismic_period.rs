// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, seismic_period_from_displacement};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn seismic_period_matches_two_independent_hand_calculations() {
    assert!((seismic_period_from_displacement(0.25, &Ntc2018).expect("25 cm example") - 1.0).abs() < 1.0e-12);
    assert!((seismic_period_from_displacement(1.0, &Ntc2018).expect("1 m example") - 2.0).abs() < 1.0e-12);
    assert!((seismic_period_from_displacement(4.0, &Ntc2018).expect("4 m example") - 4.0).abs() < 1.0e-12);
}

#[test]
fn seismic_period_rejects_invalid_displacement() {
    assert!(matches!(seismic_period_from_displacement(0.0, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    assert!(seismic_period_from_displacement(-1.0, &Ntc2018).is_err());
    assert!(seismic_period_from_displacement(f64::NAN, &Ntc2018).is_err());
}
