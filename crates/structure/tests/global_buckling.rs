// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The buckling of a whole model against Euler's critical load.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{AnalysisError, AnalysisModel, Material, NodeLoad, Section, Settings, Support, solve_buckling};
use common::{member, node};

const HEIGHT: f64 = 3.0;
const LOAD: f64 = 100_000.0;
const INERTIA: f64 = 60.0e-6;

/// A column cut into `pieces` members: one alone cannot take the bent shape and buckles too late.
fn column(foot: Support, top: Support, pieces: usize) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material { elastic_modulus: 210.0e9, ..Material::steel("Steel") });
    model.sections.push(Section { name: "Test profile".into(), area: 0.01, iy: 180.0e-6, iz: INERTIA, it: 1.0e-4, ..Default::default() });
    for index in 0..=pieces {
        let support = if index == 0 {
            foot
        } else if index == pieces {
            top
        } else {
            Support::FREE
        };
        node(&mut model, [0.0, 0.0, HEIGHT * index as f64 / pieces as f64], support);
    }
    for index in 0..pieces {
        member(&mut model, index, index + 1, 0);
    }
    model.node_loads.push(NodeLoad { case: 0, node: pieces, force: V3::new(0.0, 0.0, -LOAD), moment: V3::ZERO });
    model
}

const PINNED_TOP: Support = Support { ux: true, uy: true, uz: false, rx: false, ry: false, rz: false };

/// Euler's load over the applied one, for an effective length.
fn euler(effective_length: f64) -> f64 {
    std::f64::consts::PI.powi(2) * 210.0e9 * INERTIA / (effective_length * effective_length) / LOAD
}

fn check(model: AnalysisModel, expected: f64, tolerance: f64, effective_length: f64) {
    let result = solve_buckling(&model, &Settings::default()).expect("supported global buckling case");
    let error = (result.critical_multiplier - expected).abs() / expected;
    assert!(error <= tolerance, "multiplier={} expected={expected} error={error}", result.critical_multiplier);
    let maximum = result.mode.iter().flat_map(|node| node.iter()).map(|value| value.abs()).fold(0.0_f64, f64::max);
    assert!((maximum - 1.0).abs() < 1.0e-9);
    let length = result.effective_lengths[0].expect("compressed member");
    assert!((length - effective_length).abs() / effective_length <= tolerance, "length={length} expected={effective_length}");
    assert!(result.relative_residual < 1.0e-5, "residual={}", result.relative_residual);
}

#[test]
fn a_cantilever_column_buckles_at_twice_its_height() {
    check(column(Support::FIXED, Support::FREE, 10), euler(2.0 * HEIGHT), 0.02, 2.0 * HEIGHT);
}

#[test]
fn a_fixed_pinned_column_buckles_at_the_first_root_of_tan_x_equals_x() {
    let length = std::f64::consts::PI * HEIGHT / 4.493_409_457_909_064;
    check(column(Support::FIXED, PINNED_TOP, 10), euler(length), 0.03, length);
}

#[test]
fn a_pinned_column_buckles_at_its_height() {
    check(column(Support::PINNED, PINNED_TOP, 10), euler(HEIGHT), 0.02, HEIGHT);
}

#[test]
fn global_fixed_fixed_without_lateral_mode_returns_a_typed_error() {
    let model = column(Support::FIXED, Support { ux: true, uy: true, rx: true, ry: true, ..Support::FREE }, 1);
    assert!(matches!(solve_buckling(&model, &Settings::default()), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn global_buckling_requires_compressive_axial_force() {
    let mut model = column(Support::FIXED, Support::FREE, 1);
    model.node_loads.clear();
    model.load_cases[0].self_weight_factor = 0.0;
    let error = solve_buckling(&model, &Settings::default()).expect_err("zero axial force must be rejected");
    assert!(matches!(error, AnalysisError::InvalidProperties { .. }), "error={error:?}");
}
