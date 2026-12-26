// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{RcWallShearInput, check_rc_wall_shear};
use bimopen_structure_norm_ntc2018::Ntc2018;

// lw = 2.0 m, bw = 0.20 m, ρh = 0.001, fyd = 391.3 MPa, VEd = 100 kN, NEd = 500 kN.
// NTC 2018 §7.4.4.5.1: for αs ≥ 2 the web reinforcement is checked with §4.1.2.3.5.2, eq. 4.1.27,
// z = 0.8 lw, θ = 45°, without VRd,c:
//   VRsd = ρh · fyd · bw · 0.8 · lw = 0.001 · 391.3e6 · 0.20 · 1.6 = 125 216 N
//   utilization = 100 000 / 125 216 = 0.798620
fn input(moment: f64, critical_region: bool) -> RcWallShearInput {
    RcWallShearInput {
        wall_length: 2.0,
        wall_thickness: 0.2,
        vertical_area: 0.001,
        horizontal_ratio: 0.001,
        vertical_ratio: 0.001,
        moment,
        axial_compression: 500_000.0,
        shear: 100_000.0,
        critical_region,
    }
}

#[test]
fn wall_shear_above_ratio_two_uses_the_truss_of_eq_4_1_27() {
    let materials = rc::materials();
    // αs = 500 000 / (100 000 · 2.0) = 2.5
    for critical_region in [true, false] {
        let check = check_rc_wall_shear(&input(500_000.0, critical_region), &materials, 30.0e6, 1.5, &Ntc2018).expect("shear ratio above two");
        assert!((check.shear_ratio - 2.5).abs() < 1.0e-12);
        assert!(check.eurocode_branch);
        assert_eq!(check.concrete_capacity, 0.0);
        assert!((check.horizontal_capacity - 125_216.0).abs() < 1.0e-6);
        assert!((check.horizontal_utilization - 0.798_619_984_666).abs() < 1.0e-11);
        assert_eq!(check.vertical_utilization, 0.0);
        assert!(check.satisfied);
    }
}

#[test]
fn wall_shear_at_ratio_two_already_uses_the_truss() {
    // αs = 400 000 / (100 000 · 2.0) = 2.0 exactly: "Se αs ≥ 2" -> 125 216 N, not [7.4.16]
    // (which would give 169 596.59 + 0.75 · 0.001 · 391.3e6 · 0.20 · 2.0 · 2.0 = 404 376.59 N).
    let check = check_rc_wall_shear(&input(400_000.0, true), &rc::materials(), 30.0e6, 1.5, &Ntc2018).expect("shear ratio exactly two");
    assert!(check.eurocode_branch);
    assert!((check.horizontal_capacity - 125_216.0).abs() < 1.0e-6);
    assert!(check.satisfied);
}

#[test]
fn wall_shear_above_ratio_two_fails_when_the_truss_is_short() {
    // VEd = 150 kN, MEd = 750 kN·m -> αs = 2.5; 150 000 / 125 216 = 1.197930 > 1.
    // The former expression VRd,c + 0.5 · VRsd = 169 596.59 + 62 608 = 232 204.59 N accepted it.
    let check =
        check_rc_wall_shear(&RcWallShearInput { shear: 150_000.0, ..input(750_000.0, false) }, &rc::materials(), 30.0e6, 1.5, &Ntc2018).expect("short truss");
    assert!((check.horizontal_utilization - 1.197_929_976_999_744).abs() < 1.0e-11);
    assert!(!check.satisfied);
}
