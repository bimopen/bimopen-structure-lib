// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The automatic checks use the section as it is, not a rectangle of the same area and inertia.
mod common;

#[path = "common/material.rs"]
mod material;

use bimopen_structure::{
    AnalysisModel, MaterialData, MaterialKind, MemberVerificationData, NodeLoad, ProfileData, ProfileKind, Section, Settings, Support, V3, VerificationEntry,
    VerificationKind, solve, verify,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};

const SPAN: f64 = 2.0;

/// A cantilever along x with forces at its tip, checked at the fixed end.
fn cantilever(section: Section, profile: Option<ProfileData>, kind: MaterialKind, tip: V3, design: MemberVerificationData) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(section);
    if let Some(profile) = profile {
        model.project.profile_data.insert(0, profile);
    }
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [SPAN, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.project.material_data.insert(0, MaterialData { kind, ..material::data() });
    model.member_verification.insert(0, design);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: tip, moment: V3::ZERO });
    model
}

fn root(model: &AnalysisModel, kind: VerificationKind) -> VerificationEntry {
    let settings = Settings::default();
    let report = verify(model, &solve(model, &settings).expect("solution"), &settings, &Ntc2018).expect("report");
    report.entries.into_iter().find(|entry| entry.kind == kind && entry.station == 0.0).expect("entry at the fixed end")
}

/// The equivalent stress of the steel entry, elastic or plastic.
fn stress(entry: &VerificationEntry) -> f64 {
    entry.values.iter().find(|value| value.label == "Tensione equivalente [Pa]").expect("equivalent stress").value
}

fn profile(kind: ProfileKind, height: f64, width: f64, flange: f64, web: f64) -> ProfileData {
    ProfileData { kind, dimensions: [height, width, flange, web], ..Default::default() }
}

#[test]
fn an_i_profile_is_stressed_at_the_corners_of_its_flanges() {
    let (h, b, tf, tw) = (0.30_f64, 0.15_f64, 0.0107_f64, 0.0071_f64);
    let section = Section::i_symmetric("I", b, h, tf, tw);
    let design = MemberVerificationData { steel_shear_area: Some(0.002), ..Default::default() };
    let model = cantilever(section, Some(profile(ProfileKind::I, h, b, tf, tw)), MaterialKind::Steel, V3::new(0.0, 3_000.0, -40_000.0), design);
    let hw = h - 2.0 * tf;
    let modulus_y = (b * h.powi(3) - (b - tw) * hw.powi(3)) / 12.0 / (h / 2.0);
    let modulus_z = (2.0 * tf * b.powi(3) + hw * tw.powi(3)) / 12.0 / (b / 2.0);
    let normal = 40_000.0 * SPAN / modulus_y + 3_000.0 * SPAN / modulus_z;
    let shear = 40_000.0_f64.hypot(3_000.0) / 0.002;
    close(stress(&root(&model, VerificationKind::SteelPlastic)), normal.hypot(3.0_f64.sqrt() * shear), 1.0e-6);
}

#[test]
fn the_shear_stress_of_an_i_profile_is_the_one_at_its_neutral_axis() {
    let (h, b, tf, tw) = (0.30_f64, 0.15_f64, 0.0107_f64, 0.0071_f64);
    let model = cantilever(
        Section::i_symmetric("I", b, h, tf, tw),
        Some(profile(ProfileKind::I, h, b, tf, tw)),
        MaterialKind::Steel,
        V3::new(0.0, 0.0, -40_000.0),
        Default::default(),
    );
    let hw = h - 2.0 * tf;
    let inertia = (b * h.powi(3) - (b - tw) * hw.powi(3)) / 12.0;
    // Half section above the neutral axis: flange b·tf at (h − tf)/2, half web at hw/4. τ = V·S/(I·tw).
    let first = b * tf * (h - tf) / 2.0 + tw * hw.powi(2) / 8.0;
    let (normal, shear) = (40_000.0 * SPAN * h / 2.0 / inertia, 40_000.0 * first / (inertia * tw));
    close(stress(&root(&model, VerificationKind::SteelPlastic)), normal.hypot(3.0_f64.sqrt() * shear), 1.0e-3);
}

