// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Wraps of polymer sheets and of reinforced mortar given to the members of the model, from the assignment to the report.
#[path = "common/code.rs"]
#[allow(dead_code)]
mod code;
mod common;
#[path = "common/material.rs"]
mod material;
#[path = "common/other_code.rs"]
#[allow(dead_code)]
mod other_code;

use bimopen_structure::{
    AnalysisModel, CleanupOptions, GeometryTransform, LoadCase, Material, MaterialData, MaterialKind, Member, MemberKind, MemberReinforcementData, Node,
    NodeLoad, ProjectData, RcShearReinforcement, RebarLayerData, Section, Settings, Support, UnverifiedReason, V3, VerificationKind, VerificationLimitState,
    VerificationReport, WrappingData, cleanup_model, duplicate_model, solve, verify,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use code::Irregular;
use common::close;
use other_code::OtherMembers;

/// E = 230 GPa, tf = 0.2 mm, εfk = 0.015, ηa = 0.95, γf = 1.10, γf,d = 1.20.
fn sheet() -> MaterialData {
    MaterialData {
        kind: MaterialKind::Fibre,
        fibre_elastic_modulus: 230.0e9,
        fibre_thickness: 0.2e-3,
        fibre_strain: 0.015,
        fibre_environment_factor: 0.95,
        fibre_gamma: 1.10,
        fibre_gamma_delamination: 1.20,
        ..material::data()
    }
}

/// E = 200 GPa, tf = 0.05 mm, σlim,conv = 1500 MPa, σu = 3000, ηa = 0.9, γm = 1.5.
fn mesh() -> MaterialData {
    MaterialData {
        kind: MaterialKind::Frcm,
        fibre_elastic_modulus: 200.0e9,
        fibre_environment_factor: 0.9,
        fibre_gamma: 1.5,
        fibre_thickness: 0.05e-3,
        fibre_strain: 0.015,
        frcm_conventional_limit: 1500.0e6,
        frcm_ultimate_stress: 3000.0e6,
        ..material::data()
    }
}

/// A cantilever loaded at its free end.
fn member(kind: MemberKind, end: V3, section: Section, own: MaterialData, wrap: MaterialData, force: V3) -> AnalysisModel {
    let node = |name: &str, position, support| Node { name: name.into(), position, support, springs: [0.0; 6], mass: [0.0; 6] };
    let named = |name: &str| Material { name: name.into(), elastic_modulus: 30.0e9, poisson: 0.2, density: 1800.0, ..Material::default() };
    let mut model = AnalysisModel {
        materials: vec![named("Asta"), named("Fibra")],
        sections: vec![section],
        nodes: vec![node("Base", V3::ZERO, Support::FIXED), node("Testa", end, Support::default())],
        members: vec![Member {
            name: "Asta".into(),
            start: 0,
            end: 1,
            material: 0,
            section: 0,
            kind,
            releases: [[false; 3]; 2],
            foundation: None,
            source_element: None,
            angle: 0.0,
        }],
        load_cases: vec![LoadCase { name: "P".into(), self_weight_factor: 0.0 }],
        ..Default::default()
    };
    model.project.material_data.extend([(0, own), (1, wrap)]);
    model.project.case_limit_states.insert(0, VerificationLimitState::Ultimate);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force, moment: V3::ZERO });
    let layer = |depth| RebarLayerData { count: 2, diameter: 0.016, depth, position: 0.0 };
    let depth = bimopen_structure::SectionShape::of(&model, 0).expect("shape").height;
    let shear = RcShearReinforcement { area: 100.0e-6, spacing: 0.15, stirrup_diameter: 0.008, cot_theta: 1.0, ..Default::default() };
    let longitudinal = vec![layer(0.05), layer(depth - 0.05)];
    model.member_reinforcement.insert(0, MemberReinforcementData { longitudinal, shear, stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() });
    model.member_covers.insert(0, 0.045);
    model
}

fn concrete() -> MaterialData {
    MaterialData { kind: MaterialKind::ReinforcedConcrete, yield_strength: 450.0e6, ..material::data() }
}

/// 0.30 × 0.30 m, 1 m high.
fn column(wrap: MaterialData, force: V3) -> AnalysisModel {
    member(MemberKind::Column, V3::new(0.0, 0.0, 1.0), Section::rectangular("Pilastro", 0.30, 0.30), concrete(), wrap, force)
}

