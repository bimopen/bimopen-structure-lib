// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Buckling of steel and timber members under all their actions in the report: Circolare 2019 §C4.2.4.1.3.3.1, NTC 2018 §4.4.8.2.
mod common;

use bimopen_structure::{
    AnalysisModel, LoadDuration, MaterialData, MaterialKind, MemberVerificationData, NodeLoad, ProfileData, ProfileKind, Section, Settings, SteelAxisBuckling,
    SteelBucklingCurve, Support, UnverifiedReason, V3, VerificationEntry, VerificationKind, VerificationReport, solve, verify,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};

/// A cantilever along x, fixed at its start, with forces at its tip.
fn cantilever(span: f64, section: Section, kind: MaterialKind, elastic_modulus: f64, tip: V3, design: MemberVerificationData) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(section);
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [span, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.materials[0].elastic_modulus = elastic_modulus;
    model.materials[0].poisson = 0.3;
    // γM1 away from γM0 = 1.05, to tell them apart.
    model.project.material_data.insert(0, MaterialData { kind, yield_strength: 235.0e6, gamma_m0: 1.05, gamma_m1: 1.1, ..MaterialData::default() });
    model.member_verification.insert(0, design);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: tip, moment: V3::ZERO });
    model
}

fn report(model: &AnalysisModel) -> VerificationReport {
    verify(model, &solve(model, &Settings::default()).expect("solution"), &Settings::default(), &Ntc2018).expect("report")
}

fn entry(report: &VerificationReport, kind: VerificationKind) -> &VerificationEntry {
    report.entries.iter().find(|entry| entry.kind == kind).expect("entry")
}

fn open(report: &VerificationReport, kind: VerificationKind) -> Option<UnverifiedReason> {
    report.not_verified.iter().find(|check| check.kind == kind).map(|check| check.reason.clone())
}

/// Left open for a datum of this name.
#[track_caller]
fn asked(report: &VerificationReport, kind: VerificationKind, datum: &str) {
    let message = open(report, kind).expect("open").message();
    assert!(message.contains(datum), "{message}");
}

fn bar(compression: f64, design: MemberVerificationData) -> AnalysisModel {
    cantilever(2.0, Section::rectangular("100", 0.1, 0.1), MaterialKind::Steel, 210.0e9, V3::new(-compression, 0.0, -5.0e3), design)
}

fn curve_c() -> MemberVerificationData {
    MemberVerificationData { steel_effective_length: Some(2.0), steel_curve: Some(SteelBucklingCurve::C), ..Default::default() }
}

#[test]
fn a_steel_bar_buckles_in_compression_and_bending_with_gamma_m1() {
    let report = report(&bar(600.0e3, curve_c()));
    // 100×100, l0 = 2 m: Ncr = 4317.95 kN, λ = 0.737726, curve c: χ = 0.701215. 600·1.1/(0.701215·2350) = 0.400521.
    let check = entry(&report, VerificationKind::SteelBeamColumn);
    close(check.values[0].value, 0.400_521, 1.0e-4);
    // M = 5·2 = 10 kN·m, triangular: Meq = 0.75·10; Wpl = 250 cm³: 7.5·1.1/(58.75·(1 − 600/4317.95)) = 0.163087.
    close(check.values[1].value, 0.163_087, 1.0e-4);
    close(check.utilization, 0.563_608, 1.0e-4);
    assert_eq!(check.values[4].value, 1.0);
    // The axial check alone: the same 0.400521.
    close(entry(&report, VerificationKind::SteelStability).utilization, 0.400_521, 1.0e-4);
    // λ = 2000/28.8675 = 69.282 on 200.
    close(entry(&report, VerificationKind::SteelSlenderness).utilization, 0.346_410, 1.0e-4);
}

