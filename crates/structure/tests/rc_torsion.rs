// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/other_code.rs"]
mod other_code;
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{AnalysisError, RcTorsionReinforcement, RectangularRcSection, check_rc_torsion};
use bimopen_structure_norm_ntc2018::Ntc2018;
use other_code::OtherMembers;

fn section() -> RectangularRcSection {
    RectangularRcSection { width: 0.30, height: 0.40, reinforcement: Vec::new() }
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() / expected.abs().max(1.0) < 1.0e-9, "actual={actual}, expected={expected}");
}

#[test]
fn rc_torsion_concrete_capacity_matches_hand_calculation() {
    let materials = rc::materials();
    let reinforcement = rc::torsion();
    let thickness = 0.30 * 0.40 / (2.0 * (0.30 + 0.40));
    let core = (0.30 - thickness) * (0.40 - thickness);
    // cot(theta)=1: TRcd=2*Ak*t*0.5*fcd/2.
    let expected = core * thickness * 0.5 * materials.concrete_design_strength;
    let check = check_rc_torsion(&section(), &materials, &reinforcement, 30_000.0, &Ntc2018).expect("valid torsion check");
    close(check.concrete_capacity, expected);
    close(check.capacity, check.concrete_capacity.min(check.stirrup_capacity).min(check.longitudinal_capacity));
    close(check.utilization, 30_000.0 / check.capacity);
    assert!(check.satisfied);
}

#[test]
fn rc_torsion_longitudinal_capacity_matches_hand_calculation() {
    let materials = rc::materials();
    let reinforcement = RcTorsionReinforcement { cot_theta: 2.0, ..rc::torsion() };
    let thickness = 0.30 * 0.40 / 1.4;
    let core = (0.30 - thickness) * (0.40 - thickness);
    let perimeter = 2.0 * (0.30 + 0.40 - 2.0 * thickness);
    // TRld=2*Ak*(Sigma_Al/um)*fyd/cot(theta).
    let expected = 2.0 * core * 0.0012 / perimeter * materials.steel_design_strength / 2.0;
    let check = check_rc_torsion(&section(), &materials, &reinforcement, expected * 1.1, &Ntc2018).expect("valid torsion check");
    close(check.longitudinal_capacity, expected);
    close(check.capacity, expected);
    close(check.utilization, 1.1);
    assert!(!check.satisfied);
}

#[test]
fn rc_torsion_stirrups_and_required_areas_match_hand_calculation() {
    let materials = rc::materials();
    let reinforcement = RcTorsionReinforcement { stirrup_area: 0.00005, ..rc::torsion() };
    let thickness = 0.30 * 0.40 / 1.4;
    let core = (0.30 - thickness) * (0.40 - thickness);
    let perimeter = 2.0 * (0.30 + 0.40 - 2.0 * thickness);
    let demand = 20_000.0;
    // TRsd=2*Ak*(As/s)*fyd*cot(theta), with cot(theta)=1.
    let expected = 2.0 * core * 0.00005 / 0.10 * materials.steel_design_strength;
    let check = check_rc_torsion(&section(), &materials, &reinforcement, demand, &Ntc2018).expect("valid torsion check");
    close(check.stirrup_capacity, expected);
    close(check.capacity, expected);
    close(check.required_stirrup_area_per_length, demand / (2.0 * core * materials.steel_design_strength));
    close(check.required_longitudinal_area, demand * perimeter / (2.0 * core * materials.steel_design_strength));
}

#[test]
fn invalid_equivalent_wall_returns_a_typed_error() {
    let reinforcement = RcTorsionReinforcement { cover_to_bar_center: 0.20, ..rc::torsion() };
    assert!(matches!(check_rc_torsion(&section(), &rc::materials(), &reinforcement, 0.0, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn torsion_matches_two_independent_numeric_examples() {
    let materials = rc::materials();
    let first = check_rc_torsion(&section(), &materials, &rc::torsion(), 50_000.0, &Ntc2018).expect("unit angle example");
    close(first.concrete_capacity, 40_898.833819242);
    close(first.stirrup_capacity, 82_747.971428571);
    close(first.longitudinal_capacity, 59_828.108108108);
    close(first.capacity, 40_898.833819242);
    close(first.utilization, 50_000.0 / 40_898.833819242);
    assert!(!first.satisfied);

    let reinforcement = RcTorsionReinforcement { cot_theta: 2.0, ..rc::torsion() };
    let second = check_rc_torsion(&section(), &materials, &reinforcement, 33_000.0, &Ntc2018).expect("cot two example");
    close(second.concrete_capacity, 32_719.067055394);
    close(second.stirrup_capacity, 165_495.942857143);
    close(second.longitudinal_capacity, 29_914.054054054);
    close(second.capacity, 29_914.054054054);
    close(second.utilization, 33_000.0 / 29_914.054054054);
    assert!(!second.satisfied);
}

#[test]
fn struts_that_the_member_does_not_give_are_those_of_the_code() {
    let materials = rc::materials();
    let bare = RcTorsionReinforcement { stirrup_area: 1.0e-4, spacing: 0.10, longitudinal_area: 1.0e-3, ..Default::default() };
    // Walls of 0.05 m, core 0.25·0.35 m, cot θ = 2, ν = 0.3: 2·0.0875·0.05·0.3·fcd·2/5.
    let sample = check_rc_torsion(&section(), &materials, &bare, 1.0e3, &OtherMembers).expect("torsion");
    close(sample.concrete_capacity, 2.0 * 0.0875 * 0.05 * 0.3 * materials.concrete_design_strength * 0.4);
    close(sample.stirrup_capacity, 2.0 * 0.0875 * 1.0e-3 * materials.steel_design_strength * 2.0);
    let given = RcTorsionReinforcement { cot_theta: 1.0, strut_strength_factor: 0.5, ..bare };
    assert_eq!(check_rc_torsion(&section(), &materials, &bare, 1.0e3, &Ntc2018), check_rc_torsion(&section(), &materials, &given, 1.0e3, &Ntc2018));
    let given = check_rc_torsion(&section(), &materials, &given, 1.0e3, &OtherMembers).expect("torsion");
    close(given.concrete_capacity, 2.0 * 0.0875 * 0.05 * 0.5 * materials.concrete_design_strength * 0.5);
}
