// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Whoever names an entry of a catalogue names the same one after a cleanup.
use bimopen_structure::*;

/// Materials C0 to C`count`, sections S0…, stratigraphies T0… and levels L0…, with no element.
fn catalogues(count: usize) -> AnalysisModel {
    let mut model = AnalysisModel {
        materials: (0..count).map(|index| Material::concrete(format!("C{index}"))).collect(),
        sections: (0..count).map(|index| Section::rectangular(format!("S{index}"), 0.3, 0.3 + 0.1 * index as f64)).collect(),
        levels: (0..count).map(|index| LevelData { name: format!("L{index}"), height: 3.0 * index as f64, rigid_diaphragm: false }).collect(),
        ..AnalysisModel::default()
    };
    model.project.stratigraphies = (0..count).map(|index| Stratigraphy { name: format!("T{index}"), ..Default::default() }).collect();
    model
}

/// What names a material or a section, in an order of its own: the n-th names the n-th entry from the second on.
fn named(model: &mut AnalysisModel) -> (Vec<&mut usize>, Vec<&mut usize>) {
    let project = &mut model.project;
    let Some(WallComposite::Mesh(mesh)) = &mut project.wall_reinforcement_types[0].composite else { panic!("a mesh") };
    let materials = vec![
        &mut project.foundation_types[0].material,
        &mut mesh.material,
        &mut project.wrapping_types[0].material,
        &mut project.shell_base_reinforcement.get_mut(&0).expect("bars").material,
        &mut project.shell_wall_base_reinforcement.get_mut(&0).expect("bars").material,
        &mut model.node_reinforcement.get_mut(&0).expect("bars").material,
        &mut model.foundation_reinforcement.get_mut(&0).expect("bars").material,
        &mut model.force_joints[0].plate_material,
    ];
    let mut sections = vec![&mut project.stairs[0].data.section];
    sections.extend(&mut project.trusses[0].data.sections);
    (materials, sections)
}

#[test]
fn every_index_follows_its_entry() {
    let mut model = catalogues(12);
    let project = &mut model.project;
    project.wall_reinforcement_types = vec![WallReinforcementData { composite: Some(WallComposite::Mesh(WallMesh::default())), ..Default::default() }];
    project.wrapping_types = vec![WrappingData::default()];
    project.stairs = vec![StairRecord { data: StairData::default(), nodes: vec![], members: vec![], shells: vec![] }];
    project.trusses = vec![TrussRecord { data: TrussData::default(), nodes: vec![], members: vec![] }];
    project.shell_base_reinforcement.insert(0, Default::default());
    project.shell_wall_base_reinforcement.insert(0, Default::default());
    model.node_reinforcement.insert(0, Default::default());
    model.foundation_reinforcement.insert(0, Default::default());
    model.force_joints.push(ForceJointData::default());
    // The first entry of each catalogue is named by nothing.
    let (materials, sections) = named(&mut model);
    let counts = (materials.len(), sections.len());
    assert_eq!(counts, (8, 5));
    materials.into_iter().enumerate().for_each(|(place, index)| *index = place + 1);
    sections.into_iter().enumerate().for_each(|(place, index)| *index = place + 1);
    model.project.material_data = [(3, MaterialData { concrete_strength: 33.0e6, ..MaterialData::c30_37_b450c() })].into();

    assert_eq!((cleanup_counts(&model).materials, cleanup_counts(&model).sections), (4, 7));
    let removed = cleanup_model(&mut model, CleanupOptions::all());
    // C0 and those after C8; S0 and those after S5.
    assert_eq!((removed.materials, removed.sections), (4, 7));
    let names: (Vec<String>, Vec<String>) =
        (model.materials.iter().map(|material| material.name.clone()).collect(), model.sections.iter().map(|section| section.name.clone()).collect());
    let (materials, sections) = named(&mut model);
    for (place, index) in materials.into_iter().enumerate() {
        assert_eq!(names.0[*index], format!("C{}", place + 1), "material {place}");
    }
    for (place, index) in sections.into_iter().enumerate() {
        assert_eq!(names.1[*index], format!("S{}", place + 1), "section {place}");
    }
    assert_eq!(model.project.material_data[&2].concrete_strength, 33.0e6);
}

#[test]
fn the_ground_of_a_footing_stays() {
    let mut model = catalogues(4);
    model.project.foundation_types[0].stratigraphy = 2;
    let removed = cleanup_model(&mut model, CleanupOptions::all());
    assert_eq!((removed.stratigraphies, removed.levels), (2, 3));
    assert_eq!(model.project.stratigraphies[model.project.foundation_types[0].stratigraphy].name, "T2");
}

#[test]
fn a_section_kept_in_the_catalogue_stays_unused() {
    let mut model = catalogues(3);
    model.project.profile_data.insert(1, ProfileData { kept: true, ..Default::default() });
    assert_eq!(cleanup_model(&mut model, CleanupOptions::all()).sections, 2);
    assert_eq!((model.sections[0].name.as_str(), model.sections.len()), ("S1", 1));
    assert!(model.project.profile_data[&0].kept);
}
