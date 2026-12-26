// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Checks on catalogue profiles against values computed independently from the code formulas.
//!
//! The expected numbers below are worked out by hand, step by step, from the profile tables
//! and the code; they do not come from the engine.
use bimopen_structure::{LoadDuration, SteelBucklingCurve, SteelMaterial, SteelStabilitySection, TimberServiceClass, check_steel_stability, class_of};
use bimopen_structure_norm_api::TimberRules;
use bimopen_structure_norm_ntc2018::Ntc2018;

/// IPE 300 in S275, 4 m long, buckling about the weak axis (curve b, γM1 = 1.05).
///
/// A = 53.81 cm², iz = 3.35 cm → λ = 400/3.35 = 119.4; λ1 = 93.9·√(235/275) = 86.80;
/// λ̄ = 1.3756; Φ = 0.5·[1 + 0.34·(1.3756 − 0.2) + 1.3756²] = 1.6460;
/// χ = 1/(Φ + √(Φ² − λ̄²)) = 0.3922; Nb,Rd = 0.3922·5381·275/1.05 = 552.7 kN.
#[test]
fn an_ipe_300_column_buckles_at_the_hand_value() {
    let steel = class_of("S275", &Ntc2018).expect("NTC 2018").expect("class");
    let section = SteelStabilitySection { area: 53.81e-4, radius_of_gyration: 3.35e-2, elastic_modulus: steel.elastic_modulus };
    let material = SteelMaterial { yield_strength: steel.data.yield_strength, safety_factor: 1.05 };
    let check = check_steel_stability(&section, &material, SteelBucklingCurve::B, 4.0, 400.0e3, &Ntc2018).expect("check");
    assert!((check.normalized_slenderness - 1.3756).abs() < 2.0e-3, "{}", check.normalized_slenderness);
    assert!((check.reduction_factor - 0.3922).abs() < 1.0e-3, "{}", check.reduction_factor);
    assert!((check.capacity / 1.0e3 - 552.7).abs() < 1.5, "{}", check.capacity);
    assert!((check.utilization - 400.0 / 552.7).abs() < 3.0e-3);
    assert!(check.required && check.satisfied);
}

/// HEB 200 in S355, 3.5 m, strong axis (curve b): A = 78.08 cm², iy = 8.54 cm.
///
/// λ = 350/8.54 = 40.98; λ1 = 93.9·√(235/355) = 76.40; λ̄ = 0.5364;
/// Φ = 0.5·[1 + 0.34·0.3364 + 0.2877] = 0.7011; χ = 1/(0.7011 + √(0.4915 − 0.2877)) = 0.8677;
/// Nb,Rd = 0.8677·7808·355/1.05 = 2290.6 kN.
#[test]
fn an_heb_200_column_buckles_at_the_hand_value() {
    let steel = class_of("S355", &Ntc2018).expect("NTC 2018").expect("class");
    let section = SteelStabilitySection { area: 78.08e-4, radius_of_gyration: 8.54e-2, elastic_modulus: steel.elastic_modulus };
    let material = SteelMaterial { yield_strength: steel.data.yield_strength, safety_factor: 1.05 };
    let check = check_steel_stability(&section, &material, SteelBucklingCurve::B, 3.5, 1000.0e3, &Ntc2018).expect("check");
    assert!((check.normalized_slenderness - 0.5364).abs() < 2.0e-3, "{}", check.normalized_slenderness);
    assert!((check.reduction_factor - 0.8677).abs() < 1.5e-3, "{}", check.reduction_factor);
    assert!((check.capacity / 1.0e3 - 2290.6).abs() < 5.0, "{}", check.capacity);
}

/// kmod of solid and glued laminated timber (NTC 2018, table 4.4.IV).
#[test]
fn kmod_follows_the_code_table() {
    use LoadDuration::{Instantaneous, Long, Medium, Permanent, Short};
    let table = [
        (TimberServiceClass::Class1, [0.60, 0.70, 0.80, 0.90, 1.10]),
        (TimberServiceClass::Class2, [0.60, 0.70, 0.80, 0.90, 1.10]),
        (TimberServiceClass::Class3, [0.50, 0.55, 0.65, 0.70, 0.90]),
    ];
    for (service, row) in table {
        for (duration, expected) in [Permanent, Long, Medium, Short, Instantaneous].into_iter().zip(row) {
            assert_eq!(Ntc2018.timber_strength_factor(&service.id(), &duration.id()), Ok(expected), "{service:?} {duration:?}");
        }
    }
}
