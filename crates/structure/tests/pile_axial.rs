// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, PileAxialAction, PileAxialInput, PileInstallation, check_pile_axial_capacity};
use bimopen_structure_norm_api::FoundationRules;
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> PileAxialInput {
    PileAxialInput { base_capacity: 400_000.0, shaft_capacity: 250_000.0, self_weight: 50_000.0, demand: 500_000.0, action: PileAxialAction::Compression }
}

#[test]
fn pile_axial_capacity_matches_compression_and_tension_hand_calculations() {
    let compression = check_pile_axial_capacity(&input()).expect("compression example");
    assert!((compression.capacity - 600_000.0).abs() < 1.0e-9);
    assert!((compression.utilization - 0.8333333333333334).abs() < 1.0e-12);
    assert!(compression.satisfied);

    let tension = check_pile_axial_capacity(&PileAxialInput { demand: 400_000.0, action: PileAxialAction::Tension, ..input() }).expect("tension example");
    assert!((tension.capacity - 300_000.0).abs() < 1.0e-9);
    assert!((tension.utilization - 1.3333333333333333).abs() < 1.0e-12);
    assert!(!tension.satisfied);
}

#[test]
fn pile_axial_capacity_handles_zero_and_invalid_values() {
    let zero = check_pile_axial_capacity(&PileAxialInput { base_capacity: 0.0, shaft_capacity: 50_000.0, ..input() }).expect("zero-net-capacity example");
    assert_eq!(zero.capacity, 0.0);
    assert!(zero.utilization.is_infinite());
    assert!(!zero.satisfied);

    assert!(matches!(
        check_pile_axial_capacity(&PileAxialInput { base_capacity: 0.0, shaft_capacity: 0.0, ..input() }),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(check_pile_axial_capacity(&PileAxialInput { demand: f64::NAN, ..input() }).is_err());
}

#[test]
fn pile_partial_and_correlation_factors_follow_ntc_tables() {
    let resistance = |installation: PileInstallation| {
        let factors = Ntc2018.pile_resistance_factors(&installation.id()).expect("listed");
        (factors.base, factors.shaft_in_compression, factors.shaft_in_tension)
    };
    let correlation = |verticals| Ntc2018.pile_correlation_factors(verticals).map(|xi| (xi.mean, xi.least)).expect("any number");
    // NTC 2018 Tab. 6.4.II (R3): gamma_b = 1.15 / 1.35 / 1.3, gamma_s = 1.15, gamma_st = 1.25.
    assert_eq!(resistance(PileInstallation::Driven), (1.15, 1.15, 1.25));
    assert_eq!(resistance(PileInstallation::Bored), (1.35, 1.15, 1.25));
    assert_eq!(resistance(PileInstallation::ContinuousFlightAuger), (1.3, 1.15, 1.25));
    // Tab. 6.4.VI (R3): γT.
    assert_eq!(Ntc2018.pile_lateral_factor(), Ok(1.3));
    // NTC 2018 Tab. 6.4.IV: n = 1, 2, 3, 4, 5, 7, >= 10.
    assert_eq!(correlation(0), (1.70, 1.70));
    assert_eq!(correlation(1), (1.70, 1.70));
    assert_eq!(correlation(2), (1.65, 1.55));
    assert_eq!(correlation(3), (1.60, 1.48));
    assert_eq!(correlation(4), (1.55, 1.42));
    assert_eq!(correlation(6), (1.50, 1.34));
    assert_eq!(correlation(8), (1.45, 1.28));
    assert_eq!(correlation(12), (1.40, 1.21));
}
