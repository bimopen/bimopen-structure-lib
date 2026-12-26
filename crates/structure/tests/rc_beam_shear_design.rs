// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcDuctilityClass, rc_beam_design_shear};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn rc_beam_shear_matches_both_ductility_class_hand_calculations() {
    let class_a =
        rc_beam_design_shear(20_000.0, 10_000.0, 0.3, 4.0, 150_000.0, 200_000.0, RcDuctilityClass::High, &Ntc2018).expect("class A beam shear example");
    let class_b =
        rc_beam_design_shear(20_000.0, 10_000.0, 0.3, 4.0, 150_000.0, 200_000.0, RcDuctilityClass::Medium, &Ntc2018).expect("class B beam shear example");
    assert!((class_a - 151_000.0).abs() < 1.0e-9);
    assert!((class_b - 142_250.0).abs() < 1.0e-9);
}

#[test]
fn rc_beam_shear_rejects_invalid_data() {
    assert!(matches!(
        rc_beam_design_shear(20_000.0, 10_000.0, 0.3, 0.0, 150_000.0, 200_000.0, RcDuctilityClass::High, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(rc_beam_design_shear(20_000.0, 10_000.0, -0.3, 4.0, 150_000.0, 200_000.0, RcDuctilityClass::High, &Ntc2018).is_err());
}
