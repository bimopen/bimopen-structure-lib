// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Triangular and quadrilateral shells against constant fields and the classical plate solutions.
//! With w upwards, zero transverse shear means θx = w,y and θy = −w,x, and M11 = −D(w,xx + ν·w,yy).
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, Material, NodeLoad, Shell, ShellEdgeLoad, Support, SupportSettlement, SurfaceLoad, shell_nodal_forces_from_displacements, solve,
};
use common::{close, node};
use std::f64::consts::PI;

const E: f64 = 30.0e9;
const NU: f64 = 0.2;
const T: f64 = 0.20;
const RIGIDITY: f64 = E * T * T * T / (12.0 * (1.0 - NU * NU));

fn empty() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: E, poisson: NU, ..Material::concrete("Concrete") });
    model
}

fn shell(model: &mut AnalysisModel, nodes: Vec<usize>) {
    model.shells.push(Shell { name: format!("S{}", model.shells.len()), nodes, material: 0, thickness: T, foundation: None });
}

/// A 3 × 2 m rectangle around one free node off its centre, as triangles or irregular quadrilaterals.
fn patch(triangles: bool, field: impl Fn(f64, f64) -> [f64; 6]) -> AnalysisModel {
    let mut model = empty();
    let mut points = vec![(0.0, 0.0), (3.0, 0.0), (3.0, 2.0), (0.0, 2.0), (1.3, 0.8)];
    if !triangles {
        points.extend([(1.7, 0.0), (3.0, 1.1), (1.2, 2.0), (0.0, 0.9)]);
    }
    for (index, (x, y)) in points.into_iter().enumerate() {
        let inner = index == 4;
        node(&mut model, [x, y, 0.0], if inner { Support::FREE } else { Support::FIXED });
        if !inner {
            model.support_settlements.push(SupportSettlement { case: 0, node: index, displacement: field(x, y) });
        }
    }
    let shells = if triangles {
        vec![vec![0, 1, 4], vec![1, 2, 4], vec![2, 3, 4], vec![3, 0, 4]]
    } else {
        vec![vec![0, 5, 4, 8], vec![5, 1, 6, 4], vec![4, 6, 2, 7], vec![8, 4, 7, 3]]
    };
    for nodes in shells {
        shell(&mut model, nodes);
    }
    model
}

#[test]
fn a_constant_curvature_passes_through_an_irregular_patch() {
    let (a, b, c) = (0.002, -0.001, 0.0015);
    // w = a·x²/2 + b·y²/2 + c·x·y.
    let field = |x: f64, y: f64| [0.0, 0.0, a * x * x / 2.0 + b * y * y / 2.0 + c * x * y, b * y + c * x, -(a * x + c * y), 0.0];
    let expected = [RIGIDITY * (a + NU * b), RIGIDITY * (b + NU * a), RIGIDITY * (1.0 - NU) * c];
    for triangles in [true, false] {
        let model = patch(triangles, field);
        let results = solve(&model, &Default::default()).expect("bending patch");
        let inner = model.nodes[4].position;
        for (moved, exact) in results.displacements[4].into_iter().zip(field(inner.x, inner.y)) {
            assert!((moved - exact).abs() < 1.0e-9, "triangles={triangles}: {moved} against {exact}");
        }
        for (shell, result) in model.shells.iter().zip(&results.shells) {
            let edge = model.nodes[shell.nodes[1]].position - model.nodes[shell.nodes[0]].position;
            let (cos, sin) = (edge.x / edge.len(), edge.y / edge.len());
            // The moments about the shell's own axes, turned back to the global ones.
            let [m11, m22, m12] = result.plate_moments;
            let global = [
                m11 * cos * cos + m22 * sin * sin - 2.0 * m12 * sin * cos,
                m11 * sin * sin + m22 * cos * cos + 2.0 * m12 * sin * cos,
                (m11 - m22) * sin * cos + m12 * (cos * cos - sin * sin),
            ];
            for (moment, expected) in global.into_iter().zip(expected) {
                close(moment, expected, 1.0e-6);
            }
            assert!(result.transverse_shear.iter().all(|shear| shear.abs() < 1.0), "{:?}", result.transverse_shear);
        }
    }
}

