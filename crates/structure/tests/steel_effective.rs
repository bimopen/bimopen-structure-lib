// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/steel.rs"]
mod steel;

use bimopen_structure::{AnalysisError, IPlateSection, effective_i_section_bending, effective_i_section_compression};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn non_slender_plates_keep_the_gross_area() {
    let section = steel::plate_section();
    let result = effective_i_section_compression(&section, 235.0e6, &Ntc2018).expect("valid stocky section");
    let gross = section.web_clear_depth * section.web_thickness + 2.0 * section.flange_thickness * (section.web_thickness + 2.0 * section.flange_outstand);
    assert_eq!(result.classification.section_class, 2);
    assert_eq!(result.flange_reduction, 1.0);
    assert_eq!(result.web_reduction, 1.0);
    assert!((result.gross_area - gross).abs() < 1.0e-12);
    assert!((result.effective_area - gross).abs() < 1.0e-12);
}

#[test]
fn slender_flanges_and_web_match_hand_calculated_reductions() {
    let section = IPlateSection { flange_outstand: 0.08, flange_thickness: 0.004, web_clear_depth: 0.32, web_thickness: 0.004 };
    let result = effective_i_section_compression(&section, 235.0e6, &Ntc2018).expect("valid slender section");
    let lambda_f = 20.0 / (28.4 * 0.43_f64.sqrt());
    let lambda_w = 80.0_f64 / (28.4 * 2.0);
    let rho_f = (lambda_f - 0.188) / lambda_f.powi(2);
    let rho_w = (lambda_w - 0.055 * 4.0) / lambda_w.powi(2);
    let expected = section.web_clear_depth * section.web_thickness * rho_w
        + 2.0 * section.flange_thickness * (section.web_thickness + 2.0 * section.flange_outstand * rho_f);
    assert_eq!(result.classification.section_class, 4);
    assert!((result.flange_slenderness - lambda_f).abs() < 1.0e-12);
    assert!((result.web_slenderness - lambda_w).abs() < 1.0e-12);
    assert!((result.flange_reduction - rho_f).abs() < 1.0e-12);
    assert!((result.web_reduction - rho_w).abs() < 1.0e-12);
    assert!((result.effective_area - expected).abs() < 1.0e-12);
    assert!(result.effective_area < result.gross_area);
}

#[test]
fn only_class_four_plates_are_reduced() {
    let section = IPlateSection { flange_thickness: 0.004, ..steel::plate_section() };
    let result = effective_i_section_compression(&section, 235.0e6, &Ntc2018).expect("valid mixed-class section");
    assert_eq!(result.classification.flange_class, 4);
    assert!(result.classification.web_class < 4);
    assert!(result.flange_reduction < 1.0);
    assert_eq!(result.web_reduction, 1.0);
    let expected = section.web_clear_depth * section.web_thickness
        + 2.0 * section.flange_thickness * (section.web_thickness + 2.0 * section.flange_outstand * result.flange_reduction);
    assert!((result.effective_area - expected).abs() < 1.0e-12);
}

