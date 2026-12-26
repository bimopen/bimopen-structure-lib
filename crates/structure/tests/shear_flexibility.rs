// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Members whose sections have shear areas, against the closed forms of Timoshenko's beam.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, Material, MemberLoad, MemberLoadPoint, MemberPointLoad, NodeLoad, PDeltaModel, PDeltaSettings, Section, Settings, Support,
    member_deformation_at, solve, solve_buckling, solve_modal, solve_p_delta,
};
use common::{close, member, node};
use std::f64::consts::PI;

const E: f64 = 30.0e9;
const G: f64 = 12.5e9;
const DENSITY: f64 = 2500.0;
/// A deep section, 0.30 × 1.00 m: A = 0.30 m², Iy = 0.025 m⁴, Iz = 0.00225 m⁴, shear areas 5/6·A.
const AREA: f64 = 0.30;
const IY: f64 = 0.025;
const IZ: f64 = 0.00225;
const SHEAR: f64 = 0.25;

const ENDS: Support = Support { ux: false, uy: true, uz: true, rx: true, ry: false, rz: false };

/// `pieces` members in a line along X, `length` long.
fn beam(length: f64, pieces: usize, start: Support, end: Support) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: E, poisson: 0.2, density: DENSITY, ..Material::default() });
    model.sections.push(Section { shear_areas: Some([SHEAR, SHEAR]), ..Section::rectangular("Deep", 0.30, 1.00) });
    for index in 0..=pieces {
        let support = if index == 0 {
            start
        } else if index == pieces {
            end
        } else {
            Support::FREE
        };
        node(&mut model, [length * index as f64 / pieces as f64, 0.0, 0.0], support);
    }
    for index in 0..pieces {
        member(&mut model, index, index + 1, 0);
    }
    model
}

fn push(model: &mut AnalysisModel, node: usize, force: V3) {
    model.node_loads.push(NodeLoad { case: 0, node, force, moment: V3::ZERO });
}

#[test]
fn a_deep_cantilever_bends_and_slides() {
    // w = P·L³/(3EI) + P·L/(G·As) and θ = P·L²/(2EI): on 2 m the shear is a sixth of the whole.
    let (length, load) = (2.0, 100.0e3);
    let mut model = beam(length, 1, Support::FIXED, Support::FREE);
    push(&mut model, 1, V3::new(0.0, load, -load));
    let results = solve(&model, &Settings::default()).expect("cantilever");
    let tip = results.displacements[1];
    close(-tip[2], load * length.powi(3) / (3.0 * E * IY) + load * length / (G * SHEAR), 1.0e-8);
    close(tip[1], load * length.powi(3) / (3.0 * E * IZ) + load * length / (G * SHEAR), 1.0e-8);
    close(tip[4], load * length.powi(2) / (2.0 * E * IY), 1.0e-8);
    // Inside: w(x) = P·x²·(3L − x)/(6EI) + P·x/(G·As).
    let x: f64 = 0.5;
    let inside = member_deformation_at(&model, &results.displacements, 0, x).expect("deformation");
    close(-inside.translation[2], load * x.powi(2) * (3.0 * length - x) / (6.0 * E * IY) + load * x / (G * SHEAR), 1.0e-8);
}

#[test]
fn a_simple_beam_adds_the_deflection_of_shear() {
    // w = 5qL⁴/(384EI) + qL²/(8·G·As).
    let (length, load) = (4.0, 50.0e3);
    let mut model = beam(length, 2, ENDS, Support { ux: true, ..ENDS });
    for member in 0..2 {
        model.member_loads.push(MemberLoad { member, global_force_per_length: V3::new(0.0, 0.0, -load), ..Default::default() });
    }
    let results = solve(&model, &Settings::default()).expect("simple beam");
    close(-results.displacements[1][2], 5.0 * load * length.powi(4) / (384.0 * E * IY) + load * length.powi(2) / (8.0 * G * SHEAR), 1.0e-8);
}

#[test]
fn the_ends_of_a_deep_fixed_beam_share_a_load_out_of_the_middle() {
    // M = P·a·b²/L²·(1 + φL/(2b))/(1 + φ), φ = 12EI/(G·As·L²): with φ = 0 the one of the slender beam.
    let (length, a, load) = (3.0, 1.0, 120.0e3);
    let b = length - a;
    let mut model = beam(length, 1, Support::FIXED, Support::FIXED);
    model.member_point_loads.push(MemberPointLoad { member: 0, station: a, global_force: V3::new(0.0, 0.0, -load), ..Default::default() });
    let results = solve(&model, &Settings::default()).expect("fixed beam");
    let phi = 12.0 * E * IY / (G * SHEAR * length * length);
    let near = load * a * b * b / (length * length) * (1.0 + phi * length / (2.0 * b)) / (1.0 + phi);
    let far = load * b * a * a / (length * length) * (1.0 + phi * length / (2.0 * a)) / (1.0 + phi);
    close(results.reactions[0][4].abs(), near, 1.0e-8);
    close(results.reactions[1][4].abs(), far, 1.0e-8);
    close(results.reactions[0][2], (load * b + near - far) / length, 1.0e-8);
}

