// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{AnalysisError, RebarLayer, RectangularRcSection, check_rc_shear_no_reinforcement};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn section() -> RectangularRcSection {
    RectangularRcSection { width: 0.30, height: 0.40, reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.36 }] }
}

#[test]
fn no_reinforcement_shear_matches_two_independent_numeric_examples() {
    let materials = rc::materials();
    let first = check_rc_shear_no_reinforcement(&section(), &materials, 30.0e6, 1.5, 0.0, 50_000.0, &Ntc2018).expect("unloaded example");
    assert!((first.size_factor - 1.745355992500).abs() < 1.0e-12);
    assert!((first.reinforcement_ratio - 0.003703703704).abs() < 1.0e-12);
    assert!((first.capacity - 50_474.828635322).abs() < 1.0e-9);
    assert!((first.minimum_capacity - 47_739.565213198).abs() < 1.0e-9);
    assert!(first.satisfied);

    let axial = 0.1 * materials.concrete_design_strength * 0.12;
    let second = check_rc_shear_no_reinforcement(&section(), &materials, 30.0e6, 1.5, axial, 75_000.0, &Ntc2018).expect("compressed example");
    assert!((second.compression_stress - 1.417).abs() < 1.0e-12);
    assert!((second.capacity - 73_430.228635322).abs() < 1.0e-9);
    assert!((second.utilization - 75_000.0 / 73_430.228635322).abs() < 1.0e-12);
    assert!(!second.satisfied);
}

#[test]
fn compression_bars_do_not_enter_the_reinforcement_ratio() {
    // NTC 2018 eq. 4.1.23: rho_l counts the tension bars only. 4 cm² at the top (d' = 4 cm) and 4 cm² at
    // the bottom (d = 36 cm) on 30×40: rho_l = 4.0e-4 / (0.30·0.36) = 0.0037037, VRd = 50 474.83 N as for
    // the bottom bars alone (summing both layers gave rho_l = 0.0074 and a capacity 26 % higher).
    let materials = rc::materials();
    let doubly = RectangularRcSection {
        width: 0.30,
        height: 0.40,
        reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.04 }, RebarLayer { area: 0.0004, depth: 0.36 }],
    };
    let check = check_rc_shear_no_reinforcement(&doubly, &materials, 30.0e6, 1.5, 0.0, 50_000.0, &Ntc2018).expect("doubly reinforced");
    assert!((check.reinforcement_ratio - 0.003703703704).abs() < 1.0e-12);
    assert!((check.capacity - 50_474.828635322).abs() < 1.0e-9);
}

#[test]
fn no_reinforcement_shear_enforces_ratio_limits_and_input_validation() {
    let materials = rc::materials();
    let dense = RectangularRcSection { width: 0.30, height: 0.40, reinforcement: vec![RebarLayer { area: 0.01, depth: 0.36 }] };
    let capped = check_rc_shear_no_reinforcement(&dense, &materials, 30.0e6, 1.5, 0.0, 0.0, &Ntc2018).expect("capped ratio");
    assert_eq!(capped.reinforcement_ratio, 0.02);
    assert!(matches!(check_rc_shear_no_reinforcement(&section(), &materials, 0.0, 1.5, 0.0, 0.0, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn compression_counts_up_to_its_limit_and_tension_takes_the_resistance_away() {
    let materials = rc::materials();
    let check = |axial: f64| check_rc_shear_no_reinforcement(&section(), &materials, 30.0e6, 1.5, axial, 10_000.0, &Ntc2018).expect("shear");
    let limit = 0.2 * materials.concrete_design_strength * 0.12;
    assert!((check(limit * 3.0).capacity - check(limit).capacity).abs() < 1.0e-6);
    // 60 kN of tension: σcp = -0.5 MPa, 50 474.83 - 0.15 · 0.5 · 300 · 360 = 42 374.83 N.
    assert!((check(-60_000.0).capacity - 42_374.828_635).abs() < 1.0e-3);
    // fctd = 0.7 · 0.30 · 30^(2/3) / 1.5 = 1.3517 MPa, 162.2 kN on 0.12 m².
    let cracked = check(-163_000.0);
    assert_eq!((cracked.capacity, cracked.satisfied), (0.0, false));
}

/// C90: fctm = 2.12 · ln(1 + 98/10) = 5.044 MPa [11.2.3b], fctd = 0.7 · 5.044 / 1.5 = 2.354 MPa, 282.5 kN on 0.12 m².
#[test]
fn a_strong_concrete_is_pulled_apart_at_the_strength_of_its_own_formula() {
    let materials = rc::materials();
    let check = |axial: f64| check_rc_shear_no_reinforcement(&section(), &materials, 90.0e6, 1.5, axial, 10_000.0, &Ntc2018).expect("shear");
    assert!(check(-282_000.0).capacity > 0.0);
    assert_eq!(check(-283_000.0).capacity, 0.0);
}
