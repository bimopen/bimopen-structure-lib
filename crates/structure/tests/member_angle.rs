// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The section of a member turned about the member's own axis.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, GeometryTransform, MemberLoad, NodeLoad, Results, Section, Support, TransformScope, member_deformation_at, member_forces_at, solve,
    transform_model,
};
use common::{close, member, node};
use std::f64::consts::PI;

const HEIGHT: f64 = 4.0;
const FORCE: f64 = 10.0e3;

/// A column 0.30 along X by 0.60 along Y before it turns, pushed along X at its head.
fn column(angle: f64) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("30x60", 0.30, 0.60));
    node(&mut model, [0.0; 3], Support::FIXED);
    node(&mut model, [0.0, 0.0, HEIGHT], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.members[0].angle = angle;
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(FORCE, 0.0, 0.0), moment: V3::ZERO });
    model
}

fn solved(model: &AnalysisModel) -> Results {
    solve(model, &Default::default()).expect("solution")
}

#[test]
fn a_turned_column_bends_about_its_own_axes() {
    // Depth 0.30 along the axis at the angle a from X, 0.60 across it. The force splits along the two:
    // u_x = F·H³/3E·(cos²a/I₁ + sin²a/I₂), u_y = F·H³/3E·sin a·cos a·(1/I₁ − 1/I₂).
    let (weak, strong) = (0.60 * 0.30_f64.powi(3) / 12.0, 0.30 * 0.60_f64.powi(3) / 12.0);
    let scale = FORCE * HEIGHT.powi(3) / (3.0 * 30.0e9);
    for degrees in [0.0_f64, 30.0, 90.0, 135.0] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let model = column(degrees.to_radians());
        let results = solved(&model);
        let moved = results.displacements[1];
        close(moved[0], scale * (cos * cos / weak + sin * sin / strong), 1.0e-6);
        assert!((moved[1] - scale * sin * cos * (1.0 / weak - 1.0 / strong)).abs() <= 1.0e-6 * moved[0]);
        // The diagrams and the deformed line are read along the same axes.
        let forces = member_forces_at(&model, &results, 0, 0.0).expect("forces");
        close(forces.moment_z.abs() + 1.0, FORCE * HEIGHT * cos.abs() + 1.0, 1.0e-6);
        close(forces.moment_y.abs() + 1.0, FORCE * HEIGHT * sin.abs() + 1.0, 1.0e-6);
        let head = member_deformation_at(&model, &results.displacements, 0, HEIGHT).expect("deformation").translation;
        close(head[1].hypot(head[2]), moved[0].hypot(moved[1]), 1.0e-9);
        close(head[1].abs() + 1.0, (moved[0] * cos + moved[1] * sin).abs() + 1.0, 1.0e-9);
    }
}

#[test]
fn an_angle_that_is_not_a_number_is_refused() {
    assert!(solve(&column(f64::NAN), &Default::default()).is_err());
}

/// Turning the building turns the results, whatever the angle and the direction of each member.
#[test]
fn oblong_sections_follow_a_turn_and_a_mirror() {
    let mut model = column(0.4);
    let far = node(&mut model, [5.0, 1.0, HEIGHT], Support::FREE);
    let foot = node(&mut model, [6.0, 1.0, 0.0], Support::FIXED);
    let beam = member(&mut model, 1, far, 0);
    let leg = member(&mut model, far, foot, 0);
    model.members[leg].angle = -0.7;
    for index in [0, beam, leg] {
        let local = V3::new(300.0, 2.0e3, -3.0e3);
        model.member_loads.push(MemberLoad { case: 0, member: index, local_force_per_length: local, local_moment_per_length: local, ..Default::default() });
    }
    let before = solved(&model);
    let axis = V3::new(0.0, 0.0, 1.0);
    let turns = [33.0_f64, 90.0, 217.0].map(|degrees| (GeometryTransform::rotation(V3::ZERO, axis, degrees * PI / 180.0).expect("turn"), 1.0));
    let tilt = (GeometryTransform::rotation(V3::ZERO, V3::new(1.0, 0.3, 0.2), 1.1).expect("tilt"), 1.0);
    let mirror = (GeometryTransform::mirror_vertical(V3::ZERO, V3::new(1.0, 2.0, 0.0)).expect("mirror"), -1.0);
    for (transform, hand) in turns.into_iter().chain([tilt, mirror]) {
        let mut other = model.clone();
        transform_model(&mut other, TransformScope::All, transform).expect("transformed");
        let after = solved(&other);
        for node in 0..4 {
            let part = |values: &[f64; 6], from: usize| V3::new(values[from], values[from + 1], values[from + 2]);
            let (one, two) = (&after.displacements[node], &before.displacements[node]);
            assert!((part(one, 0) - transform.vector(part(two, 0))).len() < 1.0e-9, "node {node}");
            assert!((part(one, 3) - transform.vector(part(two, 3)) * hand).len() < 1.0e-9, "node {node}");
        }
    }
}
