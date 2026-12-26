// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Deflections of whole beams in the report against the closed forms of the elastic line.
mod common;

#[path = "common/material.rs"]
mod material;
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, Material, MaterialData, MaterialKind, MemberLoad, MemberReinforcementData, MemberVerificationData, RebarLayerData, RigidLink, RigidLinkKind,
    Section, SteelDeflectionInput, Support, TimberServiceabilityInput, UnverifiedReason, VerificationKind, VerificationLimitState, VerificationReport, solve,
    verify,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};

const LOAD: f64 = 10_000.0;
const SPAN: f64 = 6.0;
const STIFFNESS: f64 = 30.0e9 * 0.20 * 0.30 * 0.30 * 0.30 / 12.0;

/// A steel beam under a uniform load; returns the deflection and the reference span of every member's entry.
fn beam(start: Support, end: Support, pieces: usize, sideways: bool) -> Vec<(f64, f64)> {
    beam_with(start, end, pieces, sideways, |_| {})
}

fn beam_with(start: Support, end: Support, pieces: usize, sideways: bool, more: impl Fn(&mut AnalysisModel)) -> Vec<(f64, f64)> {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.project.case_limit_states.insert(0, VerificationLimitState::Service);
    model.sections.push(if sideways { Section::rectangular("Beam", 0.30, 0.20) } else { Section::rectangular("Beam", 0.20, 0.30) });
    for index in 0..=pieces {
        let support = if index == 0 {
            start
        } else if index == pieces {
            end
        } else {
            Support::FREE
        };
        node(&mut model, [SPAN * index as f64 / pieces as f64, 0.0, 0.0], support);
    }
    let input = SteelDeflectionInput { permanent_deflection: 0.0, variable_deflection: 0.0, camber: 0.0, total_limit: 0.024, final_limit: 0.020 };
    for index in 0..pieces {
        let index = member(&mut model, index, index + 1, 0);
        let force = if sideways { V3::new(0.0, -LOAD, 0.0) } else { V3::new(0.0, 0.0, -LOAD) };
        model.member_loads.push(MemberLoad { case: 0, member: index, global_force_per_length: force, ..Default::default() });
        model.member_verification.insert(index, MemberVerificationData { steel_deflection: Some(input), ..Default::default() });
    }
    more(&mut model);
    model.project.material_data.insert(0, MaterialData { kind: MaterialKind::Steel, ..material::data() });
    let results = solve(&model, &Default::default()).expect("beam");
    let report = verify(&model, &results, &Default::default(), &Ntc2018).expect("report");
    let entries: Vec<_> = report.entries.iter().filter(|entry| entry.kind == VerificationKind::SteelDeflection).collect();
    assert_eq!(entries.len(), pieces);
    entries.iter().map(|entry| (entry.values[0].value.abs(), entry.values[2].value)).collect()
}

const PIN: Support = Support { ux: true, uy: true, uz: true, rx: true, ry: false, rz: false };
const ROLLER: Support = Support { ux: false, ..PIN };

#[test]
fn a_supported_beam_in_one_member_deflects_at_midspan() {
    // Both ends of the member stay where they are: 5qL⁴/384EI is all between them.
    let expected = 5.0 * LOAD * SPAN.powi(4) / (384.0 * STIFFNESS);
    for sideways in [false, true] {
        let found = beam(PIN, ROLLER, 1, sideways);
        close(found[0].0, expected, 1.0e-3);
        close(found[0].1, SPAN, 1.0e-12);
    }
}

#[test]
fn a_beam_cut_in_pieces_is_followed_along_its_whole_length() {
    let expected = 5.0 * LOAD * SPAN.powi(4) / (384.0 * STIFFNESS);
    for (value, span) in beam(PIN, ROLLER, 4, false) {
        close(value, expected, 1.0e-3);
        close(span, SPAN, 1.0e-12);
    }
}

#[test]
fn a_built_in_beam_deflects_a_fifth() {
    close(beam(Support::FIXED, Support::FIXED, 1, false)[0].0, LOAD * SPAN.powi(4) / (384.0 * STIFFNESS), 1.0e-3);
}

#[test]
fn a_cantilever_counts_for_twice_its_length() {
    // qL⁴/8EI at the free end; NTC 2018 §4.2.4.2.1 takes twice the overhang as its span.
    for pieces in [1, 3] {
        for (value, span) in beam(Support::FIXED, Support::FREE, pieces, false) {
            close(value, LOAD * SPAN.powi(4) / (8.0 * STIFFNESS), 1.0e-3);
            close(span, 2.0 * SPAN, 1.0e-12);
        }
    }
}

