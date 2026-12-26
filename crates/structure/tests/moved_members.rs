// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reinforcement, cover and verification data of members that are copied, turned, seen in a mirror and put in a block.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, BlockDefinition, CustomSectionData, GeometryTransform, Material, MaterialData, MemberReinforcementData, MemberVerificationData, ProfileData,
    ProfileKind, RcShearReinforcement, RebarLayerData, RebarSectionData, Section, Support, TransformScope, delete_block_instance, duplicate_model,
    insert_block, transform_model, update_block_instances,
};
use common::{member, node};

/// Three bars at one side of the section, two more at the end.
fn bars(side: f64) -> MemberReinforcementData {
    let layer = |count| RebarLayerData { position: side * 0.1, depth: 0.04, diameter: 0.016, count };
    MemberReinforcementData {
        longitudinal: vec![layer(3)],
        shear: RcShearReinforcement { spacing: 0.125, ..Default::default() },
        stirrup_blocks: Vec::new(),
        longitudinal_sections: vec![RebarSectionData { start: 0.0, layers: vec![layer(3)] }, RebarSectionData { start: 0.8, layers: vec![layer(5)] }],
    }
}

fn design() -> MemberVerificationData {
    MemberVerificationData { rc_hierarchy: true, steel_effective_length: Some(2.4), ..Default::default() }
}

/// Two columns: the second has its own data, the first those of the project.
fn columns() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::concrete("Concrete"));
    model.sections.push(Section::rectangular("Rectangle", 0.3, 0.5));
    for x in [0.0, 4.0] {
        let foot = node(&mut model, [x, 0.0, 0.0], Support::FIXED);
        let head = node(&mut model, [x, 0.0, 3.0], Support::FREE);
        member(&mut model, foot, head, 0);
    }
    model.member_reinforcement.insert(1, bars(1.0));
    model.member_covers.insert(1, 0.045);
    model.member_verification.insert(1, design());
    model
}

fn triangle() -> CustomSectionData {
    CustomSectionData { points: vec![[0.0, 0.0], [0.3, 0.0], [0.0, 0.3]], grid: 10 }
}

/// The members with data of their own are `own` and no others.
fn check(model: &AnalysisModel, own: &[(usize, f64)]) {
    let keys: Vec<usize> = own.iter().map(|(index, _)| *index).collect();
    assert_eq!(model.member_reinforcement.keys().copied().collect::<Vec<_>>(), keys);
    assert_eq!(
        model.member_covers.iter().map(|(index, cover)| (*index, *cover)).collect::<Vec<_>>(),
        keys.iter().map(|index| (*index, 0.045)).collect::<Vec<_>>()
    );
    assert_eq!(model.member_verification.keys().copied().collect::<Vec<_>>(), keys);
    for (index, side) in own {
        assert_eq!(model.member_reinforcement[index], bars(*side));
        assert_eq!(model.member_verification[index], design());
    }
}

#[test]
fn a_block_carries_the_data_of_its_members() {
    let block = BlockDefinition::new("Columns", V3::ZERO, &columns());
    check(&block.model, &[(1, 1.0)]);
    let mut model = columns();
    model.project.blocks.push(block);
    insert_block(&mut model, 0, V3::new(0.0, 5.0, 0.0)).expect("block");
    insert_block(&mut model, 0, V3::new(0.0, 9.0, 0.0)).expect("block");
    check(&model, &[(1, 1.0), (3, 1.0), (5, 1.0)]);
    delete_block_instance(&mut model, 0).expect("delete");
    check(&model, &[(1, 1.0), (3, 1.0)]);
    update_block_instances(&mut model, 0).expect("update");
    check(&model, &[(1, 1.0), (3, 1.0)]);
}

