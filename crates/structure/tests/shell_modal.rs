// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisModel, Material, NodeLoad, Settings, Shell, Support, V3, solve, solve_modal};
use common::node;

fn model(quad: bool) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::concrete("Concrete"));
    let supports = [Support::FIXED, Support::FIXED, Support { ux: true, uy: true, uz: false, rx: true, ry: true, rz: true }, Support::FIXED];
    node(&mut model, [0.0, 0.0, 0.0], supports[0]);
    node(&mut model, [1.0, 0.0, 0.0], supports[1]);
    node(&mut model, [1.0, 1.0, 0.0], supports[2]);
    if quad {
        node(&mut model, [0.0, 1.0, 0.0], supports[3]);
    }
    model.shells.push(Shell { name: "Shell".into(), nodes: (0..model.nodes.len()).collect(), material: 0, thickness: 0.1, foundation: None });
    model.nodes[2].springs[2] = 1000.0;
    model.node_loads.push(NodeLoad { case: 0, node: 2, force: V3::new(0.0, 0.0, 1.0), moment: V3::ZERO });
    model
}

#[test]
fn triangular_shell_mass_matches_static_stiffness_and_participation() {
    let model = model(false);
    let static_result = solve(&model, &Settings::default()).expect("stable static shell solution");
    let displacement = static_result.displacements[2][2];
    let mass = 2500.0 * 0.1 * 0.5 / 6.0;
    let expected = 1.0 / (displacement * mass);
    let result = solve_modal(&model, 1, &Settings::default()).expect("triangular shell mode");
    assert!((result.modes[0].angular_frequency.powi(2) - expected).abs() / expected < 1.0e-6);
    assert!((result.modes[0].participation[2] - 1.0 / 6.0).abs() < 1.0e-8);
}

#[test]
fn quadrilateral_shell_mass_matches_static_stiffness_and_participation() {
    let model = model(true);
    let static_result = solve(&model, &Settings::default()).expect("stable static quad solution");
    let displacement = static_result.displacements[2][2];
    let mass = 2500.0 * 0.1 * 1.0 / 9.0;
    let expected = 1.0 / (displacement * mass);
    let result = solve_modal(&model, 1, &Settings::default()).expect("quadrilateral shell mode");
    assert!((result.modes[0].angular_frequency.powi(2) - expected).abs() / expected < 1.0e-6);
    assert!((result.modes[0].participation[2] - 1.0 / 9.0).abs() < 1.0e-8, "participation={}", result.modes[0].participation[2]);
}
