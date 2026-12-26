// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisModel, MemberLoad, Section, Support, V3, member_forces_at, solve};
use common::{close, member, node};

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
fn local_uniform_distributed_moment_matches_hermite_loads() {
    let mut model = fixed_beam();
    model.member_loads.push(MemberLoad { case: 0, member: 0, local_moment_per_length: V3::new(0.0, 120.0, 0.0), ..Default::default() });
    let result = solve(&model, &Default::default()).expect("local distributed bending moment");
    // m·x balances the shear everywhere: ends without moment, R = m = 120 N, couple R·L = 480 = m·L.
    close(result.reactions[0][2], -120.0, 1.0e-10);
    close(result.reactions[1][2], 120.0, 1.0e-10);
    assert!(result.reactions[0][4].abs() < 1.0e-9 && result.reactions[1][4].abs() < 1.0e-9);
    assert!(member_forces_at(&model, &result, 0, 1.0).expect("diagram at one metre").moment_y.abs() < 1.0e-9);
}

#[test]
fn global_trapezoidal_distributed_moment_matches_hermite_loads() {
    let mut model = fixed_beam();
    model.member_loads.push(MemberLoad {
        case: 0,
        member: 0,
        global_moment_per_length: V3::new(0.0, 0.0, 120.0),
        global_moment_per_length_end: Some(V3::new(0.0, 0.0, 240.0)),
        ..Default::default()
    });
    let result = solve(&model, &Default::default()).expect("global trapezoidal bending moment");
    // R = (m0 + m1)/2 = 180, M = (m1 − m0)L/12 = 40; about the first node 40 − 40 + 720 − 4·180 = 0.
    close(result.reactions[0][1], 180.0, 1.0e-10);
    close(result.reactions[1][1], -180.0, 1.0e-10);
    close(result.reactions[0][5], 40.0, 1.0e-10);
    close(result.reactions[1][5], -40.0, 1.0e-10);
    // −40 + 180·1 − (120·1 + 30·1²/2) = 5
    close(member_forces_at(&model, &result, 0, 1.0).expect("diagram at one metre").moment_z, 5.0, 1.0e-10);
}
