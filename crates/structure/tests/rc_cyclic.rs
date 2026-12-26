// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{RcCyclicDemand, RcCyclicSection, RcElementImportance, check_rc_cyclic_shear};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn demand() -> RcCyclicDemand {
    RcCyclicDemand { axial_compression: 1_000_000.0, plastic_ductility: 1.5, transverse_capacity: 100_000.0, shear: 0.0 }
}

#[test]
fn cyclic_shear_matches_hand_calculation() {
    let materials = rc::materials();
    let section = rc::cyclic_section();
    let demand = demand();
    // Circolare 2019 eq. C8.7.2.8, units MN and m, fc = 14.17 MPa, h = 0.40, x = 0.04, Lv = 1.0, Ac = 0.12:
    // axial    = 0.36 / 2.0 · min(1.0; 0.55·0.12·14.17 = 0.93522) MN = 0.1683396 MN = 168 339.6 N
    // concrete = 0.16 · max(0.5; 100·0.01) · (1 - 0.16·min(5; 2.5)) · sqrt(14.17) · 0.12
    //          = 0.16 · 1 · 0.6 · 3.764306 · 0.12 = 0.04336481 MN = 43 364.806 N
    // factor   = 1 - 0.05·min(0.5; 1.5) = 0.975 (Circolare text, min(0.5; mu))
    // VR       = (168 339.6 + 0.975·(43 364.806 + 100 000)) / 1.15 = 267 930.683 N
    let axial = 168_339.6;
    let concrete = 43_364.805_637_752;
    let factor = 0.975;
    let capacity = (axial + factor * (concrete + demand.transverse_capacity)) / 1.15;
    assert!((capacity - 267_930.683_040_703).abs() < 1.0e-6);
    let check = check_rc_cyclic_shear(&section, &materials, RcElementImportance::Primary, RcCyclicDemand { shear: 0.999 * capacity, ..demand }, &Ntc2018)
        .expect("valid cyclic shear");
    assert!((check.axial_capacity - axial).abs() < 1.0e-6);
    assert!((check.concrete_capacity - concrete).abs() < 1.0e-6);
    // The concrete term is in newtons, not 1000 times smaller (sqrt of fc in Pa).
    assert!(check.concrete_capacity > 40_000.0);
    assert!((check.ductility_factor - factor).abs() < 1.0e-12);
    assert!((check.capacity - capacity).abs() < 1.0e-6);
    assert!((check.utilization - 0.999).abs() < 1.0e-9);
    assert!(check.satisfied);
}

#[test]
fn cyclic_shear_secondary_element_uses_unit_gamma() {
    let materials = rc::materials();
    let section = rc::cyclic_section();
    let primary = check_rc_cyclic_shear(&section, &materials, RcElementImportance::Primary, demand(), &Ntc2018).expect("primary");
    let secondary = check_rc_cyclic_shear(&section, &materials, RcElementImportance::Secondary, demand(), &Ntc2018).expect("secondary");
    assert!((secondary.capacity - primary.capacity * 1.15).abs() < 1.0e-6);
}

#[test]
fn cyclic_shear_caps_ductility_reduction() {
    let materials = rc::materials();
    let check = check_rc_cyclic_shear(
        &rc::cyclic_section(),
        &materials,
        RcElementImportance::Primary,
        RcCyclicDemand { plastic_ductility: 20.0, ..demand() },
        &Ntc2018,
    )
    .expect("large ductility");
    assert_eq!(check.ductility_factor, 0.975);
}

#[test]
fn cyclic_shear_validates_neutral_axis_and_ratio() {
    let materials = rc::materials();
    assert!(matches!(
        check_rc_cyclic_shear(
            &RcCyclicSection { neutral_axis_depth: 0.50, ..rc::cyclic_section() },
            &materials,
            RcElementImportance::Primary,
            demand(),
            &Ntc2018
        ),
        Err(bimopen_structure::AnalysisError::InvalidProperties { .. })
    ));
    assert!(matches!(
        check_rc_cyclic_shear(
            &RcCyclicSection { longitudinal_ratio: -0.01, ..rc::cyclic_section() },
            &materials,
            RcElementImportance::Primary,
            demand(),
            &Ntc2018
        ),
        Err(bimopen_structure::AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn cyclic_shear_matches_two_independent_numeric_examples() {
    let materials = rc::materials();
    let section = rc::cyclic_section();
    let primary = check_rc_cyclic_shear(&section, &materials, RcElementImportance::Primary, RcCyclicDemand { shear: 100_000.0, ..demand() }, &Ntc2018)
        .expect("primary example");
    assert!((primary.axial_capacity - 168_339.6).abs() < 1.0e-6);
    // Same hand calculation as above: VR = 267 930.683 N, 100 000 / 267 930.683 = 0.373231.
    assert!((primary.concrete_capacity - 43_364.805_637_752).abs() < 1.0e-6);
    assert!((primary.capacity - 267_930.683_040_703).abs() < 1.0e-6);
    assert!((primary.utilization - 0.373_230_862_793).abs() < 1.0e-12);
    assert!(primary.satisfied);

    let secondary = check_rc_cyclic_shear(&section, &materials, RcElementImportance::Secondary, RcCyclicDemand { shear: 320_000.0, ..demand() }, &Ntc2018)
        .expect("secondary example");
    // Secondary element, gamma_el = 1.0: VR = 168 339.6 + 0.975·143 364.806 = 308 120.285 N, 320 000 / VR = 1.038556.
    assert!((secondary.capacity - 308_120.285_496_808).abs() < 1.0e-6);
    assert!((secondary.utilization - 320_000.0 / 308_120.285_496_808).abs() < 1.0e-12);
    assert!(!secondary.satisfied);
}

#[test]
fn cyclic_shear_says_what_the_bound_of_five_would_give() {
    let section = rc::cyclic_section();
    let check = |plastic_ductility| {
        let demand = RcCyclicDemand { plastic_ductility, ..demand() };
        check_rc_cyclic_shear(&section, &rc::materials(), RcElementImportance::Primary, demand, &Ntc2018).expect("valid")
    };
    // With μΔ,pl = 1.5: (168 339.6 + (1 − 0.05·1.5)·143 364.806)/1.15; with 20 the bound of 5 takes away a quarter.
    for (ductility, factor) in [(1.5, 0.925), (20.0, 0.75)] {
        let check = check(ductility);
        let other = check.other_reading.expect("another reading");
        assert!((other.capacity - (168_339.6 + factor * 143_364.805_637_752) / 1.15).abs() < 1.0e-6);
        assert!((check.ductility_factor - 0.975).abs() < 1.0e-12, "the printed value holds");
    }
    assert_eq!(check(0.5).other_reading, None);
}
