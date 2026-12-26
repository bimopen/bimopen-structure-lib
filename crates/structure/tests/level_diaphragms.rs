// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A level declared rigid in its plane is one plate in every analysis, or the analysis refuses it.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{AnalysisModel, LevelData, NodeLoad, RigidLink, RigidLinkKind, Section, Settings, Support, solve, solve_modal};
use common::{close, member, node};

const HEIGHT: f64 = 3.0;

/// Four columns, one three times as deep, with their heads on a level pushed at one of them.
fn heads(rigid: bool) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections = vec![Section::rectangular("30x30", 0.30, 0.30), Section::rectangular("90x90", 0.90, 0.90)];
    for (index, [x, y]) in [[0.0, 0.0], [6.0, 0.0], [6.0, 5.0], [0.0, 5.0]].into_iter().enumerate() {
        let foot = node(&mut model, [x, y, 0.0], Support::FIXED);
        let head = node(&mut model, [x, y, HEIGHT], Support::FREE);
        member(&mut model, foot, head, usize::from(index == 0));
        model.node_levels.insert(foot, 0);
        model.node_levels.insert(head, 1);
        model.nodes[head].mass = [1.0e4, 1.0e4, 0.0, 0.0, 0.0, 0.0];
    }
    model.levels =
        vec![LevelData { name: "0".into(), height: 0.0, rigid_diaphragm: rigid }, LevelData { name: "1".into(), height: HEIGHT, rigid_diaphragm: rigid }];
    model.node_loads.push(NodeLoad { case: 0, node: 3, force: V3::new(50.0e3, 20.0e3, 0.0), moment: V3::ZERO });
    model
}

/// The same plate drawn with links to one of the heads.
fn linked() -> AnalysisModel {
    let mut model = heads(false);
    for slave in [3, 5, 7] {
        model.rigid_links.push(RigidLink { master: 1, slave, kind: RigidLinkKind::Diaphragm });
    }
    model
}

#[test]
fn a_rigid_level_is_the_plate_drawn_with_links() {
    let level = solve(&heads(true), &Settings::default()).expect("level");
    let links = solve(&linked(), &Settings::default()).expect("links");
    for node in 0..8 {
        for dof in 0..6 {
            let (actual, expected) = (level.displacements[node][dof], links.displacements[node][dof]);
            assert!((actual - expected).abs() <= 1.0e-10, "node {node}, {dof}: {actual} for {expected}");
        }
    }
    let modes = |model: &AnalysisModel| solve_modal(model, 3, &Settings::default()).expect("modes").modes.iter().map(|mode| mode.period).collect::<Vec<_>>();
    for (actual, expected) in modes(&heads(true)).into_iter().zip(modes(&linked())) {
        close(actual, expected, 1.0e-6);
    }
}

#[test]
fn links_already_drawn_on_a_rigid_level_go_with_it() {
    // One link drawn by hand to a master that is not on the level, the rest left to the level.
    let mut model = heads(true);
    let master = node(&mut model, [3.0, 2.5, HEIGHT], Support { uz: true, rx: true, ry: true, ..Support::FREE });
    model.rigid_links.push(RigidLink { master, slave: 1, kind: RigidLinkKind::Diaphragm });
    let (level, links) = (solve(&model, &Settings::default()).expect("level"), solve(&linked(), &Settings::default()).expect("links"));
    for node in 0..8 {
        close(level.displacements[node][0] + 1.0, links.displacements[node][0] + 1.0, 1.0e-10);
        close(level.displacements[node][1] + 1.0, links.displacements[node][1] + 1.0, 1.0e-10);
    }
}

#[test]
fn a_level_that_cannot_be_rigid_is_refused_by_its_number() {
    // Two heads held along X, 5 m apart along Y: a support on a joint that the plate already moves.
    let mut model = heads(true);
    for head in [1, 7] {
        model.nodes[head].support.ux = true;
    }
    let error = solve(&model, &Settings::default()).expect_err("refused");
    assert!(error.message().contains('2'), "{}", error.message());
}
