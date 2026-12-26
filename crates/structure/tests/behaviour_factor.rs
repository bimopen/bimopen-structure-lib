// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! q0 and αu/α1 of a building against its structure: NTC 2018 tab. 7.3.II, §7.8.1.3 and §7.8.5, Circolare 7/2019 §C8.5.5.
mod common;
#[path = "common/masonry_wall.rs"]
mod masonry_wall;

use bimopen_structure::*;
use bimopen_structure_norm_ntc2018::Ntc2018;
use masonry_wall::{checked, checked_by, silent, wall};

const RATIO: &str = "deve venire da un'analisi statica non lineare";

/// Two walls of masonry 4 m apart, each alone under its loads.
fn walls() -> AnalysisModel {
    let mut model = wall(20.0e3, VerificationLimitState::Seismic);
    for node in 0..2 {
        let mut other = model.nodes[node].clone();
        other.position.x += 4.0;
        model.nodes.push(other);
    }
    model.members.push(Member { name: "Altra".into(), start: 2, end: 3, ..model.members[0].clone() });
    model.node_loads.push(NodeLoad { node: 3, ..model.node_loads[0].clone() });
    model
}

fn bars() -> MasonryReinforcementData {
    MasonryReinforcementData {
        edge_area: 2.0e-4,
        edge_distance: 0.1,
        shear_area: 4.0e-5,
        shear_spacing: 0.4,
        yield_strength: 450.0e6,
        characteristic_yield_strength: Some(517.5e6),
        face_distance: Some(0.125),
        elastic_modulus: 200.0e9,
    }
}

fn reinforce(model: &mut AnalysisModel, members: &[usize]) {
    for member in members {
        model.member_verification.entry(*member).or_default().masonry_reinforcement = Some(bars());
    }
}

fn declared(mut model: AnalysisModel, q0: f64, ratio: f64) -> AnalysisModel {
    model.project.q_from_code = true;
    for declared in &mut model.project.behaviour {
        (declared.q0, declared.overstrength_ratio) = (q0, ratio);
    }
    model
}

/// What the building has not verified and what is told of it, that is said once.
#[track_caller]
fn said(model: &AnalysisModel) -> (Option<String>, Vec<String>) {
    let report = checked(model);
    let kind = VerificationKind::SeismicAnalysis;
    let open: Vec<_> = report.not_verified.iter().filter(|check| check.kind == kind).collect();
    let notes: Vec<_> = report.notes.iter().filter(|note| note.kind == kind).collect();
    assert!(open.len() <= 1 && open.iter().all(|check| check.member.is_none()) && notes.iter().all(|note| note.member.is_none()), "{open:?} {notes:?}");
    (open.first().map(|check| check.reason.message()), notes.iter().map(|note| note.message.clone()).collect())
}

#[track_caller]
fn refused(model: &AnalysisModel, text: &str) {
    let (open, _) = said(model);
    assert!(open.as_ref().is_some_and(|message| message.contains(text)), "{open:?}");
}

#[track_caller]
fn clean(model: &AnalysisModel) {
    assert_eq!(said(model), (None, Vec::new()));
}

#[test]
fn a_silent_code_leaves_the_behaviour_factor_open() {
    let report = checked_by(&declared(walls(), 1.0, 1.0), &bimopen_structure_norm_eurocode::Eurocode::default());
    assert!(silent(&report, VerificationKind::SeismicAnalysis, "behaviour factor of a building of masonry"), "{:?}", report.not_verified);
}

/// Tab. 7.3.II: 1.75 for an ordinary masonry with 1.7, 2.5 for a reinforced one with 1.5, 3.0 for one designed by capacity with 1.3.
#[test]
fn a_new_masonry_is_held_to_its_system_once_for_the_building() {
    clean(&declared(walls(), 1.75, 1.7));
    refused(&declared(walls(), 1.8, 1.7), "q0 of an ordinary masonry = 1.8 outside 1–1.75 of NTC 2018 §7.8.1.3, tab. 7.3.II");
    let mut reinforced = walls();
    reinforce(&mut reinforced, &[0, 1]);
    clean(&declared(reinforced.clone(), 2.5, 1.5));
    refused(&declared(reinforced.clone(), 3.0, 1.3), "q0 without capacity design = 3 outside 1–2.5");
    reinforced.project.masonry_capacity_design = true;
    clean(&declared(reinforced.clone(), 3.0, 1.3));
    refused(&declared(reinforced.clone(), 3.0, 2.6), "αu/α1 = 2.6 outside 1–2.5");
    let (open, notes) = said(&declared(reinforced, 3.0, 1.5));
    assert!(open.is_none() && notes.len() == 1 && notes[0].contains(RATIO), "{notes:?}");
    // Half way between 1 and 1.7 in a plan that is not regular: 1.35.
    let mut model = declared(walls(), 1.75, 1.4);
    clean(&model);
    model.project.regular_plan = false;
    assert_eq!(said(&model).1.len(), 1);
    // One axis alone; no dissipation; q already composed.
    let mut model = walls();
    model.project.q_from_code = true;
    model.project.behaviour[1].q0 = 2.0;
    refused(&model, "= 2 outside 1–1.75");
    model.project.non_dissipative = true;
    clean(&model);
    let mut model = walls();
    clean(&model);
    model.project.qy = 2.9;
    let (open, notes) = said(&model);
    assert!(open.is_none() && notes.len() == 1 && notes[0].contains("q è dato già composto"), "{notes:?}");
}