#[test]
fn a_member_and_its_two_halves_carry_the_same_loads() {
    // Every load of a member, on a beam fixed at one end and propped at the other.
    let (length, middle) = (3.0, 1.5);
    let linear = |x: f64, start: V3, end: V3| start + (end - start) * (x / length);
    let (force, moment) = ([V3::new(0.0, 5.0e3, -10.0e3), V3::new(0.0, -8.0e3, -70.0e3)], [V3::new(0.0, 9.0e3, 4.0e3), V3::new(0.0, 30.0e3, -11.0e3)]);
    let end = Support { ry: false, rz: false, ..Support::FIXED };
    let mut whole = beam(length, 1, Support::FIXED, end);
    let mut halves = beam(length, 2, Support::FIXED, end);
    let part = |member: usize, from: f64, to: f64| MemberLoad {
        member,
        global_force_per_length: linear(from, force[0], force[1]),
        global_force_per_length_end: Some(linear(to, force[0], force[1])),
        global_moment_per_length: linear(from, moment[0], moment[1]),
        global_moment_per_length_end: Some(linear(to, moment[0], moment[1])),
        ..Default::default()
    };
    whole.member_loads.push(part(0, 0.0, length));
    halves.member_loads.extend([part(0, 0.0, middle), part(1, middle, length)]);
    // A load that peaks at the middle, and a force with a couple at 2 m.
    let peak = V3::new(0.0, 0.0, -20.0e3);
    whole.member_loads.push(MemberLoad {
        member: 0,
        global_force_per_length_end: Some(V3::ZERO),
        global_force_per_length_points: vec![MemberLoadPoint { fraction: 0.5, force: peak }],
        ..Default::default()
    });
    halves.member_loads.push(MemberLoad { member: 0, global_force_per_length_end: Some(peak), ..Default::default() });
    halves.member_loads.push(MemberLoad { member: 1, global_force_per_length: peak, global_force_per_length_end: Some(V3::ZERO), ..Default::default() });
    let point = MemberPointLoad { global_force: V3::new(0.0, 3.0e3, -40.0e3), global_moment: V3::new(0.0, 25.0e3, 7.0e3), ..Default::default() };
    whole.member_point_loads.push(MemberPointLoad { member: 0, station: 2.0, ..point.clone() });
    halves.member_point_loads.push(MemberPointLoad { member: 1, station: 0.5, ..point });
    let (one, two) = (solve(&whole, &Settings::default()).expect("whole"), solve(&halves, &Settings::default()).expect("halves"));
    for dof in 0..6 {
        for (left, right) in [(one.reactions[0][dof], two.reactions[0][dof]), (one.reactions[1][dof], two.reactions[2][dof])] {
            assert!((left - right).abs() < 1.0e-3, "{dof}: {left} for {right}");
        }
        assert!((one.displacements[1][dof] - two.displacements[2][dof]).abs() < 1.0e-12);
    }
}

#[test]
fn a_deep_beam_vibrates_slower() {
    // ω² = EI·k⁴/(ρA)/(1 + EI·k²/(G·As)), k = π/L, without the inertia of the turning sections.
    let length = 4.0;
    let mut model = beam(length, 32, ENDS, Support { ux: true, ..ENDS });
    // Only the bending in the vertical plane.
    model.nodes.iter_mut().for_each(|node| (node.support.uy, node.support.rz, node.support.rx) = (true, true, true));
    let k = PI / length;
    let expected = (E * IY * k.powi(4) / (DENSITY * AREA) / (1.0 + E * IY * k * k / (G * SHEAR))).sqrt();
    let modes = solve_modal(&model, 1, &Settings::default()).expect("modes");
    close(modes.modes[0].angular_frequency, expected, 1.0e-4);
}

#[test]
fn a_deep_column_buckles_earlier() {
    // Engesser: P = PE/(1 + PE/(G·As)), PE = π²EI/L², about the weak axis.
    let length = 2.0;
    let mut model = beam(length, 24, Support { ux: true, ..ENDS }, ENDS);
    push(&mut model, 24, V3::new(-1.0e6, 0.0, 0.0));
    let euler = PI.powi(2) * E * IZ / (length * length);
    let result = solve_buckling(&model, &Settings::default()).expect("buckling");
    close(result.critical_multiplier * 1.0e6, euler / (1.0 + euler / (G * SHEAR)), 1.0e-4);
}

#[test]
fn a_compressed_cantilever_sways_more_with_its_shear() {
    // S = G·As, k² = P/(EI·(1 − P/S)): δ = H/P·(tan(kL)/(k·(1 − P/S)) − L).
    let (length, axial, side) = (3.0_f64, 10.0e6, 100.0e3);
    let mut model = beam(length, 8, Support::FIXED, Support::FREE);
    push(&mut model, 8, V3::new(-axial, side, 0.0));
    let left = 1.0 - axial / (G * SHEAR);
    let k = (axial / (E * IZ * left)).sqrt();
    let expected = side / axial * ((k * length).tan() / (k * left) - length);
    let settings = PDeltaSettings { formulation: PDeltaModel::Frame, ..Default::default() };
    let result = solve_p_delta(&model, &settings).expect("second order");
    close(result.results.displacements[8][1], expected, 1.0e-4);
}

#[test]
fn a_shear_area_must_be_positive() {
    let mut model = beam(2.0, 1, Support::FIXED, Support::FREE);
    push(&mut model, 1, V3::new(0.0, 0.0, -1.0));
    model.sections[0].shear_areas = Some([SHEAR, 0.0]);
    assert!(solve(&model, &Settings::default()).is_err());
}
