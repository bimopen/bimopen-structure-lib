// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Frames against the closed-form solutions of the force method, written out in each test.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{AnalysisModel, Material, MemberLoad, NodeLoad, RigidLink, RigidLinkKind, Section, Support, ThermalLoad, member_forces_at, solve};
use common::{close, member, node};

const SPAN: f64 = 6.0;
const HEIGHT: f64 = 4.0;
/// The columns' and the beam's inertia in the portal's plane (m⁴): 0.40 m and 0.45 m deep, 0.30 m wide.
const COLUMN: f64 = 0.30 * 0.40 * 0.40 * 0.40 / 12.0;
const BEAM: f64 = 0.30 * 0.45 * 0.45 * 0.45 / 12.0;
/// The beam's stiffness over the columns'.
const K: f64 = (BEAM / SPAN) / (COLUMN / HEIGHT);

/// A one-bay portal in the XZ plane with members that hardly shorten.
fn portal(base: Support) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, thermal_expansion: 1.0e-5, ..Material::concrete("Concrete") });
    let column = Section::rectangular("Column", 0.30, 0.40);
    model.sections.push(Section { iy: column.iz, iz: column.iy, area: column.area * 1.0e4, ..column });
    let beam = Section::rectangular("Beam", 0.30, 0.45);
    model.sections.push(Section { area: beam.area * 1.0e4, ..beam });
    node(&mut model, [0.0, 0.0, 0.0], base);
    node(&mut model, [0.0, 0.0, HEIGHT], Support::FREE);
    node(&mut model, [SPAN, 0.0, HEIGHT], Support::FREE);
    node(&mut model, [SPAN, 0.0, 0.0], base);
    member(&mut model, 0, 1, 0);
    member(&mut model, 1, 2, 1);
    member(&mut model, 2, 3, 0);
    model
}

#[test]
fn fixed_portal_under_a_uniform_load() {
    let q = 15_000.0;
    let mut model = portal(Support::FIXED);
    model.member_loads.push(MemberLoad { case: 0, member: 1, global_force_per_length: V3::new(0.0, 0.0, -q), ..Default::default() });
    let results = solve(&model, &Default::default()).expect("stable portal");
    // Foot moment qL²/12(K+2), knee moment twice as much, thrust their sum over the height.
    let foot = q * SPAN * SPAN / (12.0 * (K + 2.0));
    close(results.reactions[0][2], q * SPAN / 2.0, 0.005);
    close(results.reactions[0][0].abs(), 3.0 * foot / HEIGHT, 0.005);
    close(results.reactions[0][4].abs(), foot, 0.005);
    close(results.members[1].local_end_forces[4].abs(), 2.0 * foot, 0.005);
}

#[test]
fn fixed_portal_under_a_horizontal_force() {
    let force = 36_000.0;
    let mut model = portal(Support::FIXED);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(force, 0.0, 0.0), moment: V3::ZERO });
    let results = solve(&model, &Default::default()).expect("stable portal");
    // Each foot takes half the force; its moment is Fh/2·(3K+1)/(6K+1), the knee's Fh/2·3K/(6K+1).
    let half = force * HEIGHT / 2.0;
    let (foot, knee) = (half * (3.0 * K + 1.0) / (6.0 * K + 1.0), half * 3.0 * K / (6.0 * K + 1.0));
    close(results.reactions[0][0], -force / 2.0, 0.005);
    close(results.reactions[0][2], -2.0 * knee / SPAN, 0.005);
    close(results.reactions[0][4].abs(), foot, 0.005);
    close(results.members[1].local_end_forces[4].abs(), knee, 0.005);
}

#[test]
fn pinned_portal_with_a_heated_beam() {
    let mut model = portal(Support { ry: false, ..Support::FIXED });
    model.thermal_loads.push(ThermalLoad { case: 0, member: 1, uniform: 25.0, gradient: 0.0, depth: 0.45 });
    let results = solve(&model, &Default::default()).expect("stable portal");
    // The thrust that takes back the beam's stretch: αΔT·L = H·(2h³/3EIc + h²L/EIb).
    let elastic = 30.0e9;
    let thrust = 1.0e-5 * 25.0 * SPAN / (2.0 * HEIGHT.powi(3) / (3.0 * elastic * COLUMN) + HEIGHT * HEIGHT * SPAN / (elastic * BEAM));
    // The beam grows, the feet push it back: compression, and tension on its upper face.
    close(results.reactions[0][0], thrust, 0.005);
    let forces = member_forces_at(&model, &results, 1, SPAN / 2.0).expect("forces");
    close(forces.axial, -thrust, 0.005);
    close(forces.moment_y, -thrust * HEIGHT, 0.005);
}

