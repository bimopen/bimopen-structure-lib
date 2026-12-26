// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Hinged member ends against closed forms: a hinge passes no moment to the joint and does not hold its rotation.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{AnalysisError, AnalysisModel, MemberKind, MemberLoad, NodeLoad, Section, Support, solve, solve_buckling, solve_modal};
use common::{close, member, node};

const HINGED: [[bool; 3]; 2] = [[false, true, true]; 2];
const HEIGHT: f64 = 3.0;
const SPAN: f64 = 5.0;

/// Two fixed columns and a beam between their heads.
fn portal() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Square", 0.30, 0.30));
    for x in [0.0, SPAN] {
        node(&mut model, [x, 0.0, 0.0], Support::FIXED);
        node(&mut model, [x, 0.0, HEIGHT], Support::FREE);
    }
    member(&mut model, 0, 1, 0);
    member(&mut model, 2, 3, 0);
    member(&mut model, 1, 3, 0);
    model
}

fn bending(model: &AnalysisModel) -> f64 {
    model.materials[0].elastic_modulus * model.sections[0].iy
}

#[test]
fn a_hinged_beam_leaves_the_columns_as_cantilevers() {
    let push = 100_000.0;
    for truss in [false, true] {
        let mut model = portal();
        if truss {
            model.members[2].kind = MemberKind::Truss;
        } else {
            model.members[2].releases = HINGED;
        }
        for top in [1, 3] {
            model.node_loads.push(NodeLoad { case: 0, node: top, force: V3::new(push / 2.0, 0.0, 0.0), moment: V3::ZERO });
        }
        let results = solve(&model, &Default::default()).expect("portal");
        // Each column alone: δ = (H/2)·h³/(3EI), base moment (H/2)·h.
        close(results.displacements[1][0], push / 2.0 * HEIGHT.powi(3) / (3.0 * bending(&model)), 1.0e-6);
        close(results.reactions[0][4].abs(), push / 2.0 * HEIGHT, 1.0e-6);
        assert!(results.members[2].local_end_forces[4].abs() < 1.0e-3);
    }
}

#[test]
fn the_load_of_a_hinged_beam_bends_no_column() {
    let mut model = portal();
    model.members[2].releases = HINGED;
    model.member_loads.push(MemberLoad { case: 0, member: 2, global_force_per_length: V3::new(0.0, 0.0, -20_000.0), ..Default::default() });
    let results = solve(&model, &Default::default()).expect("portal");
    // Each column takes q·L/2 = 50 kN, centred.
    for (base, top) in [(0, 1), (2, 3)] {
        close(results.reactions[base][2], 50_000.0, 1.0e-6);
        assert!(results.reactions[base][4].abs() < 1.0e-2);
        assert!(results.displacements[top][4].abs() < 1.0e-9);
    }
}

#[test]
fn a_joint_of_hinged_bars_alone_is_solved_and_takes_no_moment() {
    // Two bars at 45°, joint loaded with P downwards: N = −P/√2 each, δ = P·L/(E·A) with L the bar length.
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Bar", 0.10, 0.10));
    node(&mut model, [-2.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [2.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 0.0, 2.0], Support { uy: true, ..Support::FREE });
    for base in [0, 1] {
        let bar = member(&mut model, base, 2, 0);
        model.members[bar].kind = MemberKind::Truss;
    }
    let load = 100_000.0;
    model.node_loads.push(NodeLoad { case: 0, node: 2, force: V3::new(0.0, 0.0, -load), moment: V3::ZERO });
    let results = solve(&model, &Default::default()).expect("two bars");
    let stiffness = model.materials[0].elastic_modulus * model.sections[0].area;
    close(results.displacements[2][2], -load * 8.0_f64.sqrt() / stiffness, 1.0e-6);
    for bar in &results.members {
        close(bar.local_end_forces[0], load / 2.0_f64.sqrt(), 1.0e-6);
    }
    model.node_loads[0].moment = V3::new(0.0, 1_000.0, 0.0);
    assert!(matches!(solve(&model, &Default::default()), Err(AnalysisError::Singular { dof }) if dof / 6 == 2));
}

/// A column fixed at the base whose hinged head meets a joint that slides without turning.
fn hinged_head() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Square", 0.30, 0.30));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 0.0, HEIGHT], Support { uy: true, rx: true, ry: true, rz: true, ..Support::FREE });
    member(&mut model, 0, 1, 0);
    model.members[0].releases = [[false; 3], [false, true, true]];
    model
}

#[test]
fn buckling_follows_the_shape_of_the_hinged_column() {
    let mut model = hinged_head();
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(0.0, 0.0, -1_000.0), moment: V3::ZERO });
    let result = solve_buckling(&model, &Default::default()).expect("buckling");
    // Energy with v = (3x²L − x³)/(2L³): ∫EI·v''² = 3EI/L³, ∫v'² = 6/(5L), so P = 2.5·EI/L² (exact π²/4 = 2.467).
    close(result.critical_multiplier * 1_000.0, 2.5 * bending(&model) / HEIGHT.powi(2), 1.0e-5);
}

#[test]
fn vibration_follows_the_shape_of_the_hinged_column() {
    let mut model = hinged_head();
    model.materials[0].density = 2_500.0;
    let result = solve_modal(&model, 1, &Default::default()).expect("modes");
    // Same shape: ∫ρA·v² = 33/140·ρAL, so ω² = 3EI/L³ / (33/140·ρAL).
    let mass = 33.0 / 140.0 * model.materials[0].density * model.sections[0].area * HEIGHT;
    close(result.modes[0].angular_frequency.powi(2), 3.0 * bending(&model) / HEIGHT.powi(3) / mass, 1.0e-5);
}

/// A vertical bar free to twist at both ends spins about the global Z: node 1 (its end), rz.
#[test]
fn a_bar_that_spins_on_itself_names_the_node_and_the_global_direction() {
    let mut model = AnalysisModel::default();
    model.sections.push(Section::rectangular("Square", 0.30, 0.30));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 0.0, HEIGHT], Support::FIXED);
    let bar = member(&mut model, 0, 1, 0);
    model.members[bar].releases = [[true, false, false]; 2];
    assert_eq!(solve(&model, &Default::default()).expect_err("spinning bar"), AnalysisError::Singular { dof: 6 + 5 });
}
