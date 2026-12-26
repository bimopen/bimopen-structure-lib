// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rigid bodies and diaphragms against u = u_master + θ × r, written out component by component.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisError, AnalysisModel, EntityKind, Material, NodeLoad, RigidLink, RigidLinkKind, Section, Support, SupportSettlement, solve, solve_modal,
};
use common::{close, member, node};

fn empty() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, poisson: 0.2, ..Material::concrete("Concrete") });
    model.sections.push(Section::rectangular("Column", 0.35, 0.35));
    model
}

#[test]
fn a_body_turns_as_theta_cross_r_about_the_three_axes() {
    let (a, b, c) = (0.001, 0.002, 0.003);
    let (x, y, z) = (1.0, 2.0, 3.0);
    let mut model = empty();
    let master = node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    let other = node(&mut model, [4.0, 0.0, 0.0], Support::FIXED);
    member(&mut model, master, other, 0);
    let slave = node(&mut model, [x, y, z], Support::FREE);
    model.rigid_links.push(RigidLink { master, slave, kind: RigidLinkKind::Body });
    model.support_settlements.push(SupportSettlement { case: 0, node: master, displacement: [0.01, 0.02, 0.03, a, b, c] });
    let moved = solve(&model, &Default::default()).expect("settled body").displacements[slave];
    let expected = [0.01 + b * z - c * y, 0.02 + c * x - a * z, 0.03 + a * y - b * x, a, b, c];
    for (moved, expected) in moved.into_iter().zip(expected) {
        close(moved, expected, 1.0e-12);
    }
}

/// Four columns fixed at the foot, their heads free only in plan, on a diaphragm centred on them.
fn floor(half: [f64; 2], height: f64) -> (AnalysisModel, usize, Vec<usize>) {
    let mut model = empty();
    let head = Support { uz: true, rx: true, ry: true, ..Support::FREE };
    let master = node(&mut model, [0.0, 0.0, height], head);
    let mut heads = Vec::new();
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let foot = node(&mut model, [x * half[0], y * half[1], 0.0], Support::FIXED);
        let top = node(&mut model, [x * half[0], y * half[1], height], head);
        member(&mut model, foot, top, 0);
        model.rigid_links.push(RigidLink { master, slave: top, kind: RigidLinkKind::Diaphragm });
        heads.push(top);
    }
    (model, master, heads)
}

#[test]
fn an_eccentric_force_turns_the_floor_counter_clockwise() {
    let (half, height, force, eccentricity) = ([3.0, 2.0], 3.5, 80_000.0, 1.5);
    let (mut model, master, heads) = floor(half, height);
    // +Y force at x = +e: the turning moment about the centre is +F·e.
    let point = node(&mut model, [eccentricity, 0.0, height], Support { uz: true, rx: true, ry: true, ..Support::FREE });
    model.rigid_links.push(RigidLink { master, slave: point, kind: RigidLinkKind::Diaphragm });
    model.node_loads.push(NodeLoad { case: 0, node: point, force: V3::new(0.0, force, 0.0), moment: V3::ZERO });
    let results = solve(&model, &Default::default()).expect("stable floor");
    // Each column: 12EI/h³ sideways, GJ/h in torsion.
    let sway = 12.0 * 30.0e9 * (0.35_f64.powi(4) / 12.0) / height.powi(3);
    let torsion = 30.0e9 / 2.4 * model.sections[0].it / height;
    let shift = force / (4.0 * sway);
    let turn = force * eccentricity / (4.0 * (sway * (half[0] * half[0] + half[1] * half[1]) + torsion));
    close(results.displacements[master][5], turn, 1.0e-8);
    for head in heads {
        let at = model.nodes[head].position;
        close(results.displacements[head][0], -turn * at.y, 1.0e-8);
        close(results.displacements[head][1], shift + turn * at.x, 1.0e-8);
    }
}

#[test]
fn every_mode_moves_the_floor_as_a_rigid_plate() {
    let (mut model, master, heads) = floor([3.0, 2.0], 3.5);
    model.nodes[master].mass = [40_000.0, 40_000.0, 0.0, 0.0, 0.0, 90_000.0];
    // A heavy corner couples the turning with both translations.
    model.nodes[heads[2]].mass = [20_000.0, 20_000.0, 0.0, 0.0, 0.0, 0.0];
    let modes = solve_modal(&model, 3, &Default::default()).expect("three floor modes").modes;
    for mode in modes {
        let centre = mode.shape[master];
        for &head in &heads {
            let at = model.nodes[head].position;
            assert!((mode.shape[head][0] - (centre[0] - centre[5] * at.y)).abs() < 1.0e-12);
            assert!((mode.shape[head][1] - (centre[1] + centre[5] * at.x)).abs() < 1.0e-12);
        }
    }
}

#[test]
fn a_supported_master_reacts_to_what_its_body_carries() {
    let mut model = empty();
    let master = node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    let other = node(&mut model, [4.0, 0.0, 0.0], Support::FIXED);
    member(&mut model, master, other, 0);
    let slave = node(&mut model, [1.0, 2.0, 3.0], Support::FREE);
    model.rigid_links.push(RigidLink { master, slave, kind: RigidLinkKind::Body });
    model.node_loads.push(NodeLoad { case: 0, node: slave, force: V3::new(10.0, 20.0, 30.0), moment: V3::new(1.0, 2.0, 3.0) });
    let reaction = solve(&model, &Default::default()).expect("fixed body").reactions[master];
    // −F and −(M + r × F), with r × F = (2·30 − 3·20, 3·10 − 1·30, 1·20 − 2·10) = 0.
    for (reaction, expected) in reaction.into_iter().zip([-10.0, -20.0, -30.0, -1.0, -2.0, -3.0]) {
        close(reaction, expected, 1.0e-9);
    }
    model.node_loads[0].force = V3::new(0.0, 0.0, 30.0);
    let reaction = solve(&model, &Default::default()).expect("fixed body").reactions[master];
    // r × F = (2·30, −1·30, 0).
    for (reaction, expected) in reaction.into_iter().zip([0.0, 0.0, -30.0, -61.0, 28.0, -3.0]) {
        assert!((reaction - expected).abs() < 1.0e-9, "actual={reaction}, expected={expected}");
    }
}

#[test]
fn a_support_on_a_moving_slave_is_refused() {
    let (mut model, _, heads) = floor([3.0, 2.0], 3.5);
    model.nodes[heads[1]].support = Support::FIXED;
    let error = solve(&model, &Default::default()).expect_err("the support contradicts the diaphragm");
    assert_eq!(error, AnalysisError::InvalidReference { entity: EntityKind::RigidLink, index: 1 });
}