/// 0.30 × 0.50 m, d = 0.45 m, 1 m long.
fn beam(wrap: MaterialData, up: f64) -> AnalysisModel {
    member(MemberKind::Beam, V3::new(1.0, 0.0, 0.0), Section::rectangular("Trave", 0.30, 0.50), concrete(), wrap, V3::new(0.0, 0.0, up))
}

fn wrapped(mut model: AnalysisModel, data: WrappingData) -> AnalysisModel {
    model.project.wrapping_types = vec![WrappingData { name: "Fascia".into(), material: 1, ..data }];
    model.project.member_wrappings.insert(0, 0);
    model
}

fn checked(model: &AnalysisModel) -> VerificationReport {
    checked_by(model, &Ntc2018)
}

fn checked_by(model: &AnalysisModel, code: &dyn NormPlugin) -> VerificationReport {
    let settings = Settings { load_case: 0, ..Settings::default() };
    verify(model, &solve(model, &settings).expect("solved"), &settings, code).expect("verified")
}

fn silent(report: &VerificationReport, kind: VerificationKind, subject: &str) -> bool {
    let refusal = format!("not covered by the code: {subject}");
    report.not_verified.iter().any(|check| check.kind == kind && matches!(&check.reason, UnverifiedReason::Refused { message } if message.ends_with(&refusal)))
}

fn read(report: &VerificationReport, kind: VerificationKind, label: &str) -> Option<f64> {
    let entry = report.entries.iter().find(|entry| entry.kind == kind && entry.station == 0.0);
    let entry = entry.unwrap_or_else(|| panic!("{:?}", report.not_verified));
    entry.values.iter().find(|value| value.label == label).map(|value| value.value)
}

/// The checks left aside under the name of the wrap.
fn refused(report: &VerificationReport) -> Vec<VerificationKind> {
    let named = |reason: &UnverifiedReason| matches!(reason, UnverifiedReason::Refused { message } if message.contains("«Fascia»"));
    report.not_verified.iter().filter(|check| check.member == Some(0) && named(&check.reason)).map(|check| check.kind).collect()
}

/// fccd/1.10 of two layers on the column, Pa.
const FCCD: f64 = 23_084_222.194;
/// VRd,f of the strips on the beam, N.
const STRIPS: f64 = 42_282.351;
/// fmcd of the masonry pillar, Pa.
const FMCD: f64 = 3_108_055.935;
const CORE: &str = "Resistenza del nucleo confinato [Pa]";
const ADDED: &str = "V della fasciatura [N]";

#[test]
fn a_sheet_round_a_column_raises_the_strength_of_a_centred_compression() {
    let pressed = V3::new(0.0, 0.0, -900.0e3);
    let bare = checked(&column(sheet(), pressed));
    assert_eq!(read(&bare, VerificationKind::RcFlexure, CORE), None);
    let jacket = |layers| WrappingData { layers, corner_radius: 0.03, ..Default::default() };
    let report = checked(&wrapped(column(sheet(), pressed), jacket(2)));
    // kH = 1 − 2·0.24²/(3·0.09) = 0.57333; fl,eff = kH·0.4 mm·230 GPa·0.004/0.15 = 1.40658 MPa on fcd = 17 MPa;
    // fccd = 17·(1 + 2.6·0.082740^⅔) = 25.3927 MPa, over 1.10.
    close(read(&report, VerificationKind::RcFlexure, CORE).expect("confined"), FCCD, 1.0e-6);
    let ratio = |report: &VerificationReport| report.entries.iter().find(|entry| entry.kind == VerificationKind::RcFlexure).expect("checked").utilization;
    assert!(ratio(&report) < ratio(&bare));
    assert!(refused(&report).is_empty());
    // Never less than the bare one, whatever γRd: the pressure of a thin sheet does not count.
    let thin = checked(&wrapped(column(MaterialData { fibre_thickness: 0.02e-3, ..sheet() }, pressed), jacket(1)));
    close(read(&thin, VerificationKind::RcFlexure, CORE).expect("confined"), 17.0e6, 1.0e-9);
    // At most one and a half times the bare one: 25.5 MPa.
    let strong = checked(&wrapped(column(sheet(), pressed), jacket(4)));
    close(read(&strong, VerificationKind::RcFlexure, CORE).expect("confined"), 25.5e6, 1.0e-9);
}

