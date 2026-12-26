// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{
    AnalysisError, RcPunchingInput, RcPunchingReinforcement, check_rc_punching_column_face, check_rc_punching_interior, check_rc_punching_reinforced,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcPunchingInput {
    RcPunchingInput {
        column_width: 0.30,
        column_height: 0.30,
        effective_depth: 0.20,
        reinforcement_ratio_x: 0.005,
        reinforcement_ratio_y: 0.005,
        average_compression: 0.0,
        shear_force: 250_000.0,
    }
}

#[test]
fn punching_matches_two_independent_numeric_examples() {
    let materials = rc::materials();
    let first = check_rc_punching_interior(&input(), &materials, 30.0e6, 1.5, &Ntc2018).expect("interior column example");
    // EN 1992-1-1 §6.4.2: u1 = 2(0.30+0.30) + 4π·0.20 = 3.713274 m (rounded corners), u1·d = 0.742655 m².
    assert!((first.critical_perimeter - (1.2 + 0.8 * std::f64::consts::PI)).abs() < 1.0e-12);
    assert_eq!(first.size_factor, 2.0);
    assert!((first.reinforcement_ratio - 0.005).abs() < 1.0e-12);
    assert!((first.capacity - 591_890.897839).abs() < 1.0e-6);
    assert!((first.minimum_capacity - 542_217.668469).abs() < 1.0e-6);
    // vEd = 1.15·250 000 / 0.742655 = 387 124.66 Pa
    assert!((first.demand_stress - 387_124.664766).abs() < 1.0e-5);
    assert!(first.satisfied);

    let compressed =
        check_rc_punching_interior(&RcPunchingInput { average_compression: 1.0e6, shear_force: 300_000.0, ..input() }, &materials, 30.0e6, 1.5, &Ntc2018)
            .expect("compressed example");
    assert!((compressed.capacity - 691_890.897839).abs() < 1.0e-6);
    // vEd = 1.15·300 000 / 0.742655 = 464 549.60 Pa
    assert!((compressed.demand_stress - 464_549.597719).abs() < 1.0e-5);
    assert!(compressed.satisfied);

    // vEd = 1.15·400 000 / 0.742655 = 619 399.46 Pa > 591 890.90 Pa
    let excessive =
        check_rc_punching_interior(&RcPunchingInput { shear_force: 400_000.0, ..input() }, &materials, 30.0e6, 1.5, &Ntc2018).expect("excessive example");
    assert!(excessive.demand_stress > excessive.capacity);
    assert!(!excessive.satisfied);
}

