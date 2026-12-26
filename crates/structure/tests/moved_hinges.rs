// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Plastic hinges of members that are copied, turned, seen in a mirror, put in a block and cleaned.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, BlockDefinition, CleanupOptions, FramePushoverSettings, GeometryTransform, Material, NodeLoad, PlasticHingeData, Section, SectionHinges,
    Support, TransformError, TransformScope, UniaxialKind, UniaxialMaterial, append_model, cleanup_counts, cleanup_model, delete_block_instance,
    duplicate_model, insert_block, plastic_pushover, transform_model,
};
use common::{close, member, node};

const HEIGHT: f64 = 3.0;
const FORCE: f64 = 60.0e3;
/// 30.0e9·0.3⁴/12.
const EI: f64 = 2.025e7;

/// A column of 3 m drawn from the top, held at its foot, which is its second end and has a hinge about Y; pushed along X.
fn column() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, density: 0.0, ..Material::concrete("Massless") });
    model.sections.push(Section::rectangular("Square", 0.3, 0.3));
    let head = node(&mut model, [1.0, 0.5, HEIGHT], Support::FREE);
    let foot = node(&mut model, [1.0, 0.5, 0.0], Support::FIXED);
    member(&mut model, head, foot, 0);
    model.node_loads.push(NodeLoad { case: 0, node: head, force: V3::new(FORCE, 0.0, 0.0), moment: V3::ZERO });
    model.project.uniaxial_materials.push(UniaxialMaterial {
        kind: UniaxialKind::Bilinear,
        yield_deformation: 0.005,
        yield_force: 150.0e3,
        end_deformation: 0.025,
        end_force: 250.0e3,
        ..Default::default()
    });
    model.project.member_further_hinges.insert(0, vec![PlasticHingeData { end: 1, dof: 4, material: 1 }]);
    model
}

/// F·h³/3EI + h·θ, with M = 180 kNm: θ = 0.005 + 30/100·0.02 = 0.011.
const SWAY: f64 = FORCE * 27.0 / (3.0 * EI) + HEIGHT * 0.011;

fn sway(model: &AnalysisModel, control_node: usize, control_dof: usize) -> f64 {
    let settings = FramePushoverSettings { control_node, control_dof, maximum_factor: 1.0, steps: 4 };
    plastic_pushover(model, &settings, &Default::default()).expect("pushover")[3].control_displacement
}

fn turn(degrees: f64) -> GeometryTransform {
    GeometryTransform::rotation(V3::ZERO, V3::new(0.0, 0.0, 1.0), degrees.to_radians()).expect("rotation")
}

#[test]
fn a_hinge_turns_with_its_member() {
    let mut model = column();
    close(sway(&model, 0, 0), SWAY, 1.0e-6);
    transform_model(&mut model, TransformScope::All, turn(90.0)).expect("turn");
    assert_eq!(model.project.member_further_hinges[&0], [PlasticHingeData { end: 1, dof: 3, material: 1 }]);
    close(sway(&model, 0, 1), SWAY, 1.0e-6);
    // The first hinge of a member turns as the further ones.
    let mut model = column();
    model.project.member_plastic_hinges.insert(0, PlasticHingeData { end: 0, dof: 5, material: 1 });
    transform_model(&mut model, TransformScope::All, GeometryTransform::rotation(V3::ZERO, V3::new(0.0, 1.0, 0.0), 90.0_f64.to_radians()).expect("rotation"))
        .expect("turn");
    assert_eq!(model.project.member_plastic_hinges[&0].dof, 3);
    assert_eq!(model.project.member_further_hinges[&0][0].dof, 4);
}

#[test]
fn a_hinge_off_the_axes_is_refused() {
    let mut model = column();
    let before = model.clone();
    assert_eq!(transform_model(&mut model, TransformScope::All, turn(30.0)), Err(TransformError::DirectionOffAxes));
    assert_eq!(model, before);
    assert_eq!(append_model(&mut model, &before, turn(30.0)), Err(TransformError::DirectionOffAxes));
    assert_eq!(model, before);
}