#[test]
fn a_compressed_steel_member_without_buckling_data_is_not_passed_over() {
    // 0.04·Ncr = 0.04·4317.95/4 = 43.2 kN with l0 = 4 m, twice the member.
    assert_eq!(open(&report(&bar(45.0e3, Default::default())), VerificationKind::SteelBeamColumn), Some(UnverifiedReason::MissingData));
    assert_eq!(open(&report(&bar(40.0e3, Default::default())), VerificationKind::SteelBeamColumn), None);
    assert_eq!(open(&report(&bar(-600.0e3, Default::default())), VerificationKind::SteelBeamColumn), None);
}

fn i_beam(tip: V3, web: f64, design: MemberVerificationData) -> AnalysisModel {
    let (h, b, tf) = (0.30, 0.15, 0.0107);
    let mut model = cantilever(4.0, Section::i_symmetric("I", b, h, tf, web), MaterialKind::Steel, 210.0e9, tip, design);
    model.project.profile_data.insert(0, ProfileData { kind: ProfileKind::I, dimensions: [h, b, tf, web], ..Default::default() });
    model
}

#[test]
fn an_i_column_takes_each_axis_and_lateral_buckling() {
    let strong = SteelAxisBuckling { effective_length: 8.0, curve: SteelBucklingCurve::B };
    let design = MemberVerificationData {
        steel_effective_length: Some(4.0),
        steel_curve: Some(SteelBucklingCurve::C),
        steel_strong_axis_buckling: Some(strong),
        ..Default::default()
    };
    let report = report(&i_beam(V3::new(-200.0e3, 0.0, -5.0e3), 0.0071, design));
    let check = entry(&report, VerificationKind::SteelBeamColumn);
    // A = 5188.06 mm², Iz = 602.706 cm⁴, l0 = 4 m, curve c: λ = 1.249638, χ = 0.410768: 200·1.1/(0.410768·1219.194) = 0.439292.
    // About y l0 = 8 m, curve b: Ncr = 2590.44 kN.
    close(check.values[0].value, 0.439_292, 1.0e-4);
    // Web 278.6/7.1 = 39.2 in compression: class 3, Wel = 533.266 cm³. Mcr = 150.250 kN·m over 4 m: λLT = 0.913269, h/b = 2,
    // curve c: χLT = 0.692628.
    close(check.values[4].value, 0.692_628, 1.0e-4);
    // 0.75·20 kN·m: 15·1.1/(0.692628·125.318·(1 − 200/2590.44)) = 0.206000.
    close(check.values[1].value, 0.206_000, 1.0e-4);
    // 4000/34.084 = 117.357 on 200.
    close(entry(&report, VerificationKind::SteelSlenderness).utilization, 0.586_786, 1.0e-4);
}

#[test]
fn class_four_columns_and_slender_webs() {
    // Web 278.6/2: class 4 in compression, and over 72: shear buckling is due.
    let report = report(&i_beam(V3::new(-100.0e3, 0.0, -5.0e3), 0.002, MemberVerificationData { steel_effective_length: Some(4.0), ..curve_c() }));
    assert_eq!(open(&report, VerificationKind::SteelBeamColumn), Some(UnverifiedReason::SlenderSection));
    assert!(report.entries.iter().any(|entry| entry.kind == VerificationKind::SteelShearPanel));
    let stocky = self::report(&i_beam(V3::new(0.0, 0.0, -5.0e3), 0.0071, Default::default()));
    assert!(stocky.entries.iter().all(|entry| entry.kind != VerificationKind::SteelShearPanel));
}

