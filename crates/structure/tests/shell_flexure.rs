// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{
    AnalysisModel, Node, RcDemand, RebarLayer, RectangularRcSection, Shell, ShellBaseFlexureInput, ShellBaseReinforcementData, ShellFaceReinforcementData,
    Support, V3, check_rectangular_rc, check_shell_base_flexure, redesign_shell_base_reinforcement, shell_base_reinforcement_lengths, shell_design_moments,
    shell_membrane_axial_compression,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> ShellBaseFlexureInput {
    ShellBaseFlexureInput {
        thickness: 0.20,
        cover: 0.025,
        diameter: 0.012,
        spacing: [0.25, 0.20],
        top: None,
        moments: [20_000.0, -15_000.0, 0.0],
        membrane_forces: [0.0; 3],
        angle: 0.0,
        materials: rc::materials(),
        additional: Default::default(),
    }
}

#[test]
fn positive_shell_components_match_the_one_metre_rc_strip() {
    let input = input();
    let result = check_shell_base_flexure(&input, &Ntc2018).expect("shell flexure check");
    assert!(result.bottom_directions[0].is_some());
    assert!(result.bottom_directions[1].is_none());
    // Hogging with no top bars: MRd = 0 against MEd (NTC 2018 [4.1.18a]) is a failed check, not a missing one.
    assert!(result.top_directions[0].is_none());
    let bare = result.top_directions[1].expect("hogging without top bars");
    assert!(!bare.satisfied && bare.utilization.is_infinite() && bare.capacity_moment == 0.0);
    assert!((result.effective_depth - 0.169).abs() < 1.0e-12);
    let area = std::f64::consts::PI * 0.012_f64.powi(2) / 4.0 / 0.25;
    assert!((result.area_per_metre[0] - area).abs() < 1.0e-12);
    let section =
        RectangularRcSection { width: 1.0, height: 0.20, reinforcement: vec![RebarLayer { area: 0.0, depth: 0.031 }, RebarLayer { area, depth: 0.169 }] };
    let expected = check_rectangular_rc(&section, &rc::materials(), RcDemand { axial_compression: 0.0, moment: 20_000.0 }).expect("strip check");
    let actual = result.bottom_directions[0].expect("positive direction");
    assert!((actual.utilization - expected.utilization).abs() < 1.0e-12);
    assert!((actual.capacity_moment - expected.capacity_moment).abs() < 1.0e-9);
}

#[test]
fn top_reinforcement_enables_negative_components_and_survives_serde() {
    let top = ShellFaceReinforcementData { diameter: 0.016, spacing: [0.20, 0.25] };
    let mut input = input();
    input.top = Some(top);
    input.moments = [-20_000.0, -15_000.0, 0.0];
    let result = check_shell_base_flexure(&input, &Ntc2018).expect("negative shell flexure");
    assert_eq!(result.bottom_directions, [None, None]);
    assert!(result.top_directions.iter().all(Option::is_some));
    assert!((result.top_effective_depth.expect("top depth") - 0.167).abs() < 1.0e-12);
    let top_area = std::f64::consts::PI * 0.016_f64.powi(2) / 4.0 / 0.20;
    assert!((result.top_area_per_metre[0] - top_area).abs() < 1.0e-12);
    let bottom_area = std::f64::consts::PI * 0.012_f64.powi(2) / 4.0 / 0.25;
    let section = RectangularRcSection {
        width: 1.0,
        height: 0.20,
        reinforcement: vec![RebarLayer { area: top_area, depth: 0.033 }, RebarLayer { area: bottom_area, depth: 0.169 }],
    };
    let expected = check_rectangular_rc(&section, &rc::materials(), RcDemand { axial_compression: 0.0, moment: -20_000.0 }).expect("negative strip");
    assert!((result.top_directions[0].expect("checked direction").utilization - expected.utilization).abs() < 1.0e-12);
    let data = ShellBaseReinforcementData { top: Some(top), ..Default::default() };
    let encoded = serde_json::to_string(&data).expect("serialize top reinforcement");
    let restored: ShellBaseReinforcementData = serde_json::from_str(&encoded).expect("deserialize top reinforcement");
    assert_eq!(restored.top, data.top);
}

#[test]
fn shell_flexure_checks_both_design_moments_faces() {
    let mut input = input();
    input.top = Some(ShellFaceReinforcementData { diameter: 0.012, spacing: [0.25; 2] });
    input.moments = [0.0, 0.0, 5_000.0];
    let result = check_shell_base_flexure(&input, &Ntc2018).expect("pure torsion flexure");
    assert_eq!(result.design_moments.bottom, [5_000.0; 2]);
    assert_eq!(result.design_moments.top, [-5_000.0; 2]);
    assert!(result.bottom_directions.iter().all(Option::is_some));
    assert!(result.top_directions.iter().all(Option::is_some));
}

