// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, SteelDeflectionInput, check_steel_deflection};

fn input() -> SteelDeflectionInput {
    SteelDeflectionInput { permanent_deflection: 0.005, variable_deflection: 0.003, camber: 0.002, total_limit: 0.010, final_limit: 0.005 }
}

#[test]
fn steel_deflection_matches_two_independent_hand_calculations() {
    let first = check_steel_deflection(&input()).expect("cambered-beam example");
    assert!((first.total_deflection - 0.008).abs() < 1.0e-12);
    assert!((first.final_deflection - 0.006).abs() < 1.0e-12);
    assert!((first.total_utilization - 0.8).abs() < 1.0e-12);
    assert!((first.final_utilization - 1.2).abs() < 1.0e-12);
    assert!(!first.satisfied);

    let second = check_steel_deflection(&SteelDeflectionInput { camber: 0.0, final_limit: 0.010, ..input() }).expect("uncambered-beam example");
    assert!((second.final_deflection - 0.008).abs() < 1.0e-12);
    assert!((second.total_utilization - 0.8).abs() < 1.0e-12);
    assert!((second.final_utilization - 0.8).abs() < 1.0e-12);
    assert!(second.satisfied);
}

#[test]
fn steel_deflection_rejects_invalid_limits() {
    assert!(matches!(check_steel_deflection(&SteelDeflectionInput { total_limit: 0.0, ..input() }), Err(AnalysisError::InvalidProperties { .. })));
    assert!(check_steel_deflection(&SteelDeflectionInput { final_limit: f64::NAN, ..input() }).is_err());
}
