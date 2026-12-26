// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisError, AnalysisModel, FloorRecord, FloorSpanDirection, NodeLoad, Section, Support, V3, solve};
use common::{member, node};

#[test]
fn unrestrained_model_returns_a_typed_error() {
    let mut model = AnalysisModel::default();
    model.sections.push(Section::rectangular("Rectangle", 0.2, 0.4));
    node(&mut model, [0.0, 0.0, 0.0], Support::FREE);
    node(&mut model, [1.0, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    let error = solve(&model, &Default::default()).expect_err("unrestrained model must be rejected");
    assert_eq!(error, AnalysisError::Unrestrained);
}

#[test]
fn unconnected_node_reports_the_singular_global_dof() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangle", 0.2, 0.4));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [2.0, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.node_loads.push(NodeLoad { case: 0, node: 2, force: V3::new(0.0, 0.0, 1000.0), moment: V3::ZERO });
    let error = solve(&model, &Default::default()).expect_err("unconnected loaded node must be rejected");
    assert_eq!(error, AnalysisError::Singular { dof: 12 });
    let message = error.message();
    assert!(message.contains("3,") && message.ends_with("ux"), "{message}");
}

#[test]
fn isolated_floor_master_is_nonstructural_only_without_model_data() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangle", 0.2, 0.4));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.5, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.project.floors.push(FloorRecord { master: 2, nodes: vec![0, 1], load_case: 0, pressure: 0.0, span_direction: FloorSpanDirection::X, rotation: 0.0 });
    let results = solve(&model, &Default::default()).expect("isolated floor master is excluded");
    assert_eq!(results.displacements[2], [0.0; 6]);
    assert_eq!(results.reactions[2], [0.0; 6]);

    let mut connected = model.clone();
    member(&mut connected, 1, 2, 0);
    assert!(!connected.is_nonstructural_floor_master(2));
    solve(&connected, &Default::default()).expect("connected floor master remains structural");

    model.node_loads.push(NodeLoad { case: 0, node: 2, force: V3::new(0.0, 0.0, 1000.0), moment: V3::ZERO });
    assert!(!model.is_nonstructural_floor_master(2));
    assert!(matches!(solve(&model, &Default::default()), Err(AnalysisError::Singular { .. })));
}
