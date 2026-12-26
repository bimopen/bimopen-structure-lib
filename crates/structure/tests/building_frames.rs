// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Two small frames, of steel and of concrete, with strong columns and weak beams: one node of each by hand.
#[path = "common/buildings.rs"]
mod buildings;
#[path = "common/rc_by_hand.rs"]
mod rc_by_hand;

use bimopen_structure::{MemberForces, MemberKind, RebarLayerData, VerificationKind, member_forces_at_combined, verify_combination};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use buildings::*;
use std::f64::consts::PI;

/// ΣMc and 1.3·ΣMb at the head of the first column, with the forces of the two columns there.
fn first_node(frame: &Frame, kind: VerificationKind) -> ([f64; 2], [MemberForces; 2]) {
    let (lower, upper) = (frame.columns[0][0], frame.columns[1][0]);
    let report = report(&frame.model, 0);
    let entry = |member: usize, station: f64| {
        let entry = report.entries.iter().find(|entry| (entry.member, entry.kind, entry.station) == (member, kind, station));
        let entry = entry.unwrap_or_else(|| panic!("no hierarchy: {:?}", report.not_verified));
        assert!((entry.utilization - entry.values[1].value / entry.values[0].value).abs() < 1.0e-12);
        [entry.values[0].value, entry.values[1].value]
    };
    // The node is the head of one column and the foot of the other.
    assert_eq!(entry(lower, 3.0), entry(upper, 0.0));
    let (solved, combination) = (all(&frame.model), &frame.model.combinations[0]);
    let forces = [(lower, 3.0), (upper, 0.0)].map(|(member, station)| member_forces_at_combined(&frame.model, combination, &solved, member, station));
    (entry(lower, 3.0), forces.map(|forces| forces.expect("forces")))
}

#[test]
fn all_consistency_checks() {
    check_everything(&steel_frame().model);
    check_everything(&concrete_frame().model);
}

/// The beam along X, Wpl = 0.1·0.0085·0.1915 + 0.0056·0.183²/4 = 209.66 cm³, bends the columns about z, Wpl = 0.015·0.2²/2 + 0.17·0.009²/4 =
/// 303.44 cm³. With n under a = (A − 2·b·tf)/A = 0.203 the axial force takes nothing, [4.2.34]. fyd = 223.81 MPa: ΣMc = 135.83 kN·m and
/// 1.3·Mb = 61.00 kN·m. Along Y the columns have 620.03 cm³ against a beam of 118.95.
#[test]
fn the_first_node_of_the_steel_frame_by_hand() {
    let (sums, forces) = first_node(&steel_frame(), VerificationKind::SteelHierarchy);
    assert!(forces.iter().all(|forces| forces.axial < 0.0 && -forces.axial < 0.203 * 0.007_53 * 223.81e6), "{forces:?}");
    near_all("ΣMc and 1.3·ΣMb", &sums, &[135.826_6e3, 61.000_6e3], 1.0e-4);
}

/// fcd = 0.85·25/1.5. The columns under their own axial force, the beams without; along X the columns are 30 cm deep and along Y 40 cm, and
/// the one beam of each direction hogs with three bars.
#[test]
fn the_first_node_of_the_concrete_frame_by_hand() {
    let (sums, forces) = first_node(&concrete_frame(), VerificationKind::RcHierarchy);
    let limits = rc_by_hand::ntc(25.0e6);
    let bars = |diameter: f64, count: f64| count * PI * diameter * diameter / 4.0;
    let (pair, three, two) = (bars(0.020, 2.0), bars(0.016, 3.0), bars(0.016, 2.0));
    let along = |depth: f64, width: f64| {
        let column = |forces: &MemberForces| rc_by_hand::moment(depth, |_| width, &[(0.05, pair), (depth - 0.05, pair)], limits, -forces.axial);
        forces.iter().map(column).sum::<f64>()
    };
    let (along_x, along_y) = (along(0.30, 0.40), along(0.40, 0.30));
    assert!(along_x < along_y);
    let hogging = rc_by_hand::moment(0.40, |_| 0.30, &[(0.05, two), (0.35, three)], limits, 0.0);
    near_all("by hand", &[along_x, 1.3 * hogging], &[117.357e3, 98.761e3], 1.0e-4);
    near_all("ΣMc and 1.3·ΣMb", &sums, &[along_x, 1.3 * hogging], 5.0e-4);
}

/// One bar of 16 mm in the beams: x is some 3 cm of 35 and the bar passes 3 %. NTC 2018 lets it, the sample code stops it at 2 %.
#[test]
fn the_bars_stretch_as_far_as_the_code_lets_them() {
    let mut frame = concrete_frame();
    let beams: Vec<_> = (0..frame.model.members.len()).filter(|index| frame.model.members[*index].kind == MemberKind::Beam).collect();
    for beam in beams {
        frame.model.member_reinforcement.get_mut(&beam).expect("beam").longitudinal =
            vec![RebarLayerData { position: 0.0, depth: 0.35, diameter: 0.016, count: 1 }];
    }
    let bar = PI * 0.016 * 0.016 / 4.0;
    let of = |limits| rc_by_hand::moment(0.40, |_| 0.30, &[(0.35, bar)], limits, 0.0);
    let sample = rc_by_hand::Limits { fcd: 0.9 * 25.0e6 / 1.5, strains: [0.0018, 0.003], bars: Some(0.02) };
    assert!(of(sample) < 0.9995 * of(rc_by_hand::Limits { bars: None, ..sample }));
    let sum = |norm: &dyn NormPlugin| {
        let report = verify_combination(&frame.model, &frame.model.combinations[0], 0, &all(&frame.model), norm).expect("report");
        let entry = report.entries.iter().find(|entry| entry.kind == VerificationKind::RcHierarchy);
        entry.unwrap_or_else(|| panic!("{:?}", report.not_verified)).values[1].value
    };
    near_all("1.3·Mb and 2·Mb + 10 kN·m", &[sum(&Ntc2018), sum(&SampleCode)], &[1.3 * of(rc_by_hand::ntc(25.0e6)), 2.0 * of(sample) + 10.0e3], 2.0e-4);
}
