// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A concrete building of two storeys, from its loads to its checks.
#[path = "common/buildings.rs"]
mod buildings;

use bimopen_structure::{Settings, StiffnessFactor, VerificationKind, member_forces_at, member_forces_at_combined, solve_modal, with_load_masses};
use buildings::*;
use std::f64::consts::PI;

#[test]
fn the_loads_reach_the_ground() {
    let building = concrete();
    let results = all(&building.model);
    let vertical = |case: usize| results[case].1.reactions.iter().map(|value| value[2]).sum::<f64>();
    // Columns 6·0.12·6.5 = 4.68 m³, beams 2·(20·0.15 + 12·0.12) = 8.88 m³, at 24.525 kN/m³.
    near("own weight", vertical(0), 13.56 * 2500.0 * G, 332_559.0, 1.0e-8);
    // 40 m² on each of two floors.
    near("slabs", vertical(1), 400.0e3, 400.0e3, 1.0e-8);
    near("live load", vertical(2), 160.0e3, 160.0e3, 1.0e-8);
    // Separate direct-stiffness program; X, Y, Z, MX, MY, MZ.
    let corner = results[1].1.reactions[building.nodes[0][0][0]];
    near_all("corner under the slabs", &corner, &[1768.538, 0.0, 44_263.43, 0.0, 2063.295, 0.0], 1.0e-6);
    let middle = results[1].1.reactions[building.nodes[0][0][1]];
    near_all("middle under the slabs", &middle, &[0.0, 0.0, 111_473.1, 0.0, 0.0, 0.0], 1.0e-6);
}

#[test]
fn all_consistency_checks() {
    check_everything(&concrete().model);
}

#[test]
fn a_symmetric_building_reacts_symmetrically() {
    let building = concrete();
    for case in 0..3 {
        let results = solved(&building.model, case);
        for row in 0..2 {
            let [left, _, right] = building.nodes[0][row].map(|node| results.reactions[node]);
            near_all("left and right", &[right[0], right[1], right[2], right[3], right[4]], &[-left[0], left[1], left[2], left[3], -left[4]], 1.0e-6);
        }
        for master in building.masters {
            assert!(results.displacements[master].iter().all(|value| value.abs() < 1.0e-10), "a symmetric load does not sway the floors");
        }
    }
}

/// Slope-deflection for the X frames under 10 kN/m on the beams, no axial strain, no rotation on the middle line:
/// (4EIc/3.5 + 4EIc/3 + 4EIb/5)·θ1 + 2EIc/3·θ2 = qL²/12 and 2EIc/3·θ1 + (4EIc/3 + 4EIb/5)·θ2 = qL²/12, with
/// Ic = 9.0e-4 and Ib = 3.125e-3 m⁴: 4.728571·θ1 + 0.6·θ2 = 20.8333 and 0.6·θ1 + 3.7·θ2 = 20.8333 (kN·m, 1e-3 E)
/// give θ1 = 3.768931, θ2 = 5.019452. End moment −20.8333 + 2.5·θ, at the middle line −20.8333 − 1.25·θ.
#[test]
fn beam_moments_follow_slope_deflection() {
    let mut building = concrete();
    building.model.project.stiffness_factors = vec![StiffnessFactor { axial: 1.0e5, ..StiffnessFactor::default() }];
    building.model.member_stiffness = (0..building.model.members.len()).map(|member| (member, 0)).collect();
    let results = solved(&building.model, 1);
    let moment = |member: usize, station: f64| member_forces_at(&building.model, &results, member, station).expect("forces").moment_y;
    for (storey, outer, middle) in [(0, -11_411.01, -25_544.50), (1, -8284.70, -27_107.65)] {
        let beam = building.beams[storey][0][0];
        near("outer end", moment(beam, 0.0), outer, 25.0e3, 1.0e-5);
        near("middle line", moment(beam, 5.0), middle, 25.0e3, 1.0e-5);
        // Sagging is positive: qL²/8 less the mean of the ends.
        near("midspan", moment(beam, 2.5), 31_250.0 + (outer + middle) / 2.0, 25.0e3, 1.0e-5);
    }
}

#[test]
fn floors_sway_and_turn_as_computed_apart() {
    let building = concrete();
    let floors = |case: usize| {
        let results = solved(&building.model, case);
        building.masters.map(|master| [0, 1, 5].map(|dof| results.displacements[master][dof]))
    };
    let [first, second] = floors(3);
    near_all("X, floors", &[first[0], second[0]], &[0.007_916_057, 0.012_557_63], 1.0e-6);
    let [first, second] = floors(4);
    near_all("Y, floors", &[first[1], second[1]], &[0.006_082_864, 0.011_014_95], 1.0e-6);
    let [first, second] = floors(5);
    near_all("torque, rotations", &[first[2], second[2]], &[0.000_101_201_2, 0.000_196_911_6], 1.0e-6);
    // Counter-clockwise torque: the corner at the origin is pushed towards +X, its base answers towards −X.
    let base = solved(&building.model, 5).reactions[building.nodes[0][0][0]];
    near_all("torque, corner", &base, &[-1144.113, 4039.282, 5686.962, -8873.003, -2270.913, -739.0627], 1.0e-6);
}

