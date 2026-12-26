// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Expected values by hand from NTC 2018 §4.4.8.
#[path = "common/material.rs"]
mod material;

use bimopen_structure::{
    LoadDuration, TimberColumnType, TimberCombinedDemand, TimberMaterial, TimberSectionShape, TimberServiceClass, TimberStabilityInput, check_timber_stability,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= 2.0e-5 * expected.abs(), "{actual} instead of {expected}");
}

/// Solid timber 120×300, fm 24, fc 21, E0.05 7400 MPa, γM 1.5, kmod 0.8 (class 1, medium duration), l0 = 3 m, 6 m between restraints.
fn input(axial: f64, moment_y: f64, moment_z: f64) -> TimberStabilityInput {
    TimberStabilityInput {
        shape: TimberSectionShape::Rectangular,
        width: 0.12,
        height: 0.30,
        timber_type: TimberColumnType::Solid,
        service: TimberServiceClass::Class1,
        duration: LoadDuration::Medium,
        effective_lengths: [3.0, 3.0],
        lateral_effective_length: Some(6.0),
        size_factor: false,
        demand: TimberCombinedDemand { axial, moment_y, moment_z },
    }
}

fn material() -> TimberMaterial {
    TimberMaterial { compression_strength: 21.0e6, elastic_modulus_05: 7.4e9, ..TimberMaterial::of(&material::data()) }
}

#[test]
fn compression_and_biaxial_bending_with_both_instabilities() {
    let check = check_timber_stability(&input(-60.0e3, 10.0e3, 1.0e3), &material(), &Ntc2018).expect("stability");
    // iz = 120/√12 = 34.641 mm, λz = 86.6025; λrel = 86.6025/π·√(21/7400) = 1.468502.
    // k = 0.5(1 + 0.2·1.168502 + 2.156498) = 1.695099; kc = 1/(1.695099 + √(2.873361 − 2.156498)) = 0.393426.
    close(check.column.reduction_factor, 0.393_426);
    // fc0d = 0.8·21/1.5 = 11.2 MPa; σc = 60000/36000 = 1.66667 MPa; ratio 0.148810/0.393426 = 0.378241.
    close(check.axial_term, 0.378_241);
    // σcrit = 0.78·120²·7400/(300·6000) = 46.176 MPa; λrel,m = √(24/46.176) = 0.720937: kcrit = 1.
    assert_eq!(check.beam.expect("beam").reduction_factor, 1.0);
    // fmd = 12.8 MPa; Wy = 1.8e6 mm³: 5.55556/12.8 = 0.434028; Wz = 0.72e6 mm³: 1.38889/12.8 = 0.108507.
    close(check.moment_terms[0], 0.434_028);
    close(check.moment_terms[1], 0.108_507);
    // 0.378241 + 0.434028 + 0.7·0.108507 = 0.888224.
    close(check.utilization, 0.888_224);
    assert!(check.required && check.satisfied);
}

#[test]
fn long_unrestrained_beam_loses_strong_axis_strength() {
    let long = TimberStabilityInput { lateral_effective_length: Some(12.0), ..input(-60.0e3, 10.0e3, 1.0e3) };
    let check = check_timber_stability(&long, &material(), &Ntc2018).expect("stability");
    // σcrit = 23.088 MPa, λrel,m = 1.019558, kcrit = 1.56 − 0.75·1.019558 = 0.795331; 0.434028/0.795331 = 0.545720.
    close(check.moment_terms[0], 0.545_720);
    close(check.moment_terms[1], 0.108_507);
    close(check.utilization, 0.999_916);
    // The same beam lying down: the strong axis is z and only its term is reduced.
    let flat = TimberStabilityInput { width: 0.30, height: 0.12, demand: TimberCombinedDemand { axial: -60.0e3, moment_y: 1.0e3, moment_z: 10.0e3 }, ..long };
    let flat = check_timber_stability(&flat, &material(), &Ntc2018).expect("stability");
    close(flat.moment_terms[1], 0.545_720);
    close(flat.utilization, 0.999_916);
}

#[test]
fn a_single_action_gives_the_formula_of_the_code() {
    let compressed = check_timber_stability(&input(-60.0e3, 0.0, 0.0), &material(), &Ntc2018).expect("column");
    close(compressed.utilization, 0.378_241);
    let bent = check_timber_stability(&input(0.0, 10.0e3, 1.0e3), &material(), &Ntc2018).expect("beam");
    // [4.4.5a]: 0.434028 + 0.7·0.108507 = 0.509983. Neither instability is due.
    close(bent.utilization, 0.509_983);
    assert!(!bent.required);
    // Tension does not buckle and is left to [4.4.6].
    let pulled = check_timber_stability(&input(60.0e3, 10.0e3, 1.0e3), &material(), &Ntc2018).expect("tension");
    assert_eq!(pulled.axial_term, 0.0);
}

#[test]
fn round_member_has_no_lateral_buckling() {
    let round = TimberStabilityInput { shape: TimberSectionShape::Circular, width: 0.20, height: 0.20, ..input(0.0, 5.0e3, 5.0e3) };
    let check = check_timber_stability(&round, &material(), &Ntc2018).expect("round");
    assert!(check.beam.is_none());
    // W = π·200³/32 = 785398 mm³: 6.36620/12.8 = 0.497359 each, km = 1.
    close(check.utilization, 0.994_718);
    for wrong in [
        TimberStabilityInput { height: 0.30, ..round },
        TimberStabilityInput { shape: TimberSectionShape::Other, ..round },
        TimberStabilityInput { lateral_effective_length: Some(0.0), ..input(0.0, 1.0, 0.0) },
    ] {
        assert!(check_timber_stability(&wrong, &material(), &Ntc2018).is_err());
    }
}

#[test]
fn size_factor_raises_the_bending_strengths() {
    // Glulam 120×300: kh = (600/300)^0.1 = 1.071773 about y, (600/120)^0.1 = 1.174619 held at 1.1 about z.
    // 0.434028/1.071773 + 0.7·0.108507/1.1 = 0.404962 + 0.069050 = 0.474012.
    let glulam = TimberStabilityInput { timber_type: TimberColumnType::Glulam, size_factor: true, ..input(0.0, 10.0e3, 1.0e3) };
    close(check_timber_stability(&glulam, &material(), &Ntc2018).expect("glulam").utilization, 0.474_012);
}

#[test]
fn each_axis_has_the_size_factor_of_its_own_depth() {
    // Solid 120×300 turned: kh = (150/120)^0.2 = 1.045640 for the 120 mm depth, 1 for 300 mm.
    // 0.434028 + 0.7·0.108507/1.045640 = 0.506668.
    let solid = TimberStabilityInput { size_factor: true, ..input(0.0, 10.0e3, 1.0e3) };
    let check = check_timber_stability(&solid, &material(), &Ntc2018).expect("solid");
    close(check.moment_terms[0], 0.434_028);
    close(check.moment_terms[1], 0.103_771);
    close(check.utilization, 0.506_668);
}
