// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisModel, MemberLoad, Section, Support, member_forces_at, solve};
use common::{close, member, node};

#[test]
fn trapezoidal_torsion_matches_consistent_couples_and_diagram() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Rectangle", 0.2, 0.4));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [4.0, 0.0, 0.0], Support::FIXED);
    member(&mut model, 0, 1, 0);
    model.member_loads.push(MemberLoad { case: 0, member: 0, torsion_per_length: 120.0, torsion_per_length_end: Some(240.0), ..Default::default() });
    let result = solve(&model, &Default::default()).expect("distributed torsion");
    close(result.reactions[0][3], -320.0, 1.0e-10);
    close(result.reactions[1][3], -400.0, 1.0e-10);
    close(result.members[0].local_end_forces[3], -320.0, 1.0e-10);
    close(result.members[0].local_end_forces[9], -400.0, 1.0e-10);
    let station = member_forces_at(&model, &result, 0, 1.0).expect("torsional diagram at one metre");
    close(station.torsion, 185.0, 1.0e-10);
}
