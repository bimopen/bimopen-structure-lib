// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Masonry spandrels that a tie, a bond beam or the blocks of an existing wall hold.
mod common;
#[path = "common/masonry_wall.rs"]
mod masonry_wall;

use bimopen_structure::project_store::{from_bytes, to_bytes};
use bimopen_structure::*;
use bimopen_structure_norm_eurocode::Eurocode;
use common::close;
use masonry_wall::{checked, checked_by, resistances_at, silent, wall};

const SEISMIC: VerificationLimitState = VerificationLimitState::Seismic;

/// The wall as the beam of 3 m between two openings, 2 m high and 0.25 thick, with `axial` along it: fhd = 1.25 MPa, fvd0 = 150 kPa.
fn spandrel(shear: f64, axial: f64, data: MasonrySpandrelData) -> AnalysisModel {
    let mut model = wall(shear, SEISMIC);
    model.node_loads[0].force.z = -axial;
    let design = MemberVerificationData { masonry_coupling: true, masonry_spandrel: Some(data), ..Default::default() };
    model.member_verification.insert(0, design);
    model.project.material_data.get_mut(&0).expect("masonry").masonry_horizontal_strength = Some(2.5e6);
    model
}

fn tie(kind: MasonryTieKind, capacity: MasonryTieCapacity) -> MasonrySpandrelData {
    MasonrySpandrelData { tie: Some(MasonryTie { kind, capacity, held: true }), ..Default::default() }
}

fn masonry(model: &mut AnalysisModel) -> &mut MaterialData {
    model.project.material_data.get_mut(&0).expect("masonry")
}

/// Bricks with φ = 0.8, fbd = 10 MPa, τ0d = 40 kPa and 0.4 MPa in the piers: the joints give 0.15 + 0.577·0.2/0.8 = 0.29425 MPa.
fn bricks(shear: f64, axial: f64) -> AnalysisModel {
    let mut model = spandrel(shear, axial, MasonrySpandrelData { pier_stress: Some(0.4e6), ..Default::default() });
    (masonry(&mut model).masonry_block_strength, masonry(&mut model).masonry_diagonal_strength) = (Some(20.0e6), Some(80.0e3));
    let state = MasonryStateData {
        masonry: "SolidBricks".into(),
        good_mortar: false,
        mortar_strength: None,
        courses: false,
        connected: false,
        interlocking: Some(0.8),
        hollow_blocks: false,
    };
    model.member_verification.get_mut(&0).expect("design").masonry_state = Some(state);
    model
}

#[track_caller]
fn at_foot(report: &VerificationReport, kind: VerificationKind) -> &VerificationEntry {
    report.entries.iter().find(|entry| entry.kind == kind && entry.station == 0.0).unwrap_or_else(|| panic!("{kind:?} {:?}", report.not_verified))
}

#[track_caller]
fn shear_of_the_beam(report: &VerificationReport) -> f64 {
    at_foot(report, VerificationKind::MasonryCoupling).values.iter().find(|value| value.label.starts_with("V ")).expect("resistance").value
}

/// Resistances at the foot in bending and in shear.
#[track_caller]
fn resists(model: &AnalysisModel, expected: [f64; 2]) -> VerificationReport {
    let report = checked(model);
    let [shear, moment] = resistances_at(&report, 0.0);
    close(moment, expected[0], 1.0e-5);
    close(shear, expected[1], 1.0e-5);
    close(shear_of_the_beam(&report), expected[1], 1.0e-5);
    report
}

#[track_caller]
fn lacking(model: &AnalysisModel, what: &str) {
    let report = checked(model);
    for kind in [VerificationKind::MasonryCoupling, VerificationKind::MasonryInPlane, VerificationKind::MasonryResistance] {
        assert!(report.not_verified.iter().any(|check| check.kind == kind && check.reason.message().contains(what)), "{what}: {:?}", report.not_verified);
    }
    assert!(report.entries.is_empty());
}

/// 0.0004·275/1.1 = 100 kN: Mu = 100·1·(1 − 100/531.25) = 81.1765 kN·m, 2·Mu/3 = 54.1176 kN. A bar of 400 kN counts 0.4·1250·0.5 = 250:
/// 132.353 kN·m, 88.235 kN over the 75 of the masonry.
#[test]
fn a_tie_or_a_bond_beam_presses_the_spandrel() {
    let steel = MasonryTieCapacity::Steel { area: 4.0e-4, yield_strength: 275.0e6, safety_factor: 1.1 };
    let report = resists(&spandrel(20.0e3, 0.0, tie(MasonryTieKind::BondBeam, steel)), [81_176.5, 54_117.6]);
    let coupling = at_foot(&report, VerificationKind::MasonryCoupling);
    close(coupling.utilization, 60.0 / 81.1765, 1.0e-5);
    assert!(coupling.satisfied && report.not_verified.is_empty(), "{:?}", report.not_verified);
    let strong = MasonryTieCapacity::Force(400.0e3);
    resists(&spandrel(20.0e3, 0.0, tie(MasonryTieKind::Lintel, strong)), [132_352.9, 75.0e3]);
    // A tie does not bend: the shear is of a lintel beside it.
    let bar = tie(MasonryTieKind::Tie, strong);
    resists(&spandrel(20.0e3, 0.0, MasonrySpandrelData { carried: true, ..bar }), [132_352.9, 75.0e3]);
    lacking(&spandrel(20.0e3, 0.0, bar), "cordolo o architrave resistente a flessione");
}

