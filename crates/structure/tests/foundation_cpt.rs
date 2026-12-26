// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, FoundationCptInput, FoundationCptShape, FoundationCptSoil, check_foundation_cpt};

// qc = 980 665 Pa = 10 kg/cm² (1 kg/cm² = 98 066.5 Pa) in every example.
fn input() -> FoundationCptInput {
    FoundationCptInput { tip_resistance: 980_665.0, demand_pressure: 200_000.0, soil: FoundationCptSoil::Cohesionless, shape: FoundationCptShape::Strip }
}

#[test]
fn cpt_bearing_matches_hand_calculated_cohesionless_examples() {
    // Strip on sand (Schmertmann 1978): (300 - 10)^1.5 = 290 * 17.029386 = 4938.522
    // q = 28 - 0.0052 * 4938.522 = 2.319685 kg/cm² = 2.319685 * 98 066.5 = 227 483.42 Pa
    // utilization = 200 000 / 227 483.42 = 0.879185
    let strip = check_foundation_cpt(&input()).expect("strip-footing example");
    assert!((strip.capacity - 227_483.424374385).abs() < 1.0e-6);
    assert!((strip.utilization - 0.879184936441).abs() < 1.0e-12);
    assert!(strip.satisfied);

    // Square on sand: q = 48 - 0.009 * 4938.522 = 3.553302 kg/cm² = 348 459.85 Pa
    // utilization = 400 000 / 348 459.85 = 1.147908
    let rectangular = check_foundation_cpt(&FoundationCptInput { demand_pressure: 400_000.0, shape: FoundationCptShape::Rectangular, ..input() })
        .expect("rectangular-footing example");
    assert!((rectangular.capacity - 348_459.849878743).abs() < 1.0e-6);
    assert!((rectangular.utilization - 1.147908432318).abs() < 1.0e-12);
    assert!(!rectangular.satisfied);
}

#[test]
fn cpt_bearing_matches_hand_calculated_cohesive_examples() {
    // Strip on clay: q = 2 + 0.28 * 10 = 4.8 kg/cm² = 4.8 * 98 066.5 = 470 719.2 Pa
    let strip = check_foundation_cpt(&FoundationCptInput { demand_pressure: 0.0, soil: FoundationCptSoil::Cohesive, ..input() })
        .expect("cohesive strip-footing example");
    assert!((strip.capacity - 470_719.2).abs() < 1.0e-6);

    // Square on clay: q = 5 + 0.34 * 10 = 8.4 kg/cm² = 823 758.6 Pa
    let rectangular = check_foundation_cpt(&FoundationCptInput {
        demand_pressure: 0.0,
        soil: FoundationCptSoil::Cohesive,
        shape: FoundationCptShape::Rectangular,
        ..input()
    })
    .expect("cohesive rectangular-footing example");
    assert!((rectangular.capacity - 823_758.6).abs() < 1.0e-6);
}

#[test]
fn cpt_bearing_stays_in_the_sand_range_up_to_300_kg_cm2() {
    // The former t/m² reading made the square-footing residual negative already at qc ~ 3 MPa.
    // qc = 10 MPa = 101.97 kg/cm²: (300 - 101.97)^1.5 = 2786.8; q = 48 - 0.009 * 2786.8 = 22.92 kg/cm² ~ 2.25 MPa
    let square =
        check_foundation_cpt(&FoundationCptInput { tip_resistance: 10.0e6, shape: FoundationCptShape::Rectangular, ..input() }).expect("dense sand example");
    let qc: f64 = 10.0e6 / 98_066.5;
    let expected = (48.0 - 0.009 * (300.0 - qc).powf(1.5)) * 98_066.5;
    assert!((square.capacity - expected).abs() < 1.0e-6);
    assert!((square.capacity - 2.2477e6).abs() < 1.0e3);
}

#[test]
fn cpt_bearing_rejects_invalid_data_and_extrapolation() {
    assert!(matches!(check_foundation_cpt(&FoundationCptInput { tip_resistance: 0.0, ..input() }), Err(AnalysisError::InvalidProperties { .. })));
    // qc = 30 MPa = 305.9 kg/cm² is beyond the 300 kg/cm² validity limit of the correlation.
    assert!(check_foundation_cpt(&FoundationCptInput { tip_resistance: 30.0e6, shape: FoundationCptShape::Rectangular, ..input() }).is_err());
    assert!(check_foundation_cpt(&FoundationCptInput { demand_pressure: f64::NAN, ..input() }).is_err());
}
