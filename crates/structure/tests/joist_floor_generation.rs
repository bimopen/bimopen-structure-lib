// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{
    AnalysisModel, FloorRecord, FloorSpanDirection, JoistFloorData, JoistFloorGenerationInput, Material, Support, generate_joist_floor, solve,
};
use common::node;

fn model(direction: FloorSpanDirection) -> (AnalysisModel, JoistFloorGenerationInput) {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::steel("Steel"));
    model.load_cases[0].self_weight_factor = 0.0;
    for point in [[0.0, 0.0, 3.0], [4.0, 0.0, 3.0], [4.0, 5.0, 3.0], [0.0, 5.0, 3.0]] {
        node(&mut model, point, Support::FIXED);
    }
    let master = node(&mut model, [2.0, 2.5, 3.0], Support::FIXED);
    let joists = JoistFloorData {
        block_height: 0.20,
        block_width: 0.40,
        joist_width: 0.10,
        joist_spacing: 0.50,
        topping_thickness: 0.05,
        concrete_density: 2400.0,
        ..Default::default()
    };
    let input = JoistFloorGenerationInput {
        floor: FloorRecord { master, nodes: vec![0, 1, 2, 3], load_case: 0, pressure: -2_000.0, span_direction: direction, rotation: 0.0 },
        joists,
        material: 0,
    };
    (model, input)
}

#[test]
fn generated_joists_are_real_solvable_members_with_exact_load_resultant() {
    let (mut model, input) = model(FloorSpanDirection::X);
    let generated = generate_joist_floor(&mut model, &input).expect("joist generation");
    assert_eq!(generated.joist_count, 10);
    assert_eq!(generated.members.len(), 10);
    assert_eq!(model.sections[generated.section].area, 0.025);
    assert!(model.member_loads.iter().all(|load| (load.global_force_per_length.z + 1_000.0).abs() < 1.0e-12));
    assert!((generated.total_line_load + 40_000.0).abs() < 1.0e-9);
    let solved = solve(&model, &Default::default()).expect("solve simply supported joists");
    let reaction = solved.reactions.iter().map(|reaction| reaction[2]).sum::<f64>();
    assert!((reaction - 40_000.0).abs() < 1.0e-6, "reaction={reaction}");
    assert!(solved.displacements.iter().flatten().all(|value| value.is_finite()));
}

#[test]
fn generation_respects_y_direction_and_rejects_invalid_input_transactionally() {
    let (mut y_model, y_input) = model(FloorSpanDirection::Y);
    let generated = generate_joist_floor(&mut y_model, &y_input).expect("Y joists");
    assert_eq!(generated.joist_count, 8);
    assert!((generated.total_line_load + 40_000.0).abs() < 1.0e-9);
    let (mut model, mut input) = model(FloorSpanDirection::X);
    input.floor.span_direction = FloorSpanDirection::Isotropic;
    let before = model.clone();
    assert!(generate_joist_floor(&mut model, &input).is_err());
    assert_eq!(model, before);
}
