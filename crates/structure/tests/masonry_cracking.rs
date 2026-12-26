// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Piers of an existing masonry that crack along the diagonal.
#[path = "common/code.rs"]
#[allow(dead_code)]
mod code;
mod common;
#[path = "common/masonry_wall.rs"]
mod masonry_wall;

use bimopen_structure::*;
use common::close;
use masonry_wall::{checked, checked_by, resistances, silent, wall};

const SEISMIC: VerificationLimitState = VerificationLimitState::Seismic;

/// The pier of 2 × 0.25 m, 3 m high, under 120 kN, with fb = 20 MPa: it slides at 80.25 kN.
fn pier(masonry: &str, change: impl Fn(&mut MaterialData, &mut MasonryStateData)) -> AnalysisModel {
    let mut model = wall(20.0e3, SEISMIC);
    let mut state = MasonryStateData {
        masonry: masonry.into(),
        good_mortar: false,
        mortar_strength: None,
        courses: false,
        connected: false,
        interlocking: None,
        hollow_blocks: false,
    };
    let data = model.project.material_data.get_mut(&0).expect("masonry");
    data.masonry_block_strength = Some(20.0e6);
    change(data, &mut state);
    model.member_verification.insert(0, MemberVerificationData { masonry_state: Some(state), ..Default::default() });
    model
}

#[track_caller]
fn lacking(model: &AnalysisModel, what: &str) {
    let report = checked(model);
    let kind = VerificationKind::MasonryResistance;
    assert!(report.entries.iter().all(|entry| entry.kind != kind));
    assert!(report.not_verified.iter().any(|check| check.kind == kind && check.reason.message().contains(what)), "{:?}", report.not_verified);
}

/// 1.5·τ0d = 45 kPa under 240: 0.5·45/1.5·√(1 + 240/45) = 37.7492 kN. Faces bonded across the wall, 1.3 times τ0: 58.5 kPa, 44.0483 kN.
#[test]
fn the_diagonal_of_a_pier_goes_by_its_strength_without_load() {
    let with = |connected| {
        pier("SplitStone", |data, state| {
            data.masonry_diagonal_strength = Some(60.0e3);
            state.connected = connected;
        })
    };
    close(resistances(&pier("SplitStone", |_, _| ()))[0], 80.25e3, 1.0e-9);
    close(resistances(&with(false))[0], 37_749.2, 1.0e-5);
    close(resistances(&with(true))[0], 44_048.3, 1.0e-5);
    // The sliding is the least when τ0 is high.
    close(resistances(&pier("SplitStone", |data, _| data.masonry_diagonal_strength = Some(0.4e6)))[0], 80.25e3, 1.0e-9);
    let mut new = with(false);
    new.member_verification.clear();
    new.project.material_data.get_mut(&0).expect("masonry").existing_material = false;
    close(resistances(&new)[0], 80.25e3, 1.0e-9);
    assert!(silent(&checked_by(&with(false), &code::Irregular(Some(1.0))), VerificationKind::MasonryResistance, "diagonal cracking of an existing masonry"));
}

/// φ = 1: (0.15 + 0.577·0.24)/1.577 = 0.182930 MPa on 0.5/1.5 m², 60.9765 kN; with φ = 0.5 0.223889 MPa, 74.6294 kN. Blocks of 4 MPa, fbtd = 0.2:
/// 0.2/2.3·√2.2 = 0.128977 MPa, 42.9924 kN, but the sliding is held to 0.065·2 = 0.13 MPa on 1.5 m, 48.75 kN.
#[test]
fn a_regular_pier_cracks_along_its_joints_or_through_its_blocks() {
    let with = |ratio, blocks| {
        pier("SolidBricks", |data, state| {
            state.interlocking = Some(ratio);
            data.masonry_block_strength = blocks;
        })
    };
    close(resistances(&with(1.0, Some(20.0e6)))[0], 60_976.5, 1.0e-5);
    close(resistances(&with(0.5, Some(20.0e6)))[0], 74_629.4, 1.0e-5);
    close(resistances(&with(1.0, Some(4.0e6)))[0], 42_992.4, 1.0e-5);
    lacking(&with(1.0, None), "resistenza a compressione dei blocchi");
    lacking(&pier("Rubble", |_, state| state.interlocking = Some(1.0)), "resistenza a taglio τ0");
    // Where both are given τ0 counts.
    let both = pier("SolidBricks", |data, state| {
        state.interlocking = Some(1.0);
        data.masonry_diagonal_strength = Some(60.0e3);
    });
    close(resistances(&both)[0], 37_749.2, 1.0e-5);
}

/// The mesh adds its 108 kN to what the masonry has.
#[test]
fn a_mesh_adds_to_the_least_of_the_two() {
    let mut model = pier("SplitStone", |data, _| data.masonry_diagonal_strength = Some(60.0e3));
    let mesh = WallMesh { material: 1, layers: 2, faces: 2, amplification: 1.5, anchored: true, ..Default::default() };
    model.project.wall_reinforcement_types = vec![WallReinforcementData { composite: Some(WallComposite::Mesh(mesh)), ..Default::default() }];
    model.project.member_wall_reinforcements.insert(0, 0);
    close(resistances(&model)[0], 145_749.2, 1.0e-5);
}
