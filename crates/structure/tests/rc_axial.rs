// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{
    AnalysisError, RcDuctilityClass, RcElementKind, check_rc_seismic_axial, rc_minimum_eccentricity_moments, rc_weak_wall_dynamic_axial_range,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn seismic_axial_limits_match_all_hand_calculated_coefficients() {
    let materials = rc::materials();
    let base = materials.concrete_design_strength * 0.30 * 0.40;
    for (ductility, element, coefficient) in [
        (RcDuctilityClass::High, RcElementKind::Wall, 0.35),
        (RcDuctilityClass::High, RcElementKind::Column, 0.55),
        (RcDuctilityClass::Medium, RcElementKind::Wall, 0.40),
        (RcDuctilityClass::Medium, RcElementKind::Column, 0.65),
    ] {
        let check = check_rc_seismic_axial(&materials, 0.12, ductility, element, 0.9 * coefficient * base, &Ntc2018).expect("valid axial check");
        assert_eq!(check.coefficient, coefficient);
        assert!((check.capacity - coefficient * base).abs() < 1.0e-6);
        assert!((check.utilization - 0.9).abs() < 1.0e-9);
        assert!(check.satisfied);
    }
}

#[test]
fn axial_demand_above_the_seismic_limit_fails() {
    let materials = rc::materials();
    let capacity = 0.55 * materials.concrete_design_strength * 0.12;
    let check = check_rc_seismic_axial(&materials, 0.12, RcDuctilityClass::High, RcElementKind::Column, capacity * 1.1, &Ntc2018).expect("valid demand");
    assert!((check.utilization - 1.1).abs() < 1.0e-9);
    assert!(!check.satisfied);
}

#[test]
fn invalid_gross_area_returns_a_typed_error() {
    assert!(matches!(
        check_rc_seismic_axial(&rc::materials(), 0.0, RcDuctilityClass::High, RcElementKind::Column, 0.0, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn seismic_axial_matches_two_independent_numeric_examples() {
    let materials = rc::materials();
    let column = check_rc_seismic_axial(&materials, 0.12, RcDuctilityClass::High, RcElementKind::Column, 900_000.0, &Ntc2018).expect("column example");
    assert!((column.capacity - 935_220.0).abs() < 1.0e-6);
    assert!((column.utilization - 900_000.0 / 935_220.0).abs() < 1.0e-12);
    assert!(column.satisfied);

    let wall = check_rc_seismic_axial(&materials, 0.12, RcDuctilityClass::Medium, RcElementKind::Wall, 700_000.0, &Ntc2018).expect("wall example");
    assert!((wall.capacity - 680_160.0).abs() < 1.0e-6);
    assert!((wall.utilization - 700_000.0 / 680_160.0).abs() < 1.0e-12);
    assert!(!wall.satisfied);
}

#[test]
fn weak_wall_dynamic_axial_matches_threshold_and_sign_examples() {
    let above = rc_weak_wall_dynamic_axial_range(800_000.0, 3.0, &Ntc2018).expect("q above two");
    assert!((above.additional - 400_000.0).abs() < 1.0e-8);
    assert!((above.minimum - 400_000.0).abs() < 1.0e-8);
    assert!((above.maximum - 1_200_000.0).abs() < 1.0e-8);

    let at_threshold = rc_weak_wall_dynamic_axial_range(800_000.0, 2.0, &Ntc2018).expect("q equal to two");
    assert_eq!(at_threshold.additional, 0.0);
    assert_eq!(at_threshold.minimum, 800_000.0);
    assert_eq!(at_threshold.maximum, 800_000.0);

    let tension = rc_weak_wall_dynamic_axial_range(-200_000.0, 4.0, &Ntc2018).expect("gravity tension");
    assert!((tension.additional - 100_000.0).abs() < 1.0e-8);
    assert!((tension.minimum + 300_000.0).abs() < 1.0e-8);
    assert!((tension.maximum + 100_000.0).abs() < 1.0e-8);

    assert!(rc_weak_wall_dynamic_axial_range(800_000.0, 0.0, &Ntc2018).is_err());
    assert!(rc_weak_wall_dynamic_axial_range(f64::NAN, 3.0, &Ntc2018).is_err());
}

#[test]
fn compressed_column_takes_a_least_eccentricity_about_one_axis_at_a_time() {
    // NTC 2018 §4.1.2.3.4.2, N = 1000 kN: l0 = 3 m gives 15 mm, so 20 mm: 20 kNm; l0 = 6 m gives 30 mm: 30 kNm.
    let moments = |n: f64, m: [f64; 2], l0: f64| rc_minimum_eccentricity_moments(n, m, l0, &Ntc2018).expect("moments");
    assert_eq!(moments(1.0e6, [0.0, -5.0e3], 3.0), [[20.0e3, -5.0e3], [0.0, -20.0e3]]);
    assert_eq!(moments(1.0e6, [0.0, 0.0], 6.0), [[30.0e3, 0.0], [0.0, 30.0e3]]);
    // A moment that already reaches N·e stays; tension asks for nothing.
    assert_eq!(moments(1.0e6, [-25.0e3, 1.0e3], 3.0), [[-25.0e3, 1.0e3]]);
    assert_eq!(moments(-1.0e6, [0.0, 0.0], 3.0), [[0.0, 0.0]]);
    assert!(rc_minimum_eccentricity_moments(1.0e6, [0.0; 2], 0.0, &Ntc2018).is_err());
}
