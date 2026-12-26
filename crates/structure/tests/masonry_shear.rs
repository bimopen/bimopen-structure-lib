// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Masonry walls in and out of their plane, from the load to the verdict, NTC 2018 §7.8.2.2.
mod common;

#[path = "common/code.rs"]
mod code;
#[path = "common/material.rs"]
mod material;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, MasonryDemand, MasonryMaterial, MasonrySection, MaterialData, MaterialKind, MemberKind, NodeLoad, Section, Support, UnverifiedReason,
    VerificationKind, VerificationReport, check_masonry_section, masonry_shear_capacity, solve, verify,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};

/// A wall 2.00 × 0.25 m, 3 m high, fixed at the foot; its length lies along Y.
fn wall(force: V3) -> VerificationReport {
    wall_by(force, &Ntc2018)
}

fn wall_by(force: V3, norm: &dyn NormPlugin) -> VerificationReport {
    wall_with(force, norm, None)
}

fn wall_with(force: V3, norm: &dyn NormPlugin, masonry_block_strength: Option<f64>) -> VerificationReport {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Wall", 0.25, 2.0));
    node(&mut model, [0.0; 3], Support::FIXED);
    let top = node(&mut model, [0.0, 0.0, 3.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.members[0].kind = MemberKind::Wall;
    model.project.material_data.insert(
        0,
        MaterialData {
            kind: MaterialKind::Masonry,
            masonry_compression_strength: 4.4e6,
            masonry_shear_strength: 0.22e6,
            masonry_block_strength,
            masonry_safety_factor: 2.2,
            ..material::data()
        },
    );
    model.node_loads.push(NodeLoad { case: 0, node: top, force, moment: V3::ZERO });
    let results = solve(&model, &Default::default()).expect("wall");
    verify(&model, &results, &Default::default(), norm).expect("wall report")
}

fn at_foot(report: &VerificationReport, kind: VerificationKind) -> (f64, Vec<f64>) {
    let entry = report.entries.iter().find(|entry| entry.kind == kind && entry.station == 0.0).expect("entry");
    (entry.utilization, entry.values.iter().map(|value| value.value).collect())
}

#[test]
fn shear_in_the_plane_uses_the_compressed_length() {
    // M = 20·3 = 60 kN·m, N = 120 kN, e = 0.5 m > l/6: l' = 3·(1 − 0.5) = 1.5 m.
    // σn = 120/(1.5·0.25) = 0.32 MPa: fvk0 + 0.4·σn = 0.22 + 0.128 = 0.348 MPa, held to 0.065·4.4 = 0.286 MPa.
    // Vt = 1.5·0.25·0.286/2.2 = 48.75 kN.
    let report = wall(V3::new(0.0, 20_000.0, -120_000.0));
    let (utilization, values) = at_foot(&report, VerificationKind::MasonryResistance);
    close(values[1], 48_750.0, 1.0e-9);
    close(utilization, 20.0 / 48.75, 1.0e-9);
    // fd = 2 MPa: x = 120/(0.85·2000·0.25) = 0.28235 m, Mu = 120·(2 − x)/2 = 103.06 kN·m.
    let (utilization, _) = at_foot(&report, VerificationKind::MasonryInPlane);
    close(utilization, 60.0 / (120.0 * (2.0 - 120.0 / 425.0) / 2.0), 1.0e-9);
    // Across the wall there is only the execution eccentricity, h/200/2 = 7.5 mm at mid-height.
    close(at_foot(&report, VerificationKind::MasonryFlexural).1[1], 0.0075, 1.0e-9);
}

/// NTC 2018 [7.8.3] and [11.10.4]–[11.10.6]: Vt = l'·t·fvk/γM, fvk = fvk0 + 0.4·σn on the compressed part.
#[test]
fn the_vertical_stress_raises_the_shear_strength_up_to_its_limit() {
    let material = MasonryMaterial { compression_strength: 4.4e6, shear_strength: 0.10e6, safety_factor: 2.0, ..Default::default() };
    let capacity = |compression: f64, moment: f64| masonry_shear_capacity(2.0, 0.25, &material, compression, moment, &Ntc2018).expect("capacity");
    // σn = 100/(2·0.25) = 0.2 MPa: fvk = 0.10 + 0.08 = 0.18 MPa, Vt = 0.5·0.18/2 = 45 kN.
    close(capacity(100.0e3, 0.0), 45.0e3, 1.0e-12);
    // e = 0.6 m, l' = 1.2 m, σn = 1/3 MPa: Vt = (0.3·0.10 + 0.4·0.1)/2 MN = 35 kN.
    close(capacity(100.0e3, 60.0e3), 35.0e3, 1.0e-12);
    // σn = 1 MPa: 0.50 MPa is over 0.065·4.4 = 0.286 MPa, Vt = 0.5·0.286/2 = 71.5 kN.
    close(capacity(500.0e3, 0.0), 71.5e3, 1.0e-12);
    // The strength without compression is given: the limit does not lower it.
    let strong = MasonryMaterial { shear_strength: 0.40e6, ..material };
    close(masonry_shear_capacity(2.0, 0.25, &strong, 500.0e3, 0.0, &Ntc2018).expect("capacity"), 100.0e3, 1.0e-12);
    // The same strength in the check of a section, on the whole area.
    let section = MasonrySection { area: 0.5, thickness: 0.25, free_height: 3.0 };
    let check = check_masonry_section(&section, &material, MasonryDemand { axial_compression: 100.0e3, shear: 9.0e3 }, &Ntc2018).expect("section");
    close(check.shear_utilization, 0.2, 1.0e-12);
}

#[test]
fn a_moment_beyond_the_edge_leaves_no_shear_capacity() {
    // e = 50·3/120 = 1.25 m > l/2.
    let report = wall(V3::new(0.0, 50_000.0, -120_000.0));
    assert!(at_foot(&report, VerificationKind::MasonryResistance).0.is_infinite());
}

#[test]
fn masonry_does_not_carry_a_net_tension() {
    let report = wall(V3::new(0.0, 0.0, 50_000.0));
    let entry = report.entries.iter().find(|entry| entry.kind == VerificationKind::MasonryResistance).expect("entry");
    assert!(!entry.satisfied && entry.utilization.is_infinite());
}

/// The rest is there: only the tension is missing.
#[test]
fn a_net_tension_without_a_rule_is_not_verified() {
    let kind = VerificationKind::MasonryResistance;
    let by_other = |force| wall_by(force, &code::Irregular(Some(1.0)));
    assert!(by_other(V3::new(0.0, 0.0, -50_000.0)).entries.iter().any(|entry| entry.kind == kind));
    let report = by_other(V3::new(0.0, 0.0, 50_000.0));
    assert!(report.entries.iter().all(|entry| entry.kind != kind));
    let named = |reason: &UnverifiedReason| matches!(reason, UnverifiedReason::Refused { message } if message.contains("net tension of masonry"));
    assert!(report.not_verified.iter().any(|check| check.kind == kind && named(&check.reason)), "{:?}", report.not_verified);
}

/// NTC 2018 [11.10.6]: fvk ≤ 0.065·fb, on the blocks.
#[test]
fn the_strength_of_the_blocks_sets_the_limit() {
    let material = MasonryMaterial { compression_strength: 4.4e6, shear_strength: 0.10e6, safety_factor: 2.0, ..Default::default() };
    let capacity = |block_strength: Option<f64>, compression: f64| {
        masonry_shear_capacity(2.0, 0.25, &MasonryMaterial { block_strength, ..material }, compression, 0.0, &Ntc2018)
    };
    // σn = 1 MPa: 0.10 + 0.40 = 0.50 MPa, under 0.065·10 = 0.65: Vt = 0.5·0.50/2 = 125 kN.
    close(capacity(Some(10.0e6), 500.0e3).expect("capacity"), 125.0e3, 1.0e-12);
    // σn = 2 MPa: 0.90 MPa is held to 0.65 MPa, Vt = 162.5 kN.
    close(capacity(Some(10.0e6), 1.0e6).expect("capacity"), 162.5e3, 1.0e-12);
    // Without the blocks 0.065·fk = 0.286 MPa.
    close(capacity(None, 1.0e6).expect("capacity"), 71.5e3, 1.0e-12);
    assert!(capacity(Some(0.0), 1.0e6).is_err());
}

/// The wall of the first test: 0.348 MPa are held to 0.286 by the strength of the wall, and are all there under 0.065·6 = 0.39 of the blocks:
/// 1.5·0.25·0.348/2.2 = 59.318 kN. What the missing datum takes away is told once.
#[test]
fn the_report_reads_the_blocks_and_tells_when_they_are_not_given() {
    let told = |report: &VerificationReport| report.notes.iter().filter(|note| note.message.contains("resistenza dei blocchi non data")).count();
    let force = V3::new(0.0, 20_000.0, -120_000.0);
    let (bare, blocks) = (wall(force), wall_with(force, &Ntc2018, Some(6.0e6)));
    close(at_foot(&bare, VerificationKind::MasonryResistance).1[1], 48_750.0, 1.0e-9);
    close(at_foot(&blocks, VerificationKind::MasonryResistance).1[1], 1.5 * 0.25 * 0.348e6 / 2.2, 1.0e-9);
    assert_eq!([told(&bare), told(&blocks)], [1, 0]);
    // 30 kN: 0.22 + 0.4·0.06 = 0.244 MPa, that no limit holds.
    assert_eq!(told(&wall(V3::new(0.0, 0.0, -30_000.0))), 0);
}
