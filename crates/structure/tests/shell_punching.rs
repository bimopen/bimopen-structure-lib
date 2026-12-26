// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{
    ColumnPlace, PunchingColumn, RcPunchingInput, RcPunchingReinforcement, ShellBaseReinforcementData, ShellFaceReinforcementData, ShellPunchingBars,
    ShellPunchingCheckInput, check_rc_punching_reinforced, check_shell_punching,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> ShellPunchingCheckInput {
    ShellPunchingCheckInput {
        column: PunchingColumn {
            place: ColumnPlace::Interior,
            sides: [0.30; 2],
            shear_force: 250_000.0,
            average_compression: 0.0,
            bars: Some(ShellPunchingBars { diameter: 0.016, rays: 12, rings: 4, start: 0.30, spacing: 0.15, angle_degrees: 90.0 }),
        },
        shell_thickness: 0.20,
        cover: 0.025,
        base: ShellBaseReinforcementData {
            diameter: 0.012,
            spacing: [0.25; 2],
            top: Some(ShellFaceReinforcementData { diameter: 0.012, spacing: [0.25; 2] }),
            ..Default::default()
        },
        additional: Default::default(),
        materials: rc::materials(),
        concrete_characteristic_strength: 30.0e6,
        concrete_safety_factor: 1.5,
    }
}

#[test]
fn radial_shell_punching_matches_direct_rc_check_and_real_layout_area() {
    let input = input();
    let result = check_shell_punching(&input, &Ntc2018).expect("shell punching");
    // Top mesh φ12/250 in both directions, h = 0.20 m, c = 0.025 m: the two layers sit at c + φ/2 and
    // c + 3φ/2 from the top face, mean d = 0.20 - 0.025 - 0.012 = 0.163 m (EN 1992-1-1 §6.4.2(1)).
    assert!((result.effective_depth - 0.163).abs() < 1.0e-12);
    let expected_area = 12.0 * std::f64::consts::PI * 0.016_f64.powi(2) / 4.0;
    assert!((result.reinforcement_area - expected_area).abs() < 1.0e-12);
    assert!((result.radial_spacing - 0.15).abs() < 1.0e-12);
    let bar_area = std::f64::consts::PI * 0.012_f64.powi(2) / 4.0;
    // ρl = 113.1 mm² / 250 mm / 163 mm = 0.002776 in each direction
    let ratio = bar_area / 0.25 / 0.163;
    let direct_input = RcPunchingInput {
        column_width: 0.30,
        column_height: 0.30,
        effective_depth: 0.163,
        reinforcement_ratio_x: ratio,
        reinforcement_ratio_y: ratio,
        average_compression: 0.0,
        shear_force: 250_000.0,
    };
    let expected = check_rc_punching_reinforced(
        &direct_input,
        &RcPunchingReinforcement { area: expected_area, radial_spacing: 0.15, angle_degrees: 90.0 },
        &rc::materials(),
        30.0e6,
        1.5,
        &Ntc2018,
    )
    .expect("direct reinforced punching");
    let actual = result.reinforced.expect("reinforced shell check");
    assert!((actual.capacity - expected.capacity).abs() < 1.0e-9);
    assert!((actual.utilization - expected.utilization).abs() < 1.0e-12);
    assert_eq!(actual.satisfied, expected.satisfied);
    let expected_utilization = expected.utilization.max(result.column_face.utilization);
    assert!((result.utilization - expected_utilization).abs() < 1.0e-12);
}

#[test]
fn shell_punching_without_stirrups_keeps_only_concrete_checks() {
    let mut input = input();
    input.column.bars = None;
    let result = check_shell_punching(&input, &Ntc2018).expect("unreinforced punching");
    assert!(result.reinforced.is_none());
    assert_eq!(result.reinforcement_area, 0.0);
    assert_eq!(result.radial_spacing, 0.0);
}

#[test]
fn shell_punching_rejects_edge_and_corner_columns() {
    for place in [ColumnPlace::Edge, ColumnPlace::Corner] {
        let mut input = input();
        input.column.place = place;
        assert!(check_shell_punching(&input, &Ntc2018).is_err());
    }
}

#[test]
fn shell_punching_uses_the_top_tension_mesh_over_an_interior_column() {
    // EN 1992-1-1 §6.4.4(1): ρl is the bonded tension steel, i.e. the top mesh over an interior column.
    // Bottom φ8/300, top φ16/100: d = 0.20 - 0.025 - 0.016 = 0.159 m,
    // ρl = (π · 16² / 4) / 100 / 159 = 201.06 / 15 900 = 0.012645 per direction.
    // The bottom mesh would have given ρl = 50.27 / 300 / 171 = 0.000980.
    let mut input = input();
    input.column.bars = None;
    input.base.diameter = 0.008;
    input.base.spacing = [0.30; 2];
    input.base.top = Some(ShellFaceReinforcementData { diameter: 0.016, spacing: [0.10; 2] });
    let result = check_shell_punching(&input, &Ntc2018).expect("top mesh punching");
    assert!((result.effective_depth - 0.159).abs() < 1.0e-12);
    let expected = std::f64::consts::PI * 0.016_f64.powi(2) / 4.0 / 0.10 / 0.159;
    assert!((expected - 0.012_645).abs() < 1.0e-6);
    for ratio in result.reinforcement_ratios {
        assert!((ratio - expected).abs() < 1.0e-12);
    }
    assert!((result.interior.reinforcement_ratio - expected).abs() < 1.0e-12);
}

#[test]
fn shell_punching_without_top_mesh_has_no_tension_steel() {
    // No top mesh: ρl = 0 and vRd,c falls back to vmin (EN 1992-1-1 eq. 6.47);
    // d = 0.20 - 0.025 - 0.012 = 0.163 m, k = min(1 + sqrt(200/163), 2) = 2,
    // vmin = 0.035 · 2^1.5 · 30^0.5 = 0.542218 MPa.
    let mut input = input();
    input.column.bars = None;
    input.base.top = None;
    let result = check_shell_punching(&input, &Ntc2018).expect("no top mesh");
    assert_eq!(result.reinforcement_ratios, [0.0; 2]);
    assert!((result.effective_depth - 0.163).abs() < 1.0e-12);
    let vmin = 0.035 * 2.0_f64.powf(1.5) * 30.0_f64.sqrt();
    assert!((vmin - 0.542_218).abs() < 1.0e-6);
    assert!((result.interior.capacity / 1.0e6 - vmin).abs() < 1.0e-9, "{:?}", result.interior);
}
