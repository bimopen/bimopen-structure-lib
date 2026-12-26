// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The buckling of plates and walls against the closed forms of Euler and Bryan.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{AnalysisModel, Material, MemberKind, NodeLoad, Section, Settings, Shell, Support, solve_buckling};
use common::{close, member, node};
use std::f64::consts::PI;

const MODULUS: f64 = 30.0e9;

/// `columns` by `rows` quadrilaterals between the points `at(u, v)`, u and v from 0 to 1.
fn mesh(
    poisson: f64,
    thickness: f64,
    columns: usize,
    rows: usize,
    at: impl Fn(f64, f64) -> [f64; 3],
    support: impl Fn(usize, usize) -> Support,
) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: MODULUS, poisson, ..Material::concrete("Concrete") });
    for row in 0..=rows {
        for column in 0..=columns {
            node(&mut model, at(column as f64 / columns as f64, row as f64 / rows as f64), support(column, row));
        }
    }
    for row in 0..rows {
        for column in 0..columns {
            let first = row * (columns + 1) + column;
            let nodes = vec![first, first + 1, first + columns + 2, first + columns + 1];
            model.shells.push(Shell { name: "Plate".into(), nodes, material: 0, thickness, foundation: None });
        }
    }
    model
}

/// `total` shared among the `count + 1` nodes of an edge as a uniform load does.
fn along_edge(model: &mut AnalysisModel, nodes: impl Iterator<Item = usize>, count: usize, total: V3) {
    for (place, node) in nodes.enumerate() {
        let share = if place == 0 || place == count { 0.5 } else { 1.0 } / count as f64;
        model.node_loads.push(NodeLoad { case: 0, node, force: total * share, moment: V3::ZERO });
    }
}

#[test]
fn a_square_plate_on_four_supports_buckles_at_bryans_load() {
    // N = k·π²·D/b², k = (m·b/a + a/(m·b))² = 4 for a = b and m = 1; D = E·t³/(12·(1 − ν²)).
    let (side, thickness, poisson, pieces) = (2.0, 0.02, 0.3, 12);
    let mut model = mesh(
        poisson,
        thickness,
        pieces,
        pieces,
        |u, v| [side * u, side * v, 0.0],
        |column, row| {
            let (across, along) = (column == 0 || column == pieces, row == 0 || row == pieces);
            Support { ux: column == 0, uy: row == 0, uz: across || along, rx: across, ry: along, rz: false }
        },
    );
    let load = 1_000.0;
    along_edge(&mut model, (0..=pieces).map(|row| row * (pieces + 1) + pieces), pieces, V3::new(-load * side, 0.0, 0.0));
    let result = solve_buckling(&model, &Settings::default()).expect("plate buckling");
    let bending = MODULUS * thickness.powi(3) / (12.0 * (1.0 - poisson * poisson));
    close(result.critical_multiplier * load, 4.0 * PI.powi(2) * bending / (side * side), 0.015);
    // One half wave each way: the largest displacement is at the centre.
    let centre = (pieces / 2) * (pieces + 1) + pieces / 2;
    close(result.mode[centre][2].abs(), result.mode.iter().map(|node| node[2].abs()).fold(0.0, f64::max), 1.0e-9);
}

/// A wall 3 m high fixed at the foot, bending about its weak axis along x.
fn wall(width: f64, thickness: f64) -> AnalysisModel {
    mesh(0.0, thickness, 2, 12, |u, v| [0.0, width * (u - 0.5), 3.0 * v], |_, row| if row == 0 { Support::FIXED } else { Support::FREE })
}

#[test]
fn a_wall_fixed_at_the_foot_buckles_as_eulers_column() {
    // P = π²·E·I/(2H)², I = b·t³/12, with ν = 0.
    let (width, thickness) = (1.0, 0.10);
    let mut model = wall(width, thickness);
    along_edge(&mut model, 36..39, 2, V3::new(0.0, 0.0, -1.0e5));
    let result = solve_buckling(&model, &Settings::default()).expect("wall buckling");
    let inertia = width * thickness * thickness * thickness / 12.0;
    close(result.critical_multiplier * 1.0e5, PI.powi(2) * MODULUS * inertia / 36.0, 0.01);
    assert!(result.effective_lengths.is_empty());
}

#[test]
fn a_wall_props_the_hinged_column_tied_to_it() {
    // The hinged strut leans on the unloaded wall, a spring 3EI/H³ at its head: P = k·H = 3EI/H².
    let (width, thickness) = (0.40, 0.10);
    let mut model = wall(width, thickness);
    model.sections.push(Section { name: "Strut".into(), area: 0.01, iy: 1.0e-4, iz: 1.0e-4, it: 1.0e-4, ..Default::default() });
    let foot = node(&mut model, [2.0, 0.0, 0.0], Support::FIXED);
    let head = node(&mut model, [2.0, 0.0, 3.0], Support { ux: false, uz: false, ..Support::FIXED });
    for (start, end) in [(foot, head), (37, head)] {
        let bar = member(&mut model, start, end, 0);
        model.members[bar].kind = MemberKind::Truss;
    }
    model.node_loads.push(NodeLoad { case: 0, node: head, force: V3::new(0.0, 0.0, -1.0e5), moment: V3::ZERO });
    let result = solve_buckling(&model, &Settings::default()).expect("propped strut");
    close(result.critical_multiplier * 1.0e5, 3.0 * MODULUS * width * thickness.powi(3) / 12.0 / 9.0, 0.01);
}

#[test]
fn a_wall_in_tension_does_not_buckle() {
    let mut model = wall(1.0, 0.10);
    along_edge(&mut model, 36..39, 2, V3::new(0.0, 0.0, 1.0e5));
    assert!(solve_buckling(&model, &Settings::default()).is_err());
}
