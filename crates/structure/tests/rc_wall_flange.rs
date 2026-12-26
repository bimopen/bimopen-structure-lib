// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, rc_wall_effective_flange_width};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn rc_wall_flange_matches_each_governing_limit() {
    let actual = rc_wall_effective_flange_width(1.0, 12.0, 3.0, &Ntc2018).expect("actual flange width governs");
    assert!((actual - 1.0).abs() < 1.0e-12);

    let height = rc_wall_effective_flange_width(2.0, 8.0, 6.0, &Ntc2018).expect("wall height governs");
    assert!((height - 2.0).abs() < 1.0e-12);

    let distance = rc_wall_effective_flange_width(2.0, 12.0, 2.0, &Ntc2018).expect("web distance governs");
    assert!((distance - 1.0).abs() < 1.0e-12);
}

#[test]
fn rc_wall_flange_rejects_invalid_geometry() {
    assert!(matches!(rc_wall_effective_flange_width(-0.1, 8.0, 3.0, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    assert!(rc_wall_effective_flange_width(1.0, 0.0, 3.0, &Ntc2018).is_err());
    assert!(rc_wall_effective_flange_width(1.0, 8.0, 0.0, &Ntc2018).is_err());
    assert!(rc_wall_effective_flange_width(1.0, f64::NAN, 3.0, &Ntc2018).is_err());
}
