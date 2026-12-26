// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisModel, MemberKind, PrestrainLoad, Section, StiffnessFactor, Support, ThermalLoad, member_forces_at, solve};
use common::{close, member, node};

#[test]
fn self_weight_is_distributed_and_reacted_by_supports() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 1.0;
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    node(&mut model, [0.0, 0.0, 0.0], Support::PINNED);
    node(&mut model, [6.0, 0.0, 0.0], Support::PINNED);
    member(&mut model, 0, 1, 0);
    model.materials[0].density = 2500.0;
    let results = solve(&model, &Default::default()).expect("self-weight beam");
    let total_weight = 9.81 * 2500.0 * 0.20 * 0.40 * 6.0;
    close(results.reactions[0][2], total_weight / 2.0, 0.001);
    close(results.reactions[1][2], total_weight / 2.0, 0.001);
}

#[test]
fn thermal_gradient_produces_the_expected_fixed_end_moments() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [6.0, 0.0, 0.0], Support::FIXED);
    member(&mut model, 0, 1, 0);
    model.thermal_loads.push(ThermalLoad { case: 0, member: 0, uniform: 0.0, gradient: 10.0, depth: 0.40 });
    let results = solve(&model, &Default::default()).expect("fixed thermal beam");
    let material = &model.materials[0];
    let expected = material.elastic_modulus * model.sections[0].iy * material.thermal_expansion * 10.0 / 0.40;
    // The z+ face is the warmer one: held straight, it is compressed, a positive moment all along.
    for station in [0.0, 3.0, 6.0] {
        close(member_forces_at(&model, &results, 0, station).expect("forces").moment_y, expected, 0.001);
    }
    assert!(results.displacements.iter().flatten().all(|value| value.abs() < 1.0e-12));
}

#[test]
fn a_thermal_gradient_bows_a_free_beam_towards_its_warm_face() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    node(&mut model, [0.0, 0.0, 0.0], Support { ry: false, ..Support::FIXED });
    node(&mut model, [3.0, 0.0, 0.0], Support::FREE);
    node(&mut model, [6.0, 0.0, 0.0], Support { ux: false, ry: false, ..Support::FIXED });
    for (start, end) in [(0, 1), (1, 2)] {
        let index = member(&mut model, start, end, 0);
        model.thermal_loads.push(ThermalLoad { case: 0, member: index, uniform: 0.0, gradient: 10.0, depth: 0.40 });
    }
    // Curvature α·ΔT/h all along: κL²/8 upwards, whatever share of the stiffness is left.
    let expected = model.materials[0].thermal_expansion * 10.0 / 0.40 * 36.0 / 8.0;
    for factor in [1.0, 0.5] {
        model.project.stiffness_factors = vec![StiffnessFactor { axial: factor, bending: factor, ..StiffnessFactor::default() }];
        model.member_stiffness = [(0, 0), (1, 0)].into();
        close(solve(&model, &Default::default()).expect("free thermal beam").displacements[1][2], expected, 1.0e-6);
    }
}

#[test]
fn a_prestrain_shortens_a_free_truss_as_much_with_half_its_stiffness() {
    let mut model = prestrain_model(false);
    model.project.stiffness_factors = vec![StiffnessFactor { axial: 0.5, ..StiffnessFactor::default() }];
    model.member_stiffness.insert(0, 0);
    close(solve(&model, &Default::default()).expect("free pre-deformation").displacements[1][0], -0.006, 1.0e-9);
}

fn prestrain_model(fixed_end: bool) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Tie", 0.1, 0.1));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    let end_support = if fixed_end { Support::FIXED } else { Support { uy: true, uz: true, rx: true, ry: true, rz: true, ..Support::FREE } };
    node(&mut model, [6.0, 0.0, 0.0], end_support);
    member(&mut model, 0, 1, 0);
    model.members[0].kind = MemberKind::Truss;
    model.prestrain_loads.push(PrestrainLoad { case: 0, member: 0, strain: 0.001 });
    model
}

#[test]
fn positive_prestrain_produces_tension_in_a_fixed_truss() {
    let mut model = prestrain_model(true);
    let results = solve(&model, &Default::default()).expect("pre-tensioned truss");
    let expected = model.materials[0].elastic_modulus * model.sections[0].area * 0.001;
    close(member_forces_at(&model, &results, 0, 3.0).expect("axial force").axial, expected, 0.001);
    close(results.reactions[0][0], -expected, 0.001);
    close(results.reactions[1][0], expected, 0.001);
    model.members[0].kind = MemberKind::Beam;
    assert!(solve(&model, &Default::default()).is_err());
}

#[test]
fn free_truss_shortens_without_axial_force() {
    let model = prestrain_model(false);
    let results = solve(&model, &Default::default()).expect("free pre-deformation");
    close(results.displacements[1][0], -0.006, 1.0e-9);
    close(member_forces_at(&model, &results, 0, 3.0).expect("axial force").axial, 0.0, 0.001);
}
