// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The reaction at the top of a footing carried down to its base.
mod common;

use bimopen_structure::{
    AnalysisModel, CombinationTerm, FootingShape, FoundationData, FoundationPressureInput, FoundationVerificationData, LoadCombination, Material,
    NodeFoundationData, Results, Support, UnverifiedCheck, UnverifiedReason, VerificationKind, VerificationReport, footing_base_reaction, footing_weight,
    foundation_contact_pressure, verify, verify_combination,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, node};

#[test]
fn the_horizontal_force_bends_the_base_and_the_weight_loads_it() {
    // The ground pushes the 2 × 3 × 0.80 m footing with 30 kN along X, 20 along Y, 200 upwards and 50, 40 kN·m.
    // Weight 2500·9.81·4.8 = 117.72 kN. The top pushes the base through 0.80 m: the ground must answer with
    // Mx − 20·0.8 = 34 and My + 30·0.8 = 64 kN·m.
    let weight = footing_weight([2.0, 3.0, 0.80], 2500.0);
    close(weight, 117_720.0, 1.0e-12);
    let base = footing_base_reaction([30.0e3, 20.0e3, 200.0e3, 50.0e3, 40.0e3, 7.0e3], 0.80, weight);
    for (actual, expected) in base.into_iter().zip([30.0e3, 20.0e3, 317.72e3, 34.0e3, 64.0e3, 7.0e3]) {
        close(actual, expected, 1.0e-12);
    }
}

#[test]
fn a_cantilever_down_to_the_base_gives_the_same_moment() {
    // A column 3 m high pushed by H at its head on a footing 1 m high: at the top the ground answers with
    // −H and My = −3H, at the base with My = −4H, which is H·(3 + 1).
    let push = 10.0e3;
    let base = footing_base_reaction([-push, 0.0, 100.0e3, 0.0, -3.0 * push, 0.0], 1.0, 0.0);
    close(base[4], -4.0 * push, 1.0e-12);
    // On a base of 2 m: e = 0.4 m, 3·(1 − 0.4) = 1.8 m of contact, p = 2·100/(2·1.8) kPa.
    let input = FoundationPressureInput { axial_force: base[2], width: 2.0, length: 2.0, moment_width: base[4], moment_length: base[3] };
    close(foundation_contact_pressure(&input).expect("pressure").maximum_pressure, 200.0e3 / 3.6, 1.0e-9);
}

#[test]
fn a_footing_weighs_what_its_shape_holds() {
    let weight = |shape: FootingShape| FoundationData { height: 0.80, shape, ..Default::default() }.weight([2.0, 3.0], 2500.0);
    let unit = 2500.0 * 9.81;
    close(weight(FootingShape::Block).expect("block"), 4.8 * unit, 1.0e-12);
    // 0.30 m upright: 1.8 m³. Then 0.50 m from 2 × 3 to 0.5 × 0.6, ∫(2 − 1.5t)·(3 − 2.4t)·0.5 dt on 0…1 =
    // 0.5·(6 − 9.3/2 + 3.6/3) = 1.275 m³.
    let shape = FootingShape::Sloped { edge: 0.30, top: [0.5, 0.6] };
    close(weight(shape).expect("sloped"), 3.075 * unit, 1.0e-12);
    // A pyramid cut at half its height: 7/8 of the whole, 7/24·A·H with H = 1.60 m.
    let shape = FootingShape::Sloped { edge: 0.0, top: [1.0, 1.5] };
    close(weight(shape).expect("pyramid"), 7.0 / 24.0 * 6.0 * 1.60 * unit, 1.0e-12);
    // 2 × 3 × 0.40, 1.4 × 2 × 0.25 and 0.8 × 1 × 0.15 m: 2.4 + 0.7 + 0.12 m³.
    let shape = FootingShape::Stepped(vec![[1.4, 2.0, 0.25], [0.8, 1.0, 0.15]]);
    close(weight(shape).expect("stepped"), 3.22 * unit, 1.0e-12);
    // A sloped shape without its measures, a top wider than the base and steps higher than the footing have no weight.
    assert_eq!(weight(FootingShape::Sloped { edge: 0.0, top: [0.0; 2] }), None);
    assert_eq!(weight(FootingShape::Sloped { edge: 0.30, top: [2.5, 0.6] }), None);
    assert_eq!(weight(FootingShape::Stepped(vec![[1.0, 1.0, 0.80]])), None);
}

