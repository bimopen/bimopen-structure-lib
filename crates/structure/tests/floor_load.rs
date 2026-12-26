// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisModel, FloorRecord, FloorSpanDirection, MemberLoad, Section, Support, V3, apply_floor_load};
use common::{member, node};

fn vertical_resultant(model: &AnalysisModel, load: &MemberLoad) -> f64 {
    let member = &model.members[load.member];
    let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
    let mut fractions = vec![0.0, 1.0];
    fractions.extend(load.global_force_per_length_points.iter().map(|point| point.fraction));
    fractions.sort_by(|a, b| a.total_cmp(b));
    fractions.dedup();
    fractions
        .windows(2)
        .map(|interval| length * (interval[1] - interval[0]) * (load.global_force_at(interval[0]).z + load.global_force_at(interval[1]).z) * 0.5)
        .sum()
}

fn rectangular_floor(direction: FloorSpanDirection) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    node(&mut model, [0.0, 0.0, 3.0], Support::PINNED);
    node(&mut model, [4.0, 0.0, 3.0], Support::PINNED);
    node(&mut model, [4.0, 5.0, 3.0], Support::PINNED);
    node(&mut model, [0.0, 5.0, 3.0], Support::PINNED);
    for (start, end) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
        member(&mut model, start, end, 0);
    }
    let master = node(&mut model, [2.0, 2.5, 3.0], Support::FREE);
    model.project.floors.push(FloorRecord { master, nodes: vec![0, 1, 2, 3], load_case: 0, pressure: -2000.0, span_direction: direction, rotation: 0.0 });
    model
}

#[test]
fn one_way_x_load_matches_tributary_width_and_is_idempotent() {
    let mut model = rectangular_floor(FloorSpanDirection::X);
    model.member_loads.push(MemberLoad { case: 0, member: 0, global_force_per_length: V3::new(0.0, 0.0, -1.0), ..Default::default() });
    assert_eq!(apply_floor_load(&mut model, 4).expect("floor load"), 2);
    let generated: Vec<_> = model.member_loads.iter().filter(|load| load.source_floor == Some(4)).collect();
    assert_eq!(generated.len(), 2);
    assert_eq!(generated.iter().map(|load| load.member).collect::<Vec<_>>(), [1, 3]);
    for load in generated {
        assert_eq!(load.global_force_per_length, V3::new(0.0, 0.0, -4000.0));
    }
    let total: f64 = model
        .member_loads
        .iter()
        .filter(|load| load.source_floor == Some(4))
        .map(|load| {
            let member = &model.members[load.member];
            let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
            load.global_force_per_length.z * length
        })
        .sum();
    assert!((total + 40_000.0).abs() < 1.0e-9);
    apply_floor_load(&mut model, 4).expect("replace floor load");
    assert_eq!(model.member_loads.iter().filter(|load| load.source_floor == Some(4)).count(), 2);
    assert!(model.member_loads.iter().any(|load| load.source_floor.is_none()));
}

#[test]
fn changing_span_replaces_only_generated_loads_and_preserves_resultant() {
    let mut model = rectangular_floor(FloorSpanDirection::Y);
    apply_floor_load(&mut model, 4).expect("Y floor load");
    let generated: Vec<_> = model.member_loads.iter().filter(|load| load.source_floor == Some(4)).collect();
    assert_eq!(generated.iter().map(|load| load.member).collect::<Vec<_>>(), [0, 2]);
    for load in generated {
        assert_eq!(load.global_force_per_length.z, -5000.0);
    }
    model.project.floors[0].span_direction = FloorSpanDirection::X;
    apply_floor_load(&mut model, 4).expect("replace with X floor load");
    assert_eq!(model.member_loads.len(), 2);
    assert!(model.member_loads.iter().all(|load| (load.global_force_per_length.z + 4000.0).abs() < 1.0e-8));
    let encoded = serde_json::to_string(&model).expect("serialize generated floor loads");
    let restored: AnalysisModel = serde_json::from_str(&encoded).expect("deserialize generated floor loads");
    assert_eq!(restored.member_loads, model.member_loads);
    assert_eq!(restored.project.floors, model.project.floors);
}

