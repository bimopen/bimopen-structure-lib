// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcWallShearDiagramInput, rc_wall_critical_height, rc_wall_shear_at};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcWallShearDiagramInput {
    RcWallShearDiagramInput { wall_length: 1.0, wall_height: 9.0, storey_count: 3, storey_height: 3.0, base_shear: 300_000.0, top_shear: 150_000.0 }
}

#[test]
fn rc_wall_diagram_matches_hand_calculated_regions_and_transition() {
    // NTC 2018 fig. 7.4.5: VB holds from a third of the height, 3 m, to the top.
    assert!((rc_wall_critical_height(&input(), &Ntc2018).expect("critical height") - 1.5).abs() < 1.0e-12);
    for (height, expected) in [(0.0, 300_000.0), (1.5, 300_000.0), (3.0, 300_000.0), (4.5, 150_000.0), (6.0, 150_000.0), (9.0, 150_000.0)] {
        let point = rc_wall_shear_at(&input(), height, &Ntc2018).expect("valid diagram point");
        assert!((point.shear - expected).abs() < 1.0e-8, "height={height}");
        assert!((point.critical_height - 1.5).abs() < 1.0e-12);
    }
}

#[test]
fn rc_wall_critical_height_enforces_all_ntc_upper_limits() {
    let twice_length = RcWallShearDiagramInput { wall_height: 30.0, storey_count: 6, storey_height: 5.0, ..input() };
    assert!((rc_wall_critical_height(&twice_length, &Ntc2018).expect("2lw limit") - 2.0).abs() < 1.0e-12);
    assert!((rc_wall_shear_at(&twice_length, 15.0, &Ntc2018).expect("2lw diagram limit").critical_height - 2.0).abs() < 1.0e-12);

    let one_storey = RcWallShearDiagramInput { wall_length: 2.0, wall_height: 18.0, storey_count: 6, storey_height: 2.5, ..input() };
    assert!((rc_wall_critical_height(&one_storey, &Ntc2018).expect("hs limit") - 2.5).abs() < 1.0e-12);

    let two_storeys = RcWallShearDiagramInput { wall_length: 4.0, wall_height: 42.0, storey_count: 7, storey_height: 3.0, ..input() };
    assert!((rc_wall_critical_height(&two_storeys, &Ntc2018).expect("2hs limit") - 6.0).abs() < 1.0e-12);
}

#[test]
fn rc_wall_diagram_enforces_minimum_top_shear() {
    let limited = RcWallShearDiagramInput { top_shear: 60_000.0, ..input() };
    for (height, expected) in [(3.0, 300_000.0), (4.5, 150_000.0), (6.0, 150_000.0), (9.0, 150_000.0)] {
        let point = rc_wall_shear_at(&limited, height, &Ntc2018).expect("minimum VB envelope");
        assert!((point.shear - expected).abs() < 1.0e-8, "height={height}");
    }
}

#[test]
fn rc_wall_diagram_rejects_out_of_range_height_and_invalid_data() {
    assert!(matches!(rc_wall_shear_at(&input(), 10.0, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    assert!(rc_wall_shear_at(&input(), f64::NAN, &Ntc2018).is_err());
    assert!(rc_wall_critical_height(&RcWallShearDiagramInput { wall_height: 0.0, ..input() }, &Ntc2018).is_err());
    assert!(rc_wall_critical_height(&RcWallShearDiagramInput { storey_count: 0, ..input() }, &Ntc2018).is_err());
    assert!(rc_wall_critical_height(&RcWallShearDiagramInput { storey_height: 0.0, ..input() }, &Ntc2018).is_err());
    assert!(rc_wall_shear_at(&RcWallShearDiagramInput { base_shear: -1.0, ..input() }, 0.0, &Ntc2018).is_err());
    assert!(rc_wall_shear_at(&RcWallShearDiagramInput { top_shear: -1.0, ..input() }, 0.0, &Ntc2018).is_err());
}
