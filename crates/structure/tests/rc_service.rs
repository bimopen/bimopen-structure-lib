// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/other_code.rs"]
mod other_code;
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{AnalysisError, RcServiceCombination, RcServiceMaterials, RebarLayer, RectangularRcSection, check_rc_service};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use other_code::OtherMembers;

fn section() -> RectangularRcSection {
    RectangularRcSection { width: 0.30, height: 0.40, reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.36 }] }
}

fn expected() -> (f64, f64, f64) {
    let n: f64 = 15.0;
    let area: f64 = 0.0004;
    let b: f64 = 0.30;
    let d: f64 = 0.36;
    let x = n * area / b * (-1.0 + (1.0 + 2.0 * b * d / (n * area)).sqrt());
    let denominator = b * x * x / 3.0 + n * area * (d - x).powi(2) / x;
    let concrete = 50_000.0 / denominator;
    let steel = n * concrete * (d - x) / x;
    (x, concrete, steel)
}

#[test]
fn cracked_section_stresses_match_hand_calculation() {
    let (x, concrete, steel) = expected();
    let check = check_rc_service(&section(), &rc::service_materials(), RcServiceCombination::Characteristic, 50_000.0, &Ntc2018).expect("valid service check");
    assert!((check.neutral_axis - x).abs() < 1.0e-9);
    assert!((check.concrete_stress - concrete).abs() < 1.0e-5);
    assert!((check.maximum_steel_stress - steel).abs() < 1.0e-5);
    assert_eq!(check.concrete_limit, 18.0e6);
    assert_eq!(check.steel_limit, Some(360.0e6));
    assert!((check.utilization - (concrete / 18.0e6).max(steel / 360.0e6)).abs() < 1.0e-9);
    assert!(!check.satisfied);
}

#[test]
fn quasi_permanent_uses_only_the_concrete_limit() {
    let (_, concrete, _) = expected();
    let check = check_rc_service(&section(), &rc::service_materials(), RcServiceCombination::QuasiPermanent, 50_000.0, &Ntc2018).expect("valid service check");
    assert_eq!(check.concrete_limit, 13.5e6);
    assert_eq!(check.steel_limit, None);
    assert!((check.utilization - concrete / 13.5e6).abs() < 1.0e-9);
}

#[test]
fn negative_bending_uses_the_opposite_compressed_edge() {
    let top = RectangularRcSection { width: 0.30, height: 0.40, reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.04 }] };
    let (x, concrete, steel) = expected();
    let check = check_rc_service(&top, &rc::service_materials(), RcServiceCombination::Characteristic, -50_000.0, &Ntc2018).expect("valid negative bending");
    assert!((check.neutral_axis - x).abs() < 1.0e-9);
    assert!((check.concrete_stress - concrete).abs() < 1.0e-5);
    assert!((check.maximum_steel_stress - steel).abs() < 1.0e-5);
}

#[test]
fn missing_reinforcement_returns_a_typed_error() {
    let empty = RectangularRcSection { width: 0.30, height: 0.40, reinforcement: Vec::new() };
    assert!(matches!(
        check_rc_service(&empty, &rc::service_materials(), RcServiceCombination::Characteristic, 50_000.0, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn service_matches_two_independent_numeric_examples() {
    let materials = rc::service_materials();
    let characteristic = check_rc_service(&section(), &materials, RcServiceCombination::Characteristic, 50_000.0, &Ntc2018).expect("characteristic example");
    assert!((characteristic.neutral_axis - 0.101655250606).abs() < 1.0e-12);
    assert!((characteristic.concrete_stress - 10_054_911.816170).abs() < 1.0e-6);
    assert!((characteristic.maximum_steel_stress - 383_300_467.685104).abs() < 1.0e-6);
    assert!((characteristic.utilization - 1.064723521348).abs() < 1.0e-12);
    assert!(!characteristic.satisfied);

    let quasi = check_rc_service(&section(), &materials, RcServiceCombination::QuasiPermanent, 50_000.0, &Ntc2018).expect("quasi permanent example");
    assert_eq!(quasi.concrete_limit, 13.5e6);
    assert_eq!(quasi.steel_limit, None);
    assert!((quasi.utilization - 10_054_911.816170 / 13.5e6).abs() < 1.0e-12);
    assert!(quasi.satisfied);
}

/// 15 for Circolare 7/2019 §C4.1.2.2.5.
#[test]
fn without_a_modular_ratio_it_is_that_of_the_code() {
    let check = |modular_ratio: f64, norm: &dyn NormPlugin| {
        let materials = RcServiceMaterials { modular_ratio, ..rc::service_materials() };
        check_rc_service(&section(), &materials, RcServiceCombination::Characteristic, 50_000.0, norm)
    };
    assert_eq!(RcServiceMaterials::default().modular_ratio, 0.0);
    assert_eq!(check(0.0, &Ntc2018).expect("covered"), check(15.0, &Ntc2018).expect("given"));
    assert_eq!(check(0.0, &OtherMembers).expect("covered"), check(8.0, &OtherMembers).expect("given"));
    let silent = check(0.0, &SampleCode);
    assert!(matches!(&silent, Err(AnalysisError::Norm { refusal }) if refusal.contains("modular ratio")), "{silent:?}");
}
