// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{RcWallDuctilityInput, check_rc_wall_ductility};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn wall_ductility_uses_absolute_base_moment() {
    let check = check_rc_wall_ductility(
        &RcWallDuctilityInput { period: 2.0, characteristic_period: 1.0, behaviour_factor: 4.0, base_moment: -0.5e6, base_moment_capacity: 1.0e6 },
        &Ntc2018,
    )
    .expect("negative base-moment example");
    assert!((check.q0 - 2.0).abs() < 1.0e-12);
    assert!((check.period_ratio - 0.5).abs() < 1.0e-12);
    assert!((check.curvature_demand - 3.6).abs() < 1.0e-12);
}
