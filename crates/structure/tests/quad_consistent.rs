// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisModel, ElasticFoundation, Material, NodeLoad, Shell, ShellThermalLoad, Support, SurfaceLoad, V3, solve};
use common::{close, node};

fn model(free_vertical: bool) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, density: 2500.0, ..Material::default() });
    let free = Support { ux: true, uy: true, uz: false, rx: true, ry: true, rz: true };
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [2.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [2.5, 1.0, 0.0], if free_vertical { free } else { Support::FIXED });
    node(&mut model, [0.0, 1.0, 0.0], Support::FIXED);
    model.shells.push(Shell { name: "Skewed Q4".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.2, foundation: None });
    model
}

fn shape_integrals() -> ([f64; 4], f64) {
    let coordinates = [[0.0, 0.0], [2.0, 0.0], [2.5, 1.0], [0.0, 1.0]];
    let mut shares = [0.0; 4];
    let mut second = 0.0;
    let weight = 1.0 / 3.0_f64.sqrt();
    for (xi, eta) in [(-weight, -weight), (weight, -weight), (weight, weight), (-weight, weight)] {
        let shape = [(1.0 - xi) * (1.0 - eta) / 4.0, (1.0 + xi) * (1.0 - eta) / 4.0, (1.0 + xi) * (1.0 + eta) / 4.0, (1.0 - xi) * (1.0 + eta) / 4.0];
        let d_xi = [-(1.0 - eta) / 4.0, (1.0 - eta) / 4.0, (1.0 + eta) / 4.0, -(1.0 + eta) / 4.0];
        let d_eta = [-(1.0 - xi) / 4.0, -(1.0 + xi) / 4.0, (1.0 + xi) / 4.0, (1.0 - xi) / 4.0];
        let mut j = [[0.0; 2]; 2];
        for node in 0..4 {
            j[0][0] += coordinates[node][0] * d_xi[node];
            j[0][1] += coordinates[node][1] * d_xi[node];
            j[1][0] += coordinates[node][0] * d_eta[node];
            j[1][1] += coordinates[node][1] * d_eta[node];
        }
        let determinant = j[0][0] * j[1][1] - j[0][1] * j[1][0];
        for node in 0..4 {
            shares[node] += shape[node] * determinant;
        }
        second += shape[2].powi(2) * determinant;
    }
    close(shares.iter().sum::<f64>(), 2.25, 1.0e-12);
    (shares, second)
}

#[test]
fn quadrilateral_pressure_uses_consistent_shape_loads() {
    let mut model = model(false);
    model.surface_loads.push(SurfaceLoad { case: 0, shell: 0, pressure: -1000.0, ..Default::default() });
    let result = solve(&model, &Default::default()).expect("skewed Q4 pressure");
    let (shares, _) = shape_integrals();
    for (reaction, share) in result.reactions.iter().zip(shares) {
        close(reaction[2], 1000.0 * share, 1.0e-9);
    }
}

#[test]
fn quadrilateral_explicit_direction_applies_global_force() {
    let mut model = model(false);
    model.surface_loads.push(SurfaceLoad { case: 0, shell: 0, pressure: 1000.0, direction: Some(V3::new(2.0, 0.0, 0.0)) });
    let result = solve(&model, &Default::default()).expect("global X pressure");
    let (shares, _) = shape_integrals();
    for (reaction, share) in result.reactions.iter().zip(shares) {
        close(reaction[0], -1000.0 * share, 1.0e-9);
        close(reaction[2], 0.0, 1.0e-9);
    }
}

#[test]
fn quadrilateral_self_weight_uses_consistent_shape_loads() {
    let mut model = model(false);
    model.load_cases[0].self_weight_factor = 1.0;
    let result = solve(&model, &Default::default()).expect("skewed Q4 self weight");
    let (shares, _) = shape_integrals();
    for (reaction, share) in result.reactions.iter().zip(shares) {
        close(reaction[2], 9.81 * 2500.0 * 0.2 * share, 1.0e-9);
    }
}

#[test]
fn quadrilateral_foundation_uses_consistent_shape_springs() {
    let mut model = model(true);
    model.node_loads.push(NodeLoad { case: 0, node: 2, force: V3::new(0.0, 0.0, 1000.0), moment: V3::ZERO });
    let elastic = solve(&model, &Default::default()).expect("Q4 without foundation");
    let stiffness = 1000.0 / elastic.displacements[2][2];
    let (_, second) = shape_integrals();
    model.shells[0].foundation =
        Some(ElasticFoundation { normal_modulus: 2.0e6, tangent_modulus: 0.0, contact_width: 1.0, contact_height: 0.0, ..Default::default() });
    let result = solve(&model, &Default::default()).expect("Q4 with consistent foundation");
    let expected = 1000.0 / (stiffness + 2.0e6 * second);
    close(result.displacements[2][2], expected, 1.0e-8);
}

#[test]
fn quadrilateral_temperature_uses_gauss_jacobian_weights() {
    let mut model = model(false);
    model.shell_thermal_loads.push(ShellThermalLoad { case: 0, shell: 0, uniform: 10.0 });
    let result = solve(&model, &Default::default()).expect("skewed Q4 temperature");
    let coordinates = [[0.0, 0.0], [2.0, 0.0], [2.5, 1.0], [0.0, 1.0]];
    let mut expected = [[0.0; 2]; 4];
    let weight = 1.0 / 3.0_f64.sqrt();
    for (xi, eta) in [(-weight, -weight), (weight, -weight), (weight, weight), (-weight, weight)] {
        let d_xi = [-(1.0 - eta) / 4.0, (1.0 - eta) / 4.0, (1.0 + eta) / 4.0, -(1.0 + eta) / 4.0];
        let d_eta = [-(1.0 - xi) / 4.0, -(1.0 + xi) / 4.0, (1.0 + xi) / 4.0, (1.0 - xi) / 4.0];
        let mut j = [[0.0; 2]; 2];
        for node in 0..4 {
            j[0][0] += coordinates[node][0] * d_xi[node];
            j[0][1] += coordinates[node][1] * d_xi[node];
            j[1][0] += coordinates[node][0] * d_eta[node];
            j[1][1] += coordinates[node][1] * d_eta[node];
        }
        let determinant = j[0][0] * j[1][1] - j[0][1] * j[1][0];
        for node in 0..4 {
            let dx = (j[1][1] * d_xi[node] - j[0][1] * d_eta[node]) / determinant;
            let dy = (-j[1][0] * d_xi[node] + j[0][0] * d_eta[node]) / determinant;
            expected[node][0] += 30.0e9 * 0.2 * 1.0e-5 * 10.0 * dx * determinant;
            expected[node][1] += 30.0e9 * 0.2 * 1.0e-5 * 10.0 * dy * determinant;
        }
    }
    for (reaction, expected) in result.reactions.iter().zip(expected) {
        for (found, expected) in reaction.iter().zip(expected) {
            close(*found, -expected, 1.0e-9);
        }
    }
}