#[test]
fn a_timber_member_adds_the_two_instabilities() {
    let design = MemberVerificationData { timber_effective_lengths: Some([3.0, 3.0]), timber_beam_effective_length: Some(6.0), ..Default::default() };
    let mut model = cantilever(2.0, Section::rectangular("120×300", 0.12, 0.30), MaterialKind::Timber, 11.0e9, V3::new(-60.0e3, 500.0, -5.0e3), design);
    model.project.timber_load_duration = LoadDuration::Medium;
    let data = model.project.material_data.get_mut(&0).expect("timber");
    data.timber_tension_strength = 14.0e6;
    data.timber_shear_strength = 4.0e6;
    data.timber_compression_strength = 21.0e6;
    data.timber_bending_strength = 24.0e6;
    data.timber_bending_strength_z = 24.0e6;
    data.timber_elastic_modulus_05 = 7.4e9;
    data.timber_safety_factor = 1.5;
    // The figures of `compression_and_biaxial_bending_with_both_instabilities`: 0.378241 + 0.434028 + 0.7·0.108507.
    let checked = report(&model);
    let check = entry(&checked, VerificationKind::TimberStability);
    assert_eq!(check.station, 0.0);
    close(check.utilization, 0.888_224, 1.0e-4);
    model.member_verification.get_mut(&0).expect("design").timber_beam_effective_length = None;
    asked(&report(&model), VerificationKind::TimberStability, "svergolamento");
    model.member_verification.get_mut(&0).expect("design").timber_effective_lengths = None;
    asked(&report(&model), VerificationKind::TimberColumnStability, "lunghezze libere di inflessione");
}

#[test]
fn a_bent_steel_beam_without_lateral_data_is_not_passed_over() {
    let kind = VerificationKind::SteelLateralTorsional;
    let beam = |design| report(&i_beam(V3::new(0.0, 0.0, -5.0e3), 0.0071, design));
    let bare = beam(Default::default());
    assert_eq!(open(&bare, kind), Some(UnverifiedReason::MissingData));
    assert!(!bare.satisfied());
    let held = beam(MemberVerificationData { laterally_restrained: true, ..Default::default() });
    assert!(open(&held, kind).is_none() && held.entries.iter().all(|entry| entry.kind != kind));
    // With 4 m between the restraints Mcr = 150.250 kN·m; class 1 in bending: the plastic modulus, plate by plate.
    let known = beam(MemberVerificationData { steel_effective_length: Some(4.0), ..curve_c() });
    let check = entry(&known, kind);
    let plastic = 0.15 * 0.0107 * (0.30 - 0.0107) + 0.0071 * 0.2786_f64.powi(2) / 4.0;
    // Curve c for h/b = 2, λLT,0 = 0.4, β = 0.75.
    let slenderness = (plastic * 235.0e6 / check.values[0].value).sqrt();
    let phi = 0.5 * (1.0 + 0.49 * (slenderness - 0.4) + 0.75 * slenderness * slenderness);
    let reduction = 1.0 / (phi + (phi * phi - 0.75 * slenderness * slenderness).sqrt());
    close(check.values[0].value, 150_250.0, 1.0e-4);
    close(check.utilization, 20.0e3 * 1.1 / (reduction * plastic * 235.0e6), 1.0e-6);
}

