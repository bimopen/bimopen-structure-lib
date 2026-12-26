// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisError, AnalysisModel, EntityKind, RigidLink, RigidLinkKind, Section, Support, SupportSettlement, solve};
use common::{member, node};

fn fixed_beam() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangle", 0.2, 0.4));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [4.0, 0.0, 0.0], Support::FIXED);
    member(&mut model, 0, 1, 0);
    model
}

#[test]
fn fixed_beam_settlement_matches_stiffness_end_forces() {
    let mut model = fixed_beam();
    let settlement = 0.01;
    model.support_settlements.push(SupportSettlement { case: 0, node: 0, displacement: [0.0, 0.0, settlement, 0.0, 0.0, 0.0] });
    let result = solve(&model, &Default::default()).expect("prescribed support settlement");
    let stiffness = model.materials[0].elastic_modulus * model.sections[0].iy;
    let force = 12.0 * stiffness * settlement / 4.0_f64.powi(3);
    let moment = 6.0 * stiffness * settlement / 4.0_f64.powi(2);
    assert_eq!(result.displacements[0][2], settlement);
    assert_eq!(result.displacements[1][2], 0.0);
    for (actual, expected) in [
        (result.reactions[0][2], force),
        (result.reactions[0][4], -moment),
        (result.reactions[1][2], -force),
        (result.reactions[1][4], -moment),
        (result.members[0].local_end_forces[2], force),
        (result.members[0].local_end_forces[4], -moment),
        (result.members[0].local_end_forces[8], -force),
        (result.members[0].local_end_forces[10], -moment),
    ] {
        assert!((actual - expected).abs() / expected.abs() < 1.0e-10, "actual={actual}, expected={expected}");
    }
}

#[test]
fn support_rotation_propagates_through_a_rigid_body() {
    let mut model = fixed_beam();
    let rotation = 0.01;
    node(&mut model, [1.0, 2.0, 3.0], Support::FREE);
    model.rigid_links.push(RigidLink { master: 0, slave: 2, kind: RigidLinkKind::Body });
    model.support_settlements.push(SupportSettlement { case: 0, node: 0, displacement: [0.0, 0.0, 0.0, 0.0, rotation, 0.0] });
    let result = solve(&model, &Default::default()).expect("settlement through rigid body");
    assert!((result.displacements[2][0] - 3.0 * rotation).abs() < 1.0e-12);
    // θ × r = (0, θ, 0) × (1, 2, 3) = (3θ, 0, −θ).
    assert!(result.displacements[2][1].abs() < 1.0e-12);
    assert!((result.displacements[2][2] + rotation).abs() < 1.0e-12);
    assert!((result.displacements[2][4] - rotation).abs() < 1.0e-12);
}

#[test]
fn settlement_on_a_free_dof_returns_a_typed_error() {
    let mut model = fixed_beam();
    model.nodes[1].support.uz = false;
    model.support_settlements.push(SupportSettlement { case: 0, node: 1, displacement: [0.0, 0.0, 0.01, 0.0, 0.0, 0.0] });
    let error = solve(&model, &Default::default()).expect_err("free DOF cannot be prescribed as a support");
    assert_eq!(error, AnalysisError::InvalidProperties { entity: EntityKind::Node, index: 1 });
}
