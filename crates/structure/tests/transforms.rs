// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A model turned or seen in a mirror behaves as the one it comes from.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, GeometryTransform, LinkElement, MemberLoad, NodeLoad, Results, Section, Shell, ShellEdgeLoad, ShellSupport, Support, SurfaceLoad,
    TransformError, TransformScope, UniaxialKind, UniaxialMaterial, solve, transform_model,
};
use common::{close, member, node};

fn solved(model: &AnalysisModel) -> Results {
    solve(model, &Default::default()).expect("solution")
}

fn turned(model: &AnalysisModel, degrees: f64) -> Result<AnalysisModel, TransformError> {
    let mut model = model.clone();
    let turn = GeometryTransform::rotation(V3::new(1.0, 2.0, 0.0), V3::new(0.0, 0.0, 1.0), degrees.to_radians()).expect("rotation");
    transform_model(&mut model, TransformScope::All, turn).map(|_| model)
}

/// Seen in the plane x = 0.
fn mirrored(model: &AnalysisModel) -> AnalysisModel {
    let mut model = model.clone();
    let mirror = GeometryTransform::mirror_vertical(V3::ZERO, V3::new(0.0, 1.0, 0.0)).expect("mirror");
    transform_model(&mut model, TransformScope::All, mirror).expect("mirrored");
    model
}

fn frame() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Beam", 0.20, 0.40));
    model
}

/// A beam along Y guided at its end: free along X, on a spring along X.
fn guided() -> AnalysisModel {
    let mut model = frame();
    node(&mut model, [0.0; 3], Support::FIXED);
    let end = node(&mut model, [0.0, 4.0, 0.0], Support { ux: false, rz: false, ..Support::FIXED });
    model.nodes[end].springs[0] = 2.0e6;
    member(&mut model, 0, end, 0);
    model.node_loads.push(NodeLoad { case: 0, node: end, force: V3::new(10.0e3, 0.0, 0.0), moment: V3::ZERO });
    model
}

#[test]
fn supports_and_springs_turn_with_the_model() {
    let model = guided();
    let (before, after) = (solved(&model), solved(&turned(&model, 90.0).expect("quarter")));
    // What was along X is along Y.
    close(after.displacements[1][1], before.displacements[1][0], 1.0e-6);
    close(after.reactions[1][1], before.reactions[1][0], 1.0e-6);
}

#[test]
fn a_guide_out_of_the_axes_is_refused_and_not_left_as_it_was() {
    assert!(turned(&guided(), 30.0).is_err());
}

#[test]
fn an_elastic_link_turns_with_the_model() {
    let mut model = guided();
    model.nodes[1].springs = [0.0; 6];
    let ground = node(&mut model, [1.0, 4.0, 0.0], Support::FIXED);
    model.project.uniaxial_materials = vec![UniaxialMaterial { kind: UniaxialKind::Elastic, stiffness: 2.0e6, ..UniaxialMaterial::default() }];
    model.links = vec![LinkElement { start: 1, end: ground, materials: [Some(0), None, None, None, None, None], ..LinkElement::default() }];
    close(solved(&turned(&model, 90.0).expect("quarter")).displacements[1][1], solved(&model).displacements[1][0], 1.0e-6);
}

#[test]
fn a_distributed_torque_turns_the_other_way_in_the_mirror() {
    // Free end of a cantilever under a torque t per length: φ = t·L²/(2·GJ) about its own axis X, −φ·X in the mirror is
    // the same turn about +X, since the axis turns over and the torque does too.
    let mut model = frame();
    node(&mut model, [0.0; 3], Support::FIXED);
    node(&mut model, [3.0, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.member_loads.push(MemberLoad { case: 0, member: 0, torsion_per_length: 1.0e3, ..Default::default() });
    let before = solved(&model).displacements[1][3];
    close(before, 1.0e3 * 9.0 / (2.0 * model.materials[0].shear_modulus() * model.sections[0].it), 1.0e-6);
    close(solved(&mirrored(&model)).displacements[1][3], before, 1.0e-6);
}

/// A slab held along the edge at y = 0, under a pressure along its normal and forces on the opposite edge.
fn slab() -> AnalysisModel {
    let mut model = frame();
    member_material(&mut model);
    for [x, y] in [[1.0, 0.0], [3.0, 0.0], [3.0, 1.5], [1.0, 1.5]] {
        node(&mut model, [x, y, 0.0], Support::FREE);
    }
    model.shells.push(Shell { name: "Slab".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.2, foundation: None });
    model.shell_supports.push(ShellSupport { shell: 0, edge: Some(0), support: Support::FIXED });
    model.surface_loads.push(SurfaceLoad { case: 0, shell: 0, pressure: -5.0e3, direction: None });
    let local_start = V3::new(1.0e3, 2.0e3, -4.0e3);
    let edge = ShellEdgeLoad { case: 0, shell: 0, edge: 1, global_start: V3::new(0.0, 0.0, -1.0e3), global_end: V3::ZERO, local_start, local_end: None };
    model.shell_edge_loads.push(edge);
    model
}

fn member_material(model: &mut AnalysisModel) {
    model.materials.push(bimopen_structure::Material { elastic_modulus: 30.0e9, poisson: 0.2, ..Default::default() });
}

#[test]
fn a_slab_keeps_its_loads_supports_and_faces_in_the_mirror() {
    let model = slab();
    let (before, after) = (solved(&model), solved(&mirrored(&model)));
    let greatest = before.displacements.iter().flatten().fold(0.0_f64, |greatest, value| greatest.max(value.abs()));
    for node in 0..4 {
        // Displacements mirror along X; rotations, being axial, along Y and Z.
        for (dof, sign) in [-1.0, 1.0, 1.0, 1.0, -1.0, -1.0].into_iter().enumerate() {
            let (after, before) = (after.displacements[node][dof], sign * before.displacements[node][dof]);
            assert!((after - before).abs() <= 1.0e-6 * greatest, "node {node}, {dof}: {after} for {before}");
        }
    }
    // The bottom face is still the bottom one.
    close(after.shells[0].plate_moments[0], before.shells[0].plate_moments[0], 1.0e-6);
    close(after.shells[0].plate_moments[1], before.shells[0].plate_moments[1], 1.0e-6);
}

#[test]
fn an_inclined_slab_keeps_the_loads_of_its_edges_when_it_turns() {
    let mut model = slab();
    for index in [2, 3] {
        model.nodes[index].position.z = 1.0;
    }
    let (before, after) = (solved(&model), solved(&turned(&model, 90.0).expect("quarter")));
    for node in 0..4 {
        for (dof, (from, sign)) in [(1, -1.0), (0, 1.0), (2, 1.0)].into_iter().enumerate() {
            let expected = sign * before.displacements[node][from];
            assert!((after.displacements[node][dof] - expected).abs() <= 1.0e-9, "node {node}, {dof}");
        }
    }
}