#[test]
fn isotropic_rectangle_uses_corner_tributary_areas_and_preserves_resultant() {
    let mut model = rectangular_floor(FloorSpanDirection::Isotropic);
    apply_floor_load(&mut model, 4).expect("isotropic floor load");
    assert_eq!(model.member_loads.len(), 4);
    for load in &model.member_loads {
        assert_eq!(load.global_force_per_length, V3::ZERO);
        assert_eq!(load.global_force_per_length_end, Some(V3::ZERO));
        let points = &load.global_force_per_length_points;
        assert!(points.iter().all(|point| (point.force.z + 4000.0).abs() < 1.0e-9));
        if matches!(load.member, 0 | 2) {
            assert_eq!(points.len(), 1);
            assert!((points[0].fraction - 0.5).abs() < 1.0e-12);
        } else {
            assert_eq!(points.len(), 2);
            assert!((points[0].fraction - 0.4).abs() < 1.0e-12);
            assert!((points[1].fraction - 0.6).abs() < 1.0e-12);
        }
    }
    let total: f64 = model.member_loads.iter().map(|load| vertical_resultant(&model, load)).sum();
    assert!((total + 40_000.0).abs() < 1.0e-8);
}

#[test]
fn isotropic_square_uses_equal_edge_loads() {
    let mut model = rectangular_floor(FloorSpanDirection::Isotropic);
    model.nodes[2].position.y = 4.0;
    model.nodes[3].position.y = 4.0;
    apply_floor_load(&mut model, 4).expect("square isotropic load");
    assert_eq!(model.member_loads.len(), 4);
    assert!(model.member_loads.iter().all(|load| {
        load.global_force_per_length_points.len() == 1
            && (load.global_force_per_length_points[0].fraction - 0.5).abs() < 1.0e-12
            && (load.global_force_per_length_points[0].force.z + 4000.0).abs() < 1.0e-9
    }));
    let total: f64 = model.member_loads.iter().map(|load| vertical_resultant(&model, load)).sum();
    assert!((total + 32_000.0).abs() < 1.0e-8);
}

#[test]
fn trapezoidal_floor_matches_exact_area_and_support_resultants() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    for position in [[0.0, 0.0, 3.0], [4.0, -2.0, 3.0], [4.0, 4.0, 3.0], [0.0, 2.0, 3.0]] {
        node(&mut model, position, Support::PINNED);
    }
    for (start, end) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
        member(&mut model, start, end, 0);
    }
    let master = node(&mut model, [2.0, 1.0, 3.0], Support::FREE);
    model.project.floors.push(FloorRecord {
        master,
        nodes: vec![0, 1, 2, 3],
        load_case: 0,
        pressure: -2000.0,
        span_direction: FloorSpanDirection::X,
        rotation: 0.0,
    });
    apply_floor_load(&mut model, master).expect("trapezoidal floor load");
    assert_eq!(model.member_loads.iter().map(|load| load.member).collect::<Vec<_>>(), [1, 3]);
    assert!(model.member_loads.iter().all(|load| (load.global_force_per_length.z + 4000.0).abs() < 1.0e-9));
    let total: f64 = model
        .member_loads
        .iter()
        .map(|load| {
            let member = &model.members[load.member];
            let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
            load.global_force_per_length.z * length
        })
        .sum();
    assert!((total + 32_000.0).abs() < 1.0e-8);
}

#[test]
fn rotated_rectangle_uses_its_local_span_axes() {
    let mut model = rectangular_floor(FloorSpanDirection::X);
    let angle = std::f64::consts::FRAC_PI_6;
    let (cosine, sine) = (angle.cos(), angle.sin());
    for node in &mut model.nodes {
        let point = node.position;
        node.position = V3::new(cosine * point.x - sine * point.y, sine * point.x + cosine * point.y, point.z);
    }
    model.project.floors[0].rotation = angle;
    apply_floor_load(&mut model, 4).expect("rotated floor load");
    assert_eq!(model.member_loads.len(), 2);
    assert_eq!(model.member_loads.iter().map(|load| load.member).collect::<Vec<_>>(), [1, 3]);
    assert!(model.member_loads.iter().all(|load| (load.global_force_per_length.z + 4000.0).abs() < 1.0e-8));
    let total: f64 = model
        .member_loads
        .iter()
        .map(|load| {
            let member = &model.members[load.member];
            let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
            load.global_force_per_length.z * length
        })
        .sum();
    assert!((total + 40_000.0).abs() < 1.0e-8);
}

#[test]
fn invalid_floor_does_not_change_existing_loads() {
    let mut model = rectangular_floor(FloorSpanDirection::X);
    apply_floor_load(&mut model, 4).expect("valid floor load");
    let before = model.clone();
    model.nodes[2].position.z += 1.0;
    assert!(apply_floor_load(&mut model, 4).is_err());
    assert_eq!(model.member_loads, before.member_loads);
}