/// Of an existing building: 2.0, 1.75 for hollow blocks, 1.5 for αu/α1; a quarter less when it is not regular in elevation, 2.0·1.5·0.75 = 2.25.
#[test]
fn an_existing_masonry_is_held_to_its_blocks() {
    let existing = |types: [Option<&str>; 2]| {
        let mut model = walls();
        model.project.existing_building.enabled = true;
        model.project.material_data.get_mut(&0).expect("masonry").existing_material = true;
        for (member, masonry) in types.into_iter().enumerate() {
            let state = masonry.map(|masonry| MasonryStateData {
                masonry: masonry.into(),
                good_mortar: false,
                mortar_strength: None,
                courses: false,
                connected: false,
                interlocking: None,
                hollow_blocks: false,
            });
            model.member_verification.entry(member).or_default().masonry_state = state;
        }
        model
    };
    let (stone, hollow) = (Some("SquaredStone"), Some("HollowBricks"));
    let model = declared(existing([stone; 2]), 2.0, 1.5);
    clean(&model);
    assert_eq!(said(&declared(model.clone(), 2.0, 1.6)).1.len(), 1);
    refused(&declared(model.clone(), 2.1, 1.5), "q0 of an existing masonry = 2.1 outside 1–2 of Circolare 7/2019 §C8.5.5.1");
    refused(&declared(existing([stone, hollow]), 2.0, 1.5), "hollow blocks = 2 outside 1–1.75");
    refused(&declared(existing([stone, None]), 2.0, 1.5), "type of every masonry");
    clean(&declared(existing([None; 2]), 1.75, 1.5));
    let q = |mut model: AnalysisModel, regular| {
        model.project.regular_elevation = regular;
        model.behaviour_factor(0, &Ntc2018).expect("q")
    };
    assert_eq!([q(model.clone(), true), q(model, false)], [3.0, 2.25]);
    // 1.75·1.6·0.8 = 2.24 for a new one.
    common::close(q(declared(walls(), 1.75, 1.6), false), 2.24, 1.0e-12);
}

/// §7.8.5: a column of concrete beside the walls asks for a nonlinear analysis, unless it is hinged; one storey over them has a q within 2.5.
#[test]
fn another_structure_with_the_masonry_goes_by_its_place() {
    let with_column = |[foot, head]: [f64; 2], stacked: bool| {
        let mut model = declared(walls(), 1.75, 1.4);
        model.materials.push(Material { name: "Calcestruzzo".into(), ..model.materials[0].clone() });
        let concrete = model.materials.len() - 1;
        model.project.material_data.insert(concrete, MaterialData { kind: MaterialKind::ReinforcedConcrete, ..MaterialData::default() });
        let mut low = model.nodes.len();
        if foot == 3.0 {
            low = 1;
        } else {
            model.nodes.push(Node { position: V3::new(8.0, 0.0, foot), ..model.nodes[0].clone() });
        }
        for level in 0..=usize::from(stacked) {
            model.nodes.push(Node { position: V3::new(if foot == 3.0 { 0.0 } else { 8.0 }, 0.0, head + 3.0 * level as f64), ..model.nodes[1].clone() });
            let top = model.nodes.len() - 1;
            model.members.push(Member {
                name: "Pilastro".into(),
                start: low,
                end: top,
                material: concrete,
                kind: MemberKind::Column,
                ..model.members[0].clone()
            });
            low = top;
        }
        model
    };
    let together = "not admitted by NTC 2018 §7.8.5";
    let mut model = with_column([0.0, 3.0], false);
    refused(&model, together);
    // The head has nothing else to hold it upright.
    let column = model.members.len() - 1;
    let head = model.members[column].end;
    model.nodes[head].support = Support { ux: true, uy: true, rx: true, ry: true, rz: true, ..Support::FREE };
    model.members[column].releases = [[false, true, true]; 2];
    clean(&model);
    model.project.existing_building.enabled = true;
    model.project.material_data.get_mut(&0).expect("masonry").existing_material = true;
    clean(&model);
    model.members[column].releases[0] = [false; 3];
    refused(&model, "Circolare 7/2019 §C8.7.3");
    // 1.75·1.4 = 2.45, and 1.75·1.5 = 2.625.
    clean(&with_column([3.0, 6.0], false));
    refused(&declared(with_column([3.0, 6.0], false), 1.75, 1.5), "q of the storey over the masonry = 2.625 outside 1–2.5");
    refused(&with_column([3.0, 6.0], true), together);
}

