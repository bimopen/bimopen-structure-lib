// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! How the section of a concrete member is read is of the code: the same member under another code, whose numbers are invented.
mod common;
#[path = "common/other_code.rs"]
mod other_code;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisError, AnalysisModel, Material, MaterialData, MemberKind, MemberReinforcementData, NodeLoad, RcLongitudinalDesignInput, RcMaterials,
    RcShearReinforcement, RcWallSectionDemand, RcWallShearInput, RebarLayerData, Section, Settings, Support, VerificationKind, VerificationLimitState,
    rc_wall_shear_input, rc_wall_stack, redesign_rc_wall_vertical, solve, verify,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use common::{close, member, node};
use other_code::OtherMembers;

/// A wall of 0.25×4.00 m, 6 m high, with a pair of φ10 every 0.20 m.
fn wall() -> AnalysisModel {
    let mut model = AnalysisModel { sections: vec![Section::rectangular("Wall", 0.25, 4.0)], ..AnalysisModel::default() };
    let ends = [0.0, 6.0].map(|height| node(&mut model, [0.0, 0.0, height], Support::default()));
    member(&mut model, ends[0], ends[1], 0);
    model.members[0].kind = MemberKind::Wall;
    model.project.non_dissipative = true;
    let longitudinal = (0..20).map(|row| RebarLayerData { position: 0.0, depth: 0.10 + 0.20 * f64::from(row), diameter: 0.010, count: 2 }).collect();
    let shear = RcShearReinforcement { area: 1.0e-4, spacing: 0.20, stirrup_diameter: 0.008, ..Default::default() };
    model.member_reinforcement.insert(0, MemberReinforcementData { longitudinal, shear, stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() });
    model
}

const PAIR: f64 = 2.0 * std::f64::consts::PI * 0.010 * 0.010 / 4.0;

#[test]
fn the_web_of_a_wall_lies_between_the_edges_of_the_code() {
    let model = wall();
    let stack = rc_wall_stack(&model, 0).expect("wall");
    let demand = RcWallSectionDemand { station: 0.0, moment: 1.0e6, axial_compression: 0.0, shear: 1.0e6 };
    let ratio = |norm| rc_wall_shear_input(&model, &stack, 0, [0.25, 4.0], &demand, norm).map(|input| input.vertical_ratio);
    // Edges max(0.2·4; 1.5·0.25) = 0.80 m: rows from 0.90 to 3.10 m, 12 in 2.40 m.
    close(ratio(&Ntc2018).expect("web"), 12.0 * PAIR / (0.25 * 2.40), 1.0e-12);
    // Edges 0.22·4 = 0.88 m: the same rows in 2.24 m.
    close(ratio(&SampleCode).expect("web"), 12.0 * PAIR / (0.25 * 2.24), 1.0e-12);
    assert!(matches!(ratio(&Eurocode::default()), Err(AnalysisError::Norm { refusal }) if refusal.ends_with("edges of concrete walls")));
}

#[test]
fn the_bending_of_a_wall_is_covered_as_the_code_says() {
    let stack = rc_wall_stack(&wall(), 0).expect("wall");
    // A parabola: 900 kN·m at the base, 225 at half, none at the top.
    let diagram: Vec<_> = (0..=6).map(|step| (f64::from(step), 900.0e3 * (1.0 - f64::from(step) / 6.0_f64).powi(2))).collect();
    let demand = |norm| stack.bending_demand(4.0, &diagram, 3.0, norm);
    // 6/4 is a squat wall: the analysis.
    close(demand(&Ntc2018).expect("squat"), 225.0e3, 1.0e-6);
    // The line from 900 to 0, 0.5·4 = 2 m up: at 3 m its value at 1 m, 750.
    close(demand(&SampleCode).expect("line"), 750.0e3, 1.0e-6);
    assert!(matches!(demand(&Eurocode::default()), Err(AnalysisError::Norm { refusal }) if refusal.ends_with("along their height")));
}

#[test]
fn the_rows_of_the_web_are_within_the_limits_of_the_code() {
    let materials = RcMaterials {
        concrete_design_strength: 14.0e6,
        steel_design_strength: 391.0e6,
        steel_elastic_modulus: 200.0e9,
        concrete_yield_strain: 0.002,
        concrete_ultimate_strain: 0.0035,
        steel_ultimate_strain: Some(0.01),
    };
    let input = RcWallShearInput {
        wall_length: 4.0,
        wall_thickness: 0.25,
        vertical_area: 0.002,
        horizontal_ratio: 0.004,
        vertical_ratio: 0.0001,
        moment: 1.0e6,
        axial_compression: 0.0,
        shear: 1.0e6,
        critical_region: false,
    };
    let geometry = RcLongitudinalDesignInput { cover: 0.03, stirrup_diameter: 0.008, minimum_clear_spacing: 0.02 };
    let edge = |depth| RebarLayerData { position: 0.0, depth, diameter: 0.016, count: 2 };
    let design = redesign_rc_wall_vertical(&input, &materials, 25.0e6, 1.5, &[edge(0.05), edge(3.95)], geometry, &SampleCode).expect("rows");
    // Diameters within 0.25/25 = 10 mm and at least 2.24/0.08 = 28 rows: of φ8 they have 2815 mm², of the 0.004·0.25·2.24 = 2240 due.
    assert_eq!((design.diameter, design.reinforcement.len() - 2), (0.008, 28));
}

/// A cantilever of 0.40 m of diameter, 3 m high, pushed at its head, with stirrups that govern.
#[test]
fn the_lever_arm_of_a_round_section_is_of_the_code() {
    let mut model = AnalysisModel { sections: vec![Section::circular("Round", 0.40)], ..AnalysisModel::default() };
    model.materials.push(Material::concrete("Concrete"));
    model.load_cases[0].self_weight_factor = 0.0;
    let ends = [(0.0, Support::FIXED), (3.0, Support::default())].map(|(height, support)| node(&mut model, [0.0, 0.0, height], support));
    member(&mut model, ends[0], ends[1], 0);
    model.members[0].kind = MemberKind::Column;
    model.node_loads.push(NodeLoad { case: 0, node: ends[1], force: V3::new(10.0e3, 0.0, 0.0), moment: V3::ZERO });
    model.project.material_data.insert(0, MaterialData::c30_37_b450c());
    model.project.case_limit_states.insert(0, VerificationLimitState::Ultimate);
    let longitudinal = [0.05, 0.35].map(|depth| RebarLayerData { position: 0.0, depth, diameter: 0.016, count: 3 }).to_vec();
    let shear = RcShearReinforcement { area: 1.0e-4, spacing: 0.20, stirrup_diameter: 0.008, ..Default::default() };
    model.member_reinforcement.insert(0, MemberReinforcementData { longitudinal, shear, stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() });
    model.member_covers.insert(0, 0.045);
    let settings = Settings::default();
    let results = solve(&model, &settings).expect("solved");
    let capacity = |norm: &dyn NormPlugin| {
        let report = verify(&model, &results, &settings, norm).expect("verified");
        let shear = report.entries.iter().find(|entry| entry.kind == VerificationKind::RcShear).unwrap_or_else(|| panic!("{:?}", report.not_verified));
        shear.values.iter().find(|value| value.label == "V capacità [N]").expect("capacity").value
    };
    // 0.60·d with cot θ = 2 against 0.75·d with cot θ = 1.
    close(capacity(&OtherMembers) / capacity(&Ntc2018), 0.60 * 2.0 / 0.75, 1.0e-9);
}
