// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisModel, Material, ResponseSpectrum, Section, Settings, Shell, SpectrumPoint, Support, solve_response_spectrum};
use common::{member, node};

fn model(quad: bool) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::concrete("Concrete"));
    let free_vertical = Support { ux: true, uy: true, uz: false, rx: true, ry: true, rz: true };
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 1.0, 0.0], if quad { free_vertical } else { Support::FIXED });
    if quad {
        node(&mut model, [0.0, 1.0, 0.0], Support::FIXED);
        model.sections.push(Section::rectangular("Rectangle", 0.3, 0.5));
        member(&mut model, 0, 1, 0);
    } else {
        model.nodes[2].position = bimopen_structure::V3::new(0.0, 1.0, 0.0);
        model.nodes[2].support = free_vertical;
    }
    model.shells.push(Shell { name: "Shell".into(), nodes: (0..model.nodes.len()).collect(), material: 0, thickness: 0.1, foundation: None });
    model.nodes[2].springs[2] = 1000.0;
    model
}

fn spectrum() -> ResponseSpectrum {
    ResponseSpectrum {
        points: vec![SpectrumPoint { period: 1.0, pseudo_acceleration: 100.0 }, SpectrumPoint { period: 2.0, pseudo_acceleration: 100.0 }],
        damping_ratio: 0.05,
    }
}

#[test]
fn triangular_shell_spectrum_forces_match_constitutive_law() {
    let model = model(false);
    let result = solve_response_spectrum(&model, 1, &spectrum(), 0.05, &Settings::default()).expect("triangular shell spectrum");
    let displacement = result.combined[2][2][2];
    let expected = model.materials[0].shear_modulus() * 0.1 * 5.0 / 6.0 * displacement;
    let shell = &result.shell_responses[2][0];
    assert!(shell.membrane_forces.iter().all(|value| value.abs() < 1.0e-8));
    assert!(shell.plate_moments.iter().all(|value| value.abs() < 1.0e-8));
    assert!(shell.transverse_shear[0].abs() < 1.0e-8);
    assert!((shell.transverse_shear[1] - expected).abs() / expected < 1.0e-8);
}

#[test]
fn quadrilateral_shell_spectrum_forces_match_constitutive_law() {
    let model = model(true);
    let result = solve_response_spectrum(&model, 1, &spectrum(), 0.05, &Settings::default()).expect("quadrilateral shell spectrum");
    let displacement = result.combined[2][2][2];
    let expected = model.materials[0].shear_modulus() * 0.1 * 5.0 / 6.0 * displacement / 2.0;
    assert_eq!(result.member_responses[2].len(), 1);
    assert_eq!(result.shell_responses[2].len(), 1);
    let shell = &result.shell_responses[2][0];
    assert!(shell.membrane_forces.iter().all(|value| value.abs() < 1.0e-8));
    assert!(shell.plate_moments.iter().all(|value| value.abs() < 1.0e-8));
    for value in shell.transverse_shear {
        assert!((value - expected).abs() / expected < 1.0e-8);
    }
}

#[test]
fn shell_base_shear_includes_supported_nodal_internal_forces() {
    let mut model = model(true);
    model.nodes[2].support = Support { ux: false, uy: true, uz: true, rx: true, ry: true, rz: true };
    model.nodes[2].springs = [1000.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let result = solve_response_spectrum(&model, 1, &spectrum(), 0.05, &Settings::default()).expect("shell base shear");
    let nodal = bimopen_structure::shell_nodal_forces_from_displacements(&model, &result.combined[0]).expect("shell nodal forces");
    // The shell's nodal forces are self-equilibrated, so the reactions at the restrained nodes 0, 1, 3
    // sum to −F_shell(node 2); the spring at node 2 adds the reaction −k_s·u. The base shear is
    // therefore V = −(F_shell(2) + k_s·u): both the shell and the spring resist the motion and add up.
    // The combined base shear is a CQC magnitude (NTC 2018 §7.3.3.1), torsion = 0.05·Ly·|V|, Ly = 1 m.
    let base_shear = (nodal[2][0] + 1000.0 * result.combined[0][2][0]).abs();
    assert!(base_shear > nodal[2][0].abs());
    assert!((result.accidental_torsion[0] - 0.05 * base_shear).abs() / base_shear < 1.0e-8);
    assert!(result.accidental_torsion[1].abs() < 1.0e-8);
}
