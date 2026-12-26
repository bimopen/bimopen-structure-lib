// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#![allow(dead_code)] // Each test binary uses its own part of these.
use bimopen_structure::geom::V3;
use bimopen_structure::{AnalysisModel, Material, Member, MemberKind, Node, Support};

pub fn node(model: &mut AnalysisModel, position: [f64; 3], support: Support) -> usize {
    let index = model.nodes.len();
    model.nodes.push(Node {
        name: format!("N{}", index + 1),
        position: V3::new(position[0], position[1], position[2]),
        support,
        springs: [0.0; 6],
        mass: [0.0; 6],
    });
    index
}

pub fn member(model: &mut AnalysisModel, start: usize, end: usize, section: usize) -> usize {
    if model.materials.is_empty() {
        model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    }
    let index = model.members.len();
    model.members.push(Member {
        name: format!("M{}", index + 1),
        start,
        end,
        material: 0,
        section,
        kind: MemberKind::Beam,
        releases: [[false; 3]; 2],
        foundation: None,
        source_element: None,
        angle: 0.0,
    });
    index
}

pub fn close(actual: f64, expected: f64, tolerance: f64) {
    let error = (actual - expected).abs() / expected.abs().max(1.0e-12);
    assert!(error <= tolerance, "actual={actual}, expected={expected}, relative error={error}, tolerance={tolerance}");
}
