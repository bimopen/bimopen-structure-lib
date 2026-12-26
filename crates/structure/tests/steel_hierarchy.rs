// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Strong columns and weak beams of a steel frame along each direction of the frame, NTC 2018 [7.5.11].
mod common;
#[path = "common/material.rs"]
mod material;
#[path = "common/other_code.rs"]
mod other_code;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, MaterialData, MaterialKind, MemberKind, MemberVerificationData, NodeLoad, ProfileData, ProfileKind, Section, Support, VerificationKind,
    VerificationLimitState, VerificationReport, solve, verify,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4};

/// 235/1.05 MPa.
const FYD: f64 = 235.0e6 / 1.05;
const AXIAL: f64 = 100.0e3;
/// Plastic moduli of the columns about their strong and weak axes, given by hand.
const COLUMN: [f64; 2] = [0.002, 0.0003];
/// A profile whose shape is not described: 2·0.15·0.0107 + 0.2786·0.009.
const AREA: f64 = 0.005_717_4;

fn section() -> Section {
    Section::i_symmetric("I", 0.15, 0.30, 0.0107, 0.009)
}

fn designed(moduli: [Option<f64>; 2], steel_hierarchy: bool) -> MemberVerificationData {
    let [steel_plastic_modulus_y, steel_plastic_modulus_z] = moduli;
    MemberVerificationData { steel_plastic_modulus_y, steel_plastic_modulus_z, steel_hierarchy, ..Default::default() }
}

/// Two storeys of columns turned by `angle`, under their axial force alone, and at the middle node a beam for each direction in plan with
/// its strong modulus.
fn joint(angle: f64, beams: &[(f64, f64)]) -> AnalysisModel {
    let mut model = AnalysisModel { sections: vec![section()], ..Default::default() };
    model.load_cases[0].self_weight_factor = 0.0;
    for (height, support) in [(0.0, Support::FIXED), (3.0, Support::FREE), (6.0, Support::FREE)] {
        node(&mut model, [0.0, 0.0, height], support);
    }
    for (start, end) in [(0, 1), (1, 2)] {
        let index = member(&mut model, start, end, 0);
        model.members[index].kind = MemberKind::Column;
        model.members[index].angle = angle;
        model.member_verification.insert(index, designed(COLUMN.map(Some), true));
    }
    for (direction, modulus) in beams {
        let far = node(&mut model, [4.0 * direction.cos(), 4.0 * direction.sin(), 3.0], Support::FREE);
        let index = member(&mut model, 1, far, 0);
        model.member_verification.insert(index, designed([Some(*modulus), Some(0.0001)], false));
    }
    model.project.material_data.insert(0, MaterialData { kind: MaterialKind::Steel, ..material::data() });
    model.node_loads.push(NodeLoad { case: 0, node: 2, force: V3::new(0.0, 0.0, -AXIAL), moment: V3::ZERO });
    model.project.case_limit_states.insert(0, VerificationLimitState::Seismic);
    model
}

fn report(model: &AnalysisModel) -> VerificationReport {
    let results = solve(model, &Default::default()).expect("solved");
    verify(model, &results, &Default::default(), &Ntc2018).expect("report")
}

/// ΣMc and γRd·ΣMb of the entries, all of one node, and whether it is satisfied.
fn compared(model: &AnalysisModel) -> (f64, f64, bool) {
    let report = report(model);
    let entries: Vec<_> = report.entries.iter().filter(|entry| entry.kind == VerificationKind::SteelHierarchy).collect();
    let first = entries.first().unwrap_or_else(|| panic!("no entry: {:?}", report.not_verified));
    assert!(entries.iter().all(|entry| entry.values == first.values));
    (first.values[0].value, first.values[1].value, first.satisfied)
}

/// Why the hierarchy of the columns is not verified; nothing of it is compared.
fn unverified(model: &AnalysisModel) -> Vec<String> {
    let report = report(model);
    assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::SteelHierarchy), "compared");
    report.not_verified.iter().filter(|check| check.kind == VerificationKind::SteelHierarchy).map(|check| check.reason.message()).collect()
}

/// Of an unknown shape the code gives the linear domain alone.
fn left() -> f64 {
    1.0 - AXIAL / (AREA * FYD)
}