#[test]
fn lateral_buckling_follows_the_strong_axis_whichever_it_is() {
    let kind = VerificationKind::SteelLateralTorsional;
    // A flat 200×20 bent in the plane of the 200, first upright and then lying.
    let flat =
        |width: f64, height: f64, tip: V3, design| cantilever(2.0, Section::rectangular("flat", width, height), MaterialKind::Steel, 210.0e9, tip, design);
    let (down, across) = (V3::new(0.0, 0.0, -5.0e3), V3::new(0.0, 5.0e3, 0.0));
    assert_eq!(open(&report(&flat(0.02, 0.20, down, Default::default())), kind), Some(UnverifiedReason::MissingData));
    assert_eq!(open(&report(&flat(0.20, 0.02, across, Default::default())), kind), Some(UnverifiedReason::MissingData));
    // About the weak axis, and in a square, there is nothing to buckle sideways.
    assert_eq!(open(&report(&flat(0.20, 0.02, down * 0.1, Default::default())), kind), None);
    assert_eq!(open(&report(&flat(0.10, 0.10, across, Default::default())), kind), None);
    // Mcr = 40 kN·m given: Wpl = 2·20²/4 = 200 cm³, λLT = √(47/40) = 1.083974, curve d, λLT,0 = 0.2, β = 1:
    // Φ = 0.5·(1 + 0.76·0.883974 + 1.175) = 1.423410, χLT = 1/(1.423410 + √(1.423410² − 1.175)) = 0.426265.
    let design = MemberVerificationData { steel_critical_moment: Some(40.0e3), ..Default::default() };
    for model in [flat(0.02, 0.20, down, design.clone()), flat(0.20, 0.02, across, design.clone())] {
        close(entry(&report(&model), kind).utilization, 10.0e3 * 1.1 / (0.426_265 * 47.0e3), 1.0e-4);
    }
    // Compressed too: the reduction goes with the moment about the strong axis.
    let both = MemberVerificationData { steel_critical_moment: Some(40.0e3), steel_effective_length: Some(2.0), ..curve_c() };
    let upright = report(&flat(0.02, 0.20, V3::new(-10.0e3, 0.0, -5.0e3), both.clone()));
    let lying = report(&flat(0.20, 0.02, V3::new(-10.0e3, 5.0e3, 0.0), both));
    let [upright, lying] = [&upright, &lying].map(|report| entry(report, VerificationKind::SteelBeamColumn));
    close(upright.values[4].value, 0.426_265, 1.0e-4);
    close(lying.values[4].value, 0.426_265, 1.0e-4);
    close(lying.values[2].value, upright.values[1].value, 1.0e-9);
}

#[test]
fn a_bent_timber_beam_without_lateral_data_is_not_passed_over() {
    let kind = VerificationKind::TimberBeamStability;
    let beam = |width: f64, height: f64, tip: V3, design| {
        let mut model = cantilever(2.0, Section::rectangular("beam", width, height), MaterialKind::Timber, 11.0e9, tip, design);
        let data = model.project.material_data.get_mut(&0).expect("timber");
        (data.timber_tension_strength, data.timber_shear_strength, data.timber_compression_strength) = (14.0e6, 4.0e6, 21.0e6);
        (data.timber_bending_strength, data.timber_bending_strength_z) = (24.0e6, 24.0e6);
        (data.timber_elastic_modulus_05, data.timber_safety_factor) = (7.4e9, 1.5);
        report(&model)
    };
    let (down, across) = (V3::new(0.0, 0.0, -5.0e3), V3::new(0.0, 5.0e3, 0.0));
    asked(&beam(0.12, 0.30, down, Default::default()), kind, "svergolamento");
    asked(&beam(0.30, 0.12, across, Default::default()), kind, "svergolamento");
    assert_eq!(open(&beam(0.30, 0.12, down, Default::default()), kind), None);
    assert_eq!(open(&beam(0.20, 0.20, down, Default::default()), kind), None);
    let held = beam(0.12, 0.30, down, MemberVerificationData { laterally_restrained: true, ..Default::default() });
    assert!(open(&held, kind).is_none() && held.entries.iter().all(|entry| entry.kind != kind));
    // The same beam upright and lying, 12 m between its restraints: one resistance.
    let design = MemberVerificationData { timber_beam_effective_length: Some(12.0), ..Default::default() };
    let [upright, lying] = [beam(0.12, 0.30, down, design.clone()), beam(0.30, 0.12, across, design)].map(|report| entry(&report, kind).clone());
    close(lying.values[0].value, upright.values[0].value, 1.0e-9);
    close(lying.utilization, upright.utilization, 1.0e-6);
    // σcrit = 0.78·0.12²·7400/(0.3·12) = 23.088 MPa: λ = 1.019559, kcrit = 0.795331; kmod 0.6, W = 1800 cm³.
    close(upright.values[0].value, 0.795_331 * 0.6 * 24.0e6 / 1.5 * 1.8e-3, 1.0e-4);
}
