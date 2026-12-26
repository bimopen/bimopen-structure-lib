// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Walls of reinforced masonry under an earthquake: NTC 2018 §7.8.3.2, §7.8.1.7, §7.8.6.2 and §4.5.7.
mod common;
#[path = "common/masonry_wall.rs"]
mod masonry_wall;

use bimopen_structure::*;
use bimopen_structure_norm_eurocode::Eurocode;
use common::close;
use masonry_wall::{checked, checked_by, silent, wall};

/// 2 cm² at 0.1 m from each edge and in the middle of the thickness, 0.4 cm² every 0.4 m; fyd = 517.5/1.15 = 450 MPa.
fn bars() -> MasonryReinforcementData {
    MasonryReinforcementData {
        edge_area: 2.0e-4,
        edge_distance: 0.1,
        shear_area: 4.0e-5,
        shear_spacing: 0.4,
        yield_strength: 1.0,
        characteristic_yield_strength: Some(517.5e6),
        face_distance: Some(0.125),
        elastic_modulus: 200.0e9,
    }
}

/// The wall 2.00 × 0.25 m, 3 m high under 120 kN, fd = 2.5 MPa and fvk0 = 0.3 MPa, with 20 kN in its plane and these across it.
fn with(bars: MasonryReinforcementData, across: f64) -> AnalysisModel {
    let mut model = wall(20.0e3, VerificationLimitState::Seismic);
    model.project.material_data.get_mut(&0).expect("masonry").masonry_block_strength = Some(20.0e6);
    model.member_verification.insert(0, MemberVerificationData { masonry_reinforcement: Some(bars), ..Default::default() });
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(across, 0.0, 0.0), moment: V3::ZERO });
    model
}

#[track_caller]
fn foot(report: &VerificationReport, kind: VerificationKind) -> &VerificationEntry {
    report.entries.iter().find(|entry| entry.kind == kind && entry.station == 0.0).unwrap_or_else(|| panic!("{:?}", report.not_verified))
}

fn told(report: &VerificationReport, text: &str) -> bool {
    report.notes.iter().any(|note| note.message.contains(text))
}

/// x = 0.345488 m, εm = 0.01·x/(1.9 − x) = 0.0022224: 146.832 kN of masonry at 0.861805 from the middle, near bars at 315.83 MPa, 63.166 kN, and far
/// ones at 90 kN: 126.541 + (63.166 + 90)·0.9 = 264.392 kN·m against 60.
#[test]
fn the_bars_count_in_the_bending_of_a_wall_in_its_plane() {
    let report = checked(&with(bars(), 0.0));
    let row = foot(&report, VerificationKind::MasonryInPlane);
    close(row.values[0].value, 264_391.7, 1.0e-5);
    close(row.utilization, 60.0 / 264.391_7, 1.0e-5);
    // Out of an earthquake, or without fyk, the masonry alone: 120·(2 − 120/531.25)/2 = 106.447 kN·m.
    let mut still = with(bars(), 0.0);
    still.project.case_limit_states.insert(0, VerificationLimitState::Ultimate);
    for model in [still, with(MasonryReinforcementData { characteristic_yield_strength: None, ..bars() }, 0.0)] {
        let report = checked(&model);
        assert!(told(&report, "l'armatura della muratura non conta in queste verifiche"));
        close(foot(&report, VerificationKind::MasonryInPlane).utilization, 60.0 / 106.447_06, 1.0e-6);
    }
}

/// d·t = 1.9·0.25: (0.3·475 + 0.4·120)/2 = 95.25 kN of masonry, and 0.6·1.9·0.4·450/0.4·0.1 = 51.3 of the bars, that under 0.04 % do not count.
/// By capacity the shear is 1.5·264.392/3 = 132.196 kN, whatever that of the analysis.
#[test]
fn the_shear_has_its_bars_and_comes_from_the_bending() {
    let mut model = with(bars(), 0.0);
    let report = checked(&model);
    let row = foot(&report, VerificationKind::MasonryResistance);
    close(row.values[1].value, 146_550.0, 1.0e-9);
    assert!(told(&report, "la progettazione in capacità della muratura armata non è dichiarata"));
    let shear = |report: &VerificationReport| report.entries.iter().find(|entry| entry.kind == VerificationKind::MasonryResistance).expect("row").clone();
    close(shear(&checked(&with(MasonryReinforcementData { shear_area: 1.0e-5, ..bars() }, 0.0))).values[1].value, 95_250.0, 1.0e-9);
    model.project.masonry_capacity_design = true;
    let row = shear(&checked(&model));
    close(row.values.last().expect("capacity").value, 132_195.9, 1.0e-5);
    close(row.utilization, 132.195_9 / 146.55, 1.0e-5);
    // Not of a structure that does not dissipate.
    model.project.non_dissipative = true;
    assert_eq!(shear(&checked(&model)).values.len(), 3);
}

