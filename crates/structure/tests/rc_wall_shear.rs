// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{AnalysisError, RcWallShearInput, check_rc_wall_shear};
use bimopen_structure_norm_ntc2018::Ntc2018;

// Common data: lw = 2.0 m, bw = 0.20 m, As,v = 0.001 m², ρh = ρv = 0.001, NEd = 500 kN (compression),
// fck = 30 MPa, γc = 1.5, fyd = 391.3 MPa (the fixture), fcd = 14.17 MPa.
//
// VRd,c (NTC 2018 §4.1.2.3.5.1, eq. 4.1.23) on the strip d = 0.8 lw = 1.6 m:
//   k = 1 + sqrt(200/1600) = 1.353553
//   ρl = 0.001 / (0.20 · 1.6) = 0.003125 -> (100 ρl fck)^(1/3) = 9.375^(1/3) = 2.108582
//   σcp = 500 000 / (0.20 · 2.0) = 1.25 MPa (< 0.2 fcd = 2.834 MPa)
//   vRd,c = 0.18 · 1.353553 · 2.108582 / 1.5 + 0.15 · 1.25 = 0.342514 + 0.1875 = 0.530014 MPa
//   (vmin = 0.035 · k^1.5 · fck^0.5 = 0.301885 MPa does not govern)
//   VRd,c = 0.530014 · 200 · 1600 = 169 596.59 N
const CONCRETE: f64 = 169_596.589_810_205;

fn input() -> RcWallShearInput {
    RcWallShearInput {
        wall_length: 2.0,
        wall_thickness: 0.20,
        vertical_area: 0.001,
        horizontal_ratio: 0.001,
        vertical_ratio: 0.001,
        moment: 300_000.0,
        axial_compression: 500_000.0,
        shear: 100_000.0,
        critical_region: true,
    }
}

#[test]
fn wall_shear_matches_two_independent_numeric_examples() {
    let materials = rc::materials();
    // αs = 300 000 / (100 000 · 2.0) = 1.5 < 2 -> [7.4.16], dissipative zone with compression:
    //   VRd,c is kept in full (the 0.4 factor belongs to shear-compression only) = 169 596.59 N
    //   0.75 · ρh · fyd · bw · αs · lw = 0.75 · 0.001 · 391.3e6 · 0.20 · 1.5 · 2.0 = 176 085 N
    //   VRd = 169 596.59 + 176 085 = 345 681.59 N -> utilization = 100 000 / 345 681.59 = 0.289284
    // [7.4.17]: ρv · fyd · bw · z + NEd = 0.001 · 391.3e6 · 0.20 · 1.6 + 500 000 = 625 216 N
    //   demand ρh · fyd · bw · z = 125 216 N -> 125 216 / 625 216 = 0.200276
    let first = check_rc_wall_shear(&input(), &materials, 30.0e6, 1.5, &Ntc2018).expect("wall shear example");
    assert!((first.shear_ratio - 1.5).abs() < 1.0e-12);
    assert!(!first.eurocode_branch);
    assert!((first.concrete_capacity - CONCRETE).abs() < 1.0e-6);
    assert!((first.horizontal_capacity - 345_681.589_810_205).abs() < 1.0e-6);
    assert!((first.vertical_capacity - 625_216.0).abs() < 1.0e-6);
    assert!((first.horizontal_utilization - 0.289_283_557_319).abs() < 1.0e-11);
    assert!((first.vertical_utilization - 0.200_276_384_482).abs() < 1.0e-11);
    assert!(first.satisfied);

    // VEd = 500 kN: αs = 300 000 / (500 000 · 2.0) = 0.3
    //   0.75 · 0.001 · 391.3e6 · 0.20 · 0.3 · 2.0 = 35 217 N -> VRd = 204 813.59 N
    //   utilization = 500 000 / 204 813.59 = 2.441244
    let second = check_rc_wall_shear(&RcWallShearInput { shear: 500_000.0, ..input() }, &materials, 30.0e6, 1.5, &Ntc2018).expect("high shear example");
    assert!((second.horizontal_capacity - 204_813.589_810_205).abs() < 1.0e-6);
    assert!((second.horizontal_utilization - 2.441_244_257_587).abs() < 1.0e-11);
    assert!(!second.satisfied);
}

#[test]
fn wall_shear_concrete_term_is_not_reduced_in_dissipative_zones() {
    // NTC 2018 §7.4.4.5.1: in [7.4.16] VRd,c is set to zero only for tensile NEd in dissipative zones;
    // with compression the critical and the non-critical region give the same VRd,c = 169 596.59 N.
    let materials = rc::materials();
    let critical = check_rc_wall_shear(&input(), &materials, 30.0e6, 1.5, &Ntc2018).expect("critical region");
    let outside = check_rc_wall_shear(&RcWallShearInput { critical_region: false, ..input() }, &materials, 30.0e6, 1.5, &Ntc2018).expect("outside");
    assert!((critical.concrete_capacity - CONCRETE).abs() < 1.0e-6);
    assert_eq!(critical.concrete_capacity, outside.concrete_capacity);
    assert_eq!(critical.horizontal_capacity, outside.horizontal_capacity);
}

#[test]
fn wall_shear_handles_tension_and_invalid_data() {
    let materials = rc::materials();
    // NEd = -200 kN in a dissipative zone: VRd,c = 0; horizontally 176 085 N > 100 kN, but [7.4.17]
    // gives ρv · fyd · bw · z + NEd = 125 216 - 200 000 < 0, so the vertical check fails.
    let tension =
        check_rc_wall_shear(&RcWallShearInput { axial_compression: -200_000.0, ..input() }, &materials, 30.0e6, 1.5, &Ntc2018).expect("tension example");
    assert_eq!(tension.concrete_capacity, 0.0);
    assert!((tension.horizontal_capacity - 176_085.0).abs() < 1.0e-6);
    assert!(tension.vertical_utilization.is_infinite());
    assert!(!tension.satisfied);
    assert!(check_rc_wall_shear(&RcWallShearInput { shear: 0.0, ..input() }, &materials, 30.0e6, 1.5, &Ntc2018).is_err());
    assert!(matches!(
        check_rc_wall_shear(&RcWallShearInput { wall_length: 0.0, ..input() }, &materials, 30.0e6, 1.5, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
}
