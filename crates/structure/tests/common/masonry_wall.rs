// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A masonry wall of one storey, to be strengthened.
#[path = "material.rs"]
pub mod material;

use bimopen_structure::*;
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;

/// 2.00 × 0.25 m, 3 m high, fmd = 2.5 MPa, 120 kN above; σlim,conv = 1500 MPa, σu = 3000, Ef = 200 GPa, ηa = 0.9, γm = 1.5.
pub fn wall(shear: f64, limit_state: VerificationLimitState) -> AnalysisModel {
    let node = |name: &str, z, support| Node { name: name.into(), position: V3::new(0.0, 0.0, z), support, springs: [0.0; 6], mass: [0.0; 6] };
    let masonry = MaterialData { kind: MaterialKind::Masonry, masonry_compression_strength: 5.0e6, masonry_safety_factor: 2.0, ..material::data() };
    let mesh = MaterialData {
        kind: MaterialKind::Frcm,
        fibre_elastic_modulus: 200.0e9,
        fibre_environment_factor: 0.9,
        fibre_gamma: 1.5,
        fibre_thickness: 0.05e-3,
        fibre_strain: 0.02,
        frcm_conventional_limit: 1500.0e6,
        frcm_ultimate_stress: 3000.0e6,
        ..material::data()
    };
    let named = |name: &str| Material { name: name.into(), elastic_modulus: 2.0e9, poisson: 0.2, density: 1800.0, ..Material::default() };
    let mut model = AnalysisModel {
        materials: vec![named("Muratura"), named("Rete")],
        sections: vec![Section::rectangular("Parete", 0.25, 2.0)],
        nodes: vec![node("Base", 0.0, Support::FIXED), node("Testa", 3.0, Support::default())],
        members: vec![Member {
            name: "Parete".into(),
            start: 0,
            end: 1,
            material: 0,
            section: 0,
            kind: MemberKind::Wall,
            releases: [[false; 3]; 2],
            foundation: None,
            source_element: None,
            angle: 0.0,
        }],
        load_cases: vec![LoadCase { name: "N e V".into(), self_weight_factor: 0.0 }],
        ..Default::default()
    };
    model.project.material_data.extend([(0, masonry), (1, mesh)]);
    model.project.case_limit_states.insert(0, limit_state);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(0.0, shear, -120.0e3), moment: V3::ZERO });
    model
}

pub fn checked(model: &AnalysisModel) -> VerificationReport {
    checked_by(model, &Ntc2018)
}

pub fn checked_by(model: &AnalysisModel, code: &dyn NormPlugin) -> VerificationReport {
    let settings = Settings { load_case: 0, ..Settings::default() };
    verify(model, &solve(model, &settings).expect("solved"), &settings, code).expect("verified")
}

pub fn silent(report: &VerificationReport, kind: VerificationKind, subject: &str) -> bool {
    let refusal = format!("not covered by the code: {subject}");
    report.not_verified.iter().any(|check| check.kind == kind && matches!(&check.reason, UnverifiedReason::Refused { message } if message.ends_with(&refusal)))
}

/// Shear and moment resistances at the base.
#[allow(dead_code)]
pub fn resistances(model: &AnalysisModel) -> [f64; 2] {
    resistances_at(&checked(model), 0.0)
}

pub fn resistances_at(report: &VerificationReport, station: f64) -> [f64; 2] {
    [(VerificationKind::MasonryResistance, "V "), (VerificationKind::MasonryInPlane, "M ")].map(|(kind, label)| {
        let entry = report.entries.iter().find(|entry| entry.kind == kind && (entry.station - station).abs() < 1.0e-9).expect("checked");
        entry.values.iter().find(|value| value.label.starts_with(label)).expect("resistance").value
    })
}
