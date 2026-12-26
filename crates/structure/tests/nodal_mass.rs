// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisError, AnalysisModel, Material, Section, Settings, Support, solve_modal};
use common::{member, node};

fn axial_model() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material { elastic_modulus: 3000.0, density: 0.0, ..Material::steel("Test") });
    model.sections.push(Section { name: "Axial".into(), area: 1.0, iy: 1.0, iz: 1.0, it: 1.0, ..Default::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 0.0, 3.0], Support { ux: true, uy: true, uz: false, rx: true, ry: true, rz: true });
    member(&mut model, 0, 1, 0);
    model
}

#[test]
fn nodal_mass_controls_single_axial_mode_and_participation() {
    let mut model = axial_model();
    model.nodes[1].mass[2] = 1.0;
    let result = solve_modal(&model, 1, &Settings::default()).expect("nodal mass mode");
    let expected = 3000.0 / 3.0;
    assert!((result.modes[0].angular_frequency.powi(2) - expected).abs() / expected < 1.0e-7);
    assert!((result.modes[0].participation[2] - 1.0).abs() < 1.0e-12);
}

#[test]
fn nodal_mass_adds_to_consistent_member_mass() {
    let mut model = axial_model();
    model.materials[0].elastic_modulus = 210.0e9;
    model.materials[0].density = 7850.0;
    model.sections[0].area = 0.01;
    model.nodes[1].mass[2] = 1.0;
    let result = solve_modal(&model, 1, &Settings::default()).expect("combined mass mode");
    let member_mass = 7850.0 * 0.01 * 3.0 / 3.0;
    let expected = 700.0e6 / (member_mass + 1.0);
    assert!(
        (result.modes[0].angular_frequency.powi(2) - expected).abs() / expected < 1.0e-7,
        "actual={} expected={expected}",
        result.modes[0].angular_frequency.powi(2)
    );
}

#[test]
fn nodal_rotary_inertia_controls_torsional_mode() {
    let mut model = axial_model();
    model.nodes[1].support = Support { ux: true, uy: true, uz: true, rx: true, ry: true, rz: false };
    model.nodes[1].mass[5] = 2.0;
    let result = solve_modal(&model, 1, &Settings::default()).expect("rotary inertia mode");
    let shear_modulus = 3000.0 / (2.0 * 1.3);
    let expected = shear_modulus / 3.0 / 2.0;
    assert!((result.modes[0].angular_frequency.powi(2) - expected).abs() / expected < 1.0e-7);
}

#[test]
fn negative_nodal_mass_returns_a_typed_error() {
    let mut model = axial_model();
    model.nodes[1].mass[2] = -1.0;
    assert!(matches!(solve_modal(&model, 1, &Settings::default()), Err(AnalysisError::InvalidProperties { .. })));
}
