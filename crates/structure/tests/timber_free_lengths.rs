// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Free lengths of the columns of a braced timber frame: NTC 2018 §4.4.11.
mod common;
#[path = "common/other_code.rs"]
mod other_code;

use bimopen_structure::{
    AnalysisModel, LoadDuration, MaterialData, MaterialKind, MemberKind, MemberVerificationData, NodeLoad, Section, Settings, Support,
    TimberLengthInferenceOptions, V3, VerificationKind, VerificationReport, solve, verify,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};
use other_code::OtherMembers;

const KIND: VerificationKind = VerificationKind::TimberColumnStability;

/// A column 160 × 200 of two storeys of 3 m, the lower one cut at mid-height, 100 kN on its top; at each floor beams along X and Y, of which
/// `along_x` says those that are there.
fn column(along_x: [bool; 2], sway: Option<[bool; 2]>) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("160x200", 0.16, 0.20));
    let nodes: Vec<_> = [0.0, 1.5, 3.0, 6.0].map(|z| node(&mut model, [0.0, 0.0, z], if z == 0.0 { Support::FIXED } else { Support::FREE })).to_vec();
    for pair in nodes.windows(2) {
        let index = member(&mut model, pair[0], pair[1], 0);
        model.members[index].kind = MemberKind::Column;
    }
    for (floor, along_x) in [2, 3].into_iter().zip(along_x) {
        let z = model.nodes[nodes[floor]].position.z;
        for (there, end) in [(along_x, [4.0, 0.0, z]), (true, [0.0, 4.0, z])] {
            if there {
                let far = node(&mut model, end, Support::FIXED);
                let beam = member(&mut model, nodes[floor], far, 0);
                model.members[beam].kind = MemberKind::Beam;
            }
        }
    }
    let timber = MaterialData {
        kind: MaterialKind::Timber,
        timber_tension_strength: 14.0e6,
        timber_compression_strength: 21.0e6,
        timber_bending_strength: 24.0e6,
        timber_bending_strength_z: 24.0e6,
        timber_shear_strength: 4.0e6,
        timber_elastic_modulus_05: 7.4e9,
        timber_safety_factor: 1.5,
        ..Default::default()
    };
    model.materials[0].elastic_modulus = 11.0e9;
    model.project.material_data.insert(0, timber);
    model.project.timber_load_duration = LoadDuration::Medium;
    let inferred = sway.map(|sway| TimberLengthInferenceOptions { sway, ..Default::default() });
    for index in 0..3 {
        let design = MemberVerificationData { timber_length_inference: inferred, laterally_restrained: true, ..Default::default() };
        model.member_verification.insert(index, design);
    }
    model.node_loads.push(NodeLoad { case: 0, node: nodes[3], force: V3::new(0.0, 0.0, -1000.0e3), moment: V3::ZERO });
    model
}

fn report(model: &AnalysisModel, code: &dyn NormPlugin) -> VerificationReport {
    verify(model, &solve(model, &Settings::default()).expect("solution"), &Settings::default(), code).expect("report")
}

/// λrel about y and about z.
fn slenderness(model: &AnalysisModel, code: &dyn NormPlugin, member: usize) -> [f64; 2] {
    let report = report(model, code);
    let entry = report.entries.iter().find(|entry| entry.member == member && entry.kind == KIND).unwrap_or_else(|| panic!("{:?}", report.not_verified));
    [entry.values[2].value, entry.values[3].value]
}

fn why(model: &AnalysisModel, code: &dyn NormPlugin, member: usize) -> String {
    let report = report(model, code);
    assert!(report.entries.iter().all(|entry| entry.member != member || entry.kind != KIND));
    let open = report.not_verified.iter().find(|check| check.member == Some(member) && check.kind == KIND);
    open.expect("open").reason.message()
}