#[test]
fn an_angle_bends_about_its_inclined_principal_axes() {
    let (h, b, t) = (0.10_f64, 0.10_f64, 0.010_f64);
    let design = MemberVerificationData { steel_shear_area: Some(1.0), ..Default::default() };
    let model =
        cantilever(Section::angle("L", b, h, t), Some(profile(ProfileKind::Angle, h, b, t, t)), MaterialKind::Steel, V3::new(0.0, 0.0, -1_000.0), design);
    // Vertical leg 0.10×0.01 centred at (0.005, 0.05), horizontal leg 0.09×0.01 at (0.055, 0.005).
    let (vertical, horizontal) = (h * t, (b - t) * t);
    let area = vertical + horizontal;
    let centre = (vertical * 0.005 + horizontal * 0.055) / area;
    let inertia = t * h.powi(3) / 12.0 + vertical * (0.05 - centre).powi(2) + (b - t) * t.powi(3) / 12.0 + horizontal * (0.005 - centre).powi(2);
    let product = vertical * (0.005 - centre) * (0.05 - centre) + horizontal * (0.055 - centre) * (0.005 - centre);
    // Moment M about y, none about z: σ = M(z·Iz − y·Iyz)/(Iy·Iz − Iyz²), here Iy = Iz.
    let moment = 1_000.0 * SPAN;
    let stress = |y: f64, z: f64| moment * (z * inertia - y * product) / (inertia.powi(2) - product.powi(2));
    let corners = [(0.0, 0.0), (b, 0.0), (b, t), (t, h), (0.0, h)];
    let normal = corners.iter().map(|(y, z)| stress(y - centre, z - centre).abs()).fold(0.0, f64::max);
    close(root(&model, VerificationKind::SteelElastic).values[0].value, normal.hypot(3.0_f64.sqrt() * 1_000.0), 1.0e-6);
}

#[test]
fn a_round_timber_beam_has_the_modulus_of_a_circle() {
    let radius = 0.10_f64;
    let model = cantilever(Section::circular("O", radius), None, MaterialKind::Timber, V3::new(0.0, 0.0, -4_000.0), Default::default());
    let data = material::data();
    let modulus = std::f64::consts::PI * radius.powi(3) / 4.0;
    let entry = root(&model, VerificationKind::TimberCombined);
    let kmod = entry.values[2].value;
    close(entry.utilization, 4_000.0 * SPAN / modulus / (kmod * data.timber_bending_strength / data.timber_safety_factor), 1.0e-9);
}

#[test]
fn a_section_in_class_1_is_judged_by_its_plastic_resistance_alone() {
    let (h, b, tf, tw) = (0.30_f64, 0.15_f64, 0.0107_f64, 0.0071_f64);
    let hw = h - 2.0 * tf;
    let elastic = (b * h.powi(3) - (b - tw) * hw.powi(3)) / 12.0 / (h / 2.0);
    let plastic = b * tf * (h - tf) + tw * hw.powi(2) / 4.0;
    let strength = 235.0e6 / 1.05;
    // Wpl/Wel = 1.13: a moment of 1.05·Wel·fyd is carried, one of 1.05·Wpl·fyd is not (NTC 2018 [4.2.12]).
    for (moment, carried) in [(1.05 * elastic * strength, true), (1.05 * plastic * strength, false)] {
        let model = cantilever(
            Section::i_symmetric("I", b, h, tf, tw),
            Some(profile(ProfileKind::I, h, b, tf, tw)),
            MaterialKind::Steel,
            V3::new(0.0, 0.0, -moment / SPAN),
            MemberVerificationData { laterally_restrained: true, ..Default::default() },
        );
        let settings = Settings::default();
        let report = verify(&model, &solve(&model, &settings).expect("solution"), &settings, &Ntc2018).expect("report");
        assert_eq!(report.satisfied(), carried);
        let entry = report.entries.iter().find(|entry| entry.kind == VerificationKind::SteelPlastic && entry.station == 0.0).expect("plastic entry");
        close(entry.utilization, moment / (plastic * strength), 1.0e-9);
        assert!(stress(entry) > strength);
    }
}