/// Pulled by 30 kN the bar of 100 leaves 70: 70·(1 − 70/531.25) = 60.7765 kN·m and 40.5176 kN, 0.3 of the bar. Pressed by 120 kN, more than
/// the bar gives: 120·(1 − 120/531.25) = 92.8941 kN·m.
#[test]
fn the_axial_force_of_the_model_is_counted_with_the_tie() {
    let bar = tie(MasonryTieKind::BondBeam, MasonryTieCapacity::Force(100.0e3));
    let report = resists(&spandrel(5.0e3, -30.0e3, bar), [60_776.5, 40_517.6]);
    close(at_foot(&report, VerificationKind::MasonryResistance).utilization, 0.3, 1.0e-6);
    resists(&spandrel(5.0e3, 120.0e3, bar), [92_894.1, 61_929.4]);
    let torn = checked(&spandrel(5.0e3, -110.0e3, bar));
    assert!(!at_foot(&torn, VerificationKind::MasonryResistance).satisfied && !at_foot(&torn, VerificationKind::MasonryCoupling).satisfied);
}

/// With FC = 1.35 the 250 kN and the 132.353 kN·m are 1.35 times less, and the 75 kN too.
#[test]
fn the_confidence_factor_divides_the_strengths_of_an_existing_masonry() {
    let mut model = spandrel(20.0e3, 0.0, tie(MasonryTieKind::BondBeam, MasonryTieCapacity::Force(400.0e3)));
    model.project.existing_building.enabled = true;
    model.project.existing_building.confidence_factor = 1.35;
    resists(&model, [98_039.2, 55_555.6]);
}

/// With no tie it is a panel under 120 kN: 92.8941 kN·m along the joints, where the 2.5 MPa across them would give 106.447.
#[test]
fn the_strength_along_the_joints_counts_without_a_tie_too() {
    let mut model = spandrel(5.0e3, 120.0e3, MasonrySpandrelData::default());
    let report = checked(&model);
    close(resistances_at(&report, 0.0)[1], 92_894.1, 1.0e-5);
    close(shear_of_the_beam(&report), 61_929.4, 1.0e-5);
    masonry(&mut model).masonry_horizontal_strength = None;
    close(resistances_at(&checked(&model), 0.0)[1], 106_447.06, 1.0e-6);
}

#[test]
fn what_the_tie_lacks_is_asked_by_name() {
    let bar = tie(MasonryTieKind::BondBeam, MasonryTieCapacity::Force(100.0e3));
    let mut model = spandrel(20.0e3, 0.0, bar);
    assert!(silent(&checked_by(&model, &Eurocode::default()), VerificationKind::MasonryCoupling, "masonry coupling beams with an element in tension"));
    masonry(&mut model).masonry_horizontal_strength = None;
    lacking(&model, "lungo i giunti");
    let steel = MasonryTieCapacity::Steel { area: 4.0e-4, yield_strength: 0.0, safety_factor: 1.1 };
    lacking(&spandrel(20.0e3, 0.0, tie(MasonryTieKind::BondBeam, steel)), "capacità a trazione dell'elemento teso");

    let loose = MasonrySpandrelData { tie: bar.tie.map(|tie| MasonryTie { held: false, ..tie }), ..bar };
    let report = checked(&spandrel(20.0e3, 0.0, loose));
    assert!(!at_foot(&report, VerificationKind::MasonryCoupling).satisfied);
    assert!(report.notes.iter().any(|note| note.message.contains("non è tenuto alle estremità e non conta")));

    let mut model = spandrel(20.0e3, 120.0e3, bar);
    model.member_verification.get_mut(&0).expect("design").masonry_coupling = false;
    assert!(checked(&model).notes.iter().any(|note| note.message.contains("non è una trave di accoppiamento")));

    let mut model = spandrel(20.0e3, 120.0e3, bar);
    let mesh = WallMesh { material: 1, layers: 2, faces: 2, amplification: 1.5, anchored: true, ..Default::default() };
    model.project.wall_reinforcement_types = vec![WallReinforcementData { composite: Some(WallComposite::Mesh(mesh)), ..Default::default() }];
    model.project.member_wall_reinforcements.insert(0, 0);
    lacking(&model, "effetto dei compositi insieme a ciò che regge la fascia");
}