#[test]
fn a_column_bent_about_its_weak_axis_resists_with_its_weak_modulus() {
    // The local y axis of a column is the global X: a beam along X bends it about z, one along Y about y.
    let (columns, required, satisfied) = compared(&joint(0.0, &[(0.0, 0.0005)]));
    close(columns, 2.0 * 0.0003 * FYD * left(), 1.0e-9);
    close(required, 1.3 * 0.0005 * FYD, 1.0e-9);
    assert!(!satisfied);
    let (columns, required, satisfied) = compared(&joint(0.0, &[(FRAC_PI_2, 0.0005)]));
    close(columns, 2.0 * 0.002 * FYD * left(), 1.0e-9);
    close(required, 1.3 * 0.0005 * FYD, 1.0e-9);
    assert!(satisfied);
}

#[test]
fn a_beam_across_the_action_does_not_enter_the_sum() {
    // Columns of the same strength both ways: 2·0.001 against 1.3·0.0012 along Y and 1.3·0.0009 along X, not against 1.3·0.0021.
    let mut model = joint(0.0, &[(FRAC_PI_2, 0.0012), (0.0, 0.0009)]);
    for column in 0..2 {
        model.member_verification.insert(column, designed([Some(0.001); 2], true));
    }
    let (columns, required, satisfied) = compared(&model);
    close(columns, 2.0 * 0.001 * FYD * left(), 1.0e-9);
    close(required, 1.3 * 0.0012 * FYD, 1.0e-9);
    assert!(satisfied);
}

#[test]
fn a_frame_turned_whole_is_compared_like_the_straight_one() {
    let beams = [(0.0, 0.0002), (FRAC_PI_2, 0.0012), (std::f64::consts::PI, 0.0002)];
    let straight = compared(&joint(0.0, &beams));
    let turned = compared(&joint(FRAC_PI_4, &beams.map(|(direction, modulus)| (direction + FRAC_PI_4, modulus))));
    close(turned.0, straight.0, 1.0e-9);
    close(turned.1, straight.1, 1.0e-9);
    close(straight.1, 1.3 * 0.0004 * FYD, 1.0e-9);
}

#[test]
fn beams_oblique_to_the_columns_are_projected_on_the_action() {
    // One beam at 45°: along itself it enters whole and each column resists by M·(cos/Mz + sin/My) = 1, [4.2.39].
    let (columns, required, _) = compared(&joint(0.0, &[(FRAC_PI_4, 0.0005)]));
    let oblique = 1.0 / (FRAC_1_SQRT_2 / 0.0003 + FRAC_1_SQRT_2 / 0.002);
    close(columns, 2.0 * oblique * FYD * left(), 1.0e-9);
    close(required, 1.3 * 0.0005 * FYD, 1.0e-9);
    // Two at ±45°: along the weak direction √2/2 of each, 1.414·Mb against 0.0003, worse than Mb against the oblique 0.000369.
    let (columns, required, _) = compared(&joint(0.0, &[(FRAC_PI_4, 0.0005), (-FRAC_PI_4, 0.0005)]));
    close(columns, 2.0 * 0.0003 * FYD * left(), 1.0e-9);
    close(required, 1.3 * 2.0 * FRAC_1_SQRT_2 * 0.0005 * FYD, 1.0e-9);
}

#[test]
fn without_the_weak_modulus_the_strong_one_does_not_stand_for_it() {
    let mut model = joint(0.0, &[(0.0, 0.0001)]);
    model.member_verification.insert(1, designed([Some(0.002), None], true));
    let reasons = unverified(&model);
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert!(reasons.iter().all(|reason| reason.contains("M2") && reason.contains("asse debole")), "{reasons:?}");
    // About the strong axis alone nothing is missing: the beam runs along Y.
    let mut strong = joint(0.0, &[(FRAC_PI_2, 0.0005)]);
    strong.member_verification.insert(1, designed([Some(0.002), None], true));
    assert!(compared(&strong).2);
}

