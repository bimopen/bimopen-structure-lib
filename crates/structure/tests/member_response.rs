// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisModel, Material, Section, Support, member_forces_from_displacements};
use common::{member, node};

#[test]
fn cantilever_forces_match_stiffness_times_prescribed_displacement() {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::steel("Steel"));
    model.sections.push(Section { name: "Test profile".into(), area: 0.01, iy: 180_000_000.0e-12, iz: 60_000_000.0e-12, it: 1.0e-4, ..Default::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 0.0, 3.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    let mut displacements = [[0.0; 6]; 2];
    displacements[1][0] = 0.001;
    let response = member_forces_from_displacements(&model, &displacements).expect("cantilever response");
    let stiffness = 210.0e9 * 60_000_000.0e-12;
    let shear = 12.0 * stiffness / 3.0_f64.powi(3) * 0.001;
    let moment = 6.0 * stiffness / 3.0_f64.powi(2) * 0.001;
    let (local, global) = response[0];
    assert!((local[1] + shear).abs() < 1.0e-9);
    assert!((local[5] + moment).abs() < 1.0e-9);
    assert!((local[7] - shear).abs() < 1.0e-9);
    assert!((local[11] + moment).abs() < 1.0e-9);
    assert_eq!(global[0], -shear);
}