/// Joints: x = 2·0.29425/(1.0625 + 0.29425) = 0.433757 m, M = 0.25·1062.5·x·1 = 115.217 kN·m; 1.5·40/1.5 = 40 kPa on 0.5 m² are 20 kN.
/// Pulled by 10 kN x = 0.404275 m and 109.407 kN·m. Blocks, fbd = 4: 0.2 MPa on 0.166667 m³ are 33.3333 kN·m and with 20 kN 40.
#[test]
fn the_blocks_at_the_ends_hold_a_spandrel_of_an_existing_wall() {
    let report = resists(&bricks(5.0e3, 0.0), [115_217.0, 20.0e3]);
    assert!(at_foot(&report, VerificationKind::MasonryCoupling).satisfied && report.not_verified.is_empty(), "{:?}", report.not_verified);
    let pulled = resists(&bricks(5.0e3, -10.0e3), [109_406.9, 20.0e3]);
    close(at_foot(&pulled, VerificationKind::MasonryResistance).utilization, 0.25, 1.0e-6);
    let weak = |axial: f64| {
        let mut model = bricks(5.0e3, axial);
        masonry(&mut model).masonry_block_strength = Some(8.0e6);
        model
    };
    resists(&weak(0.0), [33_333.3, 20.0e3]);
    // √(1 + 40/60) = 1.290994 times the shear.
    resists(&weak(20.0e3), [40.0e3, 25_819.9]);
    // Under 120 kN the cracked section resists more: 92.8941 kN·m, √(1 + 240/60) = 2.236068.
    resists(&weak(120.0e3), [92_894.1, 44_721.4]);
}

/// Without τ0 the bricks crack along their joints: 150/(1 + 0.577·0.8) = 102.627 kPa on 0.5/1.5 m² are 34.2091 kN.
#[test]
fn a_regular_spandrel_cracks_along_its_joints() {
    let mut model = bricks(5.0e3, 0.0);
    masonry(&mut model).masonry_diagonal_strength = None;
    resists(&model, [115_217.0, 34_209.1]);
}

/// Faces bonded across the wall: 1.3 times τ0. A tie beside it takes the place of the blocks, and the shear stays that of the diagonal.
#[test]
fn the_state_of_the_wall_and_a_tie_go_with_the_diagonal() {
    let mut model = bricks(5.0e3, 0.0);
    let design = model.member_verification.get_mut(&0).expect("design");
    design.masonry_state.as_mut().expect("state").connected = true;
    design.masonry_spandrel = Some(tie(MasonryTieKind::Tie, MasonryTieCapacity::Force(100.0e3)));
    resists(&model, [81_176.5, 26.0e3]);
}

#[test]
fn what_the_blocks_lack_is_asked_by_name() {
    let without = |change: &dyn Fn(&mut AnalysisModel)| {
        let mut model = bricks(5.0e3, 0.0);
        change(&mut model);
        model
    };
    lacking(&without(&|model| masonry(model).masonry_horizontal_strength = None), "lungo i giunti");
    let irregular = |model: &mut AnalysisModel| {
        masonry(model).masonry_diagonal_strength = None;
        model.member_verification.get_mut(&0).expect("design").masonry_state.as_mut().expect("state").masonry = "SplitStone".into();
    };
    lacking(&without(&irregular), "resistenza a taglio τ0");
    lacking(&without(&|model| masonry(model).masonry_block_strength = None), "resistenza a compressione dei blocchi");
    lacking(&without(&|model| model.member_verification.get_mut(&0).expect("design").masonry_spandrel = None), "tensione verticale media nei maschi");
    lacking(&without(&|model| masonry(model).existing_material = false), "materiale esistente");
}

/// Without compression nothing says what resists across the plane.
#[test]
fn a_force_across_a_held_spandrel_is_left_open() {
    let mut model = spandrel(5.0e3, 0.0, tie(MasonryTieKind::BondBeam, MasonryTieCapacity::Force(100.0e3)));
    model.node_loads[0].force.x = 1.0e3;
    let report = checked(&model);
    for (kind, what) in
        [(VerificationKind::MasonryResistance, "taglio fuori piano di una fascia"), (VerificationKind::MasonryFlexural, "flessione fuori piano")]
    {
        assert!(report.not_verified.iter().any(|check| check.kind == kind && check.reason.message().contains(what)), "{:?}", report.not_verified);
    }
}

#[test]
fn the_data_of_a_spandrel_are_written_and_read_back() {
    let mut model = bricks(5.0e3, 0.0);
    let spandrel = model.member_verification.get_mut(&0).and_then(|design| design.masonry_spandrel.as_mut()).expect("spandrel");
    spandrel.lintel = Some(bimopen_structure_norm_api::MasonryLintel::Arch);
    assert_eq!(from_bytes(&to_bytes(&model).expect("written")).expect("read"), model);
}
