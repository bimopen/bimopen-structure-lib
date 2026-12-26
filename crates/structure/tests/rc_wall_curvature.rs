// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcWallCurvatureInput, check_rc_wall_curvature};

fn input() -> RcWallCurvatureInput {
    RcWallCurvatureInput { ultimate_curvature: 0.01, yield_curvature: 0.002, demand: 4.0 }
}

#[test]
fn rc_wall_curvature_matches_two_independent_hand_calculations() {
    let first = check_rc_wall_curvature(&input()).expect("curvature capacity example");
    assert!((first.capacity - 5.0).abs() < 1.0e-12);
    assert!((first.utilization - 0.8).abs() < 1.0e-12);
    assert!(first.satisfied);

    let second = check_rc_wall_curvature(&RcWallCurvatureInput { demand: 6.0, ..input() }).expect("exceeded curvature capacity example");
    assert!((second.utilization - 1.2).abs() < 1.0e-12);
    assert!(!second.satisfied);
}

#[test]
fn rc_wall_curvature_rejects_invalid_data() {
    assert!(matches!(check_rc_wall_curvature(&RcWallCurvatureInput { yield_curvature: 0.0, ..input() }), Err(AnalysisError::InvalidProperties { .. })));
    assert!(check_rc_wall_curvature(&RcWallCurvatureInput { ultimate_curvature: f64::NAN, ..input() }).is_err());
    assert!(check_rc_wall_curvature(&RcWallCurvatureInput { ultimate_curvature: 0.001, ..input() }).is_err());
}