#[test]
fn a_block_with_data_of_something_it_has_not_got_is_refused() {
    let changes: [fn(&mut AnalysisModel); 6] = [
        |block| {
            block.project.material_data.insert(1, MaterialData::c30_37_b450c());
        },
        |block| {
            block.project.profile_data.insert(1, ProfileData::default());
        },
        |block| {
            block.project.custom_sections.insert(1, triangle());
        },
        |block| {
            block.member_reinforcement.insert(2, bars(1.0));
        },
        |block| {
            block.member_covers.insert(2, 0.03);
        },
        |block| {
            block.member_verification.insert(2, design());
        },
    ];
    for change in changes {
        let mut model = columns();
        let mut block = model.clone();
        change(&mut block);
        model.project.blocks.push(BlockDefinition { name: "Columns".into(), base: V3::ZERO, model: block });
        let before = model.clone();
        assert!(insert_block(&mut model, 0, V3::ZERO).is_err());
        assert_eq!(model, before);
    }
}

#[test]
fn copies_turns_and_mirrors_carry_the_data_of_the_members() {
    let turn = GeometryTransform::rotation(V3::ZERO, V3::new(0.0, 0.0, 1.0), 30.0_f64.to_radians()).expect("rotation");
    let mirror = GeometryTransform::mirror_vertical(V3::ZERO, V3::new(0.0, 1.0, 0.0)).expect("mirror");
    let mut model = columns();
    duplicate_model(&mut model, GeometryTransform::translation(V3::new(0.0, 6.0, 0.0))).expect("copy");
    check(&model, &[(1, 1.0), (3, 1.0)]);
    // In a mirror the bars change side.
    for (transform, side) in [(turn, 1.0), (mirror, -1.0)] {
        let mut model = columns();
        transform_model(&mut model, TransformScope::All, transform).expect("move");
        check(&model, &[(1, side)]);
        let mut model = columns();
        duplicate_model(&mut model, transform).expect("copy");
        check(&model, &[(1, 1.0), (3, side)]);
    }
}

fn strong() -> MaterialData {
    MaterialData { concrete_strength: 40.0e6, ..MaterialData::c30_37_b450c() }
}

/// The two columns, one with a rectangle and one with a triangle, of a concrete of 40 MPa.
fn shaped() -> AnalysisModel {
    let mut model = columns();
    model.sections.push(Section::rectangular("Triangle", 0.2, 0.2));
    model.members[1].section = 1;
    model.project.material_data.insert(0, strong());
    let rectangle = ProfileData { kind: ProfileKind::Rectangle, dimensions: [0.5, 0.3, 0.0, 0.0], ..Default::default() };
    model.project.profile_data.insert(0, rectangle);
    model.project.custom_sections.insert(1, triangle());
    model
}

