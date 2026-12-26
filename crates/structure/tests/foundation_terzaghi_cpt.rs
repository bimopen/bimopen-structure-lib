// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, FoundationCptSoil, FoundationTerzaghiCptInput, check_foundation_terzaghi_cpt};

fn input() -> FoundationTerzaghiCptInput {
    FoundationTerzaghiCptInput {
        tip_resistance: 980_665.0,
        width: 2.0,
        length: 4.0,
        depth: 1.0,
        above_unit_weight: 18_000.0,
        below_unit_weight: 18_000.0,
        soil: FoundationCptSoil::Cohesionless,
        demand_pressure: 400_000.0,
    }
}

#[test]
fn terzaghi_cpt_matches_two_independent_hand_calculations() {
    // qc = 980 665 Pa = 10 kg/cm²; Nq = Ngamma = qc / 0.8 = 12.5
    // q = gamma D N + 0.5 B gamma' N = 18 000 * 1 * 12.5 + 0.5 * 2 * 18 000 * 12.5 = 225 000 + 225 000 = 450 000 Pa
    // utilization = 400 000 / 450 000 = 0.888889
    let cohesionless = check_foundation_terzaghi_cpt(&input()).expect("cohesionless example");
    assert!((cohesionless.bearing_factor - 12.5).abs() < 1.0e-12);
    assert!((cohesionless.capacity - 450_000.0).abs() < 1.0e-6);
    assert!((cohesionless.utilization - 0.888888888889).abs() < 1.0e-12);
    assert!(cohesionless.satisfied);

    let cohesive = check_foundation_terzaghi_cpt(&FoundationTerzaghiCptInput { soil: FoundationCptSoil::Cohesive, demand_pressure: 180_000.0, ..input() })
        .expect("cohesive example");
    // qc = 100 t/m²; cu = qc / 15 = 6.6667 t/m²; q = 2 cu (1 + 0.3 B/L) = 2 * 6.6667 * 1.15 = 15.3333 t/m² = 150 368.63 Pa
    assert!((cohesive.bearing_factor - 6.666666666666667).abs() < 1.0e-12);
    assert!((cohesive.capacity - 150_368.6333333333).abs() < 1.0e-8);
    assert!((cohesive.utilization - 1.197058163061).abs() < 1.0e-12);
    assert!(!cohesive.satisfied);
}

#[test]
fn terzaghi_cpt_handles_zero_capacity_and_invalid_data() {
    let zero = check_foundation_terzaghi_cpt(&FoundationTerzaghiCptInput { above_unit_weight: 0.0, below_unit_weight: 0.0, demand_pressure: 1.0, ..input() })
        .expect("zero-capacity example");
    assert_eq!(zero.capacity, 0.0);
    assert!(zero.utilization.is_infinite());
    assert!(!zero.satisfied);

    assert!(matches!(check_foundation_terzaghi_cpt(&FoundationTerzaghiCptInput { length: 0.0, ..input() }), Err(AnalysisError::InvalidProperties { .. })));
    assert!(check_foundation_terzaghi_cpt(&FoundationTerzaghiCptInput { tip_resistance: f64::NAN, ..input() }).is_err());
}
