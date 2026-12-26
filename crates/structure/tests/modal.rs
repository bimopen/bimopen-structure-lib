// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisError, AnalysisModel, Material, Section, Settings, Support, solve_modal};
use common::{close, member, node};

fn axial_model(elements: usize) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::steel("Steel"));
    model.sections.push(Section { name: "Axial section".into(), area: 0.01, iy: 1.0e-4, iz: 1.0e-4, it: 1.0e-4, ..Default::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    let free_axial = Support { ux: true, uy: true, uz: false, rx: true, ry: true, rz: true };
    for index in 1..=elements {
        node(&mut model, [0.0, 0.0, 3.0 * index as f64 / elements as f64], free_axial);
        member(&mut model, index - 1, index, 0);
    }
    model
}

#[test]
fn single_axial_mode_matches_hand_calculation_and_participation() {
    let model = axial_model(1);
    let result = solve_modal(&model, 1, &Settings::default()).expect("one axial mode");
    let mode = &result.modes[0];
    let density = 7850.0;
    let expected = 3.0 * 210.0e9 / (density * 3.0_f64.powi(2));
    close(mode.angular_frequency.powi(2), expected, 1.0e-8);
    close(mode.frequency, expected.sqrt() / (2.0 * std::f64::consts::PI), 1.0e-8);
    close(mode.participation[2], 1.0 / 3.0, 1.0e-8);
    assert_eq!(mode.participation[0], 0.0);
}

#[test]
fn two_axial_modes_are_ordered_and_partition_total_mass() {
    let model = axial_model(2);
    let result = solve_modal(&model, 2, &Settings::default()).expect("two axial modes");
    let modulus = 210.0e9;
    let area = 0.01;
    let density = 7850.0;
    let length = 1.5;
    let k = modulus * area / length;
    let m = density * area * length / 6.0;
    let discriminant = 100.0_f64 - 28.0;
    let first = k * m * (10.0 - discriminant.sqrt()) / (14.0 * m * m);
    let second = k * m * (10.0 + discriminant.sqrt()) / (14.0 * m * m);
    close(result.modes[0].angular_frequency.powi(2), first, 1.0e-7);
    close(result.modes[1].angular_frequency.powi(2), second, 1.0e-7);
    close(result.modes.iter().map(|mode| mode.participation[2]).sum::<f64>(), 2.0 / 3.0, 1.0e-6);
}

#[test]
fn fixed_free_bending_mode_matches_consistent_mass_determinant() {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::steel("Steel"));
    model.sections.push(Section { name: "Test profile".into(), area: 0.01, iy: 180_000_000.0e-12, iz: 60_000_000.0e-12, it: 1.0e-4, ..Default::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 0.0, 3.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    let result = solve_modal(&model, 1, &Settings::default()).expect("one bending mode");
    let length = 3.0_f64;
    let stiffness = 210.0e9 * 60_000_000.0e-12;
    let mass = 7850.0 * 0.01 * length / 420.0;
    let k00 = 12.0 * stiffness / length.powi(3);
    let k01 = 6.0 * stiffness / length.powi(2);
    let k11 = 4.0 * stiffness / length;
    let m00 = 156.0 * mass;
    let m01 = 22.0 * length * mass;
    let m11 = 4.0 * length.powi(2) * mass;
    let a = k00 * k11 - k01 * k01;
    let b = -(k00 * m11 + k11 * m00 - 2.0 * k01 * m01);
    let c = m00 * m11 - m01 * m01;
    let expected = (-b - (b * b - 4.0 * a * c).sqrt()) / (2.0 * c);
    close(result.modes[0].angular_frequency.powi(2), expected, 1.0e-6);
    // The continuous cantilever: ω² = 1.8751⁴·EI/(ρA·L⁴).
    close(expected, 1.875_104_f64.powi(4) * stiffness / (7850.0 * 0.01 * length.powi(4)), 1.0e-2);
    assert!(result.modes[0].relative_residual < 1.0e-5);
}

/// The first six of a cantilever of square section, three pairs: ω = (βL)²·√(EI/(ρA·L⁴)), cos βL·cosh βL = −1.
#[test]
fn a_square_cantilever_has_its_modes_in_equal_pairs() {
    let (pieces, length) = (24, 6.0_f64);
    let mut model = AnalysisModel::default();
    model.materials.push(Material::steel("Steel"));
    model.sections.push(Section { name: "Square".into(), area: 0.01, iy: 1.0e-5, iz: 1.0e-5, it: 2.0e-5, ..Default::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    for index in 1..=pieces {
        node(&mut model, [0.0, 0.0, length * index as f64 / pieces as f64], Support::FREE);
        member(&mut model, index - 1, index, 0);
    }
    let modes = solve_modal(&model, 6, &Settings::default()).expect("three pairs").modes;
    let unit = (210.0e9 * 1.0e-5 / (7850.0 * 0.01 * length.powi(4))).sqrt();
    for (pair, root) in modes.chunks(2).zip([1.875_104_069_f64, 4.694_091_133, 7.854_757_438]) {
        for mode in pair {
            close(mode.angular_frequency, root.powi(2) * unit, 1.0e-4);
            assert!(mode.relative_residual < 1.0e-6, "residual {}", mode.relative_residual);
        }
        close(pair[0].angular_frequency, pair[1].angular_frequency, 1.0e-9);
    }
}

#[test]
fn zero_requested_modes_returns_a_typed_error() {
    assert!(matches!(solve_modal(&axial_model(1), 0, &Settings::default()), Err(AnalysisError::InvalidProperties { .. })));
}