/// Tab. 7.3.II gives a q0 to each system, and none to a building of two.
#[test]
fn two_systems_of_masonry_have_no_behaviour_factor() {
    let mut model = declared(walls(), 1.5, 1.0);
    reinforce(&mut model, &[0]);
    refused(&model, "walls of more systems of masonry");
}

/// A column of this material, 3 m high, under the earthquake alone.
fn column(kind: MaterialKind, structure: SeismicStructure) -> AnalysisModel {
    let mut model = wall(1.0e3, VerificationLimitState::Seismic);
    let data = MaterialData { kind, ..masonry_wall::material::data() };
    model.project.material_data.insert(0, data);
    model.members[0].kind = MemberKind::Column;
    for declared in &mut model.project.behaviour {
        declared.structure = structure;
    }
    model
}

/// Tab. 7.3.II: 4.5 in the higher class and 3.0 in the lower, αu/α1 1.3 of a frame; kw (1 + 1.4)/3 = 0.8 with the walls.
#[test]
fn a_structure_of_concrete_is_held_to_the_table() {
    let mut model = column(MaterialKind::ReinforcedConcrete, SeismicStructure::Concrete);
    clean(&model);
    clean(&declared(model.clone(), 4.5, 1.3));
    assert_eq!(said(&declared(model.clone(), 4.5, 1.4)).1.len(), 1);
    refused(&declared(model.clone(), 4.6, 1.3), "q0 = 4.6 outside 1–4.5 of NTC 2018 tab. 7.3.II");
    model.project.ductility = RcDuctilityClass::Medium;
    refused(&declared(model.clone(), 4.5, 1.3), "q0 = 4.5 outside 1–3");
    let mut walls = declared(model.clone(), 3.0, 1.0);
    for declared in &mut walls.project.behaviour {
        (declared.system, declared.layout) = (SeismicSystem::UncoupledWalls, SeismicLayout::UncoupledWalls);
        declared.walls = Some(GoverningWalls { slenderness: 1.4, factor: 0.8 });
    }
    clean(&walls);
    walls.project.behaviour[0].walls = Some(GoverningWalls { slenderness: 1.4, factor: 1.0 });
    refused(&walls, "kw = 1 outside 0–0.");
    walls.project.behaviour[0] = walls.project.behaviour[1].clone();
    walls.project.behaviour[1].overstrength_ratio = 1.1;
    refused(&walls, "αu/α1 = 1.1 outside 1–1");
    // The system declared is not of the model.
    model.project.behaviour[0].structure = SeismicStructure::Concrete;
    model.project.material_data.get_mut(&0).expect("material").kind = MaterialKind::Timber;
    let (_, notes) = said(&declared(model, 3.0, 1.0));
    assert!(notes.iter().any(|note| note.contains("un materiale che il modello non ha")), "{notes:?}");
}

/// Tab. 7.3.II: frames 5.0 in the higher class, 2.5 where a bracing is a V, read from the data of its diagonals.
#[test]
fn a_structure_of_steel_is_held_to_its_bracings() {
    let mut model = declared(column(MaterialKind::Steel, SeismicStructure::Steel), 5.0, 1.3);
    clean(&model);
    refused(&declared(model.clone(), 5.1, 1.3), "q0 = 5.1 outside 1–5 of");
    let chevron = SteelDuctilityInput {
        axial_demand: 0.0,
        axial_capacity: 1.0,
        section_class: 1,
        ductility_class: SteelDuctilityClass::A,
        q0: 4.5,
        bracing: Some(SteelBracing::Chevron),
    };
    model.member_verification.entry(0).or_default().steel_ductility = Some(chevron);
    refused(&model, "q0 = 5 outside 1–2.5 of");
}

/// Tab. 7.3.II: 5.0 at most, by joints that the data do not have.
#[test]
fn a_structure_of_timber_is_held_to_the_greatest_row() {
    let model = column(MaterialKind::Timber, SeismicStructure::Timber);
    let (open, notes) = said(&declared(model.clone(), 5.0, 1.0));
    assert!(open.is_none() && notes.len() == 1 && notes[0].contains("i dati non dicono la tipologia"), "{notes:?}");
    refused(&declared(model, 5.1, 1.0), "q0 = 5.1 outside 1–5 of");
}

