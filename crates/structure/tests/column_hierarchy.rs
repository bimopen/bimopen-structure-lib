// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, ColumnHierarchyInput, check_column_hierarchy};
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;

fn input(column_moments: [f64; 2], beam_moments: [f64; 2]) -> ColumnHierarchyInput {
    ColumnHierarchyInput { column_moments: column_moments.into(), beam_moments: beam_moments.into() }
}

/// ΣMc against 1.3·ΣMb, kN·m: 600/520, 600/650, 450/390, 450/520.
#[test]
fn columns_against_beams_match_the_hand_calculations() {
    for (columns, beams, required, utilization, satisfied) in [
        ([300.0e3, 300.0e3], [200.0e3, 200.0e3], 520.0e3, 0.8666666666666667, true),
        ([300.0e3, 300.0e3], [250.0e3, 250.0e3], 650.0e3, 1.0833333333333333, false),
        ([200.0e3, 250.0e3], [150.0e3, 150.0e3], 390.0e3, 0.8666666666666667, true),
        ([200.0e3, 250.0e3], [200.0e3, 200.0e3], 520.0e3, 1.1555555555555556, false),
    ] {
        let check = check_column_hierarchy(&input(columns, beams), 1.3, &Ntc2018).expect("joint");
        assert!((check.column_capacity - columns.iter().sum::<f64>()).abs() < 1.0e-9);
        assert!((check.beam_capacity - beams.iter().sum::<f64>()).abs() < 1.0e-9);
        assert!((check.required_capacity - required).abs() < 1.0e-9);
        assert!((check.utilization - utilization).abs() < 1.0e-12);
        assert_eq!(check.satisfied, satisfied);
    }
}

/// The sample code asks 1.3·400 + 10 = 530 kN·m.
#[test]
fn another_code_asks_something_else_of_the_columns() {
    let check = check_column_hierarchy(&input([300.0e3, 300.0e3], [200.0e3, 200.0e3]), 1.3, &SampleCode).expect("joint");
    assert_eq!(check.required_capacity, 530.0e3);
}

#[test]
fn missing_or_invalid_moments_and_factors_are_refused() {
    let good = input([200.0e3, 250.0e3], [150.0e3, 150.0e3]);
    let refused =
        |input: &ColumnHierarchyInput, factor: f64| matches!(check_column_hierarchy(input, factor, &Ntc2018), Err(AnalysisError::InvalidProperties { .. }));
    assert!(refused(&ColumnHierarchyInput { column_moments: Vec::new(), ..good.clone() }, 1.3));
    assert!(refused(&ColumnHierarchyInput { beam_moments: Vec::new(), ..good.clone() }, 1.3));
    assert!(refused(&ColumnHierarchyInput { beam_moments: vec![f64::NAN], ..good.clone() }, 1.3));
    assert!(refused(&input([0.0; 2], [150.0e3; 2]), 1.3));
    for factor in [0.0, -1.3, f64::NAN, f64::INFINITY] {
        assert!(refused(&good, factor), "{factor}");
    }
}