#[test]
fn a_bent_column_is_checked_without_its_wrap() {
    // e = 60/900 = 0.067 m at the base, over 0.30/6.
    let bent = V3::new(60.0e3, 0.0, -900.0e3);
    let report = checked(&wrapped(column(sheet(), bent), WrappingData { layers: 2, corner_radius: 0.03, ..Default::default() }));
    assert_eq!(read(&report, VerificationKind::RcFlexure, CORE), None);
    let label = "N capacità [N]";
    let bare = checked(&column(sheet(), bent));
    assert_eq!(read(&report, VerificationKind::RcFlexure, label), read(&bare, VerificationKind::RcFlexure, label));
}

/// Strips 0.40 m apart on a side of 0.30 m, beyond half of it.
#[test]
fn strips_too_far_apart_are_refused_with_the_reason_of_the_code() {
    let strips = WrappingData { layers: 2, corner_radius: 0.03, continuous: false, strip_width: 0.10, spacing: 0.40, ..Default::default() };
    let report = checked(&wrapped(column(sheet(), V3::new(10.0e3, 0.0, -900.0e3)), strips));
    let found = report.not_verified.iter().find(|check| check.kind == VerificationKind::RcFlexure).expect("not verified").reason.message();
    assert!(found.contains("spacing of the strips"), "{found}");
}

#[test]
fn a_wrap_on_sharp_corners_is_named_and_does_not_count() {
    let report = checked(&wrapped(column(sheet(), V3::new(10.0e3, 0.0, -900.0e3)), WrappingData { layers: 2, ..Default::default() }));
    assert_eq!(read(&report, VerificationKind::RcFlexure, CORE), None);
    let refused = refused(&report);
    assert!(refused.contains(&VerificationKind::RcFlexure) && refused.contains(&VerificationKind::RcShear), "{refused:?}");
}

#[test]
fn strips_in_u_add_to_the_stirrups_of_a_beam() {
    let strips = WrappingData { layers: 1, closed: false, continuous: false, strip_width: 0.10, spacing: 0.20, web_height: 0.40, ..Default::default() };
    let stirrups = 0.9 * 0.45 * 100.0e-6 / 0.15 * 450.0e6 / 1.15;
    let bare = checked(&beam(sheet(), 50.0e3));
    close(read(&bare, VerificationKind::RcShear, "V capacità [N]").expect("capacity"), stirrups, 1.0e-9);
    let report = checked(&wrapped(beam(sheet(), 50.0e3), strips.clone()));
    // kb = 1, ΓFd = 0.037·√(30·2) N/mm, fbd = 2·ΓFd/0.25, led = π·√(E·tf·ΓFd/2)/(1.25·fbd), ffdd = √(2·E·ΓFd/tf)/1.2,
    // ffed = ffdd·(1 − led/(3·0.40)), VRd,f = 0.9·0.45·ffed·2·tf·0.5/1.2.
    close(read(&report, VerificationKind::RcShear, ADDED).expect("added"), STRIPS, 1.0e-6);
    close(read(&report, VerificationKind::RcShear, "V capacità [N]").expect("capacity"), stirrups + STRIPS, 1.0e-6);
    // Pushed down the cantilever is compressed below, where the U is closed: it counts with its ends held alone.
    let free = checked(&wrapped(beam(sheet(), -50.0e3), strips.clone()));
    assert_eq!((read(&free, VerificationKind::RcShear, ADDED), refused(&free)), (None, vec![VerificationKind::RcShear]));
    let held = checked(&wrapped(beam(sheet(), -50.0e3), WrappingData { anchored: true, ..strips }));
    close(read(&held, VerificationKind::RcShear, ADDED).expect("added"), STRIPS, 1.0e-6);
}