#[test]
fn punching_validates_ratios_and_compression() {
    let materials = rc::materials();
    let capped =
        check_rc_punching_interior(&RcPunchingInput { reinforcement_ratio_x: 0.04, reinforcement_ratio_y: 0.01, ..input() }, &materials, 30.0e6, 1.5, &Ntc2018)
            .expect("capped ratios");
    assert!((capped.reinforcement_ratio - (0.02_f64 * 0.01).sqrt()).abs() < 1.0e-12);
    assert!(check_rc_punching_interior(&RcPunchingInput { average_compression: -1.0, ..input() }, &materials, 30.0e6, 1.5, &Ntc2018).is_err());
    assert!(check_rc_punching_interior(&RcPunchingInput { average_compression: 3.0e6, ..input() }, &materials, 30.0e6, 1.5, &Ntc2018).is_err());
    assert!(matches!(
        check_rc_punching_interior(&RcPunchingInput { effective_depth: 0.0, ..input() }, &materials, 30.0e6, 1.5, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn column_face_matches_two_independent_numeric_examples() {
    let materials = rc::materials();
    let satisfied = check_rc_punching_column_face(&RcPunchingInput { shear_force: 750_000.0, ..input() }, &materials, 30.0e6, &Ntc2018)
        .expect("column face within capacity");
    assert!((satisfied.column_perimeter - 1.2).abs() < 1.0e-12);
    assert!((satisfied.capacity - 3_740_880.0).abs() < 1.0e-6);
    assert!((satisfied.demand_stress - 3_593_750.0).abs() < 1.0e-6);
    assert!(satisfied.satisfied);

    let excessive = check_rc_punching_column_face(&RcPunchingInput { shear_force: 1_000_000.0, ..input() }, &materials, 30.0e6, &Ntc2018)
        .expect("column face above capacity");
    assert!((excessive.demand_stress - 4_791_666.666667).abs() < 1.0e-6);
    assert!(!excessive.satisfied);
}

#[test]
fn reinforced_punching_steel_term_scales_with_control_perimeter() {
    // Thick slab d = 0.50 m, 0.60 m column: u1·d = (2.4 + 2π)·0.5 = 4.3416 m² > 1 m², where adding
    // the steel force instead of the steel stress overestimated the capacity.
    let materials = rc::materials();
    let thick = RcPunchingInput { column_width: 0.60, column_height: 0.60, effective_depth: 0.50, ..input() };
    let reinforcement = RcPunchingReinforcement { area: 0.0002, radial_spacing: 0.10, angle_degrees: 90.0 };
    let check = check_rc_punching_reinforced(&thick, &reinforcement, &materials, 30.0e6, 1.5, &Ntc2018).expect("thick slab");
    // fywd,ef = min(250 + 0.25·500, 391.3) = 375 MPa; steel = 1.5·5·2.0e-4·375e6 / 4.3416 = 562 500 / 4.3416 = 129 561 Pa
    let u1d = (2.4 + 2.0 * std::f64::consts::PI) * 0.5;
    assert!((check.steel_capacity - 1.5 * 5.0 * 2.0e-4 * 375.0e6 / u1d).abs() < 1.0e-6);
    assert!((check.steel_capacity - 129_561.0).abs() < 1.0);
}

#[test]
fn reinforced_punching_matches_two_independent_numeric_examples() {
    let materials = rc::materials();
    let reinforcement = RcPunchingReinforcement { area: 0.0002, radial_spacing: 0.05, angle_degrees: 90.0 };
    let first = check_rc_punching_reinforced(&RcPunchingInput { shear_force: 750_000.0, ..input() }, &reinforcement, &materials, 30.0e6, 1.5, &Ntc2018)
        .expect("reinforced example");
    assert!((first.concrete_capacity - 591_890.897839).abs() < 1.0e-6);
    // EN 1992-1-1 eq. 6.52: fywd,ef = 250 + 0.25·200 = 300 MPa (< fyd)
    // steel = 1.5·(0.20/0.05)·2.0e-4·300e6·1 / (u1·d = 0.742655) = 360 000 / 0.742655 = 484 747.41 Pa
    // vRd,cs = 0.75·591 890.90 + 484 747.41 = 928 665.58 Pa
    // vEd = 1.15·750 000 / 0.742655 = 1 161 373.99 Pa -> utilization 1.250584
    // (Without the division by u1·d the steel term was a force of 360 000 N added to a stress.)
    assert!((first.steel_capacity - 484_747.406315).abs() < 1.0e-5);
    assert!((first.capacity - 928_665.579695).abs() < 1.0e-5);
    assert!((first.utilization - 1.250_583_654_3).abs() < 1.0e-9);
    assert!(!first.satisfied);

    let reduced = RcPunchingReinforcement { area: 0.0001, ..reinforcement };
    let second = check_rc_punching_reinforced(&RcPunchingInput { shear_force: 700_000.0, ..input() }, &reduced, &materials, 30.0e6, 1.5, &Ntc2018)
        .expect("reduced reinforcement example");
    // steel = 180 000 / 0.742655 = 242 373.70 Pa; vRd,cs = 443 918.17 + 242 373.70 = 686 291.88 Pa
    // vEd = 1.15·700 000 / 0.742655 = 1 083 949.06 Pa -> utilization 1.579429
    assert!((second.steel_capacity - 242_373.703158).abs() < 1.0e-5);
    assert!((second.capacity - 686_291.876537).abs() < 1.0e-5);
    assert!((second.utilization - 1.579_428_663_5).abs() < 1.0e-9);
    assert!(!second.satisfied);
}
