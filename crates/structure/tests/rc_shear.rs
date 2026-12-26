// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{AnalysisError, RcBentBars, RcShearReinforcement, RebarLayer, RectangularRcSection, check_rc_shear};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn section() -> RectangularRcSection {
    RectangularRcSection { width: 0.30, height: 0.40, reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.36 }] }
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() / expected.abs().max(1.0) < 1.0e-9, "actual={actual}, expected={expected}");
}

#[test]
fn rc_shear_stirrup_capacity_matches_hand_calculation() {
    let materials = rc::materials();
    let reinforcement = rc::stirrups();
    // cot(theta)=1, alpha=90°, alpha_c=1: VRsd=199046.484 N and VRcd=344331 N.
    let check = check_rc_shear(&section(), &materials, &reinforcement, 0.0, 150_000.0, &Ntc2018).expect("valid shear check");
    close(check.stirrup_capacity, 199_046.484);
    close(check.concrete_capacity, 344_331.0);
    close(check.capacity, 199_046.484);
    close(check.utilization, 150_000.0 / 199_046.484);
    close(check.moment_shift, 0.162);
    assert!(check.satisfied);
}

#[test]
fn rc_shear_concrete_capacity_includes_axial_compression() {
    let materials = rc::materials();
    let reinforcement = RcShearReinforcement { cot_theta: 2.0, ..rc::stirrups() };
    let axial = 0.1 * materials.concrete_design_strength * 0.30 * 0.40;
    // sigma_cp/fcd=0.1 gives alpha_c=1.1; with cot(theta)=2, VRcd=303011.28 N.
    let check = check_rc_shear(&section(), &materials, &reinforcement, axial, 400_000.0, &Ntc2018).expect("valid shear check");
    close(check.compression_coefficient, 1.1);
    close(check.concrete_capacity, 303_011.28);
    close(check.stirrup_capacity, 398_092.968);
    close(check.capacity, 303_011.28);
    close(check.utilization, 400_000.0 / 303_011.28);
    close(check.moment_shift, 0.324);
    assert!(!check.satisfied);
}

#[test]
fn inclined_stirrups_follow_the_truss_formula() {
    let materials = rc::materials();
    let reinforcement = RcShearReinforcement { angle_degrees: 60.0, cot_theta: 1.5, ..rc::stirrups() };
    let angle = 60.0_f64.to_radians();
    let expected = 0.9 * 0.36 * 0.000157 / 0.10 * materials.steel_design_strength * (angle.cos() / angle.sin() + 1.5) * angle.sin();
    let check = check_rc_shear(&section(), &materials, &reinforcement, 0.0, 0.0, &Ntc2018).expect("valid inclined stirrups");
    close(check.stirrup_capacity, expected);
}

#[test]
fn invalid_strut_angle_returns_a_typed_error() {
    let reinforcement = RcShearReinforcement { cot_theta: 0.9, ..rc::stirrups() };
    assert!(matches!(check_rc_shear(&section(), &rc::materials(), &reinforcement, 0.0, 0.0, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn bent_bars_match_hand_capacity_and_sum_with_stirrups() {
    let materials = rc::materials();
    let reinforcement = RcShearReinforcement { bent_bars: Some(rc::bent_bars()), ..rc::stirrups() };
    let angle = 45.0_f64.to_radians();
    let expected = 0.9 * 0.36 * 0.000157 / 0.10 * materials.steel_design_strength * (angle.cos() / angle.sin() + 1.0) * angle.sin();
    let check = check_rc_shear(&section(), &materials, &reinforcement, 0.0, 1.0e9, &Ntc2018).expect("valid bent bars");
    close(check.bent_bar_capacity, expected);
    close(check.transverse_capacity, check.stirrup_capacity + expected);
}

#[test]
fn bent_bars_are_limited_to_half_the_shear_demand() {
    let reinforcement = RcShearReinforcement { bent_bars: Some(rc::bent_bars()), ..rc::stirrups() };
    let check = check_rc_shear(&section(), &rc::materials(), &reinforcement, 0.0, 100_000.0, &Ntc2018).expect("valid bent-bar limit");
    close(check.bent_bar_capacity, 50_000.0);
    close(check.transverse_capacity, check.stirrup_capacity + 50_000.0);
}

#[test]
fn invalid_bent_bar_angle_returns_a_typed_error() {
    let reinforcement = RcShearReinforcement { bent_bars: Some(RcBentBars { angle_degrees: 0.0, ..rc::bent_bars() }), ..rc::stirrups() };
    assert!(matches!(check_rc_shear(&section(), &rc::materials(), &reinforcement, 0.0, 0.0, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
}
