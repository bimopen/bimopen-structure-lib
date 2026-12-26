// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Strong columns and weak beams with the resisting moments of the sections, NTC 2018 [7.4.4].
mod common;
#[path = "common/other_code.rs"]
mod other_code;
#[path = "common/rc_by_hand.rs"]
mod rc_by_hand;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, MaterialData, MemberKind, MemberReinforcementData, MemberVerificationData, NodeLoad, RebarLayerData, Section, Support, VerificationKind,
    VerificationReport, solve, verify,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};

/// fcd = 0.85·30/1.5 (NTC 2018 [4.1.3]) and fyd = 450/1.15.
const FCD: f64 = 17.0e6;
const FYD: f64 = 450.0e6 / 1.15;
/// Resultant and centroid of the parabola-rectangle diagram at εcu = 0.0035: 17/21 and 99/238.
const FILL: f64 = 17.0 / 21.0;
const CENTRE: f64 = 99.0 / 238.0;

fn bars(depth: f64, count: u32) -> RebarLayerData {
    RebarLayerData { position: 0.0, depth, diameter: 0.020, count }
}

fn area(count: u32) -> f64 {
    f64::from(count) * std::f64::consts::PI * 0.020 * 0.020 / 4.0
}

/// Two storeys of a 40 × 40 column with a beam 30 × 50 that leaves the middle joint along Y.
fn joint(axial: f64, push: f64) -> VerificationReport {
    turned_joint(axial, push, 0.0)
}

/// The same with the beam and the push a right angle away from Y and the columns turned with them.
fn turned_joint(axial: f64, push: f64, angle: f64) -> VerificationReport {
    checked(&turned_model(axial, push, angle))
}

fn turned_model(axial: f64, push: f64, angle: f64) -> AnalysisModel {
    let along = V3::new(-angle.sin(), angle.cos(), 0.0);
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections = vec![Section::rectangular("Column", 0.40, 0.40), Section::rectangular("Beam", 0.30, 0.50)];
    node(&mut model, [0.0; 3], Support::FIXED);
    node(&mut model, [0.0, 0.0, 3.0], Support::FREE);
    node(&mut model, [0.0, 0.0, 6.0], Support::FREE);
    node(&mut model, [4.0 * along.x, 4.0 * along.y, 3.0], Support::FREE);
    for (start, end, section, kind) in [(0, 1, 0, MemberKind::Column), (1, 2, 0, MemberKind::Column), (1, 3, 1, MemberKind::Beam)] {
        let index = member(&mut model, start, end, section);
        model.members[index].kind = kind;
        model.members[index].angle = if kind == MemberKind::Column { angle } else { 0.0 };
        let longitudinal = if kind == MemberKind::Beam { vec![bars(0.45, 6)] } else { vec![bars(0.05, 4), bars(0.35, 4)] };
        model
            .member_reinforcement
            .insert(index, MemberReinforcementData { longitudinal, shear: Default::default(), stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() });
        model.member_verification.insert(index, MemberVerificationData { rc_hierarchy: true, ..Default::default() });
    }
    model.project.material_data.insert(0, MaterialData::c30_37_b450c());
    model.node_loads.push(NodeLoad { case: 0, node: 2, force: V3::new(push * along.x, push * along.y, -axial), moment: V3::ZERO });
    model.project.case_limit_states.insert(0, bimopen_structure::VerificationLimitState::Seismic);
    model
}

fn checked(model: &AnalysisModel) -> VerificationReport {
    checked_by(model, &Ntc2018)
}

fn checked_by(model: &AnalysisModel, norm: &dyn NormPlugin) -> VerificationReport {
    let results = solve(model, &Default::default()).expect("joint");
    verify(model, &results, &Default::default(), norm).expect("joint report")
}

/// Resisting moments of the beam and of one column by hand.
fn resistances(axial: f64) -> (f64, f64) {
    // The beam has bars below only: it resists where it sags. x = As·fyd/(17/21·b·fcd) = 0.179 m.
    let tension = area(6) * FYD;
    let beam = tension * (0.45 - CENTRE * tension / (FILL * 0.30 * FCD));
    // Columns under N = 1 MN, both layers yielded: x = N/(17/21·b·fcd) = 0.182 m.
    (beam, axial * (0.20 - CENTRE * axial / (FILL * 0.40 * FCD)) + area(4) * FYD * 0.30)
}

