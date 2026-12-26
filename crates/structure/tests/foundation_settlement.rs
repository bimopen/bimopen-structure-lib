// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, FoundationSettlementInput, FoundationSettlementLayer, check_foundation_settlement};
use bimopen_structure_norm_ntc2018::Ntc2018;

const YEAR: f64 = 31_557_600.0;

fn input() -> FoundationSettlementInput {
    FoundationSettlementInput {
        instantaneous_settlement: 0.002,
        time: YEAR,
        layers: vec![
            FoundationSettlementLayer { thickness: 1.0, average_stress: 100_000.0, modulus: 10.0e6 },
            FoundationSettlementLayer { thickness: 2.0, average_stress: 50_000.0, modulus: 20.0e6 },
        ],
    }
}

#[test]
fn settlement_matches_hand_calculated_one_and_ten_year_examples() {
    let one_year = check_foundation_settlement(&input(), &Ntc2018).expect("one-year example");
    assert!((one_year.time_factor - 0.2).abs() < 1.0e-12);
    // sum(q H / E) = 1 * 100 kPa / 10 MPa + 2 * 50 kPa / 20 MPa = 0.010 + 0.005 = 0.015 m
    // C2 = 1 + 0.2 log10(1 / 0.1) = 1.2 -> s_c = 1.2 * 0.015 = 0.018 m; total = 0.002 + 0.018 = 0.020 m
    assert!((one_year.consolidation_settlement - 0.018).abs() < 1.0e-12);
    assert!((one_year.total_settlement - 0.020).abs() < 1.0e-12);

    let ten_years = check_foundation_settlement(&FoundationSettlementInput { time: 10.0 * YEAR, ..input() }, &Ntc2018).expect("ten-year example");
    assert!((ten_years.time_factor - 0.4).abs() < 1.0e-12);
    // C2 = 1 + 0.2 log10(10 / 0.1) = 1.4 -> s_c = 1.4 * 0.015 = 0.021 m; total = 0.023 m
    assert!((ten_years.consolidation_settlement - 0.021).abs() < 1.0e-12);
    assert!((ten_years.total_settlement - 0.023).abs() < 1.0e-12);
}

#[test]
fn settlement_handles_reference_time_and_invalid_data() {
    let reference = check_foundation_settlement(&FoundationSettlementInput { time: 0.1 * YEAR, ..input() }, &Ntc2018).expect("reference-time example");
    assert_eq!(reference.time_factor, 0.0);
    // At t = 0.1 yr only the primary settlement remains: s_c = 0.015 m, total = 0.017 m (the
    // previous engine returned 0 here because it dropped the primary term).
    assert!((reference.consolidation_settlement - 0.015).abs() < 1.0e-12);
    assert!((reference.total_settlement - 0.017).abs() < 1.0e-12);

    assert!(matches!(check_foundation_settlement(&FoundationSettlementInput { time: 0.0, ..input() }, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    assert!(check_foundation_settlement(&FoundationSettlementInput { layers: Vec::new(), ..input() }, &Ntc2018).is_err());
    assert!(
        check_foundation_settlement(
            &FoundationSettlementInput { layers: vec![FoundationSettlementLayer { modulus: 0.0, ..input().layers[0] }], ..input() },
            &Ntc2018
        )
        .is_err()
    );
}