/// Circolare 7/2019 §C8.5.5.2: up to 3.0 as it is, more with a justification; q is 3.0·1.3·0.8 = 3.12 in an irregular building.
#[test]
fn an_existing_structure_justifies_a_q_over_three() {
    let existing = |kind, structure, q0, ratio| {
        let mut model = declared(column(kind, structure), q0, ratio);
        model.project.existing_building.enabled = true;
        model.project.material_data.get_mut(&0).expect("material").existing_material = true;
        model
    };
    let concrete = |q0, ratio| existing(MaterialKind::ReinforcedConcrete, SeismicStructure::Concrete, q0, ratio);
    clean(&concrete(3.0, 1.0));
    let mut model = concrete(3.0, 1.3);
    model.project.regular_elevation = false;
    let (open, notes) = said(&model);
    assert!(open.is_none() && notes.len() == 2 && notes[0].contains("q = 3.12 in direzione X"), "{notes:?}");
    refused(&existing(MaterialKind::Timber, SeismicStructure::Timber, 1.5, 1.0), "q of an existing structure of timber");
    let mut typed = concrete(1.0, 1.0);
    typed.project.q_from_code = false;
    (typed.project.qx, typed.project.qy) = (3.0, 3.5);
    let (_, notes) = said(&typed);
    assert!(notes.len() == 1 && notes[0].contains("q = 3.50 in direzione Y"), "{notes:?}");
    // A structure all new in an existing building has the values of the new ones.
    model.project.material_data.get_mut(&0).expect("material").existing_material = false;
    clean(&model);
}

/// A q typed in, or given with the hazard of the site, is told for every material by the same line.
#[test]
fn a_composed_q_is_told_for_every_structure() {
    let kinds = [
        (MaterialKind::ReinforcedConcrete, SeismicStructure::Concrete),
        (MaterialKind::Steel, SeismicStructure::Steel),
        (MaterialKind::Steel, SeismicStructure::Composite),
        (MaterialKind::Timber, SeismicStructure::Timber),
    ];
    for (kind, structure) in kinds {
        let mut model = column(kind, structure);
        clean(&model);
        model.project.qy = 2.9;
        let (open, notes) = said(&model);
        assert!(open.is_none() && notes.len() == 1 && notes[0].contains("Edificio: q è dato già composto"), "{notes:?}");
        // The q of the site holds, whatever the systems say.
        let mut model = declared(model, 9.0, 1.0);
        refused(&model, "q0 = 9 outside");
        let hazard = SiteHazard { ag: 1.0, f0: 2.5, tc_star: 0.3 };
        model.project.site_hazards.push(LimitStateHazard { limit_state: SeismicLimitState::LifeSafety, hazard, behaviour: Some([1.0, 2.0]) });
        let (open, notes) = said(&model);
        assert!(open.is_none() && notes.len() == 1 && notes[0].contains("q è dato già composto"), "{notes:?}");
    }
}

/// The class of a dissipative section goes by q0: with 4.0 in the member and 5.0 in the building it is asked for too little, 5/4 = 1.25.
#[test]
fn the_q0_of_a_steel_member_is_that_of_the_building() {
    let mut model = declared(column(MaterialKind::Steel, SeismicStructure::Steel), 5.0, 1.0);
    model.project.behaviour[1].q0 = 3.0;
    let mut rows = |own: f64, change: &dyn Fn(&mut AnalysisModel)| {
        let input =
            SteelDuctilityInput { axial_demand: 0.0, axial_capacity: 1.0, section_class: 1, ductility_class: SteelDuctilityClass::A, q0: own, bracing: None };
        model.member_verification.entry(0).or_default().steel_ductility = Some(input);
        let mut model = model.clone();
        change(&mut model);
        let entries = checked(&model).entries.into_iter().filter(|entry| entry.formula.contains("q0 dell'asta"));
        entries.map(|entry| (entry.kind, entry.utilization, entry.satisfied)).collect::<Vec<_>>()
    };
    let same = |_: &mut AnalysisModel| {};
    let low = rows(4.0, &same);
    assert!(!low.is_empty() && low.iter().all(|row| *row == (VerificationKind::SteelDuctility, 1.25, false)), "{low:?}");
    assert!(rows(5.0, &same).is_empty());
    let high = rows(6.25, &same);
    assert!(!high.is_empty() && high.iter().all(|row| *row == (VerificationKind::SteelDuctility, 0.8, true)), "{high:?}");
    // No q0 of the building to compare with, or no dissipation.
    assert!(rows(4.0, &|model| model.project.q_from_code = false).is_empty());
    assert!(rows(4.0, &|model| model.project.non_dissipative = true).is_empty());
    assert!(
        rows(4.0, &|model| {
            model.project.behaviour[0].structure = SeismicStructure::Concrete;
            model.project.behaviour[1].q0 = 4.0;
        })
        .is_empty()
    );
}
