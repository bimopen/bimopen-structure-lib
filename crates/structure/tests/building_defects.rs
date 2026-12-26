// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the three complete buildings showed to be wrong, each against a closed form or plain equilibrium.
#[path = "common/buildings.rs"]
mod buildings;

use bimopen_structure::{
    AnalysisModel, FloorSpanDirection, GeometryTransform, LevelData, LinkElement, Material, MemberKind, MemberPointLoad, NodeLoad, Section, SeismicDirection,
    Settings, StiffnessFactor, Support, ThermalLoad, TransformScope, UniaxialKind, UniaxialMaterial, V3, VerificationKind, apply_floor_load, load_masses,
    member_forces_at, seismic_mass, solve_buckling, solve_modal, transform_model, verify_combination,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use buildings::*;
use std::f64::consts::PI;

/// 5 kN/m² on 80 m² are 400 kN whichever beams carry them.
#[test]
fn a_two_way_floor_has_its_mass() {
    let one_way = load_masses(&concrete().model, &[(1, 1.0)]).iter().sum::<f64>();
    near("one way", one_way * G, 400.0e3, 400.0e3, 1.0e-9);
    let two_way = load_masses(&concrete_with(FloorSpanDirection::Isotropic).model, &[(1, 1.0)]).iter().sum::<f64>();
    near("two ways", two_way * G, 400.0e3, 400.0e3, 1.0e-9);
}

fn hoist() -> Shed {
    let mut shed = shed();
    shed.model.load_cases.push(case("hoist", 0.0));
    let load = MemberPointLoad { case: 5, member: shed.rafters[1][0], station: 2.0, global_force: down(20.0e3), ..MemberPointLoad::default() };
    shed.model.member_point_loads.push(load);
    shed
}

/// 20 kN hung from a rafter.
#[test]
fn a_hung_load_has_its_mass_in_the_modes() {
    near("mass", load_masses(&hoist().model, &[(5, 1.0)]).iter().sum::<f64>(), 20.0e3 / G, 2000.0, 1.0e-9);
}

#[test]
fn a_hung_load_has_its_mass_in_the_static_analysis() {
    near("mass", seismic_mass(&hoist().model, 5, SeismicDirection::X), 20.0e3 / G, 2000.0, 1.0e-9);
}

/// A cantilever of 4 m, EI = 30e9·0.3⁴/12, its head also held by an elastic link along X.
fn propped(pieces: usize, spring: f64) -> (AnalysisModel, f64) {
    let mut model = AnalysisModel {
        materials: vec![Material { elastic_modulus: 30.0e9, ..Material::default() }],
        sections: vec![Section::rectangular("30x30", 0.30, 0.30)],
        ..AnalysisModel::default()
    };
    model.project.uniaxial_materials = vec![UniaxialMaterial { kind: UniaxialKind::Elastic, stiffness: spring, ..UniaxialMaterial::default() }];
    let plane = Support { uy: true, rx: true, rz: true, ..Support::FREE };
    let mut previous = joint(&mut model, 0.0, 0.0, 0.0, Support::FIXED);
    for piece in 1..=pieces {
        let next = joint(&mut model, 0.0, 0.0, 4.0 * piece as f64 / pieces as f64, plane);
        bar(&mut model, previous, next, 0, 0, MemberKind::Column);
        previous = next;
    }
    let ground = joint(&mut model, 1.0, 0.0, 4.0, Support::FIXED);
    model.links = vec![LinkElement { start: previous, end: ground, materials: [Some(0), None, None, None, None, None], ..LinkElement::default() }];
    let stiffness = 30.0e9 * 0.3_f64.powi(4) / 12.0;
    (model, stiffness)
}

/// k = 3EI/L³ + spring, T = 2π·√(m/k).
#[test]
fn an_elastic_link_stiffens_the_modes() {
    let (mut model, stiffness) = propped(1, 5.0e6);
    push(&mut model, 0, 1, V3::new(10.0e3, 0.0, 0.0));
    let total = 3.0 * stiffness / 64.0 + 5.0e6;
    near("static", solved(&model, 0).displacements[1][0], 10.0e3 / total, 10.0e3 / total, 1.0e-6);
    model.nodes[1].mass[0] = 10_000.0;
    let period = solve_modal(&model, 1, &Settings::default()).expect("modes").modes[0].period;
    near("period", period, 2.0 * PI * (10_000.0 / total).sqrt(), 0.2, 1.0e-4);
}

/// Fixed at the foot and held at the head: P = 20.19·EI/L² (tan u = u), against 2.47 for the free head.
#[test]
fn an_elastic_link_props_a_column_that_buckles() {
    let (mut model, stiffness) = propped(8, 1.0e11);
    push(&mut model, 0, 8, down(1.0e3));
    let critical = solve_buckling(&model, &Settings::default()).expect("buckling").critical_multiplier * 1.0e3;
    let expected = 20.1907 * stiffness / 16.0;
    near("critical load", critical, expected, expected, 5.0e-3);
}

/// docs/behaviour/model.md: a truss releases all rotations; it has no torsion to give to the frames it ties.
#[test]
fn a_truss_member_has_no_torsion() {
    let mut shed = shed();
    let bars = (0..shed.model.members.len()).filter(|member| shed.model.members[*member].section >= 2).collect::<Vec<_>>();
    for bar in &bars {
        shed.model.members[*bar].kind = MemberKind::Truss;
        shed.model.members[*bar].releases = [[false; 3]; 2];
    }
    let results = solved(&shed.model, 2);
    for bar in bars {
        near("torsion", member_forces_at(&shed.model, &results, bar, 0.0).expect("forces").torsion, 0.0, 1.0, 1.0e-3);
    }
}

/// The gable is masonry: its checks do not depend on the bars of the ring beams nor on the strength of the rafters.
fn gable_is_checked(spoil: impl Fn(&mut House)) {
    let mut house = house();
    spoil(&mut house);
    let report = verify_combination(&house.model, &house.model.combinations[0], 0, &all(&house.model), &Ntc2018);
    let report = report.unwrap_or_else(|error| panic!("no report at all: {error:?}"));
    assert!(report.entries.iter().any(|entry| entry.member == house.gables[0]));
}

#[test]
fn a_beam_without_bars_does_not_cancel_the_report() {
    gable_is_checked(|house| drop(house.model.member_reinforcement.remove(&house.rings[0])));
}

#[test]
fn a_missing_strength_does_not_cancel_the_report() {
    gable_is_checked(|house| house.model.project.material_data.get_mut(&3).expect("rafters").timber_tension_strength = 0.0);
}

/// The orientation of a building on its site changes nothing: here with columns of 30x40 cm.
#[test]
fn a_building_can_be_turned_by_a_right_angle() {
    check_rotation(&concrete().model, 90.0);
}

/// The same with round-inertia columns, by any angle: what remains is right.
#[test]
fn a_building_with_square_columns_can_be_turned() {
    let mut building = concrete();
    building.model.sections[0] = rectangle("35x35", 0.35, 0.35);
    check_rotation(&building.model, 90.0);
    check_rotation(&building.model, 33.0);
    check_everything(&building.model);
}

/// The slabs go on spanning between the same beams.
#[test]
fn a_turned_floor_loads_the_same_beams() {
    let mut building = concrete();
    let carriers = |model: &AnalysisModel| {
        let mut list = model.member_loads.iter().filter(|load| load.case == 1).map(|load| load.member).collect::<Vec<_>>();
        list.sort_unstable();
        list
    };
    let before = carriers(&building.model);
    let quarter = GeometryTransform::rotation(V3::ZERO, V3::new(0.0, 0.0, 1.0), PI / 2.0).expect("rotation");
    transform_model(&mut building.model, TransformScope::All, quarter).expect("turned");
    for master in building.model.project.floors.iter().map(|floor| floor.master).collect::<Vec<_>>() {
        apply_floor_load(&mut building.model, master).expect("floor load");
    }
    assert_eq!(carriers(&building.model), before);
}

/// A bar of 5 m warmed by 20 K: its free growth and the axial force it takes when held at both ends.
fn warmed(factor: f64) -> [f64; 2] {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials = vec![Material { elastic_modulus: 30.0e9, thermal_expansion: 1.0e-5, ..Material::default() }];
    model.sections = vec![Section::rectangular("30x50", 0.30, 0.50)];
    model.project.stiffness_factors = vec![StiffnessFactor { axial: factor, bending: factor, ..StiffnessFactor::default() }];
    let start = joint(&mut model, 0.0, 0.0, 0.0, Support::FIXED);
    let end = joint(&mut model, 5.0, 0.0, 0.0, Support::FIXED);
    let beam = bar(&mut model, start, end, 0, 0, MemberKind::Beam);
    model.member_stiffness.insert(beam, 0);
    model.thermal_loads.push(ThermalLoad { case: 0, member: beam, uniform: 20.0, gradient: 0.0, depth: 0.5 });
    let held = member_forces_at(&model, &solved(&model, 0), beam, 1.0).expect("forces").axial;
    model.nodes[end].support = Support::FREE;
    [solved(&model, 0).displacements[end][0], held]
}

/// α·ΔT·L = 1 mm, −EA·α·ΔT = −900 kN.
#[test]
fn a_warmed_member_grows_or_pushes() {
    near_all("growth", &warmed(1.0)[..1], &[0.001], 1.0e-6);
    near_all("force", &warmed(1.0)[1..], &[-900.0e3], 1.0e-6);
}

/// With half the stiffness it grows as much and pushes half as much.
#[test]
fn temperature_on_a_member_of_reduced_stiffness() {
    near_all("size", &warmed(0.5).map(f64::abs)[..1], &[0.001], 1.0e-6);
    near_all("force", &warmed(0.5).map(f64::abs)[1..], &[450.0e3], 1.0e-6);
}

/// A torque is a couple of forces: in the mirror both turn the other way, and they still do the same.
#[test]
fn a_torque_and_its_couple_agree_in_the_mirror() {
    let building = concrete();
    let mut torque = building.model.clone();
    torque.node_loads.retain(|load| load.case != 5);
    torque.node_loads.push(NodeLoad { case: 5, node: building.masters[1], force: V3::ZERO, moment: V3::new(0.0, 0.0, 100.0e3) });
    let turned = |model: &AnalysisModel| solved(model, 5).displacements[building.masters[1]][5];
    near("as drawn", turned(&torque), turned(&building.model), 1.0e-4, 1.0e-6);
    let mirror = GeometryTransform::mirror_vertical(V3::ZERO, V3::new(0.0, 1.0, 0.0)).expect("mirror");
    let mirrored = |mut model: AnalysisModel| {
        transform_model(&mut model, TransformScope::All, mirror).expect("mirrored");
        turned(&model)
    };
    near("mirrored", mirrored(torque), mirrored(building.model), 1.0e-4, 1.0e-6);
}

/// Saint-Venant: J = 0.1406·a⁴ for a square, 0.1406 = 1/3 − 0.21·(1 − 1/12); without the last term 0.1233.
#[test]
fn torsion_constant_of_a_square() {
    let square = Section::rectangular("30x30", 0.30, 0.30).it / 0.3_f64.powi(4);
    near("J / a⁴", square, 0.140_577, 0.140_577, 0.01);
}

/// A level declared rigid moves as one body, or the analysis says that it takes no account of it.
#[test]
fn a_level_declared_rigid_is_rigid() {
    let building = concrete();
    let mut model = building.model.clone();
    model.rigid_links.clear();
    model.node_loads.clear();
    model.levels = [0.0, 3.5, 3.0].map(|height| LevelData { name: format!("{height}"), height, rigid_diaphragm: height > 0.0 }).to_vec();
    for level in 0..3 {
        for node in building.nodes[level].into_iter().flatten() {
            model.node_levels.insert(node, level);
        }
    }
    for master in building.masters {
        model.nodes[master].support = Support::FIXED;
    }
    let roof = building.nodes[2];
    push(&mut model, 3, roof[0][0], V3::new(0.0, 50.0e3, 0.0));
    let Ok(results) = bimopen_structure::solve(&model, &Settings { load_case: 3, ..Settings::default() }) else { return };
    let (near_side, far_side) = (results.displacements[roof[0][0]][1], results.displacements[roof[1][0]][1]);
    near("the two ends of a line of the floor", near_side, far_side, near_side, 1.0e-9);
}

/// NTC 2018 §7.4.4.2.1 limits the compression of columns under the seismic action: not the beams, not the gravity loads.
#[test]
fn seismic_compression_only_for_columns_under_the_earthquake() {
    let building = concrete();
    let kind = VerificationKind::RcSeismicAxial;
    let seismic = report(&building.model, 1);
    assert!(seismic.entries.iter().any(|entry| entry.kind == kind && entry.member == building.columns[0][0][0]));
    assert!(!seismic.entries.iter().any(|entry| entry.kind == kind && entry.member == building.beams[0][0][0]), "a beam");
    assert!(!report(&building.model, 0).entries.iter().any(|entry| entry.kind == kind), "gravity loads");
}
