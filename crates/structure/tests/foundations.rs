// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::V3;
use bimopen_structure::{AnalysisModel, ElasticFoundation, MemberLoad, NodeLoad, Section, Support, solve};
use common::{close, member, node};

#[test]
fn nodal_spring_adds_stiffness_and_reports_its_reaction() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [4.0, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.nodes[1].springs[2] = 2.0e6;
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(0.0, 0.0, -10_000.0), moment: V3::ZERO });
    let results = solve(&model, &Default::default()).expect("spring-supported cantilever");
    let beam_stiffness = 3.0 * model.materials[0].elastic_modulus * model.sections[0].iy / 4.0_f64.powi(3);
    let expected = -10_000.0 / (beam_stiffness + 2.0e6);
    close(results.displacements[1][2], expected, 0.001);
    close(results.reactions[1][2], -2.0e6 * expected, 0.001);
}

#[test]
fn winkler_beam_has_the_expected_uniform_settlement() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Foundation", 0.40, 0.60));
    let rotations_fixed = Support { rx: true, ry: true, rz: true, ..Support::FREE };
    node(&mut model, [0.0, 0.0, 0.0], rotations_fixed);
    node(&mut model, [6.0, 0.0, 0.0], rotations_fixed);
    member(&mut model, 0, 1, 0);
    model.members[0].foundation =
        Some(ElasticFoundation { normal_modulus: 2.0e6, tangent_modulus: 2.0e6, contact_width: 0.50, contact_height: 0.0, ..Default::default() });
    model.member_loads.push(MemberLoad { case: 0, member: 0, global_force_per_length: V3::new(100.0, 200.0, -10_000.0), ..Default::default() });
    let results = solve(&model, &Default::default()).expect("stable elastic foundation");
    for (axis, expected) in [0.0001, 0.0002, -0.01].into_iter().enumerate() {
        close(results.displacements[0][axis], expected, 0.001);
        close(results.displacements[1][axis], expected, 0.001);
    }
    for end in 0..2 {
        close(results.members[0].soil_pressure[end][0], -200.0, 0.001);
        close(results.members[0].soil_pressure[end][1], -400.0, 0.001);
        close(results.members[0].soil_pressure[end][2], 20_000.0, 0.001);
    }
}