#[test]
fn a_rigid_diaphragm_moves_as_one_on_its_columns() {
    let (force, height, elastic) = (80_000.0, 3.5, 30.0e9);
    let mut model = AnalysisModel::default();
    model.materials.push(Material { elastic_modulus: elastic, ..Material::concrete("Concrete") });
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Column", 0.35, 0.35));
    // The heads cannot turn or sink: every column is fixed at both ends.
    let head = Support { uz: true, rx: true, ry: true, ..Support::FREE };
    let corners = [(0.0, 0.0), (5.5, 0.0), (5.5, 3.6), (0.0, 3.6)];
    let master = node(&mut model, [2.75, 1.8, height], head);
    let mut heads = Vec::new();
    for (x, y) in corners {
        let foot = node(&mut model, [x, y, 0.0], Support::FIXED);
        let top = node(&mut model, [x, y, height], head);
        member(&mut model, foot, top, 0);
        model.rigid_links.push(RigidLink { master, slave: top, kind: RigidLinkKind::Diaphragm });
        heads.push(top);
    }
    model.node_loads.push(NodeLoad { case: 0, node: master, force: V3::new(force, 0.0, 0.0), moment: V3::ZERO });
    let results = solve(&model, &Default::default()).expect("stable diaphragm");
    let inertia = 0.35_f64.powi(4) / 12.0;
    let drift = force * height.powi(3) / (4.0 * 12.0 * elastic * inertia);
    for top in &heads {
        close(results.displacements[*top][0], drift, 0.01);
    }
    for (a, b) in [(0, 1), (1, 2), (0, 2)] {
        let (a, b) = (heads[a], heads[b]);
        let before = (model.nodes[a].position - model.nodes[b].position).len();
        let after = (model.nodes[a].position + results.translation(a) - model.nodes[b].position - results.translation(b)).len();
        close(after, before, 1.0e-6);
    }
}

#[test]
fn a_rigid_arm_carries_an_eccentric_force_to_the_column() {
    let (force, arm) = (12_000.0, 0.80);
    let mut model = AnalysisModel::default();
    model.materials.push(Material::concrete("Concrete"));
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Column", 0.40, 0.40));
    let foot = node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    let top = node(&mut model, [0.0, 0.0, 3.0], Support::FREE);
    let tip = node(&mut model, [arm, 0.0, 3.0], Support::FREE);
    member(&mut model, foot, top, 0);
    model.rigid_links.push(RigidLink { master: top, slave: tip, kind: RigidLinkKind::Body });
    model.node_loads.push(NodeLoad { case: 0, node: tip, force: V3::new(0.0, 0.0, -force), moment: V3::ZERO });
    let results = solve(&model, &Default::default()).expect("stable column");
    close(results.reactions[foot][2], force, 1.0e-6);
    // r × F = (a, 0, 0) × (0, 0, −F) = (0, +F·a, 0); the foot holds it with the opposite.
    close(results.reactions[foot][4], -force * arm, 1.0e-6);
}

#[test]
fn a_fixed_beam_has_the_same_moment_diagram_in_both_planes() {
    let load = 9_000.0;
    for sideways in [false, true] {
        let mut model = AnalysisModel::default();
        model.load_cases[0].self_weight_factor = 0.0;
        model.sections.push(Section::rectangular("Beam", 0.30, 0.50));
        node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
        node(&mut model, [SPAN, 0.0, 0.0], Support::FIXED);
        member(&mut model, 0, 1, 0);
        let force = if sideways { V3::new(0.0, -load, 0.0) } else { V3::new(0.0, 0.0, -load) };
        model.member_loads.push(MemberLoad { case: 0, member: 0, global_force_per_length: force, ..Default::default() });
        let results = solve(&model, &Default::default()).expect("fixed beam");
        // −qL²/12 at both ends, +qL²/24 at midspan, compression on the loaded side positive.
        for (station, expected) in [(0.0, -load * SPAN * SPAN / 12.0), (SPAN / 2.0, load * SPAN * SPAN / 24.0), (SPAN, -load * SPAN * SPAN / 12.0)] {
            let forces = member_forces_at(&model, &results, 0, station).expect("forces");
            close(if sideways { forces.moment_z } else { forces.moment_y }, expected, 1.0e-6);
        }
    }
}
