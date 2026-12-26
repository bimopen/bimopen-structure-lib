// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{
    AnalysisError, AnalysisModel, Node, NodeFoundationData, NodeLoad, NonlinearFoundationData, NonlinearFoundationSettings, Support, V3,
    nonlinear_foundation_settlement, solve_nonlinear_foundations,
};

fn model(force: f64) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.nodes.push(Node {
        name: "N1".into(),
        position: V3::ZERO,
        support: Support { ux: true, uy: true, uz: false, rx: true, ry: true, rz: true },
        springs: [0.0; 6],
        mass: [0.0; 6],
    });
    model.node_loads.push(NodeLoad { case: 0, node: 0, force: V3::new(0.0, 0.0, force), moment: V3::ZERO });
    let nonlinear = NonlinearFoundationData { ultimate_force: 100_000.0, initial_stiffness: 1.0e6, ..Default::default() };
    model.node_foundations.insert(0, NodeFoundationData { nonlinear: Some(nonlinear), ..Default::default() });
    model
}

#[test]
fn nonlinear_foundation_solver_matches_inverse_duncan_chang() {
    let result = solve_nonlinear_foundations(&model(-30_000.0), &Default::default()).expect("nonlinear foundation");
    let expected = nonlinear_foundation_settlement(-30_000.0, 100_000.0, 1.0e6).expect("inverse response");
    assert!((result.results.displacements[0][2] - expected).abs() < 1.0e-9, "actual={}, expected={expected}", result.results.displacements[0][2]);
    // Independent value: F = -30 kN downwards, Qu = 100 kN, K = 1e6 N/m
    // s = F / (K (1 - |F|/Qu)) = -30 000 / 700 000 = -0.0428571 m (the signed form gave -0.0230769 m).
    assert!((result.results.displacements[0][2] + 0.04285714285714286).abs() < 1.0e-9);
    assert!(result.iterations > 0);
    assert!(result.force_residual <= 1.0e-6);
}

#[test]
fn elastic_node_returns_directly_and_invalid_nonlinear_data_is_rejected() {
    let mut elastic_model = model(-1_000.0);
    elastic_model.node_foundations.get_mut(&0).expect("assignment").nonlinear = None;
    elastic_model.nodes[0].springs[2] = 1000.0;
    let result = solve_nonlinear_foundations(&elastic_model, &Default::default()).expect("elastic foundation");
    assert_eq!(result.iterations, 0);
    assert!((result.results.displacements[0][2] + 1.0).abs() < 1.0e-12);
    let mut empty = model(0.0);
    empty.node_foundations.get_mut(&0).expect("assignment").nonlinear = Some(NonlinearFoundationData::default());
    assert!(matches!(solve_nonlinear_foundations(&empty, &Default::default()), Err(AnalysisError::InvalidProperties { .. })));
    let mut invalid = model(0.0);
    invalid.node_foundations.get_mut(&0).expect("assignment").nonlinear.as_mut().expect("nonlinear").dof = 6;
    assert!(matches!(solve_nonlinear_foundations(&invalid, &Default::default()), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn nonlinear_foundation_reports_nonconvergence() {
    let settings = NonlinearFoundationSettings { displacement_tolerance: 1.0e-12, force_tolerance: 1.0e-12, max_iterations: 1, ..Default::default() };
    assert!(matches!(solve_nonlinear_foundations(&model(-30_000.0), &settings), Err(AnalysisError::NotConverged { .. })));
}
