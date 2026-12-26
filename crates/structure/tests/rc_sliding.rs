// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{AnalysisError, RcSlidingInput, check_rc_sliding};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcSlidingInput {
    RcSlidingInput {
        vertical_area: 0.001,
        inclined_area: 0.0005,
        inclined_angle_degrees: 45.0,
        wall_length: 2.0,
        wall_thickness: 0.20,
        neutral_axis_ratio: 0.5,
        axial_compression: 500_000.0,
        moment: 400_000.0,
        shear: 300_000.0,
        // hw/lw = 1.5
        wall_height: Some(3.0),
    }
}

#[test]
fn sliding_matches_two_independent_numeric_examples() {
    let materials = rc::materials();
    let first = check_rc_sliding(&input(), &materials, 30.0e6, &Ntc2018).expect("sliding example");
    assert!((first.shear_ratio - 2.0 / 3.0).abs() < 1.0e-12);
    assert!((first.dowel_capacity - 96_801.748382971).abs() < 1.0e-9);
    // NTC 2018 eq. 7.4.21: Vid = fyd·Asi·cos 45° = 391.3e6·5.0e-4·0.707107 = 138 345.44 N
    // Vdd = min(1.3·1.0e-3·sqrt(14.17e6·391.3e6), 0.25·391.3e6·1.0e-3) = min(96 801.75, 97 825) = 96 801.75 N
    // Vfd = min(0.6·((1.0e-3·391.3e6 + 500 000)·0.5 + 400 000/1.6), 0.5·0.528·14.17e6·0.5·2·0.2) = min(417 390, 748 176)
    // VRd,S = 96 801.75 + 138 345.44 + 417 390 = 652 537.19 N; 300 000/652 537.19 = 0.459744
    assert!((first.inclined_capacity - 138_345.441739148).abs() < 1.0e-6);
    assert!((first.friction_capacity - 417_390.0).abs() < 1.0e-6);
    assert!((first.capacity - 652_537.190122119).abs() < 1.0e-6);
    assert!((first.utilization - 0.459743911215).abs() < 1.0e-12);
    assert!(!first.inclined_satisfied);
    assert!(!first.satisfied);

    let second = check_rc_sliding(&RcSlidingInput { shear: 600_000.0, ..input() }, &materials, 30.0e6, &Ntc2018).expect("high shear example");
    // Vid does not depend on the shear: same capacity 652 537.19 N, 600 000/652 537.19 = 0.919488 <= 1, but
    // hw/lw = 1.5 <= 2 and Vid = 138 345 N < VEd/2 = 300 000 N, so not satisfied.
    assert!((second.inclined_capacity - 138_345.441739148).abs() < 1.0e-6);
    assert!((second.capacity - 652_537.190122119).abs() < 1.0e-6);
    assert!((second.utilization - 0.919487822430).abs() < 1.0e-12);
    assert!(!second.inclined_satisfied);
    assert!(!second.satisfied);
}

#[test]
fn sliding_validates_geometry_and_capacity() {
    let materials = rc::materials();
    assert!(check_rc_sliding(&RcSlidingInput { shear: 0.0, ..input() }, &materials, 30.0e6, &Ntc2018).is_err());
    assert!(check_rc_sliding(&RcSlidingInput { neutral_axis_ratio: 0.0, ..input() }, &materials, 30.0e6, &Ntc2018).is_err());
    assert!(check_rc_sliding(&RcSlidingInput { wall_height: Some(0.0), ..input() }, &materials, 30.0e6, &Ntc2018).is_err());
    assert!(matches!(
        check_rc_sliding(&RcSlidingInput { wall_length: 0.0, ..input() }, &materials, 30.0e6, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
}

/// NTC 2018 §7.4.4.5: squat for hw/lw ≤ 2; §7.4.4.5.1: Vid > VEd/2 for the squat walls.
#[test]
fn the_share_of_the_inclined_bars_follows_the_height_over_the_length() {
    let check = |height: Option<f64>, moment: f64| {
        let input = RcSlidingInput { inclined_area: 0.0, moment, shear: 100_000.0, wall_height: height, ..input() };
        check_rc_sliding(&input, &rc::materials(), 30.0e6, &Ntc2018).expect("sliding")
    };
    // αs = 300/(100·2) = 1.5 and 600/(100·2) = 3.
    for (moment, ratio) in [(300_000.0, 1.5), (600_000.0, 3.0)] {
        for (height, due) in [(6.0, false), (4.0, true), (3.0, true)] {
            let check = check(Some(height), moment);
            assert!((check.shear_ratio - ratio).abs() < 1.0e-12);
            assert!(check.utilization < 1.0 && !check.inclined_satisfied);
            assert_eq!((check.inclined_due, check.satisfied), (Some(due), !due), "hw {height}, αs {ratio}");
            assert_eq!(check.unverified(), None);
        }
        // Without the height the resistance is checked and the share is left open by name.
        let open = check(None, moment);
        assert_eq!((open.inclined_due, open.satisfied), (None, true));
        assert_eq!(open.capacity, check(Some(6.0), moment).capacity);
        assert!(open.unverified().expect("open").message().contains("altezza della parete"));
    }
}
