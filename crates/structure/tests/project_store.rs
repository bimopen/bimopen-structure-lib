// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Calculation data kept as bytes and carried over to a re-derived model.
use bimopen_structure::geom::V3;
use bimopen_structure::project_store::{FORMAT, from_bytes, rebind, to_bytes};
use bimopen_structure::{AnalysisModel, LoadCase, Material, MaterialData, MemberLoad, StoreError};

fn member_load(case: usize, member: usize, z: f64) -> MemberLoad {
    MemberLoad { case, member, global_force_per_length: V3::new(0.0, 0.0, z), ..MemberLoad::default() }
}

#[test]
fn the_calculation_data_round_trips() {
    let mut model = AnalysisModel::demo();
    model.load_cases.push(LoadCase { name: "Neve".into(), self_weight_factor: 0.0 });
    assert_eq!(from_bytes(&to_bytes(&model).expect("encoded")).expect("readable"), model);
}

#[test]
fn another_format_is_refused_and_garbage_is_an_error() {
    for found in [FORMAT - 1, FORMAT + 1] {
        let other = format!("{{\"format\":{found},\"model\":{{}}}}");
        assert_eq!(from_bytes(other.as_bytes()), Err(StoreError::OtherFormat { found, supported: FORMAT }));
    }
    assert!(matches!(from_bytes(b"not json"), Err(StoreError::Decode { .. })));
}

#[test]
fn rebinding_follows_elements_and_drops_what_is_gone() {
    let mut stored = AnalysisModel::demo();
    for (index, member) in stored.members.iter_mut().enumerate() {
        member.source_element = Some(100 + index as u64);
    }
    stored.member_loads = vec![member_load(0, 0, -1000.0), member_load(0, 1, -2000.0)];
    stored.member_stiffness.insert(1, 0);
    stored.load_cases.push(LoadCase { name: "Neve".into(), self_weight_factor: 0.0 });

    // The project lost the first member's element; the others come in another order.
    let mut fresh = stored.clone();
    fresh.member_loads.clear();
    fresh.member_stiffness.clear();
    fresh.load_cases.truncate(1);
    fresh.members.remove(0);
    fresh.members.reverse();
    let new_index = fresh.members.iter().position(|member| member.source_element == Some(101)).expect("member kept");

    let rebound = rebind(&stored, &fresh);
    assert_eq!(rebound.dropped_loads, 1);
    assert_eq!(rebound.dropped_assignments, 0);
    assert_eq!(rebound.model.members, fresh.members);
    assert_eq!(rebound.model.load_cases.len(), stored.load_cases.len());
    assert_eq!(rebound.model.member_loads.len(), 1);
    assert_eq!(rebound.model.member_loads[0].member, new_index);
    assert_eq!(rebound.model.member_loads[0].global_force_per_length.z, -2000.0);
    assert_eq!(rebound.model.member_stiffness.get(&new_index), Some(&0));
}

#[test]
fn rebinding_keeps_the_restraints_of_nodes_still_there() {
    let mut stored = AnalysisModel::demo();
    stored.nodes[0].support = bimopen_structure::Support::default();
    stored.nodes[0].springs[2] = 5.0e6;
    let mut fresh = AnalysisModel::demo();
    fresh.nodes[0].support = bimopen_structure::Support::FIXED;
    let rebound = rebind(&stored, &fresh);
    assert_eq!(rebound.model.nodes[0].support, bimopen_structure::Support::default());
    assert_eq!(rebound.model.nodes[0].springs[2], 5.0e6);
}

#[test]
fn rebinding_carries_the_members_reinforcement_and_cover() {
    let mut stored = AnalysisModel::demo();
    for (index, member) in stored.members.iter_mut().enumerate() {
        member.source_element = Some(200 + index as u64);
    }
    let mut fresh = stored.clone();
    fresh.member_reinforcement.clear();
    fresh.member_covers.clear();
    fresh.members.reverse();
    stored.member_covers.insert(0, 0.045);
    let reinforcement = stored.member_reinforcement(0);
    stored.member_reinforcement.insert(0, reinforcement.clone());
    let rebound = rebind(&stored, &fresh);
    let new_index = fresh.members.iter().position(|member| member.source_element == Some(200)).expect("member");
    assert_eq!(rebound.model.member_reinforcement.get(&new_index), Some(&reinforcement));
    assert_eq!(rebound.model.member_covers.get(&new_index), Some(&0.045));
}

#[test]
fn rebinding_keeps_the_fresh_material_values_the_stored_model_lacks() {
    let mut stored = AnalysisModel::demo();
    let fresh = stored.clone();
    assert!(!fresh.project.material_data.is_empty(), "demo materials carry values");
    stored.project.material_data.clear();
    let rebound = rebind(&stored, &fresh);
    assert_eq!(rebound.model.project.material_data, fresh.project.material_data);
}

/// A model with materials of these names and concrete strengths (MPa).
fn concretes(given: &[(&str, f64)]) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    for (index, (name, strength)) in given.iter().enumerate() {
        model.materials.push(Material::concrete(*name));
        model.project.material_data.insert(index, MaterialData { concrete_strength: strength * 1.0e6, ..MaterialData::c30_37_b450c() });
    }
    model
}

#[test]
fn rebinding_does_not_choose_between_materials_of_one_name() {
    let of = |stored: &[(&str, f64)], fresh: &[(&str, f64)]| {
        let rebound = rebind(&concretes(stored), &concretes(fresh));
        let strengths: Vec<f64> = rebound.model.project.material_data.values().map(|data| data.concrete_strength / 1.0e6).collect();
        assert_eq!(rebound.homonyms_message().is_some_and(|message| message.contains('A')), !rebound.homonyms.is_empty());
        (strengths, rebound.homonyms)
    };
    let named = vec!["A".to_string()];
    // One of each name: the stored values win.
    assert_eq!(of(&[("A", 40.0), ("B", 20.0)], &[("B", 25.0), ("A", 30.0)]), (vec![20.0, 40.0], vec![]));
    // Two that differ, in another order: each finds its equal.
    assert_eq!(of(&[("A", 40.0), ("A", 30.0)], &[("A", 30.0), ("A", 40.0)]), (vec![30.0, 40.0], vec![]));
    // Two stored for one fresh, one stored for two fresh, and one of two without its equal.
    assert_eq!(of(&[("A", 30.0), ("A", 40.0)], &[("A", 25.0)]), (vec![25.0], named.clone()));
    assert_eq!(of(&[("A", 40.0)], &[("A", 25.0), ("A", 30.0)]), (vec![25.0, 30.0], named.clone()));
    assert_eq!(of(&[("A", 30.0), ("A", 40.0)], &[("A", 30.0), ("A", 25.0)]), (vec![30.0, 25.0], named));
    // Equal ones are one material.
    assert_eq!(of(&[("A", 40.0), ("A", 40.0)], &[("A", 25.0), ("A", 25.0)]), (vec![40.0, 40.0], vec![]));
}