#[test]
fn a_mirror_keeps_the_end_and_the_law_of_a_hinge() {
    // Across the plane x = 0 the push changes sense and the hinge, still about Y, stays at the foot: the law has no preferred sense.
    let mut model = column();
    transform_model(&mut model, TransformScope::All, GeometryTransform::mirror_vertical(V3::ZERO, V3::new(0.0, 1.0, 0.0)).expect("mirror")).expect("mirror");
    assert_eq!(model.project.member_further_hinges[&0], [PlasticHingeData { end: 1, dof: 4, material: 1 }]);
    close(sway(&model, 0, 0), -SWAY, 1.0e-6);
    // Across the bisector X and Y change places.
    let mut model = column();
    transform_model(&mut model, TransformScope::All, GeometryTransform::mirror_vertical(V3::ZERO, V3::new(1.0, 1.0, 0.0)).expect("mirror")).expect("mirror");
    assert_eq!(model.project.member_further_hinges[&0], [PlasticHingeData { end: 1, dof: 3, material: 1 }]);
    close(sway(&model, 0, 1), SWAY, 1.0e-6);
}

#[test]
fn a_copy_has_its_own_hinges() {
    let mut model = column();
    model.project.member_plastic_hinges.insert(0, model.project.member_further_hinges.remove(&0).expect("hinges")[0]);
    let own = SectionHinges { seismic_details: true, ..Default::default() };
    model.project.member_section_hinges.insert(0, own);
    let first = duplicate_model(&mut model, turn(90.0)).expect("copy");
    assert_eq!((first.members, model.project.member_plastic_hinges.len()), (1, 2));
    assert_eq!(model.project.member_section_hinges[&1], own);
    close(sway(&model, 0, 0), SWAY, 1.0e-6);
    close(sway(&model, 2, 1), SWAY, 1.0e-6);
    // Laws are shared as materials and sections are: a model that has not got them is not the one the copy comes from.
    let mut other = AnalysisModel { materials: model.materials.clone(), sections: model.sections.clone(), ..Default::default() };
    assert_eq!(append_model(&mut other, &column(), turn(0.0)), Err(TransformError::IncompatibleModel));
}

#[test]
fn a_block_carries_its_hinges_and_their_laws() {
    let mut source = column();
    source.project.member_section_hinges.insert(0, SectionHinges::default());
    let block = BlockDefinition::new("Column", V3::ZERO, &source);
    assert_eq!(block.model.project.member_further_hinges, source.project.member_further_hinges);
    // The model of arrival has other laws and other members with a hinge.
    let mut model = column();
    model.project.uniaxial_materials.insert(1, UniaxialMaterial { name: "Other".into(), ..Default::default() });
    model.project.member_further_hinges.get_mut(&0).expect("hinges")[0].material = 2;
    model.project.blocks.push(block);
    insert_block(&mut model, 0, V3::new(5.0, 0.0, 0.0)).expect("block");
    insert_block(&mut model, 0, V3::new(9.0, 0.0, 0.0)).expect("block");
    assert_eq!(model.project.uniaxial_materials.len(), 3);
    assert_eq!(model.project.member_further_hinges[&2], [PlasticHingeData { end: 1, dof: 4, material: 2 }]);
    close(sway(&model, 4, 0), SWAY, 1.0e-6);
    assert_eq!(model.project.member_section_hinges.keys().copied().collect::<Vec<_>>(), [1, 2]);
    delete_block_instance(&mut model, 0).expect("delete");
    assert_eq!(model.project.member_section_hinges.keys().copied().collect::<Vec<_>>(), [1]);
    assert_eq!(model.project.member_further_hinges.keys().copied().collect::<Vec<_>>(), [0, 1]);
    close(sway(&model, 2, 0), SWAY, 1.0e-6);
    // A hinge on a member the block has not got.
    model.project.blocks[0].model.project.member_further_hinges.insert(7, Vec::new());
    assert!(insert_block(&mut model, 0, V3::ZERO).is_err());
}

#[test]
fn cleaning_keeps_the_laws_in_use() {
    let mut model = column();
    model.project.uniaxial_materials.insert(1, UniaxialMaterial { name: "Unused".into(), ..Default::default() });
    model.project.member_further_hinges.get_mut(&0).expect("hinges")[0].material = 2;
    assert_eq!(cleanup_counts(&model).uniaxial_materials, 1);
    cleanup_model(&mut model, CleanupOptions::all());
    assert_eq!(model.project.uniaxial_materials.len(), 2);
    close(sway(&model, 0, 0), SWAY, 1.0e-6);
}