#[test]
fn a_mesh_on_a_beam_works_under_gravity_loads_alone() {
    let mut model = wrapped(beam(mesh(), 50.0e3), WrappingData { layers: 1, closed: false, web_height: 0.40, ..Default::default() });
    // σ = 0.9·1500/1.5 = 900 MPa, by 1 − 0.30/0.40/3 = 0.75; 0.9·0.45·675·2·0.05/1.5 = 18.225 kN.
    close(read(&checked(&model), VerificationKind::RcShear, ADDED).expect("added"), 18_225.0, 1.0e-9);
    model.project.case_limit_states.insert(0, VerificationLimitState::Seismic);
    let report = checked(&model);
    assert_eq!(read(&report, VerificationKind::RcShear, ADDED), None);
    assert_eq!(refused(&report).len(), 1);
}

/// 0.50 × 0.50 m, fmd = 2.5 MPa.
fn pillar(height: f64, force: V3) -> AnalysisModel {
    let masonry = MaterialData { kind: MaterialKind::Masonry, masonry_compression_strength: 5.0e6, masonry_safety_factor: 2.0, ..material::data() };
    member(MemberKind::Column, V3::new(0.0, 0.0, height), Section::rectangular("Pilastro", 0.50, 0.50), masonry, mesh(), force)
}

fn mortar_jacket() -> WrappingData {
    WrappingData { layers: 1, corner_radius: 0.03, mortar_thickness: 0.010, mortar_strength: 20.0e6, ..Default::default() }
}

#[test]
fn a_confined_pillar_is_stronger_and_not_stiffer() {
    let pressed = V3::new(0.0, 0.0, -100.0e3);
    let checks = [(VerificationKind::MasonryResistance, "N capacità [N]"), (VerificationKind::MasonryFlexural, "Capacità [N]")];
    let capacities = |height| {
        let reports = [pillar(height, pressed), wrapped(pillar(height, pressed), mortar_jacket())].map(|model| checked(&model));
        checks.map(|(kind, label)| [&reports[0], &reports[1]].map(|report| read(report, kind, label).expect("capacity")))
    };
    // 6 m: e = 0.03 m, m = 0.36, λ = 12, and 12·√(fmcd/fmd) = 13.38 with the jacket; Φ = 0.68 at λ = 10, 0.5388 at λ = 15.
    let phi = |slenderness: f64| 0.68 - (0.68 - 0.5388) * (slenderness - 10.0) / 5.0;
    for [bare, strong] in capacities(6.0) {
        close(bare, phi(12.0) * 2.5e6 * 0.25, 1.0e-9);
        close(strong, phi(12.0 * (FMCD / 2.5e6).sqrt()) * FMCD * 0.25, 1.0e-6);
    }
    // 9.5 m: λ = 19, and 21.2 with the jacket, out of the table: the bare pillar.
    for [bare, strong] in capacities(9.5) {
        assert!(bare > 0.0);
        assert_eq!(strong, bare);
    }
}

#[test]
fn a_jacket_of_reinforced_mortar_confines_a_masonry_pillar() {
    let pillar = |force| pillar(1.0, force);
    let pressed = V3::new(0.0, 0.0, -300.0e3);
    let jacket = mortar_jacket();
    let (bare, report) = (checked(&pillar(pressed)), checked(&wrapped(pillar(pressed), jacket.clone())));
    // kH = 1 − 2·0.44²/0.75 = 0.48373, D = 0.70711 m, kmat = 1.81·(4·0.01/D·20/2.5)² = 0.37069, ε = kmat·0.9·0.015/1.5;
    // fl,eff = kH·2·0.05 mm·200 GPa·ε/D, fmcd = 2.5·(1 + 1.8·√(fl,eff/2.5)).
    close(read(&report, VerificationKind::MasonryResistance, CORE).expect("confined"), FMCD, 1.0e-6);
    for (kind, label) in [(VerificationKind::MasonryResistance, "N capacità [N]"), (VerificationKind::MasonryFlexural, "Capacità [N]")] {
        let [bare, strong] = [&bare, &report].map(|report| read(report, kind, label).expect("capacity"));
        // λ = 2 and 2·√(fmcd/fmd), m = 0.06: Φ between 0.9688 at λ = 0 and 0.9388 at λ = 5.
        let phi = |slenderness: f64| 0.9688 - 0.0300 * slenderness / 5.0;
        close(strong / bare, FMCD / 2.5e6 * phi(2.0 * (FMCD / 2.5e6).sqrt()) / phi(2.0), 1.0e-6);
    }
    let shear = |report| read(report, VerificationKind::MasonryResistance, "V capacità [N]");
    assert_eq!(shear(&report), shear(&bare));
    // A U confines nothing.
    assert_eq!(refused(&checked(&wrapped(pillar(pressed), WrappingData { closed: false, ..jacket }))).len(), 1);
}

