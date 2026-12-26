// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Single columns against Euler's critical load for each pair of end conditions.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{AnalysisModel, Material, NodeLoad, Section, Support, euler_buckling};
use common::{close, member, node};

const LENGTH: f64 = 5.0;
const LOAD: f64 = 250_000.0;
/// The weaker inertia (m⁴).
const WEAK: f64 = 60.0e-6;

fn multiplier(foot: Support, top: Support) -> f64 {
    let mut model = AnalysisModel::default();
    model.materials.push(Material { elastic_modulus: 210.0e9, ..Material::steel("Steel") });
    model.sections.push(Section { name: "Test profile".into(), area: 0.012, iy: 180.0e-6, iz: WEAK, it: 1.0e-6, ..Default::default() });
    node(&mut model, [0.0, 0.0, 0.0], foot);
    node(&mut model, [0.0, 0.0, LENGTH], top);
    member(&mut model, 0, 1, 0);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(0.0, 0.0, -LOAD), moment: V3::ZERO });
    euler_buckling(&model, 0, LOAD).expect("supported Euler case").multiplier
}

/// The critical load for the buckling root `kl`, over the load.
fn euler(kl: f64) -> f64 {
    kl * kl * 210.0e9 * WEAK / (LENGTH * LENGTH) / LOAD
}

const PINNED_TOP: Support = Support { ux: true, uy: true, uz: false, rx: false, ry: false, rz: false };
const GUIDED_TOP: Support = Support { ux: true, uy: true, uz: false, rx: true, ry: true, rz: false };

#[test]
fn a_cantilever_column_buckles_at_half_pi() {
    close(multiplier(Support::FIXED, Support::FREE), euler(std::f64::consts::FRAC_PI_2), 1.0e-6);
}

#[test]
fn a_fixed_pinned_column_buckles_at_the_first_root_of_tan_x_equals_x() {
    let root = 4.493_409_457_909_064;
    assert!((f64::tan(root) - root).abs() < 1.0e-9);
    close(multiplier(Support::FIXED, PINNED_TOP), euler(root), 1.0e-6);
    close(multiplier(Support { rx: true, ry: true, ..Support::PINNED }, PINNED_TOP), euler(root), 1.0e-6);
}

#[test]
fn a_pinned_column_turned_upside_down_buckles_alike() {
    let root = 4.493_409_457_909_064;
    close(multiplier(Support::PINNED, GUIDED_TOP), euler(root), 1.0e-6);
}

#[test]
fn a_pinned_column_buckles_at_pi() {
    close(multiplier(Support::PINNED, PINNED_TOP), euler(std::f64::consts::PI), 1.0e-6);
}

#[test]
fn a_column_fixed_at_both_ends_buckles_at_two_pi() {
    close(multiplier(Support::FIXED, GUIDED_TOP), euler(std::f64::consts::TAU), 1.0e-6);
}
