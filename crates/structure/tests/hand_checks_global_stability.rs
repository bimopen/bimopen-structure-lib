// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Global overturning with the solver's reactions, against values worked out by hand.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{AnalysisModel, GlobalStabilityData, Material, NodeLoad, Section, Settings, Support, evaluate_global_overturning, solve};
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};

fn column(horizontal: f64) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material::steel("Steel"));
    model.sections.push(Section { name: "Column".into(), area: 0.01, iy: 1.0e-4, iz: 1.0e-4, it: 1.0e-4, ..Default::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 0.0, 3.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(horizontal, 0.0, -100_000.0), moment: V3::ZERO });
    model
}

fn overturning_ratio(horizontal: f64, rotation_point: [f64; 3]) -> (f64, bool) {
    let model = column(horizontal);
    let results = solve(&model, &Settings::default()).expect("column solution");
    let data = GlobalStabilityData { rotation_point, rotation_axis_degrees: 90.0, ..Default::default() };
    let check = evaluate_global_overturning(&model, &results.reactions, &data, &Ntc2018).expect("overturning check");
    (check.ratio, check.satisfied)
}

#[test]
fn hand_check_overturning_fixed_column_about_downstream_edge() {
    // NTC 2018 §2.6.1 (EQU). Fixed column at (0,0,0), N = 100 kN at the top, H = 20 kN towards +x at h = 3 m,
    // rotation edge along y through (1,0,0). Stabilising: 100 kN x 1 m = 100 kN m; overturning: 20 kN x 3 m = 60 kN m.
    // Ratio = 100 / 60 = 1.6667 >= 1.0 -> satisfied.
    let (ratio, satisfied) = overturning_ratio(20_000.0, [1.0, 0.0, 0.0]);
    close(ratio, 100.0 / 60.0, 1.0e-9);
    assert!(satisfied);
    // H = 50 kN: overturning = 50 x 3 = 150 kN m, ratio = 100 / 150 = 0.6667 < 1.0 -> not satisfied.
    let (ratio, satisfied) = overturning_ratio(50_000.0, [1.0, 0.0, 0.0]);
    close(ratio, 100.0 / 150.0, 1.0e-9);
    assert!(!satisfied);
}

#[test]
fn hand_check_overturning_edge_below_the_base() {
    // Same column, rotation edge 0.5 m below the base at (1, 0, -0.5): the horizontal reaction adds its lever arm.
    // Overturning: 20 kN x (3 + 0.5) m = 70 kN m; stabilising: 100 kN x 1 m = 100 kN m; ratio = 100 / 70 = 1.4286.
    let (ratio, satisfied) = overturning_ratio(20_000.0, [1.0, 0.0, -0.5]);
    close(ratio, 100.0 / 70.0, 1.0e-9);
    assert!(satisfied);
}
