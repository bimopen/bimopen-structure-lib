// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The strengths of an existing masonry are mean values over the confidence factor, once in every check.
mod common;
#[path = "common/masonry_wall.rs"]
#[allow(dead_code)]
mod masonry_wall;

use bimopen_structure::*;
use common::close;
use masonry_wall::{checked, resistances, wall};

const SEISMIC: VerificationLimitState = VerificationLimitState::Seismic;
const FACTOR: f64 = 1.25;

fn existing(mut model: AnalysisModel, factor: f64) -> AnalysisModel {
    model.project.existing_building.enabled = true;
    model.project.existing_building.confidence_factor = factor;
    model
}

/// A bearing on half of the thickness, that reads the axial force of the wall.
fn loaded() -> AnalysisModel {
    let mut model = wall(20.0e3, SEISMIC);
    let bearing = MasonryConcentratedLoad { force: 0.0, width: 0.4, depth: 0.125, edge_distance: 0.5 };
    model.member_verification.insert(0, MemberVerificationData { masonry_concentrated: Some(bearing), ..Default::default() });
    model
}

/// fd = 5/2/1.25 = 2 MPa: x = 120/(0.85·2000·0.25) = 0.282353 m, M = 120·(2 − x)/2 = 103.059 kN·m. On the 1.5 m that 60 kN·m leave compressed
/// 0.3 + 0.4·0.32 = 0.428 MPa, under 0.065·5/0.7 = 0.464: 0.428/2/1.25 on 0.375 m² are 64.2 kN. Blocks of 2.8 MPa hold it to 0.065·2.8/0.7 = 0.26 MPa,
/// 39 kN.
#[test]
fn the_factor_divides_every_strength_of_the_wall() {
    let (bare, model) = (checked(&loaded()), existing(loaded(), FACTOR));
    let [shear, moment] = resistances(&model);
    close(shear, 64.2e3, 1.0e-9);
    let mut soft = model.clone();
    soft.project.material_data.get_mut(&0).expect("masonry").masonry_block_strength = Some(2.8e6);
    close(resistances(&soft)[0], 39.0e3, 1.0e-9);
    close(moment, 103_058.8, 1.0e-6);
    let report = checked(&model);
    for (kind, label) in [
        (VerificationKind::MasonryResistance, "N capacità"),
        (VerificationKind::MasonryFlexural, "Capacità"),
        (VerificationKind::MasonryConcentrated, "Capacità"),
    ] {
        let of = |report: &VerificationReport| {
            let entry = report.entries.iter().find(|entry| entry.kind == kind).expect("checked");
            entry.values.iter().find(|value| value.label.starts_with(label)).expect("capacity").value
        };
        close(of(&report), of(&bare) / FACTOR, 1.0e-12);
    }
    let told = |report: &VerificationReport| {
        report.notes.iter().filter(|note| note.message.contains("valori medi e divise per il fattore di confidenza 1.25")).count()
    };
    assert_eq!((told(&report), told(&bare)), (1, 0));
}

#[test]
fn a_new_masonry_changes_nothing_and_a_factor_of_one_the_bound_of_the_blocks_alone() {
    // 0.065·10 MPa do not hold the shear.
    let mut strong = loaded();
    strong.project.material_data.get_mut(&0).expect("masonry").masonry_block_strength = Some(10.0e6);
    let bare = checked(&strong);
    let mut new = existing(strong.clone(), FACTOR);
    new.project.material_data.get_mut(&0).expect("masonry").existing_material = false;
    let new = checked(&new);
    assert_eq!((&new.entries, &new.notes), (&bare.entries, &bare.notes));
    assert_eq!(checked(&existing(strong, 1.0)).entries, bare.entries);
}