#[test]
fn a_wrap_on_steel_or_without_layers_is_not_silent() {
    let mut model = wrapped(column(sheet(), V3::new(0.0, 0.0, -900.0e3)), WrappingData::default());
    let missing = |report: &VerificationReport| {
        let layers = |reason: &UnverifiedReason| matches!(reason, UnverifiedReason::Refused { message } if message.contains("strati della fasciatura"));
        report.not_verified.iter().any(|check| layers(&check.reason))
    };
    assert!(missing(&checked(&model)));
    model.project.material_data.insert(0, material::data());
    assert_eq!(refused(&checked(&model)).len(), 1);
}

#[test]
fn a_closed_wrap_carries_the_shear_of_square_and_round_columns() {
    let jacket = WrappingData { layers: 1, corner_radius: 0.03, ..Default::default() };
    let pushed = V3::new(20.0e3, 0.0, -300.0e3);
    let square = checked(&wrapped(column(sheet(), pushed), jacket.clone()));
    // d = 0.25 m, kb = 1, ffdd = 676.58 MPa, φR = 0.2 + 1.6·0.03/0.30, ffed = 751.68 MPa of (4.22); 0.9·0.25·ffed·2·tf/1.2.
    close(read(&square, VerificationKind::RcShear, ADDED).expect("added"), 56_375.944, 1.0e-6);
    // At most one and a half times the stirrups.
    let stirrups = 0.9 * 0.25 * 100.0e-6 / 0.15 * 450.0e6 / 1.15;
    close(read(&square, VerificationKind::RcShear, "V capacità [N]").expect("capacity"), 1.5 * stirrups, 1.0e-9);

    let mut round = column(sheet(), pushed);
    round.sections[0] = Section::circular("Tondo", 0.20);
    // 0.40·E·0.005·π/2·tf/1.2.
    let report = checked(&wrapped(round, WrappingData { corner_radius: 0.0, ..jacket }));
    close(read(&report, VerificationKind::RcShear, ADDED).expect("added"), 120_427.718, 1.0e-6);
    assert!(refused(&report).is_empty());
}

#[test]
fn a_copy_and_a_cleaned_model_keep_their_wraps() {
    let mut model = wrapped(column(sheet(), V3::ZERO), WrappingData { layers: 2, ..Default::default() });
    duplicate_model(&mut model, GeometryTransform::translation(V3::new(5.0, 0.0, 0.0))).expect("copy");
    assert_eq!(model.project.member_wrappings, [(0, 0), (1, 0)].into());
    let unused = Material { name: "Altro".into(), ..model.materials[0].clone() };
    model.materials.insert(1, unused);
    let fibre = model.project.material_data.remove(&1).expect("fibre");
    model.project.material_data.extend([(1, concrete()), (2, fibre)]);
    model.project.wrapping_types[0].material = 2;
    cleanup_model(&mut model, CleanupOptions::all());
    let material = model.project.wrapping_types[0].material;
    assert_eq!((material, model.materials[material].name.as_str()), (1, "Fibra"));
}

#[test]
fn the_core_of_a_wrapped_column_has_the_strength_of_the_code() {
    let model = wrapped(column(sheet(), V3::new(0.0, 0.0, -600.0e3)), WrappingData { layers: 2, corner_radius: 0.015, ..Default::default() });
    let report = checked_by(&model, &SampleCode);
    // Corners from 10 mm; fl,eff = 0.5·0.4 mm·230 GPa·0.002/0.15; fcd = 0.9·30/1.5 = 18 MPa and (fcd + 6·fl,eff)/1.05.
    let pressure = 0.5 * 0.4e-3 * 230.0e9 * 0.002 / 0.15;
    close(read(&report, VerificationKind::RcFlexure, CORE).expect("confined"), (18.0e6 + 6.0 * pressure) / 1.05, 1.0e-9);
    // Its kernel is half as wide: e = 20/600 = 0.033 m, within 0.05 and out of 0.025.
    let bent = WrappingData { layers: 2, corner_radius: 0.03, ..Default::default() };
    let bent = wrapped(column(sheet(), V3::new(20.0e3, 0.0, -600.0e3)), bent);
    assert!(read(&checked(&bent), VerificationKind::RcFlexure, CORE).is_some());
    assert_eq!(read(&checked_by(&bent, &SampleCode), VerificationKind::RcFlexure, CORE), None);
}