#[test]
fn a_constant_membrane_strain_passes_through_an_irregular_patch() {
    let (exx, eyy, shear) = (1.0e-4, -2.0e-4, 1.5e-4);
    let field = |x: f64, y: f64| [exx * x + shear / 2.0 * y, eyy * y + shear / 2.0 * x, 0.0, 0.0, 0.0, 0.0];
    let factor = E * T / (1.0 - NU * NU);
    for triangles in [true, false] {
        let model = patch(triangles, field);
        let results = solve(&model, &Default::default()).expect("membrane patch");
        let inner = model.nodes[4].position;
        for (moved, exact) in results.displacements[4].into_iter().zip(field(inner.x, inner.y)) {
            assert!((moved - exact).abs() < 1.0e-10, "triangles={triangles}: {moved} against {exact}");
        }
        // The trace does not depend on the shell's axes.
        for result in &results.shells {
            close(result.membrane_forces[0] + result.membrane_forces[1], factor * (1.0 + NU) * (exx + eyy), 1.0e-6);
        }
    }
}

#[test]
fn a_rigid_motion_costs_no_force() {
    let (move_by, turn) = (V3::new(0.01, -0.02, 0.03), V3::new(0.001, 0.002, -0.003));
    for nodes in [vec![0, 1, 2], vec![0, 1, 2, 3]] {
        let mut model = empty();
        // In a leaning plane: the third and fourth points are on 0.8·y, 0.6·y.
        for (x, y) in [(0.0, 0.0), (2.0, 0.0), (2.4, 1.5), (0.3, 1.2)] {
            node(&mut model, [x, y * 0.8, y * 0.6], Support::FIXED);
        }
        shell(&mut model, nodes);
        let displacements: Vec<[f64; 6]> = model
            .nodes
            .iter()
            .map(|node| {
                let moved = move_by + turn.cross(node.position);
                [moved.x, moved.y, moved.z, turn.x, turn.y, turn.z]
            })
            .collect();
        let forces = shell_nodal_forces_from_displacements(&model, &displacements).expect("rigid motion");
        // Against E·t·u, the scale of the forces of a true strain of the same size.
        let scale = E * T * 0.01;
        assert!(forces.iter().flatten().all(|force| force.abs() < 1.0e-9 * scale), "{forces:?}");
    }
}

/// A rectangle meshed by `cells` × `rows` pairs of triangles with alternating diagonals.
fn triangles(size: [f64; 2], cells: usize, rows: usize, support: impl Fn(f64, f64) -> Support) -> AnalysisModel {
    let mut model = empty();
    for row in 0..=rows {
        for column in 0..=cells {
            let (x, y) = (size[0] * column as f64 / cells as f64, size[1] * row as f64 / rows as f64);
            node(&mut model, [x, y, 0.0], support(x, y));
        }
    }
    for row in 0..rows {
        for column in 0..cells {
            let a = row * (cells + 1) + column;
            let (b, c, d) = (a + 1, a + cells + 2, a + cells + 1);
            let pair = if (row + column) % 2 == 0 { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] };
            for nodes in pair {
                shell(&mut model, nodes.to_vec());
            }
        }
    }
    model
}

#[test]
fn a_triangulated_cantilever_strip_deflects_as_the_beam_formula_says() {
    let bending = Support { ux: true, uy: true, rz: true, ..Support::FREE };
    let mut model = triangles([4.0, 1.0], 16, 4, |x, _| if x == 0.0 { Support::FIXED } else { bending });
    model.materials[0].poisson = 0.0;
    let tip: Vec<usize> = (0..model.nodes.len()).filter(|node| model.nodes[*node].position.x == 4.0).collect();
    for &node in &tip {
        let edge = model.nodes[node].position.y == 0.0 || model.nodes[node].position.y == 1.0;
        let share = if edge { 0.125 } else { 0.25 };
        model.node_loads.push(NodeLoad { case: 0, node, force: V3::new(0.0, 0.0, -10_000.0 * share), moment: V3::ZERO });
    }
    let results = solve(&model, &Default::default()).expect("cantilever strip");
    // P·L³/3EI + P·L/(5/6·G·A).
    let inertia = T * T * T / 12.0;
    let expected = 10_000.0 * 64.0 / (3.0 * E * inertia) + 10_000.0 * 4.0 / (E / 2.0 * T * 5.0 / 6.0);
    for node in tip {
        close(-results.displacements[node][2], expected, 0.02);
    }
}

