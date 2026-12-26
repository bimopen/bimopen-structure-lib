// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Heated shells: held in their plane N = −E·t·α·ΔT/(1 − ν), left free they stretch by α·ΔT with no force.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{AnalysisModel, Material, Shell, ShellThermalLoad, Support, solve};
use common::{close, node};

const E: f64 = 30.0e9;
const NU: f64 = 0.2;
const T: f64 = 0.20;
const ALPHA: f64 = 1.0e-5;
const HEAT: f64 = 25.0;

/// A 2 × 1.5 m plate in a plane that leans about X, as one quadrilateral or two triangles.
fn plate(triangles: bool, support: impl Fn(usize) -> Support) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: E, poisson: NU, thermal_expansion: ALPHA, ..Material::concrete("Concrete") });
    // A node no shell uses, so that a shell's nodes are not the model's first ones.
    node(&mut model, [9.0, 9.0, 9.0], Support::FIXED);
    let (cos, sin) = (0.8, 0.6);
    for (index, (x, y)) in [(0.0, 0.0), (2.0, 0.0), (2.0, 1.5), (0.0, 1.5)].into_iter().enumerate() {
        node(&mut model, [x, y * cos, y * sin], support(index));
    }
    let shells = if triangles { vec![vec![1, 2, 3], vec![1, 3, 4]] } else { vec![vec![1, 2, 3, 4]] };
    for (shell, nodes) in shells.into_iter().enumerate() {
        model.shells.push(Shell { name: format!("S{shell}"), nodes, material: 0, thickness: T, foundation: None });
        model.shell_thermal_loads.push(ShellThermalLoad { case: 0, shell, uniform: HEAT });
    }
    model
}

#[test]
fn a_held_plate_is_compressed_by_the_whole_biaxial_resultant() {
    let expected = -E * T * ALPHA * HEAT / (1.0 - NU);
    for triangles in [false, true] {
        let model = plate(triangles, |_| Support::FIXED);
        let results = solve(&model, &Default::default()).expect("held plate");
        for shell in &results.shells {
            close(shell.membrane_forces[0], expected, 1.0e-9);
            close(shell.membrane_forces[1], expected, 1.0e-9);
            assert!(shell.membrane_forces[2].abs() < 1.0e-6 * expected.abs());
        }
        // On half the 1.5 m edge at x = 0 the support pushes along +X, against the stretching.
        close(results.reactions[1][0], -expected * 1.5 / 2.0, 1.0e-9);
        close(results.reactions[2][0], expected * 1.5 / 2.0, 1.0e-9);
        let along = V3::new(0.0, 0.8, 0.6);
        let push = results.reactions[1];
        close(push[1] * along.y + push[2] * along.z, -expected * 2.0 / 2.0, 1.0e-9);
    }
}

#[test]
fn a_free_plate_stretches_without_any_force() {
    let turning = Support { rx: true, ry: true, rz: true, ..Support::FREE };
    for triangles in [false, true] {
        // Statically determinate: node 1 pinned, node 2 on a line along X, node 4 kept in X.
        let model = plate(triangles, |index| match index {
            0 => Support::FIXED,
            1 => Support { uy: true, uz: true, ..turning },
            3 => Support { ux: true, ..turning },
            _ => turning,
        });
        let results = solve(&model, &Default::default()).expect("free plate");
        let stretch = ALPHA * HEAT;
        close(results.displacements[2][0], 2.0 * stretch, 1.0e-6);
        close(results.displacements[3][0], 2.0 * stretch, 1.0e-6);
        close(results.displacements[3][1], 1.5 * 0.8 * stretch, 1.0e-6);
        close(results.displacements[3][2], 1.5 * 0.6 * stretch, 1.0e-6);
        let held = E * T * stretch / (1.0 - NU);
        for shell in &results.shells {
            assert!(shell.membrane_forces.iter().all(|force| force.abs() < 1.0e-6 * held), "{:?}", shell.membrane_forces);
        }
    }
}