/// Across, 2 m of wall 0.25 m deep with its 4 cm² in the middle: 3.4·x² + 0.16·x − 0.035 = 0 (MN, m) is x = 0.0806231 m, 274.119 kN of masonry at
/// 0.125 − 0.4·x: 25.4247 kN·m. 2 kN give 6; 6 kN give 18, beyond the thickness for the masonry alone, whose shear has then no text.
#[test]
fn the_bars_count_out_of_the_plane_when_their_place_is_given() {
    let kind = VerificationKind::MasonryFlexural;
    let report = checked(&with(bars(), 2.0e3));
    close(foot(&report, kind).values[0].value, 25_424.71, 1.0e-6);
    close(foot(&report, kind).utilization, 6.0 / 25.424_71, 1.0e-6);
    let refused = |report: &VerificationReport| {
        let cracked = |reason: &UnverifiedReason| matches!(reason, UnverifiedReason::Refused { message } if message.contains("muratura armata fessurata"));
        report.not_verified.iter().any(|check| cracked(&check.reason))
    };
    assert!(!refused(&report));
    let report = checked(&with(bars(), 6.0e3));
    close(foot(&report, kind).utilization, 18.0 / 25.424_71, 1.0e-6);
    assert!(refused(&report));
    let report = checked(&with(MasonryReinforcementData { face_distance: None, ..bars() }, 2.0e3));
    assert!(told(&report, "manca la posizione delle barre nello spessore") && foot(&report, kind).values.len() == 4);
}

/// Pulled by 60 kN the bars carry the axial force, and the shear by themselves: 51.3 kN.
#[test]
fn a_pulled_wall_has_its_bars_alone_in_shear() {
    let mut model = with(bars(), 0.0);
    model.node_loads[0].force.z = 60.0e3;
    let report = checked(&model);
    close(foot(&report, VerificationKind::MasonryResistance).values[1].value, 51_300.0, 1.0e-9);
    let bent = foot(&report, VerificationKind::MasonryInPlane);
    assert!(bent.utilization.is_finite() && bent.values[0].value > 60.0e3);
    // More than the 180 kN of the bars.
    model.node_loads[0].force.z = 200.0e3;
    assert!(!foot(&checked(&model), VerificationKind::MasonryInPlane).satisfied);
}

/// 0.4/(40·25) = 0.04 %, 4/(200·25) = 0.08 %, 2 cm² at each edge, 1.8 m between them: all met; each limit then missed by itself.
#[test]
fn the_least_bars_have_their_rows() {
    let missed_in = |length: f64, bars| {
        let mut model = with(bars, 0.0);
        model.sections[0] = Section::rectangular("Parete", 0.25, length);
        let report = checked(&model);
        assert!(told(&report, "barre intermedie dell'armatura della muratura non verificati"));
        let rows: Vec<_> = report.entries.iter().filter(|entry| entry.kind == VerificationKind::MasonryDetailing).cloned().collect();
        assert_eq!(rows.len(), 7);
        rows.into_iter().filter(|row| !row.satisfied).map(|row| row.formula).collect::<Vec<_>>()
    };
    let missed = |bars| missed_in(2.0, bars);
    assert_eq!(missed(bars()), Vec::<String>::new());
    let all = bars();
    for (bars, rules) in [
        (MasonryReinforcementData { shear_area: 3.9e-5, ..all }, vec!["ρh ≥ 0.04%"]),
        (MasonryReinforcementData { shear_area: 5.1e-4, ..all }, vec!["ρh ≤ 0.5%"]),
        (MasonryReinforcementData { shear_area: 7.0e-5, shear_spacing: 0.61, ..all }, vec!["s ≤ 60 cm"]),
        (MasonryReinforcementData { edge_area: 1.2e-4, ..all }, vec!["ρv ≥ 0.05%", "As ≥ 2 cm²"]),
        (MasonryReinforcementData { edge_area: 1.9e-4, ..all }, vec!["As ≥ 2 cm²"]),
        (MasonryReinforcementData { edge_area: 2.6e-3, ..all }, vec!["ρv ≤ 1.0%"]),
    ] {
        let found = missed(bars);
        assert!(found.len() == rules.len() && found.iter().zip(&rules).all(|(row, rule)| row.contains(rule)), "{found:?}");
    }
    // 4.3 m long: 3.98 or 4.1 m between the edges, 2·3/(430·25) = 0.056 % or 2·2.5/(430·25) = 0.047 %.
    for (edge_area, edge_distance, rule) in [(3.0e-4, 0.16, None), (3.0e-4, 0.1, Some("i ≤ 4 m")), (2.5e-4, 0.16, Some("ρv ≥ 0.05%"))] {
        let found = missed_in(4.3, MasonryReinforcementData { edge_area, edge_distance, ..all });
        assert!(found.len() == usize::from(rule.is_some()) && found.iter().zip(rule).all(|(row, rule)| row.contains(rule)), "{found:?}");
    }
}

#[test]
fn a_silent_code_leaves_the_bars_open() {
    let report = checked_by(&with(bars(), 0.0), &Eurocode::default());
    let open = [(VerificationKind::MasonryInPlane, "bending of a reinforced masonry"), (VerificationKind::MasonryDetailing, "detailing of reinforced masonry")];
    for (kind, subject) in open {
        assert!(silent(&report, kind, subject), "{:?}", report.not_verified);
    }
}
