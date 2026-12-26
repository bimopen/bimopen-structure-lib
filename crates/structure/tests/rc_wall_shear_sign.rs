// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{RcWallShearInput, check_rc_wall_shear};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn wall_shear_uses_absolute_action_values_for_ratio_and_capacity() {
    // Same data as tests/rc_wall_shear.rs with MEd = -300 kN·m and VEd = -100 kN:
    //   αs = |-300 000| / (|-100 000| · 2.0) = 1.5 -> [7.4.16]
    //   VRd = VRd,c + 0.75 ρh fyd bw αs lw = 169 596.59 + 176 085 = 345 681.59 N
    //   utilization = 100 000 / 345 681.59 = 0.289284
    let materials = rc::materials();
    let check = check_rc_wall_shear(
        &RcWallShearInput {
            wall_length: 2.0,
            wall_thickness: 0.2,
            vertical_area: 0.001,
            horizontal_ratio: 0.001,
            vertical_ratio: 0.001,
            moment: -300_000.0,
            axial_compression: 500_000.0,
            shear: -100_000.0,
            critical_region: true,
        },
        &materials,
        30.0e6,
        1.5,
        &Ntc2018,
    )
    .expect("negative moment and shear example");
    assert!((check.shear_ratio - 1.5).abs() < 1.0e-12);
    assert!(!check.eurocode_branch);
    assert!((check.horizontal_capacity - 345_681.589_810_205).abs() < 1.0e-6);
    assert!((check.horizontal_utilization - 0.289_283_557_319).abs() < 1.0e-11);
    assert!(check.satisfied);
}