fn periods(model: &bimopen_structure::AnalysisModel) -> Vec<f64> {
    let loaded = with_load_masses(model, &[(1, 1.0), (2, 0.3)]);
    solve_modal(&loaded, 6, &Settings::default()).expect("modes").modes.iter().map(|mode| mode.period).collect()
}

/// Separate program, consistent masses of the members included.
#[test]
fn periods_of_the_frame() {
    near_all("frame", &periods(&concrete().model), &[0.313_425_4, 0.287_034_9, 0.246_019_6, 0.098_782_37, 0.082_124_06, 0.072_986_98], 2.0e-5);
}

#[test]
fn periods_of_the_shear_type() {
    let mut stiff = concrete();
    stiff.model.materials[0].density = 0.0;
    stiff.model.project.stiffness_factors =
        vec![StiffnessFactor { axial: 1.0e5, ..StiffnessFactor::default() }, StiffnessFactor { axial: 1.0e5, bending: 1.0e5, ..StiffnessFactor::default() }];
    stiff.model.member_stiffness = (0..stiff.model.members.len()).map(|member| (member, usize::from(member >= 12))).collect();
    let periods = periods(&stiff.model);
    // k = 6·12·E·Ic/h³ along X; m = (5 + 0.3·2) kN/m²·40 m²/g on each floor; ω² from the two by two determinant.
    let stiffness = |height: f64| 72.0 * 31_475.8e6 * 9.0e-4 / height.powi(3);
    let (lower, upper, mass) = (stiffness(3.5), stiffness(3.0), 224.0e3 / G);
    let trace = (lower + 2.0 * upper) / mass;
    let square = (trace - (trace * trace - 4.0 * lower * upper / mass / mass).sqrt()) / 2.0;
    near("first period", periods[0], 2.0 * PI / square.sqrt(), 0.2, 1.0e-3);
    near_all("six periods", &periods, &[0.211_618_2, 0.158_714_3, 0.146_330_9, 0.071_059_05, 0.053_294_42, 0.049_250_09], 2.0e-5);
}

#[test]
fn design_actions_of_a_beam_and_of_a_column() {
    let building = concrete();
    let results = all(&building.model);
    let at =
        |member: usize, station: f64| member_forces_at_combined(&building.model, &building.model.combinations[0], &results, member, station).expect("forces");
    let beam = building.beams[0][0][0];
    for (station, moment) in [(0.0, -31_644.36), (1.0, 13_678.77), (2.5, 33_321.51), (5.0, -62_852.46)] {
        near("beam moment", at(beam, station).moment_y, moment, 62.0e3, 1.0e-6);
    }
    // Shear left of a section, upwards positive on its right face: the diagram starts at −V of the support.
    near("beam shear", at(beam, 0.0).shear_z.abs(), 58_214.32, 58.0e3, 1.0e-6);
    near("beam shear", at(beam, 5.0).shear_z.abs(), 70_697.56, 70.0e3, 1.0e-6);
    let base = at(building.columns[0][0][0], 0.0);
    near_all("column foot", &[base.axial, base.moment_y, base.moment_z], &[-154_293.6, -678.5444, -5319.664], 1.0e-6);
    let head = at(building.columns[0][0][0], 3.5);
    near_all("column head", &[head.moment_y, head.moment_z], &[1357.089, 10_639.33], 1.0e-6);
}

#[test]
fn checks_of_a_beam_in_shear_and_of_a_footing() {
    let building = concrete();
    let report = report(&building.model, 0);
    // 0.9·0.456 m·100.53 mm²/0.2 m·391.3 MPa·2 = 161.44 kN; the struts carry 348.8 kN.
    near("beam shear", worst(&report, building.beams[0][0][0], VerificationKind::RcShear).utilization, 70_697.56 / 161_444.0, 0.4, 1.0e-4);
    // N = 327 576.2 N and M = 678.5 N·m on 2 x 2 m: 81 894·(1 + 6·0.002071/2) = 82 403 Pa.
    let footing = building.nodes[0][0][1];
    near("contact pressure", at_node(&report, footing, VerificationKind::FoundationPressure).utilization, 82_402.96 / 250.0e3, 0.33, 1.0e-5);
    // On the effective area 2·(2 − 2·0.002071) = 3.99171 m².
    near("bearing", at_node(&report, footing, VerificationKind::FoundationBearing).utilization, 327_576.2 / 3.991_714 / 250.0e3, 0.33, 1.0e-5);
}

#[test]
fn checks_of_a_beam_in_bending() {
    let building = concrete();
    // Parabola-rectangle at fcd = 0.85·25/1.5 = 14.17 MPa, 4 + 4 ø16: MRd = 133.65 kN·m against 62.85.
    let entry = report(&building.model, 0);
    let entry = worst(&entry, building.beams[0][0][0], VerificationKind::RcFlexure);
    near("bending at the middle line", entry.utilization, 0.470_285, 0.47, 5.0e-3);
}