#[test]
fn a_block_takes_its_materials_and_shapes_to_another_project() {
    let source = shaped();
    let block = BlockDefinition::new("Columns", V3::ZERO, &source);
    let same = |model: &AnalysisModel| {
        assert_eq!(model.project.material_data, source.project.material_data);
        assert_eq!(model.project.profile_data, source.project.profile_data);
        assert_eq!(model.project.custom_sections, source.project.custom_sections);
    };
    same(&block.model);
    let mut empty = AnalysisModel::default();
    empty.project.blocks.push(block.clone());
    insert_block(&mut empty, 0, V3::ZERO).expect("block");
    insert_block(&mut empty, 0, V3::new(9.0, 0.0, 0.0)).expect("block");
    same(&empty);
    assert_eq!((empty.materials.len(), empty.sections.len()), (1, 2));
    // The same names and stiffnesses with another strength, and with a circle in place of the rectangle.
    let mut other = shaped();
    let weak = MaterialData::c30_37_b450c();
    let circle = ProfileData { kind: ProfileKind::Circle, dimensions: [0.0, 0.4, 0.0, 0.0], ..Default::default() };
    other.project.material_data.insert(0, weak);
    other.project.profile_data.insert(0, circle.clone());
    other.project.blocks.push(block.clone());
    insert_block(&mut other, 0, V3::ZERO).expect("block");
    insert_block(&mut other, 0, V3::new(9.0, 0.0, 0.0)).expect("block");
    let used = |model: &AnalysisModel| model.members.iter().map(|member| (member.material, member.section)).collect::<Vec<_>>();
    assert_eq!(used(&other), [(0, 0), (0, 1), (1, 2), (1, 1), (1, 2), (1, 1)]);
    assert_eq!((other.project.material_data[&0], other.project.material_data[&1]), (weak, strong()));
    assert_eq!((&other.project.profile_data[&0], &other.project.profile_data[&2]), (&circle, &source.project.profile_data[&0]));
    // Each name stays that of one material.
    assert_eq!(other.materials.iter().map(|material| material.name.as_str()).collect::<Vec<_>>(), ["Concrete", "Concrete (2)"]);
    let mut stiff = shaped();
    stiff.materials[0].elastic_modulus = 40.0e9;
    stiff.materials.push(Material { density: 0.0, ..Material::concrete("Concrete (2)") });
    stiff.project.blocks.push(block.clone());
    insert_block(&mut stiff, 0, V3::ZERO).expect("block");
    insert_block(&mut stiff, 0, V3::new(9.0, 0.0, 0.0)).expect("block");
    assert_eq!(stiff.materials[2..], [Material::concrete("Concrete (3)")]);
    // A block may have none of its own.
    let mut other = shaped();
    let mut plain = block;
    plain.model.project.material_data.clear();
    plain.model.project.profile_data.clear();
    plain.model.project.custom_sections.clear();
    other.project.blocks.push(plain);
    insert_block(&mut other, 0, V3::ZERO).expect("block");
    assert_eq!(used(&other), [(0, 0), (0, 1), (0, 0), (0, 1)]);
}

#[test]
fn copies_and_blocks_carry_ribs_mechanisms_and_the_shell_of_the_added_bars() {
    use bimopen_structure::{InfillData, LocalMechanismData, RibModel, Shell, ShellReinforcementZone};
    let mut model = columns();
    model.shells.push(Shell { name: "S".into(), nodes: vec![0, 1, 3, 2], material: 0, thickness: 0.2, foundation: None });
    let project = &mut model.project;
    project.member_ribs.insert(1, RibModel::uniform(3, 3.0, 0.012).expect("ribs"));
    project.infill_types.push(InfillData { name: "Second".into(), ..Default::default() });
    project.local_mechanisms.push(LocalMechanismData { shell: 0, infill: 1, ..Default::default() });
    let zone = ShellReinforcementZone {
        shell: 0,
        center_x: 1.0,
        center_y: 0.5,
        width: 1.0,
        height: 1.0,
        diameter: 0.01,
        spacing: [0.2; 2],
        anchorage: 0.4,
        face: None,
        column: None,
    };
    project.shell_reinforcement.insert(0, vec![zone]);
    let block = BlockDefinition::new("Columns", V3::ZERO, &model);
    let check = |model: &AnalysisModel| {
        let project = &model.project;
        assert_eq!(project.member_ribs.keys().copied().collect::<Vec<_>>(), [1, 3]);
        assert_eq!(project.member_ribs[&3], project.member_ribs[&1]);
        assert_eq!(project.local_mechanisms.iter().map(|data| (data.shell, data.infill)).collect::<Vec<_>>(), [(0, 1), (1, 1)]);
        let zone = &project.shell_reinforcement[&1][0];
        assert_eq!((zone.shell, zone.center_x, zone.center_y), (1, 1.0, 6.5));
    };
    let mut copied = model.clone();
    duplicate_model(&mut copied, GeometryTransform::translation(V3::new(0.0, 6.0, 0.0))).expect("copy");
    check(&copied);
    model.project.blocks.push(block);
    insert_block(&mut model, 0, V3::new(0.0, 6.0, 0.0)).expect("block");
    check(&model);
}
