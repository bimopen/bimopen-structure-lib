// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{AnalysisModel, MemberLoad, NodeLoad, Section, Support, solve};
use common::{close, member, node};

fn cantilever() -> (AnalysisModel, f64) {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    let a = node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    let b = node(&mut model, [4.0, 0.0, 0.0], Support::FREE);
    member(&mut model, a, b, 0);
    model.node_loads.push(NodeLoad { case: 0, node: b, force: V3::new(0.0, 0.0, -10_000.0), moment: V3::ZERO });
    let stiffness = model.materials[0].elastic_modulus * model.sections[0].iy;
    (model, 10_000.0 * 4.0_f64.powi(3) / (3.0 * stiffness))
}

#[test]
fn cantilever_tip_deflection_matches_euler_bernoulli_formula() {
    let (model, expected) = cantilever();
    let results = solve(&model, &Default::default()).expect("stable cantilever");
    close(results.displacements[1][2], -expected, 0.001);
    close(results.reactions[0][2], 10_000.0, 0.001);
    close(results.reactions[0][4], -40_000.0, 0.001);
}

#[test]
fn simply_supported_beam_under_uniform_load_matches_classic_solution() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    let a = node(&mut model, [0.0, 0.0, 0.0], Support::PINNED);
    let b = node(&mut model, [3.0, 0.0, 0.0], Support::FREE);
    let c = node(&mut model, [6.0, 0.0, 0.0], Support::PINNED);
    member(&mut model, a, b, 0);
    member(&mut model, b, c, 0);
    for index in 0..2 {
        model.member_loads.push(MemberLoad { case: 0, member: index, global_force_per_length: V3::new(0.0, 0.0, -10_000.0), ..Default::default() });
    }
    let results = solve(&model, &Default::default()).expect("stable beam");
    let stiffness = model.materials[0].elastic_modulus * model.sections[0].iy;
    let expected = 5.0 * 10_000.0 * 6.0_f64.powi(4) / (384.0 * stiffness);
    close(results.displacements[1][2], -expected, 0.001);
    close(results.reactions[0][2], 30_000.0, 0.001);
    close(results.reactions[2][2], 30_000.0, 0.001);
    assert!(results.members[0].local_end_forces[4].abs() < 1.0e-3);
    assert!(results.members[1].local_end_forces[10].abs() < 1.0e-3);
}

#[test]
fn zero_length_member_returns_a_typed_error() {
    let mut model = AnalysisModel::default();
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    let a = node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    member(&mut model, a, a, 0);
    let error = solve(&model, &Default::default()).expect_err("zero length must be rejected");
    assert!(matches!(error, bimopen_structure::AnalysisError::ZeroLength { member: 0 }));
}

#[test]
fn sparse_axial_chain_with_two_thousand_nodes() {
    let count = 2_000;
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    for index in 0..count {
        node(&mut model, [index as f64 * 0.1, 0.0, 0.0], if index == 0 { Support::FIXED } else { Support::FREE });
    }
    for index in 0..count - 1 {
        member(&mut model, index, index + 1, 0);
    }
    model.node_loads.push(NodeLoad { case: 0, node: count - 1, force: V3::new(1_000.0, 0.0, 0.0), moment: V3::ZERO });
    let results = solve(&model, &Default::default()).expect("large sparse chain");
    let length = (count - 1) as f64 * 0.1;
    let expected = 1_000.0 * length / (model.materials[0].elastic_modulus * model.sections[0].area);
    close(results.displacements[count - 1][0], expected, 0.001);
}

#[test]
fn rotational_end_releases_remove_fixed_end_moments() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [6.0, 0.0, 0.0], Support::FIXED);
    member(&mut model, 0, 1, 0);
    model.member_loads.push(MemberLoad { case: 0, member: 0, global_force_per_length: V3::new(0.0, 0.0, -10_000.0), ..Default::default() });
    let fixed = solve(&model, &Default::default()).expect("fixed beam");
    close(fixed.members[0].local_end_forces[4].abs(), 30_000.0, 0.001);

    model.members[0].releases = [[false, true, false]; 2];
    let released = solve(&model, &Default::default()).expect("released beam");
    assert!(released.members[0].local_end_forces[4].abs() < 1.0e-3);
    assert!(released.members[0].local_end_forces[10].abs() < 1.0e-3);
    let middle = bimopen_structure::member_forces_at(&model, &released, 0, 3.0).expect("member midpoint");
    close(middle.moment_y, 45_000.0, 0.001);
}
