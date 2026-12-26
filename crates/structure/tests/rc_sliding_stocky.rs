// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{RcSlidingInput, check_rc_sliding};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn stocky_wall_requires_sufficient_inclined_reinforcement() {
    let materials = rc::materials();
    let check = check_rc_sliding(
        &RcSlidingInput {
            vertical_area: 0.001,
            inclined_area: 0.002,
            inclined_angle_degrees: 45.0,
            wall_length: 2.0,
            wall_thickness: 0.2,
            neutral_axis_ratio: 0.5,
            axial_compression: 500_000.0,
            moment: 400_000.0,
            shear: 300_000.0,
            wall_height: Some(3.0),
        },
        &materials,
        30.0e6,
        &Ntc2018,
    )
    .expect("stocky wall with adequate inclined reinforcement");
    // NTC 2018 eq. 7.4.21: Vid = 391.3e6·2.0e-3·cos 45° = 553 381.77 N > VEd/2 = 150 000 N
    // VRd,S = 96 801.75 + 553 381.77 + 417 390 = 1 067 573.52 N; 300 000/1 067 573.52 = 0.281011
    assert!((check.inclined_capacity - 553_381.766956592).abs() < 1.0e-6, "inclined={}", check.inclined_capacity);
    assert!((check.capacity - 1_067_573.515339563).abs() < 1.0e-6);
    assert!(check.inclined_satisfied);
    assert!((check.utilization - 0.281011092622).abs() < 1.0e-12);
    assert!(check.satisfied);
}
