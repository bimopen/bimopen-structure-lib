// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{AnalysisError, RcTorsionReinforcement, RebarLayer, RectangularRcSection, check_rc_shear_torsion};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn section() -> RectangularRcSection {
    RectangularRcSection { width: 0.30, height: 0.40, reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.36 }] }
}

fn concrete_torsion_capacity() -> f64 {
    let thickness = 0.30 * 0.40 / 1.4;
    let core = (0.30 - thickness) * (0.40 - thickness);
    core * thickness * 0.5 * rc::materials().concrete_design_strength
}

#[test]
fn shear_torsion_interaction_matches_hand_calculation() {
    let check = check_rc_shear_torsion(&section(), &rc::materials(), &rc::stirrups(), &rc::torsion(), 0.0, 100_000.0, 20_000.0, &Ntc2018)
        .expect("valid combined check");
    // Hand sum: 100000/344331 + 20000/TRcd.
    let expected = 100_000.0 / 344_331.0 + 20_000.0 / concrete_torsion_capacity();
    assert!((check.interaction - expected).abs() < 1.0e-9);
    assert!(check.satisfied);
}

#[test]
fn excessive_combined_concrete_demand_fails() {
    let check = check_rc_shear_torsion(&section(), &rc::materials(), &rc::stirrups(), &rc::torsion(), 0.0, 200_000.0, 30_000.0, &Ntc2018)
        .expect("valid combined check");
    let expected = 200_000.0 / 344_331.0 + 30_000.0 / concrete_torsion_capacity();
    assert!((check.interaction - expected).abs() < 1.0e-9);
    assert!(check.interaction > 1.0);
    assert!(!check.satisfied);
}

#[test]
fn shear_and_torsion_require_the_same_strut_angle() {
    let torsion = RcTorsionReinforcement { cot_theta: 2.0, ..rc::torsion() };
    assert!(matches!(
        check_rc_shear_torsion(&section(), &rc::materials(), &rc::stirrups(), &torsion, 0.0, 0.0, 0.0, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn shear_torsion_matches_two_independent_numeric_examples() {
    let materials = rc::materials();
    let first = check_rc_shear_torsion(&section(), &materials, &rc::stirrups(), &rc::torsion(), 0.0, 100_000.0, 20_000.0, &Ntc2018)
        .expect("combined example within unity");
    assert!((first.interaction - 0.779429729481).abs() < 1.0e-12);
    assert!(first.satisfied);

    let second = check_rc_shear_torsion(&section(), &materials, &rc::stirrups(), &rc::torsion(), 0.0, 200_000.0, 30_000.0, &Ntc2018)
        .expect("combined example above unity");
    assert!((second.interaction - 1.314353709868).abs() < 1.0e-12);
    assert!(!second.satisfied);
}