#[test]
fn the_report_reads_the_pressure_at_the_base() {
    // 2 × 2 m, 0.80 m high: 2500·9.81·3.2 = 78.48 kN. The ground answers a column with −20 kN, 200 kN and −30 kN·m:
    // at the base N = 278.48 kN and M = 46 kN·m, inside the kern: N/4 + 6·46/8 = 69.62 + 34.5 = 104.12 kPa.
    let mut model = AnalysisModel::default();
    let foot = node(&mut model, [0.0; 3], Support::FIXED);
    model.materials = vec![Material { density: 2500.0, ..Material::default() }];
    model.project.foundation_types = vec![FoundationData { height: 0.80, ..Default::default() }];
    let verification = Some(FoundationVerificationData { width: 2.0, length: 2.0, capacity_pressure: 300.0e3 });
    model.node_foundations.insert(foot, NodeFoundationData { verification, ..Default::default() });
    model.combinations = vec![LoadCombination { name: "1.3·G".into(), terms: vec![CombinationTerm { case: 0, factor: 1.3 }] }];
    let results = Results {
        case: 0,
        displacements: vec![[0.0; 6]],
        reactions: vec![[-20.0e3, 0.0, 200.0e3, 0.0, -30.0e3, 0.0]],
        members: Vec::new(),
        shells: Vec::new(),
        relative_residual: 0.0,
    };
    let pressure =
        |report: VerificationReport| report.entries.iter().find(|entry| entry.kind == VerificationKind::FoundationPressure).expect("entry").values[1].value;
    close(pressure(verify(&model, &results, &Default::default(), &Ntc2018).expect("report")), 104.12e3, 1.0e-9);
    // The weight goes with the permanent loads of the combination.
    close(pressure(verify_combination(&model, &model.combinations[0], 0, &[(0, results.clone())], &Ntc2018).expect("report")), 1.3 * 104.12e3, 1.0e-9);
    // A step of 1 × 1 × 0.50 m over 2 × 2 × 0.30: 1.7 m³ weigh 41.6925 kN, so N/4 + 34.5 = 94.923125 kPa.
    let stepped = FoundationData { height: 0.80, shape: FootingShape::Stepped(vec![[1.0, 1.0, 0.50]]), ..Default::default() };
    let block = std::mem::replace(&mut model.project.foundation_types[0], stepped);
    close(pressure(verify(&model, &results, &Default::default(), &Ntc2018).expect("report")), 94.923125e3, 1.0e-9);
    // A sloped footing without its measures has no weight: its check stays open and says why.
    model.project.foundation_types[0] = FoundationData { height: 0.80, shape: FootingShape::Sloped { edge: 0.0, top: [0.0; 2] }, ..Default::default() };
    let open = verify(&model, &results, &Default::default(), &Ntc2018).expect("report");
    let reason = |open: &UnverifiedReason| matches!(open, UnverifiedReason::Refused { message } if message.contains("misure del plinto"));
    assert!(open.entries.is_empty() && open.not_verified.iter().all(|check| check.node == Some(foot) && reason(&check.reason)), "{:?}", open.not_verified);
    let kinds = |report: &VerificationReport| report.not_verified.iter().map(|check| check.kind).collect::<Vec<_>>();
    // Each of the checks due is named, the sliding because the ground answers with a horizontal force.
    use VerificationKind::{FoundationBearing, FoundationOverturning, FoundationPressure, FoundationSliding};
    assert_eq!(kinds(&open), [FoundationPressure, FoundationOverturning, FoundationBearing, FoundationSliding]);
    // Without its height the weight and H·h are left out: the checks stay, 200/4 + 6·30/8 = 72.5 kPa, and the report says so.
    model.project.foundation_types[0] = FoundationData::default();
    let flat = verify(&model, &results, &Default::default(), &Ntc2018).expect("report");
    let height = |check: &&UnverifiedCheck| check.node == Some(foot) && check.reason.message().contains("altezza del plinto");
    assert_eq!(flat.not_verified.iter().filter(height).count(), 1, "{:?}", flat.not_verified);
    close(pressure(flat), 72.5e3, 1.0e-9);
    model.project.foundation_types[0] = block;
    // Where the case has no own weight only the moment moves: 200/4 + 34.5.
    model.load_cases[0].self_weight_factor = 0.0;
    close(pressure(verify(&model, &results, &Default::default(), &Ntc2018).expect("report")), 84.5e3, 1.0e-9);
    model.project.foundation_types[0].material = 7;
    let bare = verify(&model, &results, &Default::default(), &Ntc2018).expect("report");
    assert!(bare.entries.is_empty() && bare.not_verified.iter().all(|open| matches!(open.reason, UnverifiedReason::Refused { .. })));
    assert_eq!(kinds(&bare), kinds(&open));
}
