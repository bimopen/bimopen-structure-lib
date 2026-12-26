// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisModel, MemberLoad, MemberLoadPoint, Section, Support, V3, member_forces_at, solve};
use common::{close, member, node};

fn triangular_load(local: bool) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    node(&mut model, [0.0, 0.0, 0.0], Support::PINNED);
    node(&mut model, [6.0, 0.0, 0.0], Support::PINNED);
    member(&mut model, 0, 1, 0);
    model.member_loads.push(MemberLoad {
        case: 0,
        member: 0,
        global_force_per_length: if local { V3::ZERO } else { V3::new(0.0, 0.0, -12_000.0) },
        global_force_per_length_end: Some(V3::ZERO),
        global_force_per_length_points: Vec::new(),
        local_force_per_length: if local { V3::new(0.0, 0.0, -12_000.0) } else { V3::ZERO },
        local_force_per_length_end: Some(V3::ZERO),
        local_force_per_length_points: Vec::new(),
        torsion_per_length: 0.0,
        torsion_per_length_end: None,
        global_moment_per_length: V3::ZERO,
        global_moment_per_length_end: None,
        local_moment_per_length: V3::ZERO,
        local_moment_per_length_end: None,
        source_floor: None,
    });
    model
}

fn verify(local: bool) {
    let model = triangular_load(local);
    let results = solve(&model, &Default::default()).expect("stable trapezoidal beam");
    close(results.reactions[0][2], 24_000.0, 0.001);
    close(results.reactions[1][2], 12_000.0, 0.001);
    let middle = member_forces_at(&model, &results, 0, 3.0).expect("midpoint diagram");
    close(middle.moment_y, 27_000.0, 0.001);
}

#[test]
fn global_trapezoidal_load_has_expected_reactions_and_diagram() {
    verify(false);
}

#[test]
fn local_trapezoidal_load_has_expected_reactions_and_diagram() {
    verify(true);
}

#[test]
fn symmetric_piecewise_trapezoid_has_expected_reactions_and_diagram() {
    let mut model = triangular_load(false);
    let load = &mut model.member_loads[0];
    load.global_force_per_length = V3::ZERO;
    load.global_force_per_length_end = Some(V3::ZERO);
    load.global_force_per_length_points =
        [1.0 / 3.0, 2.0 / 3.0].into_iter().map(|fraction| MemberLoadPoint { fraction, force: V3::new(0.0, 0.0, -12_000.0) }).collect();
    let results = solve(&model, &Default::default()).expect("stable piecewise beam");
    close(results.reactions[0][2], 24_000.0, 0.001);
    close(results.reactions[1][2], 24_000.0, 0.001);
    let middle = member_forces_at(&model, &results, 0, 3.0).expect("midpoint diagram");
    close(middle.moment_y, 46_000.0, 0.001);
}

#[test]
fn symmetric_piecewise_triangle_has_expected_reactions_and_diagram() {
    let mut model = triangular_load(false);
    let load = &mut model.member_loads[0];
    load.global_force_per_length = V3::ZERO;
    load.global_force_per_length_end = Some(V3::ZERO);
    load.global_force_per_length_points = vec![MemberLoadPoint { fraction: 0.5, force: V3::new(0.0, 0.0, -12_000.0) }];
    let results = solve(&model, &Default::default()).expect("stable piecewise beam");
    close(results.reactions[0][2], 18_000.0, 0.001);
    close(results.reactions[1][2], 18_000.0, 0.001);
    let middle = member_forces_at(&model, &results, 0, 3.0).expect("midpoint diagram");
    close(middle.moment_y, 36_000.0, 0.001);
}

#[test]
fn piecewise_load_rejects_unsorted_points() {
    let mut model = triangular_load(false);
    model.member_loads[0].global_force_per_length_points =
        vec![MemberLoadPoint { fraction: 0.6, force: V3::new(0.0, 0.0, -12_000.0) }, MemberLoadPoint { fraction: 0.4, force: V3::new(0.0, 0.0, -12_000.0) }];
    assert!(matches!(solve(&model, &Default::default()), Err(bimopen_structure::AnalysisError::InvalidProperties { .. })));
}

/// A triangular load on a beam fixed at both ends: qL²/30 and qL²/20, 3qL/20 and 7qL/20.
#[test]
fn a_fixed_beam_leans_on_the_heavier_end() {
    for local in [false, true] {
        let mut model = triangular_load(local);
        model.nodes.iter_mut().for_each(|node| node.support = Support::FIXED);
        let results = solve(&model, &Default::default()).expect("fixed beam");
        // q = 12 kN/m at the first end, L = 6 m.
        close(results.reactions[0][2], 25_200.0, 1.0e-9);
        close(results.reactions[1][2], 10_800.0, 1.0e-9);
        close(results.reactions[0][4].abs(), 21_600.0, 1.0e-9);
        close(results.reactions[1][4].abs(), 14_400.0, 1.0e-9);
    }
}

/// On a beam fixed at both ends a load that peaks at the middle gives 5qL²/96, a plateau between ramps of a
/// q·(L³ − 2a²L + a³)/(12L).
#[test]
fn a_piecewise_load_holds_a_fixed_beam() {
    // q = 12 kN/m, L = 6 m, a = 2 m: 5·12·36/96 = 22.5 and 12·(216 − 48 + 8)/72 = 29.333 kN·m.
    for (fractions, moment) in [(vec![0.5], 22_500.0), (vec![1.0 / 3.0, 2.0 / 3.0], 88_000.0 / 3.0)] {
        let mut model = triangular_load(false);
        model.nodes.iter_mut().for_each(|node| node.support = Support::FIXED);
        let load = &mut model.member_loads[0];
        load.global_force_per_length = V3::ZERO;
        load.global_force_per_length_points = fractions.into_iter().map(|fraction| MemberLoadPoint { fraction, force: V3::new(0.0, 0.0, -12_000.0) }).collect();
        let results = solve(&model, &Default::default()).expect("fixed beam");
        close(results.reactions[0][4].abs(), moment, 1.0e-9);
        close(results.reactions[1][4].abs(), moment, 1.0e-9);
    }
}