/// n = 600/(5 717.4·0.22381) = 0.469 and a = (A − 2·b·tf)/A = 0.4386: [4.2.33] about the strong axis, [4.2.35] about the weak one.
#[test]
fn the_axial_force_leaves_each_axis_the_share_of_the_code() {
    let mut strong = joint(0.0, &[(FRAC_PI_2, 0.0005)]);
    let mut weak = joint(0.0, &[(0.0, 0.0005)]);
    for model in [&mut strong, &mut weak] {
        model.project.profile_data.insert(0, ProfileData { kind: ProfileKind::I, dimensions: [0.30, 0.15, 0.0107, 0.009], ..Default::default() });
        model.node_loads[0].force.z = -600.0e3;
    }
    let (n, a) = (600.0e3 / (AREA * FYD), (AREA - 2.0 * 0.15 * 0.0107) / AREA);
    close(compared(&strong).0, 2.0 * 0.002 * FYD * (1.0 - n) / (1.0 - 0.5 * a), 1.0e-9);
    close(compared(&weak).0, 2.0 * 0.0003 * FYD * (1.0 - ((n - a) / (1.0 - a)).powi(2)), 1.0e-9);
    // Under n ≤ a the weak axis keeps it whole.
    weak.node_loads[0].force.z = -AXIAL;
    close(compared(&weak).0, 2.0 * 0.0003 * FYD, 1.0e-9);
}

#[test]
fn a_beam_leaves_the_sum_for_the_moment_it_does_not_transmit_and_for_no_other() {
    let beams = [(0.0, 0.0005)];
    let with = |angle: f64, released: [bool; 3]| {
        let mut model = joint(0.0, &beams);
        model.members[2].angle = angle;
        model.members[2].releases[0] = released;
        model
    };
    // Free in torsion or sideways, the beam still bends the columns in its vertical plane.
    for released in [[true, false, false], [false, false, true], [true, false, true]] {
        close(compared(&with(0.0, released)).1, 1.3 * 0.0005 * FYD, 1.0e-9);
    }
    // On its side it bends them with its weak modulus.
    close(compared(&with(FRAC_PI_2, [true, true, false])).1, 1.3 * 0.0001 * FYD, 1.0e-9);
    for (angle, released) in [(0.0, [false, true, false]), (FRAC_PI_2, [false, false, true])] {
        assert!(unverified(&with(angle, released)).is_empty());
    }
}

#[test]
fn a_column_resists_about_an_axis_only_where_it_is_not_hinged() {
    let hinged = |released: [[bool; 3]; 2]| {
        let mut model = joint(0.0, &[(0.0, 0.0001)]);
        // Held at the head of the upper column and at the end of the beam, a hinge makes no mechanism.
        for held in [2, 3] {
            model.nodes[held].support = Support { uz: held == 3, ..Support::FIXED };
        }
        model.members[0].releases[1] = released[0];
        model.members[1].releases[0] = released[1];
        model
    };
    let (free, about_z, about_y) = ([false; 3], [false, false, true], [false, true, false]);
    close(compared(&hinged([free, about_y])).0, 2.0 * 0.0003 * FYD * left(), 1.0e-3);
    close(compared(&hinged([free, about_z])).0, 0.0003 * FYD * left(), 1.0e-3);
    let reasons = unverified(&hinged([about_z, about_z]));
    assert!(reasons.len() == 2 && reasons.iter().all(|reason| reason.contains("momento resistente")), "{reasons:?}");
}

/// Two columns above the node, out of line with the one below: the push bends them against it, and the lesser side goes with the beams.
#[test]
fn columns_out_of_line_are_summed_by_the_sense_they_give_the_node() {
    let mut model = joint(0.0, &[(0.0, 0.0005)]);
    model.nodes[2].position.x = -0.5;
    let other = node(&mut model, [0.5, 0.0, 6.0], Support::FREE);
    let index = member(&mut model, 1, other, 0);
    model.members[index].kind = MemberKind::Column;
    model.member_verification.insert(index, designed(COLUMN.map(Some), true));
    model.node_loads = [2, other].map(|node| NodeLoad { case: 0, node, force: V3::new(10.0, 0.0, 0.0), moment: V3::ZERO }).to_vec();
    let (columns, required, satisfied) = compared(&model);
    close(columns, 2.0 * 0.0003 * FYD, 1.0e-3);
    close(required, 1.3 * (0.0005 + 0.0003) * FYD, 1.0e-3);
    assert!(!satisfied);
}

