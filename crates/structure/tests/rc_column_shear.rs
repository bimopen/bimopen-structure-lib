// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcDuctilityClass, rc_column_design_shear};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn rc_column_shear_matches_both_ductility_classes_and_validates_data() {
    let class_a = rc_column_design_shear(200_000.0, 250_000.0, 3.0, RcDuctilityClass::High, &Ntc2018).expect("class A shear example");
    let class_b = rc_column_design_shear(200_000.0, 250_000.0, 3.0, RcDuctilityClass::Medium, &Ntc2018).expect("class B shear example");
    assert!((class_a - 195_000.0).abs() < 1.0e-9);
    assert!((class_b - 165_000.0).abs() < 1.0e-9);

    assert!(matches!(rc_column_design_shear(200_000.0, 250_000.0, 0.0, RcDuctilityClass::High, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    assert!(rc_column_design_shear(f64::NAN, 250_000.0, 3.0, RcDuctilityClass::High, &Ntc2018).is_err());
}
