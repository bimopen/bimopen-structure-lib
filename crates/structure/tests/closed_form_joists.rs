// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A floor joist under the NTC 2018 combinations against qL²/8 and qL²/24.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    ActionKind, AnalysisModel, CombinationRule, LoadCase, MemberLoad, PsiFactors, Section, Settings, Support, code_combination, solve_combination,
};
use bimopen_structure_norm_api::UseCategory;
use bimopen_structure_norm_ntc2018::{Ntc2018, ntc2018_action, ntc2018_use_factors};
use common::{close, member, node};

const SPAN: f64 = 5.0;
/// Structural weight, finishes and use on one joist (N/m).
const LOADS: [f64; 3] = [1_600.0, 1_100.0, 1_000.0];

fn joist(end: Support) -> AnalysisModel {
    let mut model = AnalysisModel {
        load_cases: ["G1", "G2", "Q"].iter().map(|name| LoadCase { name: (*name).into(), self_weight_factor: 0.0 }).collect(),
        ..Default::default()
    };
    model.sections.push(Section::rectangular("Joist", 0.12, 0.24));
    node(&mut model, [0.0, 0.0, 0.0], Support { rx: true, ..end });
    node(&mut model, [SPAN / 2.0, 0.0, 0.0], Support::FREE);
    node(&mut model, [SPAN, 0.0, 0.0], Support { ux: false, ..end });
    member(&mut model, 0, 1, 0);
    member(&mut model, 1, 2, 0);
    for (case, load) in LOADS.into_iter().enumerate() {
        for member in 0..2 {
            model.member_loads.push(MemberLoad { case, member, global_force_per_length: V3::new(0.0, 0.0, -load), ..Default::default() });
        }
    }
    model
}

fn midspan(model: &AnalysisModel, rule: CombinationRule) -> f64 {
    let actions = [
        ntc2018_action(0, ActionKind::PermanentStructural, PsiFactors::default()),
        ntc2018_action(1, ActionKind::PermanentNonStructural, PsiFactors::default()),
        ntc2018_action(2, ActionKind::Variable, ntc2018_use_factors(UseCategory::A)),
    ];
    let combination = code_combination("Joist", rule, Some(2), &actions, &Ntc2018).expect("valid combination");
    solve_combination(model, &combination, &Settings::default()).expect("stable joist").members[0].local_end_forces[10].abs()
}

#[test]
fn the_midspan_moment_of_a_joist_follows_the_combinations() {
    let ultimate = 1.3 * LOADS[0] + 1.5 * LOADS[1] + 1.5 * LOADS[2];
    let service: f64 = LOADS.iter().sum();
    for (end, divisor) in [(Support::PINNED, 8.0), (Support::FIXED, 24.0)] {
        let model = joist(end);
        close(midspan(&model, CombinationRule::Fundamental), ultimate * SPAN * SPAN / divisor, 0.001);
        close(midspan(&model, CombinationRule::Characteristic), service * SPAN * SPAN / divisor, 0.001);
    }
}