/// A timber beam 0.20 × 0.30 with E = 11 GPa under a uniform load; G as given.
fn timber(end: Support, pieces: usize, shear_modulus: Option<f64>) -> VerificationReport {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.project.case_limit_states.insert(0, VerificationLimitState::Service);
    model.materials.push(Material { elastic_modulus: 11.0e9, ..Material::default() });
    model.sections.push(Section::rectangular("Beam", 0.20, 0.30));
    for index in 0..=pieces {
        let support = if index == 0 && end == Support::FREE {
            Support::FIXED
        } else if index == 0 {
            PIN
        } else if index == pieces {
            end
        } else {
            Support::FREE
        };
        node(&mut model, [3.0 * index as f64 / pieces as f64, 0.0, 0.0], support);
    }
    for index in 0..pieces {
        // Every other piece runs backwards.
        let ends = if index % 2 == 0 { [index, index + 1] } else { [index + 1, index] };
        let index = member(&mut model, ends[0], ends[1], 0);
        model.member_loads.push(MemberLoad { case: 0, member: index, global_force_per_length: V3::new(0.0, 0.0, -LOAD), ..Default::default() });
        model
            .member_verification
            .insert(index, MemberVerificationData { timber_serviceability: Some(TimberServiceabilityInput::default()), ..Default::default() });
    }
    model
        .project
        .material_data
        .insert(0, MaterialData { kind: MaterialKind::Timber, timber_shear_modulus: shear_modulus, timber_safety_factor: 1.5, ..Default::default() });
    let results = solve(&model, &Default::default()).expect("beam");
    verify(&model, &results, &Default::default(), &Ntc2018).expect("report")
}

#[test]
fn a_timber_beam_deflects_by_bending_and_by_shear() {
    // L/h = 10: 5qL⁴/384EI + κ·qL²/8GA and, for a cantilever, qL⁴/8EI + κ·qL²/2GA, with κ = 6/5.
    let (length, shear_modulus) = (3.0_f64, 0.69e9);
    let bending = LOAD * length.powi(4) / (11.0e9 * 0.20 * 0.30_f64.powi(3) / 12.0);
    let shear = 1.2 * LOAD * length.powi(2) / (shear_modulus * 0.06);
    for (end, expected) in [(ROLLER, 5.0 * bending / 384.0 + shear / 8.0), (Support::FREE, bending / 8.0 + shear / 2.0)] {
        for pieces in [1, 2, 4] {
            let report = timber(end, pieces, Some(shear_modulus));
            let entries: Vec<_> = report.entries.iter().filter(|entry| entry.kind == VerificationKind::TimberServiceability).collect();
            assert_eq!(entries.len(), pieces);
            entries.iter().for_each(|entry| close(entry.values[0].value, expected, 1.0e-3));
        }
    }
}

#[test]
fn a_timber_deflection_without_its_shear_modulus_is_not_verified() {
    let report = timber(ROLLER, 1, None);
    assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::TimberServiceability));
    assert!(report.not_verified.iter().any(|check| check.kind == VerificationKind::TimberServiceability && check.reason == UnverifiedReason::MissingData));
}

#[test]
fn a_concrete_beam_with_a_piece_of_another_shape_is_not_verified_and_keeps_the_report() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.project.case_limit_states.insert(0, VerificationLimitState::ServiceQuasiPermanent);
    model.sections = vec![Section::rectangular("Beam", 0.30, 0.50), Section::circular("Round", 0.25)];
    for (x, support) in [(0.0, PIN), (3.0, Support::FREE), (6.0, ROLLER), (10.0, ROLLER)] {
        node(&mut model, [x, 0.0, 0.0], support);
    }
    for (index, section) in [0, 1, 0].into_iter().enumerate() {
        member(&mut model, index, index + 1, section);
        model.member_loads.push(MemberLoad { case: 0, member: index, global_force_per_length: V3::new(0.0, 0.0, -LOAD), ..Default::default() });
        let layers = [0.05, 0.45].map(|depth| RebarLayerData { position: 0.0, depth, diameter: 0.016, count: 3 }).to_vec();
        let reinforcement =
            MemberReinforcementData { longitudinal: layers, shear: Default::default(), stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() };
        model.member_reinforcement.insert(index, reinforcement);
        let design =
            MemberVerificationData { rc_deformation: Some(rc::deformation()), rc_service_materials: Some(rc::service_materials()), ..Default::default() };
        model.member_verification.insert(index, design);
    }
    model.project.material_data.insert(0, MaterialData::c30_37_b450c());
    let results = solve(&model, &Default::default()).expect("beam");
    let report = verify(&model, &results, &Default::default(), &Ntc2018).expect("the report goes on");
    let not_verified = |member| report.not_verified.iter().any(|check| check.member == Some(member) && check.kind == VerificationKind::RcDeformation);
    let verified = |member| report.entries.iter().any(|entry| entry.member == member && entry.kind == VerificationKind::RcDeformation);
    assert_eq!([0, 1, 2].map(not_verified), [true, true, false]);
    assert_eq!([0, 1, 2].map(verified), [false, false, true]);
}

#[test]
fn a_floor_diaphragm_does_not_prop_the_beams_it_ties() {
    // Midspan and free end follow the plate in plan and move down with the beam: 5qL⁴/384EI and qL⁴/8EI all the same.
    for (start, end, expected) in [(PIN, ROLLER, 5.0 / 384.0), (Support::FIXED, Support::FREE, 1.0 / 8.0)] {
        let entries = beam_with(start, end, 2, false, |model| {
            let slave = if end == Support::FREE { 2 } else { 1 };
            let master = node(model, [SPAN / 2.0, 1.0, 0.0], Support { uz: true, rx: true, ry: true, ..Support::FREE });
            model.rigid_links.push(RigidLink { master, slave, kind: RigidLinkKind::Diaphragm });
        });
        entries.iter().for_each(|(value, _)| close(*value, expected * LOAD * SPAN.powi(4) / STIFFNESS, 1.0e-3));
    }
}
