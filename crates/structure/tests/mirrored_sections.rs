// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sections without an axis of symmetry upright, seen in a mirror.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, ElasticFoundation, GeometryTransform, MemberReinforcementData, NodeLoad, ProfileData, ProfileKind, RebarLayerData, SectionShape, Support,
    TransformScope, append_model, custom_section, member_forces_at, solve, transform_model,
};
use common::{close, member, node};

/// The plane x = 0.
fn mirror() -> GeometryTransform {
    GeometryTransform::mirror_vertical(V3::ZERO, V3::new(0.0, 1.0, 0.0)).expect("mirror")
}

/// A cantilever along Y, pushed sideways and down at its end: its local y points to −X.
fn cantilever(section: impl Fn(&mut AnalysisModel)) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    section(&mut model);
    node(&mut model, [1.0, 0.0, 0.0], Support::FIXED);
    let end = node(&mut model, [1.0, 2.0, 0.0], Support::FREE);
    member(&mut model, 0, end, 0);
    model.node_loads.push(NodeLoad { case: 0, node: end, force: V3::new(300.0, 0.0, -800.0), moment: V3::ZERO });
    model
}

fn profile(kind: ProfileKind) -> impl Fn(&mut AnalysisModel) {
    move |model| {
        let data = ProfileData { kind, dimensions: [0.10, 0.06, 0.008, 0.006], ..Default::default() };
        model.sections.push(data.calculate("Profile").expect("profile"));
        model.project.profile_data.insert(0, data);
    }
}

/// A trapezium with one side upright.
fn trapezium(model: &mut AnalysisModel) {
    custom_section(model, "Trapezium", &[[0.0, 0.0], [0.30, 0.0], [0.15, 0.40], [0.0, 0.40]], 24).expect("section");
}

fn shape(model: &AnalysisModel, member: usize) -> SectionShape {
    SectionShape::of(model, model.members[member].section).expect("shape")
}

/// The corners of the section in the model, x and z from the centroid, in order.
fn corners(model: &AnalysisModel, member: usize, side: f64) -> Vec<[f64; 2]> {
    let mut corners = shape(model, member).outline.iter().map(|[y, z]| [-side * y, *z]).collect::<Vec<_>>();
    corners.sort_by(|a, b| (a[0] + 1.0e-6 * a[1]).total_cmp(&(b[0] + 1.0e-6 * b[1])));
    corners
}

/// The greatest bending stress at the foot.
fn stress(model: &AnalysisModel, member: usize) -> f64 {
    let results = solve(model, &Default::default()).expect("solution");
    let forces = member_forces_at(model, &results, member, 0.0).expect("forces");
    shape(model, member).maximum_bending_stress(forces.moment_y, forces.moment_z)
}

#[test]
fn an_angle_a_channel_and_a_polygon_are_reflected() {
    for model in [cantilever(profile(ProfileKind::Angle)), cantilever(profile(ProfileKind::Channel)), cantilever(trapezium)] {
        let mut mirrored = model.clone();
        transform_model(&mut mirrored, TransformScope::All, mirror()).expect("mirrored");
        for (after, before) in corners(&mirrored, 0, 1.0).into_iter().zip(corners(&model, 0, -1.0)) {
            assert!((after[0] - before[0]).hypot(after[1] - before[1]) < 1.0e-12, "{after:?} for {before:?}");
        }
        // A mirror changes no stress.
        close(stress(&mirrored, 0), stress(&model, 0), 1.0e-9);
        close(shape(&mirrored, 0).iz, shape(&model, 0).iz, 1.0e-12);
        assert!((shape(&mirrored, 0).iyz + shape(&model, 0).iyz).abs() < 1.0e-15);
        assert_eq!(shape(&mirrored, 0).kind, shape(&model, 0).kind);
        // Twice in the mirror is the model again, and no section is made a third time.
        transform_model(&mut mirrored, TransformScope::All, mirror()).expect("back");
        assert_eq!(mirrored.members[0].section, 0);
        assert_eq!(mirrored.sections.len(), 2);
    }
}

#[test]
fn a_symmetric_section_stays_the_same() {
    let mut model = cantilever(profile(ProfileKind::Tee));
    transform_model(&mut model, TransformScope::All, mirror()).expect("mirrored");
    assert_eq!((model.members[0].section, model.sections.len()), (0, 1));
}

#[test]
fn a_mirrored_copy_brings_its_section_along() {
    let source = cantilever(profile(ProfileKind::Angle));
    let mut model = source.clone();
    model.sections.push(bimopen_structure::Section::rectangular("Other", 0.2, 0.2));
    append_model(&mut model, &source, mirror()).expect("copy");
    assert_eq!((model.members[0].section, model.members[1].section, model.sections.len()), (0, 2, 3));
    close(stress(&model, 1), stress(&model, 0), 1.0e-9);
    assert!((shape(&model, 1).iyz + shape(&model, 0).iyz).abs() < 1.0e-15);
    // A second copy uses the section already there.
    append_model(&mut model, &source, mirror().then_translate(V3::new(0.0, 5.0, 0.0))).expect("copy");
    assert_eq!((model.members[2].section, model.sections.len()), (2, 3));
}

#[test]
fn bars_and_faces_against_the_ground_change_side() {
    let mut model = cantilever(trapezium);
    let bars = MemberReinforcementData {
        longitudinal: vec![RebarLayerData { position: 0.05, depth: 0.04, diameter: 0.016, count: 2 }],
        ..model.member_reinforcement(0)
    };
    model.member_reinforcement.insert(0, bars);
    // The ground touches the bottom and the side towards −y.
    model.members[0].foundation = Some(ElasticFoundation {
        normal_modulus: 1.0e7,
        tangent_modulus: 1.0e6,
        contact_width: 0.3,
        contact_height: 0.4,
        contact_faces: [true, false, true, false, false, false],
    });
    let before = solve(&model, &Default::default()).expect("solution");
    transform_model(&mut model, TransformScope::All, mirror()).expect("mirrored");
    assert_eq!(model.member_reinforcement[&0].longitudinal[0].position, -0.05);
    assert_eq!(model.members[0].foundation.expect("ground").contact_faces, [true, false, false, true, false, false]);
    let after = solve(&model, &Default::default()).expect("solution");
    for (dof, sign) in [-1.0, 1.0, 1.0, 1.0, -1.0, -1.0].into_iter().enumerate() {
        close(after.displacements[1][dof], sign * before.displacements[1][dof], 1.0e-6);
    }
}
