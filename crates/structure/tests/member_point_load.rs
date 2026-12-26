// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisError, AnalysisModel, EntityKind, MemberPointLoad, Section, Support, V3, member_forces_at, solve};
use common::{close, member, node};

fn beam(load: MemberPointLoad) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    node(&mut model, [0.0, 0.0, 0.0], Support::PINNED);
    node(&mut model, [6.0, 0.0, 0.0], Support::PINNED);
    member(&mut model, 0, 1, 0);
    model.member_point_loads.push(load);
    model
}

fn force_load(local: bool, station: f64) -> MemberPointLoad {
    MemberPointLoad {
        case: 0,
        member: 0,
        station,
        global_force: if local { V3::ZERO } else { V3::new(0.0, 0.0, -30_000.0) },
        local_force: if local { V3::new(0.0, 0.0, -30_000.0) } else { V3::ZERO },
        ..Default::default()
    }
}

#[test]
fn global_point_force_matches_simply_supported_beam() {
    let model = beam(force_load(false, 2.0));
    let results = solve(&model, &Default::default()).expect("point-loaded beam");
    close(results.reactions[0][2], 20_000.0, 1.0e-9);
    close(results.reactions[1][2], 10_000.0, 1.0e-9);
    close(member_forces_at(&model, &results, 0, 2.0).expect("load section").moment_y, 40_000.0, 1.0e-9);
    close(member_forces_at(&model, &results, 0, 4.0).expect("right span").moment_y, 20_000.0, 1.0e-9);
}

#[test]
fn local_point_force_at_midspan_matches_analytic_values() {
    let model = beam(force_load(true, 3.0));
    let results = solve(&model, &Default::default()).expect("midspan point load");
    close(results.reactions[0][2], 15_000.0, 1.0e-9);
    close(results.reactions[1][2], 15_000.0, 1.0e-9);
    close(member_forces_at(&model, &results, 0, 3.0).expect("midspan").moment_y, 45_000.0, 1.0e-9);
    let left = member_forces_at(&model, &results, 0, 2.999).expect("left shear");
    let right = member_forces_at(&model, &results, 0, 3.001).expect("right shear");
    close(right.shear_z - left.shear_z, 30_000.0, 1.0e-8);
}

#[test]
fn concentrated_couple_produces_reactions_and_moment_jump() {
    let model = beam(MemberPointLoad { station: 2.0, local_moment: V3::new(0.0, 0.0, 12_000.0), ..Default::default() });
    let results = solve(&model, &Default::default()).expect("beam with concentrated couple");
    close(results.reactions[0][1], 2_000.0, 1.0e-9);
    close(results.reactions[1][1], -2_000.0, 1.0e-9);
    let left = member_forces_at(&model, &results, 0, 1.0).expect("left moment");
    let right = member_forces_at(&model, &results, 0, 3.0).expect("right moment");
    close(left.moment_z, 2_000.0, 1.0e-9);
    close(right.moment_z, -6_000.0, 1.0e-9);
}

#[test]
fn axial_force_and_torsion_are_recovered_on_a_cantilever() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [6.0, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.member_point_loads.push(MemberPointLoad {
        station: 2.0,
        local_force: V3::new(5_000.0, 0.0, 0.0),
        local_moment: V3::new(700.0, 0.0, 0.0),
        ..Default::default()
    });
    let results = solve(&model, &Default::default()).expect("cantilever point loads");
    close(results.reactions[0][0], -5_000.0, 1.0e-9);
    close(results.reactions[0][3], -700.0, 1.0e-9);
    let before = member_forces_at(&model, &results, 0, 1.0).expect("loaded segment");
    let after = member_forces_at(&model, &results, 0, 3.0).expect("unloaded segment");
    close(before.axial - after.axial, 5_000.0, 1.0e-9);
    close(before.torsion - after.torsion, 700.0, 1.0e-9);
    close(after.axial, 0.0, 1.0e-9);
    close(after.torsion, 0.0, 1.0e-9);
}

#[test]
fn point_load_validation_and_persistence_are_explicit() {
    let model = beam(force_load(false, 2.0));
    let encoded = serde_json::to_string(&model).expect("serialize point load");
    let restored: AnalysisModel = serde_json::from_str(&encoded).expect("deserialize point load");
    assert_eq!(restored.member_point_loads, model.member_point_loads);

    let mut outside = model.clone();
    outside.member_point_loads[0].station = 6.1;
    assert!(matches!(solve(&outside, &Default::default()), Err(AnalysisError::InvalidProperties { entity: EntityKind::MemberLoad, .. })));
    let mut non_finite = model;
    non_finite.member_point_loads[0].station = f64::NAN;
    assert!(matches!(solve(&non_finite, &Default::default()), Err(AnalysisError::NonFinite { entity: EntityKind::MemberLoad, .. })));
}

/// Moments about y or z along a 6 m beam fixed at both ends, for the same load turned into either plane.
fn fixed_beam_moments(force: f64, couple: f64, at: f64, sideways: bool, stations: &[f64]) -> Vec<f64> {
    let mut model = beam(MemberPointLoad {
        station: at,
        local_force: if sideways { V3::new(0.0, force, 0.0) } else { V3::new(0.0, 0.0, force) },
        // Turning y into z turns z into −y.
        local_moment: if sideways { V3::new(0.0, 0.0, couple) } else { V3::new(0.0, -couple, 0.0) },
        ..Default::default()
    });
    model.nodes.iter_mut().for_each(|node| node.support = Support::FIXED);
    let results = solve(&model, &Default::default()).expect("fixed beam");
    let forces = stations.iter().map(|station| member_forces_at(&model, &results, 0, *station).expect("forces"));
    forces.map(|forces| if sideways { forces.moment_z } else { forces.moment_y }).collect()
}

#[test]
fn a_point_force_on_a_fixed_beam_has_the_closed_form_diagram_in_both_planes() {
    // P = 27 kN at a = 2 m, b = 4 m: −P·a·b²/L² = −24, 2P·a²·b²/L³ = 16, −P·a²·b/L² = −12 kN·m.
    for sideways in [false, true] {
        let moments = fixed_beam_moments(-27_000.0, 0.0, 2.0, sideways, &[0.0, 2.0, 6.0]);
        for (moment, expected) in moments.into_iter().zip([-24_000.0, 16_000.0, -12_000.0]) {
            close(moment, expected, 1.0e-9);
        }
    }
}

#[test]
fn a_couple_on_a_fixed_beam_jumps_by_its_whole_value_in_both_planes() {
    // M = A + R·x − C·⟨x − a⟩⁰ with C = 12 kN·m, a = 1.5 m, b = 4.5 m; no turn and no sway at the far end:
    // A·L + R·L²/2 = C·b and A·L²/2 + R·L³/6 = C·b²/2 give R = 2.25 kN, A = 2.25 kN·m.
    let edge = 1.0e-9;
    for sideways in [false, true] {
        let moments = fixed_beam_moments(0.0, 12_000.0, 1.5, sideways, &[0.0, 1.5 - edge, 1.5 + edge, 6.0]);
        for (moment, expected) in moments.into_iter().zip([2_250.0, 5_625.0, -6_375.0, 3_750.0]) {
            close(moment, expected, 1.0e-6);
        }
    }
}
