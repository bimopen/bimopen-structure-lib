// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{RcDemand, RcMaterials, RebarLayer, RectangularRcSection, check_rectangular_rc, rc_failure_domain};

#[test]
fn rc_uniform_compression_matches_hand_capacity() {
    let section = RectangularRcSection {
        width: 0.30,
        height: 0.40,
        reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.04 }, RebarLayer { area: 0.0004, depth: 0.36 }],
    };
    let materials = rc::materials();
    // At uniform eps_c2: N_Rd = fcd*b*h + fyd*(As_top+As_bottom), M_Rd = 0.
    let capacity = materials.concrete_design_strength * section.width * section.height + materials.steel_design_strength * 0.0008;
    let check = check_rectangular_rc(&section, &materials, RcDemand { axial_compression: 0.9 * capacity, moment: 0.0 }).expect("valid section");
    assert!((check.utilization - 0.9).abs() < 1.0e-8, "utilization={}", check.utilization);
    assert!((check.capacity_axial_compression - capacity).abs() / capacity < 1.0e-8);
    assert!(check.satisfied);
}

#[test]
fn rc_flexural_domain_point_matches_parabola_rectangle_hand_calculation() {
    let section = RectangularRcSection { width: 0.30, height: 0.40, reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.36 }] };
    let materials = rc::materials();
    let d = 0.36;
    let x = d * materials.concrete_ultimate_strain / (materials.concrete_ultimate_strain + materials.steel_ultimate_strain.expect("limit"));
    let z2 = x * materials.concrete_yield_strain / materials.concrete_ultimate_strain;
    let k = materials.concrete_ultimate_strain / (materials.concrete_yield_strain * x);
    let constant_depth = x - z2;
    let parabola_force_per_width = k * z2 * z2 - k * k * z2 * z2 * z2 / 3.0;
    let parabola_moment_per_width = x * parabola_force_per_width - (2.0 * k * z2.powi(3) / 3.0 - k * k * z2.powi(4) / 4.0);
    // Closed-form resultant of constant + parabolic concrete zones at eps_cu/eps_su transition.
    let concrete_force = materials.concrete_design_strength * section.width * (constant_depth + parabola_force_per_width);
    let concrete_moment_top = materials.concrete_design_strength * section.width * (constant_depth * constant_depth / 2.0 + parabola_moment_per_width);
    let centroid_depth = concrete_moment_top / concrete_force;
    let steel_tension = materials.steel_design_strength * 0.0004;
    let demand = RcDemand {
        axial_compression: concrete_force - steel_tension,
        moment: concrete_force * (section.height * 0.5 - centroid_depth) + steel_tension * (d - section.height * 0.5),
    };
    let check = check_rectangular_rc(&section, &materials, demand).expect("valid section");
    assert!((check.utilization - 1.0).abs() < 1.0e-8, "utilization={}", check.utilization);
    assert!(check.satisfied);
    let outside = check_rectangular_rc(&section, &materials, RcDemand { axial_compression: demand.axial_compression * 1.1, moment: demand.moment * 1.1 })
        .expect("valid section");
    assert!((outside.utilization - 1.1).abs() < 1.0e-8);
    assert!(!outside.satisfied);
}

#[test]
fn rc_domain_matches_two_independent_numeric_examples() {
    let materials = rc::materials();
    let section = RectangularRcSection {
        width: 0.30,
        height: 0.40,
        reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.04 }, RebarLayer { area: 0.0004, depth: 0.36 }],
    };
    let compression = check_rectangular_rc(&section, &materials, RcDemand { axial_compression: 1_812_096.0, moment: 0.0 }).expect("compression example");
    assert!((compression.capacity_axial_compression - 2_013_440.0).abs() < 1.0e-6);
    assert!((compression.utilization - 0.9).abs() < 1.0e-9);
    assert!(compression.satisfied);

    let flexural_section = RectangularRcSection { width: 0.30, height: 0.40, reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.36 }] };
    let flexural = check_rectangular_rc(&flexural_section, &materials, RcDemand { axial_compression: 164_666.666666667, moment: 76_810.933333333 })
        .expect("flexural example");
    assert!((flexural.utilization - 1.0).abs() < 1.0e-8);
    assert!(flexural.satisfied);
}

#[test]
fn rc_negative_moment_with_small_tension_has_finite_utilization() {
    let area = 2.0 * std::f64::consts::PI * 0.016_f64.powi(2) / 4.0;
    let section = RectangularRcSection { width: 0.30, height: 0.30, reinforcement: vec![RebarLayer { area, depth: 0.04 }, RebarLayer { area, depth: 0.26 }] };
    let materials = RcMaterials { concrete_design_strength: 20.0e6, steel_design_strength: 450.0e6 / 1.15, ..rc::materials() };
    let demand = RcDemand { axial_compression: -1997.8543944757444, moment: -6933.47272144953 };
    let check = check_rectangular_rc(&section, &materials, demand).expect("valid negative bending section");
    let mirrored = RectangularRcSection { reinforcement: vec![RebarLayer { area, depth: 0.26 }, RebarLayer { area, depth: 0.04 }], ..section };
    let expected = check_rectangular_rc(&mirrored, &materials, RcDemand { moment: -demand.moment, ..demand }).expect("mirrored positive bending section");
    assert!(check.utilization.is_finite());
    assert!((check.utilization - expected.utilization).abs() < 1.0e-10, "negative={} mirrored={}", check.utilization, expected.utilization);
}

#[test]
fn public_failure_domain_has_finite_points_and_validates_input() {
    let section = RectangularRcSection {
        width: 0.30,
        height: 0.40,
        reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.04 }, RebarLayer { area: 0.0004, depth: 0.36 }],
    };
    let domain = rc_failure_domain(&section, &rc::materials()).expect("valid domain");
    assert_eq!(domain.len(), 481);
    assert!(domain.iter().all(|point| point.axial_compression.is_finite() && point.moment.is_finite()));
    assert!(rc_failure_domain(&RectangularRcSection { width: 0.3, height: 0.4, reinforcement: Vec::new() }, &rc::materials()).is_err());
}