/// The check goes on without the wrap, and the report says that it is the code that does not cover it.
#[test]
fn a_wrap_that_the_code_does_not_cover_is_said_so() {
    let mut model = wrapped(beam(mesh(), 50.0e3), WrappingData { layers: 1, closed: false, web_height: 0.40, ..Default::default() });
    let report = checked_by(&model, &SampleCode);
    for kind in [VerificationKind::RcFlexure, VerificationKind::RcShear] {
        assert!(silent(&report, kind, "reinforced mortar"), "{kind:?}: {:?}", report.not_verified);
    }
    // A code that says where a composite can go and not what it carries.
    let shear = "shear of concrete strengthened with composites";
    model.project.wrapping_types[0].closed = true;
    model.project.wrapping_types[0].corner_radius = 0.03;
    model.project.material_data.insert(1, sheet());
    let report = checked_by(&model, &Irregular(None));
    assert_eq!(read(&report, VerificationKind::RcShear, ADDED), None);
    assert!(silent(&report, VerificationKind::RcShear, shear), "{:?}", report.not_verified);
    let jacket = WrappingData { layers: 2, corner_radius: 0.03, ..Default::default() };
    let report = checked_by(&wrapped(column(sheet(), V3::new(0.0, 0.0, -900.0e3)), jacket), &Irregular(None));
    assert_eq!(read(&report, VerificationKind::RcFlexure, CORE), None);
    assert!(silent(&report, VerificationKind::RcFlexure, "columns confined by composites"), "{:?}", report.not_verified);
    // What the code covers and the data miss stays the fault of the data.
    let sharp = wrapped(column(sheet(), V3::new(10.0e3, 0.0, -900.0e3)), WrappingData { layers: 2, ..Default::default() });
    assert!(refused(&checked_by(&sharp, &Irregular(None))).contains(&VerificationKind::RcFlexure));
}

/// CNR-DT 215/2018 is silent on it: the refusal says that the rule of the sheets is extended by our reading.
#[test]
fn a_u_held_on_the_compressed_side_is_refused_with_its_reason() {
    let reason = |material: MaterialData, data: WrappingData| {
        let report = checked(&wrapped(beam(material, -50.0e3), data));
        assert_eq!(read(&report, VerificationKind::RcShear, ADDED), None);
        report.not_verified.iter().find(|check| check.kind == VerificationKind::RcShear).expect("not verified").reason.message()
    };
    let u = WrappingData { layers: 1, closed: false, web_height: 0.40, ..Default::default() };
    let mortar = reason(mesh(), u.clone());
    assert!(mortar.contains("not admitted by our prudent reading") && mortar.contains("CNR-DT 215/2018 does not rule it"), "{mortar}");
    assert!(!mortar.contains("4.3.3.2"), "{mortar}");
    let polymer = reason(sheet(), u.clone());
    assert!(polymer.contains("not admitted by CNR-DT 200 R1/2013 §4.3.3.2(2)") && !polymer.contains("reading"), "{polymer}");
    // With no height of the web the fault is of the data.
    let missing = reason(mesh(), WrappingData { web_height: 0.0, ..u.clone() });
    assert!(!missing.contains("not admitted"), "{missing}");
    // Compressed above its ends are free of it: higher than the beam, it is the height that is wrong.
    let report = checked(&wrapped(beam(sheet(), 50.0e3), WrappingData { web_height: 0.60, ..u }));
    let high = report.not_verified.iter().find(|check| check.kind == VerificationKind::RcShear).expect("not verified").reason.message();
    assert!(high.contains("limiti di applicazione") && !high.contains("not admitted"), "{high}");
}

