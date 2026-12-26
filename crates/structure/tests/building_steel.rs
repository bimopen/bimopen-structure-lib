// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A steel shed with braced walls and roof, from its loads to its checks.
#[path = "common/buildings.rs"]
mod buildings;

use bimopen_structure::{
    NodeLoad, Settings, StiffnessFactor, V3, VerificationKind, VerificationLimitState, member_forces_at, member_forces_at_combined, solve_modal,
};
use buildings::*;

#[test]
fn the_loads_reach_the_ground() {
    let shed = shed();
    let results = all(&shed.model);
    let total = |case: usize, dof: usize| results[case].1.reactions.iter().map(|value| value[dof]).sum::<f64>();
    // Snow 4.8·12 kN on the inner frame and half on the others; wind (3 + 1.5)·5 kN likewise.
    near("snow", total(1, 2), 115.2e3, 115.2e3, 1.0e-8);
    near("wind along Y", total(2, 1), -45.0e3, 45.0e3, 1.0e-8);
    near("wind along X", total(4, 0), -32.0e3, 32.0e3, 1.0e-8);
    near("uplift", total(3, 2), -144.0e3, 144.0e3, 1.0e-8);
    // Separate direct-stiffness program.
    let base = |case: usize, frame: usize, point: usize| results[case].1.reactions[shed.nodes[frame][point]][..3].to_vec();
    near_all("own weight", &base(0, 1, 0), &[-71.194_87, 927.3247, 6699.641], 1.0e-6);
    near_all("snow", &base(1, 1, 0), &[-309.9273, 8520.689, 28_800.0], 1.0e-6);
    near_all("wind Y", &base(2, 1, 0), &[-592.411, -11_659.06, -1802.395], 1.0e-6);
    near_all("wind X", &base(4, 0, 0), &[-7864.235, -645.2443, -17_440.0], 1.0e-6);
}

#[test]
fn all_consistency_checks() {
    check_everything(&shed().model);
}

/// Force method, the thrust H of a two-hinged gable frame under q on plan, no axial strain:
/// H = ∫M0·y/I ds / ∫y²/I ds, y the height of the axis and M0 = q·x·(L − x)/2. It gives 8526.405 N.
#[test]
fn thrust_of_the_gable_frame_by_the_force_method() {
    let mut shed = shed();
    for load in shed.model.member_loads.iter_mut().filter(|load| load.case == 1 && !shed.rafters[1].contains(&load.member)) {
        load.global_force_per_length = load.global_force_per_length * 2.0;
    }
    shed.model.project.stiffness_factors = vec![StiffnessFactor { axial: 1.0e5, ..StiffnessFactor::default() }];
    shed.model.member_stiffness = shed.columns.into_iter().chain(shed.rafters).flatten().map(|member| (member, 0)).collect();
    let (column, rafter, q) = (shed.model.sections[0].iy, shed.model.sections[1].iy, 4.8e3);
    let slope = 6.0_f64.hypot(1.2) / 6.0;
    let steps = 2000;
    let (mut turned, mut flexible) = (0.0, 0.0);
    for step in 0..=steps {
        let x = 6.0 * f64::from(step) / f64::from(steps);
        let weight = if step == 0 || step == steps { 1.0 } else { 2.0 + 2.0 * f64::from(step % 2) } * 6.0 / f64::from(steps) / 3.0 * slope / rafter;
        let height = 5.0 + 0.2 * x;
        turned += weight * q * x * (12.0 - x) / 2.0 * height;
        flexible += weight * height * height;
    }
    let thrust = turned / (flexible + 125.0 / 3.0 / column);
    let results = solved(&shed.model, 1);
    near("thrust", results.reactions[shed.nodes[1][0]][1], thrust, thrust, 1.0e-4);
    near(
        "ridge",
        member_forces_at(&shed.model, &results, shed.rafters[1][0], length(&shed.model, shed.rafters[1][0])).expect("forces").moment_y,
        86_400.0 - 6.2 * thrust,
        33.0e3,
        1.0e-4,
    );
}

/// The longitudinal wind goes down the crossed rods: at the wall each side takes 16 kN, nearly half on each rod.
#[test]
fn rods_carry_the_longitudinal_wind() {
    let shed = shed();
    let results = solved(&shed.model, 4);
    let axial = |rod: usize| member_forces_at(&shed.model, &results, shed.rods[rod], 0.0).expect("forces").axial;
    near_all("wall rods", &[axial(0), axial(1)], &[11_122.51, -11_507.32], 1.0e-6);
    near_all("roof rods", &[axial(4), axial(5)], &[4400.861, -5070.14], 1.0e-6);
    // Horizontal shares of the two rods at 45 degrees, all but what the columns take in bending.
    let shear = (axial(0) - axial(1)) / 2.0_f64.sqrt();
    assert!((15.9e3..=16.05e3).contains(&shear), "shear on one wall {shear}");
}

#[test]
fn symmetric_loads_give_symmetric_frames() {
    let shed = shed();
    for case in [0, 1, 3] {
        let results = solved(&shed.model, case);
        for frame in shed.nodes {
            let (left, right) = (results.reactions[frame[0]], results.reactions[frame[4]]);
            near_all("feet", &right[..3], &[left[0], -left[1], left[2]], 1.0e-6);
        }
    }
}