#[test]
fn shell_reinforcement_redesign_changes_only_insufficient_directions() {
    let data = ShellBaseReinforcementData { diameter: 0.012, spacing: [0.25; 2], ..Default::default() };
    let mut satisfied_demand = input();
    satisfied_demand.moments[1] = 15_000.0;
    let satisfied = redesign_shell_base_reinforcement(&data, &satisfied_demand, 0.05, &Ntc2018).expect("satisfied layout");
    assert!(!satisfied.changed);
    assert_eq!(satisfied.data, data);
    let mut demand = input();
    demand.moments = [100_000.0, 15_000.0, 0.0];
    let redesigned = redesign_shell_base_reinforcement(&data, &demand, 0.05, &Ntc2018).expect("redesigned layout");
    assert!(redesigned.changed);
    assert!(redesigned.iterations > 0);
    assert!(redesigned.data.spacing[0] < data.spacing[0]);
    assert_eq!(redesigned.data.spacing[1], data.spacing[1]);
    assert!(redesigned.check.bottom_directions[0].expect("bottom check").satisfied);
    assert_eq!(redesigned.data.diameter, data.diameter);
    assert_eq!(redesigned.data.angle, data.angle);
}

#[test]
fn shell_reinforcement_redesign_handles_top_steel_and_rejects_missing_faces() {
    let top = ShellFaceReinforcementData { diameter: 0.016, spacing: [0.20, 0.25] };
    let mut data = ShellBaseReinforcementData { diameter: 0.012, spacing: [0.25; 2], top: Some(top), ..Default::default() };
    let mut demand = input();
    demand.top = Some(top);
    demand.moments = [200_000.0, -180_000.0, 0.0];
    let redesigned = redesign_shell_base_reinforcement(&data, &demand, 0.025, &Ntc2018).expect("two-face redesign");
    assert!(redesigned.check.bottom_directions[0].expect("bottom check").satisfied);
    assert!(redesigned.check.top_directions[1].expect("top check").satisfied);
    assert!(redesigned.data.top.expect("top data").spacing[1] < top.spacing[1]);
    data.top = None;
    demand.top = None;
    assert!(redesign_shell_base_reinforcement(&data, &demand, 0.05, &Ntc2018).is_err());
}

#[test]
fn shell_reinforcement_redesign_rejects_impossible_or_invalid_layouts() {
    let mut data = ShellBaseReinforcementData::default();
    data.spacing[0] = 0.0;
    assert!(redesign_shell_base_reinforcement(&data, &input(), 0.05, &Ntc2018).is_err());
    let mut data = ShellBaseReinforcementData { diameter: 0.012, ..Default::default() };
    data.spacing = [0.05; 2];
    let mut demand = input();
    demand.moments = [2.0e9, 0.0, 0.0];
    assert!(redesign_shell_base_reinforcement(&data, &demand, 0.05, &Ntc2018).is_err());
}

#[test]
fn membrane_forces_are_rotated_and_converted_to_compression_positive() {
    assert_eq!(shell_membrane_axial_compression([100_000.0, -200_000.0, 0.0], 0.0, &Ntc2018).expect("normal membrane"), [-100_000.0, 200_000.0]);
    let shear = shell_membrane_axial_compression([0.0, 0.0, 50_000.0], std::f64::consts::FRAC_PI_4, &Ntc2018).expect("rotated shear");
    assert!((shear[0] + 50_000.0).abs() < 1.0e-9);
    assert!((shear[1] - 50_000.0).abs() < 1.0e-9);
    assert!(shell_membrane_axial_compression([f64::NAN, 0.0, 0.0], 0.0, &Ntc2018).is_err());
}

#[test]
fn combined_membrane_and_flexure_match_the_rc_domain() {
    let mut input = input();
    input.moments = [20_000.0, 0.0, 0.0];
    input.membrane_forces = [-100_000.0, 0.0, 0.0];
    let compression = check_shell_base_flexure(&input, &Ntc2018).expect("combined compression");
    assert_eq!(compression.axial_compression, [100_000.0, 0.0]);
    let area = std::f64::consts::PI * 0.012_f64.powi(2) / 4.0 / 0.25;
    let section =
        RectangularRcSection { width: 1.0, height: 0.20, reinforcement: vec![RebarLayer { area: 0.0, depth: 0.031 }, RebarLayer { area, depth: 0.169 }] };
    let expected = check_rectangular_rc(&section, &rc::materials(), RcDemand { axial_compression: 100_000.0, moment: 20_000.0 }).expect("compression domain");
    assert!((compression.bottom_directions[0].expect("compression check").utilization - expected.utilization).abs() < 1.0e-12);
    input.membrane_forces = [100_000.0, 0.0, 0.0];
    let tension = check_shell_base_flexure(&input, &Ntc2018).expect("combined tension");
    assert_eq!(tension.axial_compression, [-100_000.0, 0.0]);
    let expected = check_rectangular_rc(&section, &rc::materials(), RcDemand { axial_compression: -100_000.0, moment: 20_000.0 }).expect("tension domain");
    assert!((tension.bottom_directions[0].expect("tension check").utilization - expected.utilization).abs() < 1.0e-12);
}

