// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The type of an existing masonry, its state and the works of tradition on it, in the report. Circolare 7/2019 §C8.5.3.1.
mod common;
#[path = "common/masonry_wall.rs"]
mod masonry_wall;
#[path = "common/other_code.rs"]
mod other_code;

use bimopen_structure::project_store::{from_bytes, to_bytes};
use bimopen_structure::{
    AnalysisModel, MasonryStateData, MasonryWork, MasonryWorkKind as Work, VerificationKind, VerificationLimitState, VerificationReport, WallComposite,
    WallMesh, WallReinforcementData,
};
use bimopen_structure_norm_eurocode::Eurocode;
use common::close;
use masonry_wall::{checked, checked_by, resistances, silent, wall};
use other_code::OtherMembers;

const SEISMIC: VerificationLimitState = VerificationLimitState::Seismic;

fn plaster() -> WallReinforcementData {
    WallReinforcementData {
        name: "Intervento A".into(),
        works: vec![MasonryWork { kind: Work::ReinforcedPlaster, both_faces: true, coefficient: None }],
        tied: true,
        composite: None,
    }
}

/// The wall of 5 MPa with 120 kN and 20 kN at its head.
fn worked(masonry: Option<&str>, data: Option<WallReinforcementData>, change: impl Fn(&mut MasonryStateData)) -> AnalysisModel {
    let mut model = wall(20.0e3, SEISMIC);
    if let Some(data) = data {
        model.project.wall_reinforcement_types = vec![data];
        model.project.member_wall_reinforcements.insert(0, 0);
    }
    model.member_verification.entry(0).or_default().masonry_state = masonry.map(|masonry| {
        let mut state = MasonryStateData {
            masonry: masonry.into(),
            good_mortar: false,
            mortar_strength: None,
            courses: false,
            connected: false,
            interlocking: None,
            hollow_blocks: false,
        };
        change(&mut state);
        state
    });
    model
}

fn told(report: &VerificationReport, what: &str) -> usize {
    report.notes.iter().filter(|note| note.message.contains(what)).count()
}

#[track_caller]
fn open(model: &AnalysisModel, what: &str) {
    let report = checked(model);
    assert!(report.not_verified.iter().any(|check| check.reason.message().contains(what)), "{what}: {:?}", report.not_verified);
    // The checks are those of the wall as it is.
    close(resistances(model)[1], 106_447.06, 1.0e-6);
}

/// Split stone under a plaster on both faces, 1.5: fd = 3.75 MPa, x = 120/(0.85·3750·0.25) = 0.150588 m and M = 120·(2 − x)/2 = 110.965 kN·m.
/// In shear 1.5·0.3 + 0.4·0.32 = 0.578 MPa are held to 0.45, over 0.065·5: 1.5·0.25·450/2 = 84.375 kN against 0.375·325/2 = 60.9375.
#[test]
fn a_plaster_betters_a_masonry_of_known_type() {
    let bare = resistances(&worked(None, None, |_| ()));
    close(bare[0], 60_937.5, 1.0e-9);
    close(bare[1], 106_447.06, 1.0e-6);
    let model = worked(Some("SplitStone"), Some(plaster()), |_| ());
    let strong = resistances(&model);
    close(strong[0], 84_375.0, 1.0e-9);
    close(strong[1], 110_964.7, 1.0e-6);
    let report = checked(&model);
    assert!(report.not_verified.is_empty(), "{:?}", report.not_verified);
    assert_eq!(told(&report, "per 1.50 e a taglio per 1.50; l'analisi tiene i moduli elastici dati, che il codice moltiplica per 1.50"), 1);
    // 5 MPa are over the 3.8 of the type.
    assert_eq!(told(&report, "oltre la massima della tipologia"), 1);
}

/// A good mortar and the connection, 1.3·1.3 = 1.69, with injections at 1.2 of the engineer: 2.028.
#[test]
fn the_state_and_the_works_multiply() {
    let injections = MasonryWork { kind: Work::Injections, both_faces: false, coefficient: Some(1.2) };
    let injected = WallReinforcementData { works: vec![injections], ..Default::default() };
    let model = worked(Some("SplitStone"), Some(injected), |state| (state.good_mortar, state.connected) = (true, true));
    close(resistances(&model)[1], 120.0e3 * (2.0 - 120.0 / (0.85 * 2500.0 * 2.028 * 0.25)) / 2.0, 1.0e-9);
    assert_eq!(told(&checked(&model), "vanno confermati con prove"), 1);
    // The state alone, without a work.
    let found = worked(Some("SplitStone"), None, |state| state.good_mortar = true);
    close(resistances(&found)[1], 120.0e3 * (2.0 - 120.0 / (0.85 * 2500.0 * 1.3 * 0.25)) / 2.0, 1.0e-9);
}

/// Bars in tension better the compression alone, 1.3.
#[test]
fn bars_in_tension_leave_the_shear() {
    let bars = MasonryWork { kind: Work::TensionBars, both_faces: false, coefficient: None };
    let bars = WallReinforcementData { works: vec![bars], ..Default::default() };
    let [shear, moment] = resistances(&worked(Some("SplitStone"), Some(bars), |_| ()));
    close(shear, 60_937.5, 1.0e-9);
    close(moment, 120.0e3 * (2.0 - 120.0 / (0.85 * 2500.0 * 1.3 * 0.25)) / 2.0, 1.0e-9);
}

#[test]
fn what_is_not_known_or_not_admitted_betters_nothing() {
    open(&worked(None, Some(plaster()), |_| ()), "rinforzo «Intervento A» assegnato, nessuna verifica ne tiene conto senza la tipologia della muratura");
    let with = |change: fn(&mut WallReinforcementData)| {
        let mut data = plaster();
        change(&mut data);
        worked(Some("SplitStone"), Some(data), |_| ())
    };
    open(&with(|data| data.works[0].both_faces = false), "coefficient for the reinforced plaster");
    open(&with(|data| data.works.clear()), "interventi del rinforzo della parete");
    let repointing = MasonryWork { kind: Work::ReinforcedRepointing, both_faces: false, coefficient: None };
    let mut two = plaster();
    two.works.push(repointing);
    open(&worked(Some("SplitStone"), Some(two), |_| ()), "tab. C8.5.II");
    let both = checked(&with(|data| data.composite = Some(WallComposite::Mesh(WallMesh::default()))));
    assert!(both.not_verified.iter().any(|check| check.reason.message().contains("effetto dei compositi insieme")), "{:?}", both.not_verified);
    open(&worked(Some("SolidBricks"), None, |state| state.courses = true), "tab. C8.5.II");
    let mut new = worked(Some("SplitStone"), Some(plaster()), |_| ());
    new.project.material_data.get_mut(&0).expect("masonry").existing_material = false;
    open(&new, "materiale esistente");
}

#[test]
fn another_code_has_its_own_coefficients_and_a_silent_one_none() {
    let model = worked(Some("Any"), Some(plaster()), |_| ());
    let report = checked_by(&model, &OtherMembers);
    assert_eq!(told(&report, "muratura «Any masonry», resistenza a compressione per 1.10 e a taglio per 1.00"), 1);
    assert!(silent(&checked_by(&model, &Eurocode::default()), VerificationKind::MasonryResistance, "state and strengthening of existing masonry"));
}

#[test]
fn the_state_and_the_works_are_saved_and_read_back() {
    let written = |model: &AnalysisModel| String::from_utf8(to_bytes(model).expect("written")).expect("text");
    let model = worked(Some("SplitStone"), Some(plaster()), |state| state.connected = true);
    assert_eq!(from_bytes(written(&model).as_bytes()).expect("read"), model);
}