#[test]
fn a_triangulated_simply_supported_slab_follows_the_navier_series() {
    let (side, load) = (6.0, 5_000.0);
    let mut model = triangles([side, side], 16, 16, |x, y| {
        let edge = x == 0.0 || y == 0.0 || x == side || y == side;
        Support { ux: true, uy: true, rz: true, uz: edge, ..Support::FREE }
    });
    for shell in 0..model.shells.len() {
        model.surface_loads.push(SurfaceLoad { case: 0, shell, pressure: load, direction: Some(V3::new(0.0, 0.0, -1.0)) });
    }
    let results = solve(&model, &Default::default()).expect("simply supported slab");
    // w = 16q·a⁴/(π⁶D)·ΣΣ s/(mn·k²), Mx = 16q·a²/π⁴·ΣΣ (m² + ν·n²)·s/(mn·k²), k = m² + n², odd terms.
    let series = |x: f64, y: f64, moment: bool| {
        let mut sum = 0.0;
        for m in (1..60).step_by(2).map(f64::from) {
            for n in (1..60).step_by(2).map(f64::from) {
                let weight = if moment { m * m + NU * n * n } else { 1.0 };
                sum += weight * (m * PI * x / side).sin() * (n * PI * y / side).sin() / (m * n * (m * m + n * n).powi(2));
            }
        }
        sum
    };
    let centre = (0..model.nodes.len()).find(|node| model.nodes[*node].position == V3::new(3.0, 3.0, 0.0)).expect("centre node");
    let deflection = 16.0 * load * side.powi(4) / (PI.powi(6) * RIGIDITY) * series(3.0, 3.0, false);
    // The thick plate adds a little shear deflection.
    let ratio = -results.displacements[centre][2] / deflection;
    assert!((0.98..1.03).contains(&ratio), "{ratio}");
    let mut checked = 0;
    for (shell, result) in model.shells.iter().zip(&results.shells) {
        let mean = shell.nodes.iter().map(|node| model.nodes[*node].position).fold(V3::ZERO, |sum, point| sum + point * (1.0 / 3.0));
        if (mean.x - 3.0).abs() < 1.0 && (mean.y - 3.0).abs() < 1.0 {
            // The sum of the two moments does not depend on the shell's axes.
            let sum = 16.0 * load * side * side / PI.powi(4) * (series(mean.x, mean.y, true) + series(mean.y, mean.x, true));
            close(result.plate_moments[0] + result.plate_moments[1], sum, 0.05);
            checked += 1;
        }
    }
    assert!(checked > 20);
}

#[test]
fn a_global_edge_load_on_an_upright_triangle_keeps_its_direction() {
    let mut model = empty();
    for (x, z) in [(0.0, 0.0), (2.0, 0.0), (0.0, 1.5)] {
        node(&mut model, [x, 0.0, z], Support::FIXED);
    }
    shell(&mut model, vec![0, 1, 2]);
    let force = V3::new(0.0, 0.0, -12_000.0);
    model.shell_edge_loads.push(ShellEdgeLoad { case: 0, shell: 0, edge: 0, global_start: force, global_end: force, local_start: V3::ZERO, local_end: None });
    let results = solve(&model, &Default::default()).expect("upright triangle");
    for node in 0..2 {
        close(results.reactions[node][2], 12_000.0, 1.0e-9);
        assert!(results.reactions[node][0].abs() < 1.0e-6 && results.reactions[node][1].abs() < 1.0e-6);
    }
}
