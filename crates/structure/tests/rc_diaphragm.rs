// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, rc_diaphragm_design_action};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn rc_diaphragm_action_matches_both_signs_and_rejects_invalid_data() {
    let positive = rc_diaphragm_design_action(100_000.0, &Ntc2018).expect("positive diaphragm action");
    assert!((positive.amplification - 1.3).abs() < 1.0e-12);
    assert!((positive.signed_action - 130_000.0).abs() < 1.0e-8);
    assert!((positive.action - 130_000.0).abs() < 1.0e-8);

    let negative = rc_diaphragm_design_action(-80_000.0, &Ntc2018).expect("negative diaphragm action");
    assert!((negative.signed_action + 104_000.0).abs() < 1.0e-8);
    assert!((negative.action - 104_000.0).abs() < 1.0e-8);

    assert!(matches!(rc_diaphragm_design_action(f64::NAN, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    assert!(rc_diaphragm_design_action(f64::INFINITY, &Ntc2018).is_err());
}