#[test]
fn periods_with_lumped_masses() {
    let mut shed = shed();
    shed.model.materials[0].density = 0.0;
    for (frame, share) in [0.5, 1.0, 0.5].into_iter().enumerate() {
        for point in 1..4 {
            let mass = 1500.0 * share;
            shed.model.nodes[shed.nodes[frame][point]].mass = [mass, mass, mass, 0.0, 0.0, 0.0];
        }
    }
    let modes = solve_modal(&shed.model, 5, &Settings::default()).expect("modes").modes;
    let periods = modes.iter().map(|mode| mode.period).collect::<Vec<_>>();
    near_all("periods", &periods, &[0.617_957_3, 0.504_116_3, 0.242_220_3, 0.179_411_7, 0.156_670_3], 2.0e-5);
}

#[test]
fn design_actions_of_the_leeward_column() {
    let shed = shed();
    let results = all(&shed.model);
    let head = member_forces_at_combined(&shed.model, &shed.model.combinations[0], &results, shed.columns[1][1], 5.0).expect("forces");
    near_all("head", &[head.axial, head.moment_y.abs(), head.shear_z.abs()], &[-49_739.51, 87_931.08, 14_211.22], 1.0e-6);
}

#[test]
fn stability_of_a_column_about_its_weak_axis() {
    let mut shed = shed();
    shed.model.combinations = vec![combination("five times the snow", &[(1, 5.0)])];
    // λ̄ = 0.86530, curve c: χ = 0.62129, Nb,Rd = 1015.77 kN; N = 142.4 kN is over 0.04·Ncr = 91.7 kN,
    // and with what the wall rods bring to the same foot it makes 5·28.8 kN.
    let report = report(&shed.model, 0);
    near("stability", worst(&report, shed.columns[1][1], VerificationKind::SteelStability).utilization, 142_445.0 / 1_015_767.0, 0.14, 1.0e-4);
}

/// A rod of 20 mm, 7.07 m long, buckles at π²EI/L² = 326 N; the longitudinal wind pushes it with 11 507 N.
#[test]
fn a_compressed_rod_does_not_pass_in_silence() {
    let mut shed = shed();
    shed.model.combinations = vec![combination("wind X", &[(4, 1.0)])];
    let report = report(&shed.model, 0);
    let rod = shed.rods[1];
    let refused = report.entries.iter().any(|entry| entry.member == rod && !entry.satisfied);
    let kind = VerificationKind::SteelStability;
    let declared = format!("{report:?}")
        .contains(&format!("UnverifiedCheck {{ member: Some({rod}), node: None, case: Combination(0), limit_state: Ultimate, kind: {kind:?}"));
    assert!(refused || declared, "the rod passes and its stability is not mentioned");
}

#[test]
fn strength_of_a_column_and_of_a_rod() {
    let mut shed = shed();
    let report_snow = report(&shed.model, 0);
    let column = shed.columns[1][1];
    // Class 1, NTC 2018 §4.2.3.1: N/Npl + M/Mpl with Wpl = 707.4 cm³.
    near("plastic", worst(&report_snow, column, VerificationKind::SteelPlastic).utilization, 0.585_808, 0.586, 1.0e-3);
    // The rod in tension under the longitudinal wind: 11 122.5 N on 314.2 mm².
    shed.model.combinations.push(combination("wind X", &[(4, 1.0)]));
    near("rod", worst(&report(&shed.model, 2), shed.rods[0], VerificationKind::SteelPlastic).utilization, 0.158_188, 0.158, 1.0e-3);
}

#[test]
fn footings_do_not_hold_an_uplift() {
    let shed = shed();
    let report = report(&shed.model, 1);
    // 47.3 kN upwards on each inner foot, no weight of the footing among the loads.
    assert!(!at_node(&report, shed.nodes[1][0], VerificationKind::FoundationPressure).satisfied);
}

/// The interstorey drift of NTC 2018 §7.3.6.1 is between floors: a rafter of slight slope has none.
#[test]
fn only_columns_have_an_interstorey_drift() {
    let mut shed = shed();
    shed.model.combinations = vec![combination("damage", &[(1, 1.0)])];
    shed.model.project.combination_limit_states.insert(0, VerificationLimitState::Damage);
    let report = report(&shed.model, 0);
    for member in shed.rafters.into_iter().flatten().chain(shed.rods) {
        assert!(!report.entries.iter().any(|entry| entry.member == member && entry.kind == VerificationKind::GlobalDrift), "member {member}");
    }
}

/// A column 5 m high that shortens by 20 mm without moving sideways has no drift.
#[test]
fn a_shortening_column_does_not_drift() {
    let mut shed = shed();
    shed.model.combinations = vec![combination("damage", &[(5, 1.0)])];
    shed.model.load_cases.push(case("weights", 0.0));
    for frame in shed.nodes {
        for point in [1, 3] {
            shed.model.node_loads.push(NodeLoad { case: 5, node: frame[point], force: V3::new(0.0, 0.0, -6.0e6), moment: V3::ZERO });
        }
    }
    shed.model.project.combination_limit_states.insert(0, VerificationLimitState::Damage);
    let results = solved(&shed.model, 5);
    let moved = results.displacements[shed.nodes[1][1]];
    let sideways = moved[0].abs().max(moved[1].abs()) / 5.0 / 0.005;
    let report = report(&shed.model, 0);
    near("drift", worst(&report, shed.columns[1][0], VerificationKind::GlobalDrift).utilization, sideways, 1.0, 1.0e-6);
}