#[test]
fn pure_membrane_force_is_checked_without_flexural_demand() {
    let mut input = input();
    input.moments = [0.0; 3];
    input.membrane_forces = [100_000.0, 0.0, 0.0];
    input.angle = std::f64::consts::FRAC_PI_4;
    let result = check_shell_base_flexure(&input, &Ntc2018).expect("pure membrane");
    // nx = 100 kN/m seen from bars at 45°: rotated tensor [50, 50, -50] kN/m; EN 1992-1-1 Annex F gives
    // 50 + |-50| = 100 kN/m tension in each bar direction (compression -100 kN/m).
    assert!(result.axial_compression.iter().all(|value| (value + 100_000.0).abs() < 1.0e-9));
    assert!(result.bottom_directions.iter().all(Option::is_some));
    assert_eq!(result.top_directions, [None, None]);
}

#[test]
fn design_moments_without_twist_preserves_signed_components() {
    let result = shell_design_moments([20_000.0, -15_000.0, 0.0], 0.0, &Ntc2018).expect("zero twist");
    assert_eq!(result.bottom, [20_000.0, 0.0]);
    assert_eq!(result.top, [0.0, -15_000.0]);
}

#[test]
fn design_moments_handles_pure_torsion_and_opposite_signs() {
    let torsion = shell_design_moments([0.0, 0.0, 5_000.0], 0.0, &Ntc2018).expect("pure torsion");
    assert_eq!(torsion.bottom, [5_000.0; 2]);
    assert_eq!(torsion.top, [-5_000.0; 2]);
    let corrected = shell_design_moments([10_000.0, -5_000.0, 6_000.0], 0.0, &Ntc2018).expect("opposite signs");
    assert_eq!(corrected.bottom, [16_000.0, 1_000.0]);
    assert_eq!(corrected.top[0], 0.0);
    assert!((corrected.top[1] + 8_600.0).abs() < 1.0e-9);
}

#[test]
fn design_moments_uses_the_actual_reinforcement_angle() {
    let positive = shell_design_moments([20_000.0, 0.0, 0.0], std::f64::consts::FRAC_PI_4, &Ntc2018).expect("rotated sagging");
    assert!((positive.bottom[0] - 20_000.0).abs() < 1.0e-9);
    assert!((positive.bottom[1] - 20_000.0).abs() < 1.0e-9);
    assert_eq!(positive.top, [0.0; 2]);
    let negative = shell_design_moments([-20_000.0, 0.0, 0.0], std::f64::consts::FRAC_PI_4, &Ntc2018).expect("rotated hogging");
    assert_eq!(negative.bottom, [0.0; 2]);
    assert!((negative.top[0] + 20_000.0).abs() < 1.0e-9);
    assert!((negative.top[1] + 20_000.0).abs() < 1.0e-9);
    assert!(shell_design_moments([f64::NAN, 0.0, 0.0], 0.0, &Ntc2018).is_err());
    assert!(shell_design_moments([0.0; 3], f64::INFINITY, &Ntc2018).is_err());
}

#[test]
fn clipped_base_lengths_match_hand_calculated_square() {
    let mut model = AnalysisModel {
        nodes: [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]
            .into_iter()
            .enumerate()
            .map(|(index, point)| Node {
                name: format!("N{index}"),
                position: V3::new(point[0], point[1], 0.0),
                support: Support::FIXED,
                springs: [0.0; 6],
                mass: [0.0; 6],
            })
            .collect(),
        ..Default::default()
    };
    model.shells.push(Shell { name: "Solaio".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.2, foundation: None });
    let top = Some(ShellFaceReinforcementData { diameter: 0.012, spacing: [0.25; 2] });
    let data = ShellBaseReinforcementData { diameter: 0.012, spacing: [0.25; 2], top, ..Default::default() };
    let lengths = shell_base_reinforcement_lengths(&model, 0, &data).expect("clipped lengths");
    assert_eq!(lengths.bottom, [64.0, 64.0]);
    assert_eq!(lengths.top, [64.0, 64.0]);
}

