// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The masses that the vertical loads give to the nodes, against hand values.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, LoadCase, Material, MemberLoad, MemberLoadPoint, MemberPointLoad, Section, SeismicDirection, Shell, ShellEdgeLoad, Support, load_masses,
    seismic_mass,
};
use common::{close, member, node};

const GRAVITY: f64 = 9.81;

/// A horizontal beam of 6 m.
fn beam() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.sections.push(Section::rectangular("Square", 0.3, 0.3));
    node(&mut model, [0.0, 0.0, 3.0], Support::FIXED);
    node(&mut model, [6.0, 0.0, 3.0], Support::FIXED);
    member(&mut model, 0, 1, 0);
    model
}

#[test]
fn a_load_at_a_point_of_a_beam_has_a_mass() {
    // 60 kN at 2 m of 6: 40 and 20 kN; half of them with ψ2 = 0.5. The same load pushing along local z.
    let mut model = beam();
    let point = MemberPointLoad {
        case: 0,
        member: 0,
        station: 2.0,
        global_force: V3::new(0.0, 0.0, -60.0e3),
        local_force: V3::ZERO,
        global_moment: V3::ZERO,
        local_moment: V3::ZERO,
    };
    model.member_point_loads.push(point);
    let masses = load_masses(&model, &[(0, 0.5)]);
    close(masses[0], 20.0e3 / GRAVITY, 1.0e-12);
    close(masses[1], 10.0e3 / GRAVITY, 1.0e-12);
    model.member_point_loads[0].local_force = V3::new(0.0, 0.0, -60.0e3);
    model.member_point_loads[0].global_force = V3::ZERO;
    close(load_masses(&model, &[(0, 0.5)])[0], 20.0e3 / GRAVITY, 1.0e-12);
}

#[test]
fn a_load_in_stretches_has_its_whole_mass() {
    // From 0 to 12 kN/m at a third of the beam and back to 0: 36 kN with the centroid at (6 + 2)/3 = 2.667 m, 16 kN on the far end.
    let mut model = beam();
    let peak = MemberLoadPoint { fraction: 1.0 / 3.0, force: V3::new(0.0, 0.0, -12.0e3) };
    model.member_loads.push(MemberLoad { case: 0, member: 0, global_force_per_length_points: vec![peak], ..MemberLoad::default() });
    let masses = load_masses(&model, &[(0, 1.0)]);
    close(masses[0], 20.0e3 / GRAVITY, 1.0e-12);
    close(masses[1], 16.0e3 / GRAVITY, 1.0e-12);
}

#[test]
fn a_load_on_the_edge_of_a_slab_has_a_mass() {
    // 5 kN/m on an edge of 2 m: 5 kN on each of its nodes.
    let mut model = AnalysisModel::default();
    model.materials.push(Material::concrete("Concrete"));
    for [x, y] in [[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [0.0, 1.0]] {
        node(&mut model, [x, y, 3.0], Support::FIXED);
    }
    model.shells.push(Shell { name: "Slab".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.2, foundation: None });
    let force = V3::new(0.0, 0.0, -5.0e3);
    model.shell_edge_loads.push(ShellEdgeLoad { case: 0, shell: 0, edge: 0, global_start: force, global_end: force, local_start: V3::ZERO, local_end: None });
    let masses = load_masses(&model, &[(0, 1.0)]);
    close(masses[0], 5.0e3 / GRAVITY, 1.0e-12);
    close(masses[1], 5.0e3 / GRAVITY, 1.0e-12);
    assert_eq!(masses[2] + masses[3], 0.0);
}

#[test]
fn the_static_analysis_weighs_the_same_loads() {
    // The 60 kN at 2 m of the 6 m beam, without the beam's own weight.
    let mut model = beam();
    model.load_cases = vec![LoadCase { name: "G".into(), self_weight_factor: 0.0 }];
    let point = MemberPointLoad {
        case: 0,
        member: 0,
        station: 2.0,
        global_force: V3::new(0.0, 0.0, -60.0e3),
        local_force: V3::ZERO,
        global_moment: V3::ZERO,
        local_moment: V3::ZERO,
    };
    model.member_point_loads.push(point);
    close(seismic_mass(&model, 0, SeismicDirection::X), 60.0e3 / GRAVITY, 1.0e-12);
}

#[test]
fn a_shell_wall_weighs_in_any_position_and_order_of_its_nodes() {
    // 2 × 3 m, 0.2 m thick: 1.2 m³ of its density, a quarter to each node; standing, or lying with its nodes clockwise.
    for corners in [[[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 0.0, 3.0], [0.0, 0.0, 3.0]], [[0.0, 0.0, 3.0], [0.0, 3.0, 3.0], [2.0, 3.0, 3.0], [2.0, 0.0, 3.0]]]
    {
        let mut model = AnalysisModel { load_cases: vec![LoadCase { name: "G".into(), self_weight_factor: 1.0 }], ..Default::default() };
        model.materials.push(Material::concrete("Concrete"));
        for corner in corners {
            node(&mut model, corner, Support::FIXED);
        }
        model.shells.push(Shell { name: "Wall".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.2, foundation: None });
        close(seismic_mass(&model, 0, SeismicDirection::X), 1.2 * model.materials[0].density, 1.0e-12);
    }
}