#[test]
fn hierarchy_compares_resisting_moments_and_not_those_of_the_analysis() {
    let axial = 1.0e6;
    let report = joint(axial, 0.0);
    let (beam, column) = resistances(axial);
    let entries: Vec<_> = report.entries.iter().filter(|entry| entry.kind == VerificationKind::RcHierarchy).collect();
    // The joint is the head of the lower column and the foot of the upper one; base and top have no beam.
    assert_eq!(entries.len(), 2);
    for entry in entries {
        close(entry.values[0].value, 2.0 * column, 2.0e-3);
        close(entry.values[1].value, 1.3 * beam, 2.0e-3);
        close(entry.utilization, 1.3 * beam / (2.0 * column), 4.0e-3);
        assert!(entry.satisfied);
    }
}

#[test]
fn a_column_moment_of_the_other_sense_goes_whole_with_the_beams() {
    // A push at the top bends both columns on the same side at the joint: opposite senses on the node.
    // NTC 2018 §7.4.4.2.1: the greater moment stays alone, the smaller joins ΣMb inside 1.3·ΣMb.
    let axial = 1.0e6;
    let report = joint(axial, 1_000.0);
    let (beam, column) = resistances(axial);
    let entries: Vec<_> = report.entries.iter().filter(|entry| entry.kind == VerificationKind::RcHierarchy).collect();
    assert_eq!(entries.len(), 2);
    for entry in entries {
        close(entry.values[0].value, column, 2.0e-3);
        close(entry.values[1].value, 1.3 * (beam + column), 2.0e-3);
        assert!(!entry.satisfied);
    }
}

/// By the other code the columns stay together and are asked 1.2·ΣMb + 20 kN·m. Its strains 0.0018 and 0.003 fill 0.8 of the diagram with
/// the centre at 0.4125, fcd = 0.9·30/1.5 = 18 MPa: x = 737.58/(0.8·0.30·18e3) = 0.17073 m, Mb = 737.58·(0.45 − 0.4125·0.17073) = 279.96 kN·m,
/// 355.96 kN·m in all.
#[test]
fn another_code_keeps_the_columns_together() {
    let sums = |push: f64| {
        let mut model = turned_model(1.0e6, push, 0.0);
        model.member_covers = (0..3).map(|member| (member, 0.03)).collect();
        let report = checked_by(&model, &other_code::OtherMembers);
        let entry = report.entries.iter().find(|entry| entry.kind == VerificationKind::RcHierarchy);
        let entry = entry.unwrap_or_else(|| panic!("{:?}", report.not_verified));
        [entry.values[0].value, entry.values[1].value]
    };
    let (still, pushed) = (sums(0.0), sums(1_000.0));
    close(still[1], 355.96e3, 2.0e-3);
    close(pushed[0], still[0], 1.0e-9);
    close(pushed[1], still[1], 1.0e-9);
}

#[test]
fn the_design_strength_of_concrete_carries_the_long_term_coefficient() {
    let report = joint(1.0e6, 0.0);
    let entry = report.entries.iter().find(|entry| entry.kind == VerificationKind::RcSeismicAxial).expect("axial entry");
    // NTC 2018 §7.4.4.2.1: capacity = coefficient · Ac · fcd.
    close(entry.values[1].value, entry.values[2].value * 0.16 * FCD, 1.0e-9);
}

#[test]
fn hierarchy_follows_the_turn_of_the_columns() {
    // The bars of a turned column stay on its own two faces: across the beam it would resist another moment.
    let axial = 1.0e6;
    let (beam, column) = resistances(axial);
    let turn = std::f64::consts::FRAC_PI_2;
    for (push, resisting, asked) in [(0.0, 2.0 * column, 1.3 * beam), (1_000.0, column, 1.3 * (beam + column))] {
        let report = turned_joint(axial, push, turn);
        let entries: Vec<_> = report.entries.iter().filter(|entry| entry.kind == VerificationKind::RcHierarchy).collect();
        assert_eq!(entries.len(), 2);
        for entry in entries {
            close(entry.values[0].value, resisting, 2.0e-3);
            close(entry.values[1].value, asked, 2.0e-3);
        }
    }
}

