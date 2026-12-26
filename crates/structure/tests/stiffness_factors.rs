// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisModel, NodeLoad, Section, StiffnessFactor, Support, V3, solve};
use common::{close, member, node};

#[test]
fn stiffness_factors_scale_axial_and_flexural_response() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Section", 0.2, 0.4));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [4.0, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(1000.0, 0.0, -10_000.0), moment: V3::ZERO });
    let baseline = solve(&model, &Default::default()).expect("baseline");
    model.project.stiffness_factors[0] = StiffnessFactor { name: "Half".into(), axial: 0.5, bending: 0.5, ..StiffnessFactor::default() };
    model.member_stiffness.insert(0, 0);
    let reduced = solve(&model, &Default::default()).expect("reduced stiffness");
    close(reduced.displacements[1][0], 2.0 * baseline.displacements[1][0], 1.0e-8);
    close(reduced.displacements[1][2], 2.0 * baseline.displacements[1][2], 1.0e-8);
}
