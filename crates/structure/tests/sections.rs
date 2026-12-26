// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisModel, NodeLoad, Section, Support, V3, solve};
use common::{close, member, node};

#[test]
fn circular_section_properties_match_hand_calculation() {
    let radius = 0.2;
    let section = Section::circular("Circular", radius);
    close(section.area, std::f64::consts::PI * radius.powi(2), 1.0e-12);
    close(section.iy, std::f64::consts::PI * radius.powi(4) / 4.0, 1.0e-12);
    close(section.iz, section.iy, 1.0e-12);
    close(section.it, std::f64::consts::PI * radius.powi(4) / 2.0, 1.0e-12);
}

#[test]
fn circular_section_axial_response_matches_ea_over_l() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    let radius = 0.1;
    model.sections.push(Section::circular("Circular", radius));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [2.0, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(1000.0, 0.0, 0.0), moment: V3::ZERO });
    let result = solve(&model, &Default::default()).expect("circular section axial response");
    let expected = 1000.0 * 2.0 / (model.materials[0].elastic_modulus * std::f64::consts::PI * radius.powi(2));
    close(result.displacements[1][0], expected, 1.0e-8);
    close(result.reactions[0][0], -1000.0, 1.0e-10);
}

#[test]
fn symmetric_i_section_properties_match_hand_calculation() {
    let section = Section::i_symmetric("I section", 0.2, 0.4, 0.02, 0.01);
    close(section.area, 0.0116, 1.0e-12);
    close(section.iy, (0.2 * 0.4_f64.powi(3) - 0.19 * 0.36_f64.powi(3)) / 12.0, 1.0e-12);
    close(section.iz, (2.0 * 0.02 * 0.2_f64.powi(3) + 0.36 * 0.01_f64.powi(3)) / 12.0, 1.0e-12);
    close(section.it, (2.0 * 0.2 * 0.02_f64.powi(3) + 0.36 * 0.01_f64.powi(3)) / 3.0, 1.0e-12);
}

#[test]
fn symmetric_i_section_bending_matches_euler_bernoulli() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::i_symmetric("I section", 0.2, 0.4, 0.02, 0.01));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [2.0, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(0.0, 0.0, -1000.0), moment: V3::ZERO });
    let result = solve(&model, &Default::default()).expect("I section bending");
    let expected = 1000.0 * 2.0_f64.powi(3) / (3.0 * model.materials[0].elastic_modulus * model.sections[0].iy);
    close(result.displacements[1][2], -expected, 1.0e-8);
}

#[test]
fn tee_section_properties_match_centroid_hand_calculation() {
    let section = Section::tee("T section", 0.2, 0.4, 0.02, 0.01);
    let flange_area = 0.2 * 0.02;
    let web_area = 0.38 * 0.01;
    let area = flange_area + web_area;
    let centroid: f64 = (flange_area * 0.01 + web_area * 0.21) / area;
    let expected =
        0.2 * 0.02_f64.powi(3) / 12.0 + flange_area * (centroid - 0.01).powi(2) + 0.01 * 0.38_f64.powi(3) / 12.0 + web_area * (0.21 - centroid).powi(2);
    close(section.area, area, 1.0e-12);
    close(section.iy, expected, 1.0e-12);
    close(section.iz, (0.02 * 0.2_f64.powi(3) + 0.38 * 0.01_f64.powi(3)) / 12.0, 1.0e-12);
    close(section.it, (0.2 * 0.02_f64.powi(3) + 0.38 * 0.01_f64.powi(3)) / 3.0, 1.0e-12);
}

#[test]
fn tee_section_bending_matches_euler_bernoulli() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::tee("T section", 0.2, 0.4, 0.02, 0.01));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [2.0, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(0.0, 0.0, -1000.0), moment: V3::ZERO });
    let result = solve(&model, &Default::default()).expect("T section bending");
    let expected = 1000.0 * 2.0_f64.powi(3) / (3.0 * model.materials[0].elastic_modulus * model.sections[0].iy);
    close(result.displacements[1][2], -expected, 1.0e-8);
}