/// Bands of 50 × 5 mm every 0.20 m on angles 50 × 5, fy = 262.5/1.05 = 250 MPa, on an existing concrete of fc = 30 MPa.
fn steel_bands() -> WrappingData {
    WrappingData { continuous: false, strip_width: 0.05, spacing: 0.20, steel_thickness: Some(0.005), steel_angle: Some([0.05, 0.005]), ..Default::default() }
}

fn jacketed(mut model: AnalysisModel, data: WrappingData) -> AnalysisModel {
    model.project.material_data.get_mut(&0).expect("concrete").existing_material = true;
    wrapped(model, data)
}

fn steel() -> MaterialData {
    MaterialData { kind: MaterialKind::Steel, yield_strength: 262.5e6, gamma_m0: 1.05, ..material::data() }
}

/// αn = 1 − 2·0.25²/0.27, αs = 0.75², ρs = 4·0.005·0.25/0.30: 17·(1 + 3.7·(0.5·αn·αs·ρs·250/30)^0.86) MPa.
#[test]
fn a_steel_jacket_confines_a_column_and_carries_its_shear() {
    let pressed = V3::new(20.0e3, 0.0, -900.0e3);
    let bare = checked(&column(steel(), pressed));
    let report = checked(&jacketed(column(steel(), pressed), steel_bands()));
    let pressure: f64 = 0.5 * (1.0 - 0.125 / 0.27) * 0.5625 * (0.02 * 0.25 / 0.30) * 250.0 / 30.0;
    close(read(&report, VerificationKind::RcFlexure, CORE).expect("confined"), 17.0e6 * (1.0 + 3.7 * pressure.powf(0.86)), 1.0e-9);
    // 0.5·2·0.005·0.25·250·0.9·0.25 = 70.3125 kN over the stirrups.
    close(read(&report, VerificationKind::RcShear, ADDED).expect("added"), 70_312.5, 1.0e-9);
    let shear = |report| read(report, VerificationKind::RcShear, "V capacità [N]").expect("capacity");
    close(shear(&report) - shear(&bare), 70_312.5, 1.0e-9);
    assert!(refused(&report).is_empty(), "{:?}", report.not_verified);
}

#[test]
fn a_steel_jacket_that_cannot_be_read_is_named() {
    let pressed = V3::new(20.0e3, 0.0, -900.0e3);
    let why = |model: &AnalysisModel, what: &str| {
        let report = checked(model);
        assert_eq!(read(&report, VerificationKind::RcFlexure, CORE), None);
        assert!(report.not_verified.iter().any(|check| check.reason.message().contains(what)), "{what}: {:?}", report.not_verified);
    };
    let mut new = jacketed(column(steel(), pressed), steel_bands());
    new.project.material_data.get_mut(&0).expect("concrete").existing_material = false;
    why(&new, "materiale esistente, per la camicia in acciaio");
    why(&jacketed(column(steel(), pressed), WrappingData { steel_thickness: None, ..steel_bands() }), "spessore e resistenza della camicia in acciaio");
    why(&jacketed(column(steel(), pressed), WrappingData { spacing: 0.70, ..steel_bands() }), "efficiency of the confinement");
    let mut round = column(steel(), pressed);
    round.sections[0] = Section::circular("Tondo", 0.30);
    why(&jacketed(round, steel_bands()), "«Fascia»");
    // On a masonry no rule reads it.
    let model = jacketed(pillar(1.0, V3::new(0.0, 0.0, -300.0e3)), steel_bands());
    let model =
        AnalysisModel { project: ProjectData { material_data: [(0, model.project.material_data[&0]), (1, steel())].into(), ..model.project.clone() }, ..model };
    assert_eq!(refused(&checked(&model)).len(), 1);
}

#[test]
fn another_code_has_its_own_steel_jacket_and_a_silent_one_none() {
    let model = jacketed(column(steel(), V3::new(20.0e3, 0.0, -900.0e3)), steel_bands());
    let report = checked_by(&model, &Irregular(None));
    assert!(silent(&report, VerificationKind::RcFlexure, "columns confined by steel jackets"), "{:?}", report.not_verified);
    assert!(silent(&report, VerificationKind::RcShear, "shear of concrete with steel jackets"), "{:?}", report.not_verified);
    let report = checked_by(&model, &OtherMembers);
    close(read(&report, VerificationKind::RcShear, ADDED).expect("added"), 1000.0, 1.0e-9);
}
