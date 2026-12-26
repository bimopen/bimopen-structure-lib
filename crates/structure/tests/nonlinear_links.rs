// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{
    AnalysisError, AnalysisModel, CyclicLinkData, LinkElement, NodeLoad, NonlinearLinkSettings, Support, UniaxialKind, V3, solve_cyclic_links,
    solve_nonlinear_links,
};
use common::node;

fn model(material: UniaxialKind, force: f64) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.project.uniaxial_materials[0].kind = material;
    model.project.uniaxial_materials[0].stiffness = 1000.0;
    model.project.uniaxial_materials[0].opening_gap = 0.1;
    model.project.uniaxial_materials[0].yield_deformation = 0.01;
    model.project.uniaxial_materials[0].yield_force = 100.0;
    model.project.uniaxial_materials[0].end_deformation = 0.03;
    model.project.uniaxial_materials[0].end_force = 160.0;
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support { ux: false, uy: true, uz: true, rx: true, ry: true, rz: true });
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(force, 0.0, 0.0), moment: V3::ZERO });
    model.links.push(LinkElement::default());
    model
}

#[test]
fn gap_link_beyond_hook_matches_closed_form() {
    let result = solve_nonlinear_links(&model(UniaxialKind::Gap, 100.0), &Default::default()).expect("nonlinear gap");
    assert!((result.results.displacements[1][0] - 0.2).abs() < 1.0e-8, "displacement={}", result.results.displacements[1][0]);
    assert!(result.iterations > 0);
    assert!(result.force_residual <= 1.0e-6);
}

#[test]
fn zero_force_gap_uses_parallel_spring_equilibrium() {
    let mut model = model(UniaxialKind::Gap, 50.0);
    model.nodes[1].springs[0] = 1000.0;
    let result = solve_nonlinear_links(&model, &Default::default()).expect("gap with parallel spring");
    assert!((result.results.displacements[1][0] - 0.05).abs() < 1.0e-7);
}

#[test]
fn bilinear_link_converges_to_second_branch() {
    let result = solve_nonlinear_links(&model(UniaxialKind::Bilinear, 130.0), &Default::default()).expect("bilinear link");
    assert!((result.results.displacements[1][0] - 0.02).abs() < 1.0e-9, "displacement={}", result.results.displacements[1][0]);
}

#[test]
fn elastic_links_return_directly_and_nonconvergence_is_reported() {
    let result = solve_nonlinear_links(&model(UniaxialKind::Elastic, 100.0), &Default::default()).expect("elastic link");
    assert_eq!(result.iterations, 0);
    assert!((result.results.displacements[1][0] - 0.1).abs() < 1.0e-10);
    let settings = NonlinearLinkSettings { displacement_tolerance: 1.0e-12, force_tolerance: 1.0e-12, max_iterations: 1, ..Default::default() };
    assert!(matches!(solve_nonlinear_links(&model(UniaxialKind::Bilinear, 130.0), &settings), Err(AnalysisError::NotConverged { .. })));
}

#[test]
fn cyclic_link_history_commits_plastic_state_at_each_step() {
    let model = model(UniaxialKind::Bilinear, 0.0);
    let data = CyclicLinkData::default();
    let history = [0.0, 0.02, 0.0, -0.02, 0.0];
    let result = solve_cyclic_links(&model, &data, &history, &Default::default()).expect("cyclic links");
    assert_eq!(result.steps.len(), history.len());
    let expected = [0.0, 130.0, -70.0, -130.0, 70.0];
    for (step, expected) in result.steps.iter().zip(expected) {
        assert!((step.control_displacement - step.prescribed_deformation).abs() < 1.0e-12);
        assert!((step.control_reaction - expected).abs() < 1.0e-7, "actual={}, expected={expected}", step.control_reaction);
    }
    assert!(result.steps[1].iterations > 0);
    assert!(result.steps[3].iterations > 0);
}

#[test]
fn cyclic_links_validate_history_and_control() {
    let model = model(UniaxialKind::Bilinear, 0.0);
    assert!(solve_cyclic_links(&model, &CyclicLinkData::default(), &[], &Default::default()).is_err());
    assert!(solve_cyclic_links(&model, &CyclicLinkData { control_dof: 6, ..Default::default() }, &[0.0], &Default::default()).is_err());
}