/// Class 1 has the plastic moment, class 3 the elastic one (§4.2.4.1.2.3) and class 4 no moment without its effective section: webs of
/// 278.6 mm in compression with c/t = 31, 39 and 46 against 33, 38 and 42 (tab. 4.2.III).
#[test]
fn a_column_has_the_moment_of_its_class() {
    let with = |web: f64| {
        let mut model = joint(0.0, &[(FRAC_PI_2, 0.0002)]);
        model.sections[0] = Section::i_symmetric("I", 0.15, 0.30, 0.0107, web);
        model.project.profile_data.insert(0, ProfileData { kind: ProfileKind::I, dimensions: [0.30, 0.15, 0.0107, web], ..Default::default() });
        for column in 0..2 {
            model.member_verification.insert(column, designed([None; 2], true));
        }
        model
    };
    let plastic = 0.15 * 0.0107 * (0.30 - 0.0107) + 0.009 * 0.2786_f64.powi(2) / 4.0;
    close(compared(&with(0.009)).0, 2.0 * plastic * FYD, 1.0e-6);
    let thin = with(0.0071);
    let (elastic, area) = (thin.sections[0].iy / 0.15, thin.sections[0].area);
    close(compared(&thin).0, 2.0 * elastic * FYD * (1.0 - AXIAL / (area * FYD)), 1.0e-6);
    let reasons = unverified(&with(0.006));
    assert!(reasons.len() == 2 && reasons.iter().all(|reason| reason.contains("classe 4")), "{reasons:?}");
}

/// A beam of concrete on columns of steel: its moment is not that of steel, nor nothing.
#[test]
fn a_member_of_another_material_leaves_the_node_not_verified() {
    let mut model = joint(0.0, &[(0.0, 0.0001), (FRAC_PI_2, 0.0005)]);
    assert!(!compared(&model).0.is_nan());
    let steel = model.materials[0].clone();
    model.materials.push(steel);
    model.project.material_data.insert(1, MaterialData::c30_37_b450c());
    model.members[3].material = 1;
    let reasons = unverified(&model);
    assert!(reasons.len() == 2 && reasons.iter().all(|reason| reason.contains("M4") && reason.contains("altro materiale")), "{reasons:?}");
}

/// Beams I 300 × 150 × 6 × 7, whose flange of 71.5/6 = 11.9 is of class 3: Wpl = 0.15·0.006·0.294 + 0.007·0.288²/4 = 409.75 cm³ by NTC 2018,
/// Wel = (0.15·0.3³ − 0.143·0.288³)/12/0.15 = 352.24 cm³ by the other code, that asks 1.2·Mb + 20 kN·m. A code that does not know the class
/// refuses.
#[test]
fn another_code_counts_a_slim_beam_with_its_elastic_modulus() {
    let mut model = joint(0.0, &[(0.0, 0.0005)]);
    model.sections.push(Section::i_symmetric("Slim", 0.15, 0.30, 0.006, 0.007));
    let slim = ProfileData { kind: ProfileKind::I, dimensions: [0.30, 0.15, 0.006, 0.007], ..Default::default() };
    model.project.profile_data.insert(1, slim);
    let beam = model.members.len() - 1;
    model.members[beam].section = 1;
    model.member_verification.insert(beam, designed([None; 2], false));
    close(compared(&model).1, 1.3 * 409.752e-6 * FYD, 1.0e-5);
    let results = solve(&model, &Default::default()).expect("solved");
    let by = |norm: &dyn NormPlugin| verify(&model, &results, &Default::default(), norm).expect("report");
    let report = by(&other_code::OtherMembers);
    let entry = report.entries.iter().find(|entry| entry.kind == VerificationKind::SteelHierarchy);
    close(entry.unwrap_or_else(|| panic!("{:?}", report.not_verified)).values[1].value, 1.2 * 352.2413e-6 * FYD + 20.0e3, 1.0e-5);
    let report = by(&bimopen_structure_norm_eurocode::Eurocode::default());
    let reasons: Vec<_> = report.not_verified.iter().filter(|open| open.kind == VerificationKind::SteelHierarchy).map(|open| open.reason.message()).collect();
    assert!(!reasons.is_empty() && reasons.iter().all(|reason| reason.contains("class of steel sections")), "{reasons:?}");
}