/// l0 = 3 m; i = 57.735 and 46.188 mm; λrel = l0/(i·π)·√(21/7400) = 0.881107 and 1.101384. The node in the storey, where nothing arrives, cuts nothing.
#[test]
fn a_braced_column_is_free_over_its_storey() {
    let model = column([true; 2], Some([false; 2]));
    for part in 0..3 {
        let [about_y, about_z] = slenderness(&model, &Ntc2018, part);
        close(about_y, 0.881_107, 1.0e-5);
        close(about_z, 1.101_384, 1.0e-5);
    }
    // Another code takes 0.8 of the storey.
    let [about_y, about_z] = slenderness(&model, &OtherMembers, 0);
    close(about_y, 0.8 * 0.881_107, 1.0e-5);
    close(about_z, 0.8 * 1.101_384, 1.0e-5);
}

/// Without the beam along X on the first floor, that way the column goes from the ground to the second one: 6 m for the bending about Y, z of the section.
#[test]
fn a_floor_holds_only_the_way_its_beams_go() {
    let [about_y, about_z] = slenderness(&column([false, true], Some([false; 2])), &Ntc2018, 0);
    let doubled = [about_y / 0.881_107, about_z / 1.101_384];
    assert!((doubled[0].max(doubled[1]) - 2.0).abs() < 1.0e-4 && (doubled[0].min(doubled[1]) - 1.0).abs() < 1.0e-4, "{doubled:?}");
}

/// The column says where its lengths come from and that they stand on the bracing declared; one with lengths given says nothing.
#[test]
fn a_column_says_where_its_lengths_come_from() {
    let notes = |model: &AnalysisModel, code: &dyn NormPlugin, member: usize| {
        let of_lengths = report(model, code).notes.into_iter().filter(|note| note.member == Some(member) && note.kind == KIND && note.not_asked.is_empty());
        of_lengths.map(|note| note.message).collect::<Vec<_>>()
    };
    let model = column([true; 2], Some([false; 2]));
    for (part, floors) in [(0, "a quota 0.00 e 3.00 m"), (1, "a quota 0.00 e 3.00 m"), (2, "a quota 3.00 e 6.00 m")] {
        let said = notes(&model, &Ntc2018, part);
        assert_eq!(said.len(), 1, "{said:?}");
        assert_eq!(said[0].matches(floors).count(), 2, "{said:?}");
        assert!(said[0].contains("3.00 m attorno a y") && said[0].contains("3.00 m attorno a z") && said[0].contains("dichiarato il controventamento"));
    }
    // 0.8·3 m by the other code; without the beam along X the storeys of the two ways are not the same.
    assert!(notes(&model, &OtherMembers, 0)[0].contains("2.40 m attorno a y"));
    let apart = &notes(&column([false, true], Some([false; 2])), &Ntc2018, 0)[0];
    assert!(apart.contains("a quota 0.00 e 6.00 m") && apart.contains("a quota 0.00 e 3.00 m"), "{apart}");
    // Drawn from the top.
    let mut downwards = model.clone();
    for member in &mut downwards.members[..3] {
        std::mem::swap(&mut member.start, &mut member.end);
    }
    assert_eq!(notes(&downwards, &Ntc2018, 2)[0].matches("a quota 3.00 e 6.00 m").count(), 2);
    let mut given = column([true; 2], None);
    given.member_verification.insert(0, MemberVerificationData { timber_effective_lengths: Some([6.0; 2]), ..Default::default() });
    assert!(notes(&given, &Ntc2018, 0).is_empty());
}

#[test]
fn what_the_model_does_not_say_is_asked_for_by_name() {
    let braced = "controventamento";
    // Nobody says that the bracing holds the floors; or it does not hold them along one direction.
    assert!(why(&column([true; 2], None), &Ntc2018, 0).contains(braced));
    assert!(why(&column([true; 2], Some([true, false])), &Ntc2018, 0).contains(braced));
    // The top that nothing holds along X.
    assert!(why(&column([true, false], Some([false; 2])), &Ntc2018, 2).contains(braced));
    // The Eurocode at hand has no such length.
    assert!(why(&column([true; 2], Some([false; 2])), &Eurocode::default(), 0).contains("not covered"));
    let given = MemberVerificationData { timber_effective_lengths: Some([6.0; 2]), ..Default::default() };
    let mut model = column([true; 2], None);
    model.member_verification.insert(0, given);
    close(slenderness(&model, &Ntc2018, 0)[0], 2.0 * 0.881_107, 1.0e-5);
}