#[test]
fn invalid_effective_section_returns_a_typed_error() {
    let section = IPlateSection { web_thickness: 0.0, ..steel::plate_section() };
    assert!(matches!(effective_i_section_compression(&section, 235.0e6, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    assert!(matches!(effective_i_section_bending(&section, 235.0e6, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn non_slender_bending_matches_gross_section_hand_calculation() {
    let section = steel::plate_section();
    let result = effective_i_section_bending(&section, 235.0e6, &Ntc2018).expect("valid gross bending section");
    let flange_width = section.web_thickness + 2.0 * section.flange_outstand;
    let flange_area = flange_width * section.flange_thickness;
    let flange_distance = (section.web_clear_depth + section.flange_thickness) / 2.0;
    let expected_inertia = section.web_thickness * section.web_clear_depth.powi(3) / 12.0
        + 2.0 * (flange_width * section.flange_thickness.powi(3) / 12.0 + flange_area * flange_distance.powi(2));
    let height = section.web_clear_depth + 2.0 * section.flange_thickness;
    assert!((result.gross_inertia - expected_inertia).abs() < 1.0e-14);
    assert!((result.effective_inertia - expected_inertia).abs() < 1.0e-14);
    assert!((result.effective_section_modulus - expected_inertia / (height / 2.0)).abs() < 1.0e-14);
    assert_eq!(result.neutral_axis, height / 2.0);
    assert_eq!(result.centroid_shift, 0.0);
    assert_eq!(result.web_reduction, 1.0);
}

#[test]
fn slender_compression_flange_shifts_axis_and_matches_hand_calculation() {
    let section = IPlateSection { flange_thickness: 0.004, ..steel::plate_section() };
    let result = effective_i_section_bending(&section, 235.0e6, &Ntc2018).expect("valid asymmetric effective section");
    let lambda = section.flange_outstand / section.flange_thickness / (28.4 * 0.43_f64.sqrt());
    let rho = (lambda - 0.188) / lambda.powi(2);
    let bottom_width = section.web_thickness + 2.0 * section.flange_outstand;
    let top_width = section.web_thickness + 2.0 * section.flange_outstand * rho;
    let bottom_area = bottom_width * section.flange_thickness;
    let top_area = top_width * section.flange_thickness;
    let web_area = section.web_clear_depth * section.web_thickness;
    let bottom_y = section.flange_thickness / 2.0;
    let web_y = section.flange_thickness + section.web_clear_depth / 2.0;
    let top_y = section.flange_thickness + section.web_clear_depth + section.flange_thickness / 2.0;
    let expected_neutral = (bottom_area * bottom_y + web_area * web_y + top_area * top_y) / (bottom_area + web_area + top_area);
    let expected_inertia = bottom_width * section.flange_thickness.powi(3) / 12.0
        + bottom_area * (bottom_y - expected_neutral).powi(2)
        + section.web_thickness * section.web_clear_depth.powi(3) / 12.0
        + web_area * (web_y - expected_neutral).powi(2)
        + top_width * section.flange_thickness.powi(3) / 12.0
        + top_area * (top_y - expected_neutral).powi(2);
    let height = section.web_clear_depth + 2.0 * section.flange_thickness;
    assert!(result.web_reduction == 1.0 && result.flange_reduction < 1.0);
    assert!((result.neutral_axis - expected_neutral).abs() < 1.0e-9, "neutral={} expected={} result={result:?}", result.neutral_axis, expected_neutral);
    assert!((result.effective_area - (bottom_area + web_area + top_area)).abs() < 1.0e-12);
    assert!((result.effective_inertia - expected_inertia).abs() < 1.0e-14);
    assert!((result.effective_section_modulus - expected_inertia / expected_neutral.max(height - expected_neutral)).abs() < 1.0e-12);
}

#[test]
fn slender_web_iterates_gradient_and_reduces_bending_properties() {
    let section = IPlateSection { web_clear_depth: 0.32, web_thickness: 0.002, ..steel::plate_section() };
    let result = effective_i_section_bending(&section, 235.0e6, &Ntc2018).expect("valid slender-web section");
    let mid_height = (section.web_clear_depth + 2.0 * section.flange_thickness) / 2.0;
    assert_eq!(result.classification.web_class, 4);
    assert!(result.web_reduction < 1.0);
    assert!(result.neutral_axis < mid_height);
    assert!(result.web_stress_ratio > -1.0 && result.web_stress_ratio < 0.0, "result={result:?}");
    assert!(result.effective_inertia < result.gross_inertia);
    assert!(result.effective_section_modulus < result.gross_section_modulus);
    assert!(result.effective_section_modulus > 0.0);
}

#[test]
fn effective_compression_matches_independent_numeric_example() {
    let section = IPlateSection { flange_outstand: 0.08, flange_thickness: 0.004, web_clear_depth: 0.32, web_thickness: 0.004 };
    let result = effective_i_section_compression(&section, 235.0e6, &Ntc2018).expect("numeric class-four example");
    assert!((result.flange_slenderness - 1.073933593892).abs() < 1.0e-12);
    assert!((result.web_slenderness - 1.408450704225).abs() < 1.0e-12);
    assert!((result.flange_reduction - 0.768150494451).abs() < 1.0e-12);
    assert!((result.web_reduction - 0.599098).abs() < 1.0e-12);
    assert!((result.gross_area - 0.002592).abs() < 1.0e-12);
    assert!((result.effective_area - 0.001782078073).abs() < 1.0e-12);
}