/// The places where the hierarchy of concrete is compared, with ΣMc and 1.3·ΣMb.
fn places(model: &AnalysisModel) -> Vec<(usize, f64, f64, f64)> {
    let entries = checked(model).entries;
    entries
        .iter()
        .filter(|entry| entry.kind == VerificationKind::RcHierarchy)
        .map(|entry| (entry.member, entry.station, entry.values[0].value, entry.values[1].value))
        .collect()
}

#[test]
fn a_beam_leaves_the_sum_for_the_moment_it_does_not_transmit_and_for_no_other() {
    let (beam, _) = resistances(1.0e6);
    for released in [[true, false, false], [false, false, true]] {
        let mut model = turned_model(1.0e6, 0.0, 0.0);
        model.members[2].releases[0] = released;
        let places = places(&model);
        assert_eq!(places.len(), 2, "{released:?}");
        close(places[0].3, 1.3 * beam, 2.0e-3);
    }
    let mut model = turned_model(1.0e6, 0.0, 0.0);
    model.members[2].releases[0] = [false, true, false];
    assert!(places(&model).is_empty());
}

/// §7.4.4.2.1 leaves out the head of the columns of the last floor: where the building goes on from another node, the floor is not the last.
#[test]
fn the_head_of_a_column_is_compared_where_the_next_one_stands_out_of_line() {
    let mut model = turned_model(1.0e6, 0.0, 0.0);
    model.members[1].start = 3;
    model.nodes[2].position.y = 4.0;
    let ends: Vec<_> = places(&model).iter().map(|place| (place.0, place.1)).collect();
    assert_eq!(ends, [(0, 3.0), (1, 0.0)]);
    // Without the column above, the floor is the last one.
    model.members[1].kind = MemberKind::Beam;
    assert!(places(&model).is_empty());
}

/// Square columns with four corner bars and a beam at 45°: along itself it enters whole, and each column resists on its diagonal.
#[test]
fn a_beam_oblique_to_the_columns_bends_them_on_the_diagonal() {
    let axial = 1.0e6;
    let mut model = turned_model(axial, 0.0, std::f64::consts::FRAC_PI_4);
    for column in 0..2 {
        model.members[column].angle = 0.0;
        model.member_covers.insert(column, 0.040);
        model.member_reinforcement.get_mut(&column).expect("column").longitudinal = vec![bars(0.05, 2), bars(0.35, 2)];
        model.member_reinforcement.get_mut(&column).expect("column").shear.stirrup_diameter = 0.0;
    }
    // From a corner the section widens to its middle; the bars lie 0.05·√2 from the corners, two on the other diagonal.
    let diagonal = 0.40 * 2.0_f64.sqrt();
    let across = [(0.05 * 2.0_f64.sqrt(), area(1)), (diagonal / 2.0, area(2)), (0.35 * 2.0_f64.sqrt(), area(1))];
    let column = rc_by_hand::moment(diagonal, |at| 2.0 * at.min(diagonal - at), &across, rc_by_hand::ntc(30.0e6), axial);
    let straight = rc_by_hand::moment(0.40, |_| 0.40, &[(0.05, area(2)), (0.35, area(2))], rc_by_hand::ntc(30.0e6), axial);
    let (beam, _) = resistances(axial);
    // Along the axes of the column the beam would count for √2/2 against a greater moment.
    assert!(beam / column > beam * std::f64::consts::FRAC_1_SQRT_2 / straight);
    let places = places(&model);
    assert_eq!(places.len(), 2);
    for (_, _, columns, required) in places {
        close(columns, 2.0 * column, 2.0e-3);
        close(required, 1.3 * beam, 2.0e-3);
    }
}
