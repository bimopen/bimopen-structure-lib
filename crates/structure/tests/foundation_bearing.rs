// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, FoundationBearingInput, check_foundation_bearing, foundation_inclination_factors};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> FoundationBearingInput {
    FoundationBearingInput {
        width: 2.0,
        depth: 1.0,
        above_unit_weight: 20_000.0,
        below_unit_weight: 20_000.0,
        cohesion: 10_000.0,
        surcharge: 5_000.0,
        cohesion_factor: 20.0,
        overburden_factor: 10.0,
        weight_factor: 8.0,
        cohesion_shape_factor: 1.2,
        overburden_shape_factor: 1.1,
        weight_shape_factor: 1.0,
        demand_pressure: 600_000.0,
        resistance_factor: 2.3,
    }
}

#[test]
fn foundation_bearing_matches_two_independent_hand_calculations() {
    let first = check_foundation_bearing(&input()).expect("bearing example");
    assert!((first.cohesion_capacity - 240_000.0).abs() < 1.0e-8);
    assert!((first.overburden_capacity - 275_000.0).abs() < 1.0e-8);
    assert!((first.weight_capacity - 160_000.0).abs() < 1.0e-8);
    assert!((first.capacity - 675_000.0).abs() < 1.0e-8);
    // NTC 2018 Tab. 6.4.I: Rd = 675 kPa / 2.3 = 293.478 kPa; 600 kPa / 293.478 kPa = 2.044444.
    // q = 600 kPa < q_lim = 675 kPa but the check must fail once gamma_R is applied.
    assert!((first.design_capacity - 675_000.0 / 2.3).abs() < 1.0e-8);
    assert!((first.utilization - 600_000.0 * 2.3 / 675_000.0).abs() < 1.0e-12);
    assert!(!first.satisfied);

    // q = 250 kPa -> 250 / 293.478 = 0.851852, satisfied.
    let second = check_foundation_bearing(&FoundationBearingInput { demand_pressure: 250_000.0, ..input() }).expect("design-bearing example");
    assert!((second.utilization - 0.8518518518518519).abs() < 1.0e-12);
    assert!(second.satisfied);
}

#[test]
fn foundation_bearing_rejects_invalid_data() {
    assert!(matches!(check_foundation_bearing(&FoundationBearingInput { width: 0.0, ..input() }), Err(AnalysisError::InvalidProperties { .. })));
    assert!(check_foundation_bearing(&FoundationBearingInput { cohesion_factor: f64::NAN, ..input() }).is_err());
    assert!(check_foundation_bearing(&FoundationBearingInput { resistance_factor: 0.5, ..input() }).is_err());
}

#[test]
fn inclination_factors_match_en1997_annex_d_hand_values() {
    // phi = 30°, c' = 10 kPa, V = 500 kN, H = 50 kN along B', B' = L' = 2 m (A' = 4 m²).
    // Nq = 18.401122, Nc = 30.139628; A' c' cot(phi) = 4 * 10 * 1.732051 = 69.282 kN
    // H / (V + A' c' cot) = 50 / 569.282 = 0.0878299; m_B = (2 + 1) / (1 + 1) = 1.5
    // iq = 0.9121701^1.5 = 0.871192; i_gamma = 0.9121701^2.5 = 0.794675
    // ic = iq - (1 - iq) / (Nc tan(phi)) = 0.871192 - 0.128808 / 17.401122 = 0.863789
    let nc = 30.139627791519086;
    let [ic, iq, ig] =
        foundation_inclination_factors(500_000.0, 50_000.0, 0.0, 2.0, 2.0, 10_000.0, std::f64::consts::FRAC_PI_6, nc, &Ntc2018).expect("drained");
    assert!((iq - 0.871191698674477).abs() < 1.0e-12);
    assert!((ig - 0.7946749943662018).abs() < 1.0e-12);
    assert!((ic - 0.8637894001499005).abs() < 1.0e-12);

    // Oblique H: Hx = 30 kN on B' = 1 m, Hy = 40 kN on L' = 2 m; m_B = 2.5 / 1.5 = 1.666667,
    // m_L = 4 / 3 = 1.333333, m = 1.666667 * 0.36 + 1.333333 * 0.64 = 1.453333;
    // ratio = 50 / (500 + 2 * 10 * 1.732051) = 0.0935207; iq = 0.9064793^1.453333 = 0.867015
    let [_, iq, _] =
        foundation_inclination_factors(500_000.0, 30_000.0, 40_000.0, 1.0, 2.0, 10_000.0, std::f64::consts::FRAC_PI_6, nc, &Ntc2018).expect("oblique");
    assert!((iq - 0.867015386066518).abs() < 1.0e-12);

    // phi = 0 (D.3): ic = 0.5 (1 + sqrt(1 - 50 / (4 * 20))) = 0.806186
    let [ic, iq, ig] =
        foundation_inclination_factors(500_000.0, 50_000.0, 0.0, 2.0, 2.0, 20_000.0, 0.0, std::f64::consts::PI + 2.0, &Ntc2018).expect("undrained");
    assert!((ic - 0.8061862178478972).abs() < 1.0e-12);
    assert_eq!((iq, ig), (1.0, 1.0));

    assert_eq!(foundation_inclination_factors(500_000.0, 0.0, 0.0, 2.0, 2.0, 0.0, 0.5, 10.0, &Ntc2018).expect("vertical"), [1.0; 3]);
}