#[test]
fn shell_flexure_rejects_invalid_geometry_and_nonfinite_data() {
    let mut invalid = input();
    invalid.cover = 0.20;
    assert!(check_shell_base_flexure(&invalid, &Ntc2018).is_err());
    let mut invalid = input();
    invalid.spacing[0] = 0.0;
    assert!(check_shell_base_flexure(&invalid, &Ntc2018).is_err());
    let mut invalid = input();
    invalid.moments[0] = f64::NAN;
    assert!(check_shell_base_flexure(&invalid, &Ntc2018).is_err());
    let mut invalid = input();
    invalid.membrane_forces[0] = f64::INFINITY;
    assert!(check_shell_base_flexure(&invalid, &Ntc2018).is_err());
    let mut negative = input();
    negative.moments = [-20_000.0, -15_000.0, 0.0];
    let result = check_shell_base_flexure(&negative, &Ntc2018).expect("valid data");
    assert_eq!(result.bottom_directions, [None, None]);
    assert!(result.top_directions.iter().all(|check| check.is_some_and(|check| !check.satisfied)));
}

#[test]
fn rounding_left_by_the_rotation_is_not_a_hogging_moment() {
    let mut rotated = input();
    rotated.moments = [20_000.0, 20_000.0, 0.0];
    rotated.angle = 0.3;
    assert_eq!(check_shell_base_flexure(&rotated, &Ntc2018).expect("sagging").top_directions, [None, None]);
}

#[test]
fn in_plane_shear_is_added_to_the_membrane_design_forces() {
    // EN 1992-1-1 Annex F: reinforcement forces nx + |nxy| and ny + |nxy|.
    // nx = ny = 0, nxy = 200 kN/m -> 200 kN/m tension in both directions (compression -200 kN/m).
    let pure_shear = shell_membrane_axial_compression([0.0, 0.0, 200_000.0], 0.0, &Ntc2018).expect("pure in-plane shear");
    assert_eq!(pure_shear, [-200_000.0, -200_000.0]);
    // nx = -300, ny = 0, nxy = 100 kN/m: nx + |nxy| = -200 < 0, so x needs no steel and carries
    // concrete compression |nx|·(1 + (nxy/nx)²) = 300 + 100²/300 = 333.333 kN/m (F.1(4));
    // y carries 0 + 100²/300 = 33.333 kN/m tension.
    let compressed = shell_membrane_axial_compression([-300_000.0, 0.0, 100_000.0], 0.0, &Ntc2018).expect("compressed x");
    assert!((compressed[0] - 333_333.333_333_333_3).abs() < 1.0e-6);
    assert!((compressed[1] + 33_333.333_333_333_3).abs() < 1.0e-6);
    // Both directions compressed beyond |nxy|: the concrete takes the tensor, forces unchanged.
    assert_eq!(shell_membrane_axial_compression([-300_000.0, -250_000.0, 100_000.0], 0.0, &Ntc2018).expect("biaxial compression"), [300_000.0, 250_000.0]);
}

#[test]
fn in_plane_shear_alone_is_checked_against_the_mesh() {
    // nxy = 200 kN/m, no moments, φ12 meshes on both faces (symmetric about mid-depth), fyd = 391.3 MPa:
    //   x: φ12/500 per face -> 2 · 113.1 / 0.50 = 452.4 mm²/m -> 452.4e-6 · 391.3e6 = 177.0 kN/m < 200 kN/m
    //      (Annex F needs 200 / 391.3 = 511 mm²/m)
    //   y: φ12/200 per face -> 2 · 113.1 / 0.20 = 1131 mm²/m -> 442.6 kN/m >= 200 kN/m
    let mut input = input();
    input.spacing = [0.50, 0.20];
    input.top = Some(ShellFaceReinforcementData { diameter: 0.012, spacing: [0.50, 0.20] });
    input.moments = [0.0; 3];
    input.membrane_forces = [0.0, 0.0, 200_000.0];
    let result = check_shell_base_flexure(&input, &Ntc2018).expect("pure in-plane shear");
    assert_eq!(result.axial_compression, [-200_000.0, -200_000.0]);
    assert!(!result.bottom_directions[0].expect("x direction checked").satisfied);
    assert!(result.bottom_directions[1].expect("y direction checked").satisfied);
}

#[test]
fn the_redesign_needs_a_minimum_spacing_and_stops_at_it() {
    let data = ShellBaseReinforcementData { diameter: 0.012, spacing: [0.25; 2], ..Default::default() };
    let mut demand = input();
    demand.moments = [100_000.0, 15_000.0, 0.0];
    for missing in [0.0, f64::NAN, 0.012] {
        assert!(redesign_shell_base_reinforcement(&data, &demand, missing, &Ntc2018).is_err());
    }
    let free = redesign_shell_base_reinforcement(&data, &demand, 0.05, &Ntc2018).expect("redesigned layout").data.spacing[0];
    assert!(free > 0.05);
    // A minimum just above the spacing the moment needs leaves no layout to propose.
    assert!(redesign_shell_base_reinforcement(&data, &demand, free / 0.9 + 1.0e-6, &Ntc2018).is_err());
}
