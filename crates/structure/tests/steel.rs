// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/steel.rs"]
mod steel;

use bimopen_structure::{
    AnalysisError, IPlateSection, PlateStress, SteelBucklingCurve, SteelDemand, SteelLateralTorsionalSection, SteelMaterial, SteelMomentDiagram, SteelSection,
    SteelShearPanel, SteelShearPanelDemand, SteelStabilitySection, check_steel_lateral_torsional, check_steel_plastic, check_steel_section,
    check_steel_shear_panel, check_steel_stability, classify_i_section, effective_i_section_compression, steel_unstiffened_web_panel,
    steel_web_shear_buckling_due,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;

#[test]
fn steel_axial_strength_matches_hand_calculation() {
    let material = steel::steel_material();
    let check = check_steel_section(
        &steel::steel_section(),
        &material,
        SteelDemand { axial: material.yield_strength / material.safety_factor * 0.01, ..Default::default() },
        &Ntc2018,
    )
    .expect("valid axial check");
    assert!((check.maximum_normal_stress - material.yield_strength / material.safety_factor).abs() < 1.0e-6);
    assert!((check.utilization - 1.0).abs() < 1.0e-12);
    assert!(check.satisfied);
}

#[test]
fn steel_biaxial_bending_matches_hand_calculation() {
    let check = check_steel_section(
        &steel::steel_section(),
        &steel::steel_material(),
        SteelDemand { moment_y: 20_000.0, moment_z: 10_000.0, ..Default::default() },
        &Ntc2018,
    )
    .expect("valid bending check");
    // 20 kNm*0.30/(2*2e-5) + 10 kNm*0.20/(2*1e-5) = 150 + 100 MPa.
    assert!((check.maximum_normal_stress - 250.0e6).abs() < 1.0e-6, "stress={}", check.maximum_normal_stress);
    assert!((check.equivalent_stress - 250.0e6).abs() < 1.0e-6);
    assert!(!check.satisfied);
}

#[test]
fn steel_von_mises_combines_normal_and_shear_stress() {
    let check = check_steel_section(
        &steel::steel_section(),
        &steel::steel_material(),
        SteelDemand { axial: 500_000.0, moment_y: 20_000.0, moment_z: 10_000.0, shear_y: 30_000.0, shear_z: 40_000.0 },
        &Ntc2018,
    )
    .expect("valid combined check");
    // N/A + My/Wy + Mz/Wz = 50 + 150 + 100 MPa; Vy/Av=5 MPa, Vz/Av=6.6667 MPa.
    let expected = (300.0e6_f64.powi(2) + 3.0 * (30_000.0_f64 / 0.006).powi(2) + 3.0 * (40_000.0_f64 / 0.006).powi(2)).sqrt();
    assert!((check.equivalent_stress - expected).abs() < 1.0e-5);
    assert!((check.utilization - expected / (235.0e6 / 1.05)).abs() < 1.0e-12);
}

#[test]
fn invalid_steel_properties_return_a_typed_error() {
    let section = SteelSection { shear_area: 0.0, ..steel::steel_section() };
    assert!(matches!(check_steel_section(&section, &steel::steel_material(), SteelDemand::default(), &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn plastic_axial_capacity_matches_hand_calculation() {
    let material = steel::steel_material();
    let section = steel::plastic_steel_section();
    let capacity = material.yield_strength / material.safety_factor * section.area;
    let check = check_steel_plastic(&section, &material, SteelDemand { axial: capacity, ..Default::default() }, &Ntc2018).expect("valid plastic check");
    assert!((check.axial_capacity - capacity).abs() < 1.0e-6);
    assert!((check.interaction - 1.0).abs() < 1.0e-12);
    assert!(check.satisfied);
}

#[test]
fn high_shear_reduces_plastic_moment_before_interaction() {
    let material = steel::steel_material();
    let section = steel::plastic_steel_section();
    let check =
        check_steel_plastic(&section, &material, SteelDemand { axial: 0.0, moment_y: 500.0, moment_z: 500.0, shear_y: 500_000.0, shear_z: 0.0 }, &Ntc2018)
            .expect("valid shear interaction");
    let design = material.yield_strength / material.safety_factor;
    let shear_capacity = design * section.shear_area / 3.0_f64.sqrt();
    let ratio = 500_000.0 / shear_capacity;
    let reduction = (2.0 * ratio - 1.0).powi(2);
    let reduced_y = (1.0 - reduction) * design * section.plastic_modulus_y;
    let reduced_z = (1.0 - reduction) * design * section.plastic_modulus_z;
    assert!((check.shear_ratio - ratio).abs() < 1.0e-12);
    assert!((check.reduced_moment_capacity_y - reduced_y).abs() < 1.0e-8);
    assert!((check.reduced_moment_capacity_z - reduced_z).abs() < 1.0e-8);
    let expected = 500.0 / reduced_y + 500.0 / reduced_z;
    assert!((check.interaction - expected).abs() < 1.0e-12);
    assert!(check.satisfied);
}

#[test]
fn shear_above_capacity_fails_even_with_small_moments() {
    let check =
        check_steel_plastic(&steel::plastic_steel_section(), &steel::steel_material(), SteelDemand { shear_y: 1_000_000.0, ..Default::default() }, &Ntc2018)
            .expect("valid demand");
    assert!(check.shear_ratio > 1.0);
    assert!(!check.satisfied);
}

#[test]
fn steel_buckling_curves_match_hand_calculation() {
    let section = steel::steel_stability_section();
    let material = steel::steel_material();
    let critical = std::f64::consts::PI.powi(2) * section.elastic_modulus * section.area * section.radius_of_gyration.powi(2) / 2.0_f64.powi(2);
    let lambda = (section.area * material.yield_strength / critical).sqrt();
    for (curve, alpha) in [
        (SteelBucklingCurve::A0, 0.13),
        (SteelBucklingCurve::A, 0.21),
        (SteelBucklingCurve::B, 0.34),
        (SteelBucklingCurve::C, 0.49),
        (SteelBucklingCurve::D, 0.76),
    ] {
        let phi = 0.5 * (1.0 + alpha * (lambda - 0.2) + lambda * lambda);
        let chi = 1.0 / (phi + (phi * phi - lambda * lambda).sqrt());
        let capacity = chi * section.area * material.yield_strength / material.safety_factor;
        let check = check_steel_stability(&section, &material, curve, 2.0, capacity, &Ntc2018).expect("valid buckling check");
        assert!((check.critical_load - critical).abs() < 1.0e-6);
        assert!((check.normalized_slenderness - lambda).abs() < 1.0e-12);
        assert!((check.reduction_factor - chi).abs() < 1.0e-12);
        assert!((check.capacity - capacity).abs() < 1.0e-6);
        assert!(check.required);
        assert!(check.satisfied);
    }
}

#[test]
fn stocky_column_does_not_require_a_buckling_check() {
    let check = check_steel_stability(&steel::steel_stability_section(), &steel::steel_material(), SteelBucklingCurve::A, 0.5, 1_000_000.0, &Ntc2018)
        .expect("valid stocky column");
    assert!(check.normalized_slenderness < 0.2);
    assert!(!check.required);
    assert!(check.satisfied);
}

#[test]
fn very_small_axial_force_does_not_require_a_buckling_check() {
    let section = steel::steel_stability_section();
    let critical = std::f64::consts::PI.powi(2) * section.elastic_modulus * section.area * section.radius_of_gyration.powi(2) / 2.0_f64.powi(2);
    let check = check_steel_stability(&section, &steel::steel_material(), SteelBucklingCurve::A, 2.0, 0.03 * critical, &Ntc2018).expect("valid small demand");
    assert!(check.normalized_slenderness >= 0.2);
    assert!(!check.required);
    assert!(check.satisfied);
}

#[test]
fn axial_force_above_buckling_capacity_fails() {
    let section = steel::steel_stability_section();
    let material = steel::steel_material();
    let reference = check_steel_stability(&section, &material, SteelBucklingCurve::A, 2.0, 0.0, &Ntc2018).expect("reference capacity");
    let check = check_steel_stability(&section, &material, SteelBucklingCurve::A, 2.0, 1.1 * reference.capacity, &Ntc2018).expect("valid demand");
    assert!(check.required);
    assert!(!check.satisfied);
}

fn section_with_ratios(flange: f64, web: f64) -> IPlateSection {
    IPlateSection { flange_outstand: flange * 0.01, flange_thickness: 0.01, web_clear_depth: web * 0.01, web_thickness: 0.01 }
}

#[test]
fn i_section_flange_boundaries_match_hand_calculated_limits() {
    for (ratio, expected) in [(9.0, 1), (9.01, 2), (10.0, 2), (10.01, 3), (14.0, 3), (14.01, 4)] {
        let classification = classify_i_section(&section_with_ratios(ratio, 30.0), 235.0e6, PlateStress::Compression, &Ntc2018).expect("valid plate geometry");
        assert_eq!(classification.flange_class, expected, "flange c/t={ratio}");
        assert!((classification.epsilon - 1.0).abs() < 1.0e-12);
    }
}

#[test]
fn i_section_compression_web_boundaries_match_hand_calculated_limits() {
    for (ratio, expected) in [(33.0, 1), (33.01, 2), (38.0, 2), (38.01, 3), (42.0, 3), (42.01, 4)] {
        let classification = classify_i_section(&section_with_ratios(8.0, ratio), 235.0e6, PlateStress::Compression, &Ntc2018).expect("valid plate geometry");
        assert_eq!(classification.web_class, expected, "web d/t={ratio}");
    }
}

#[test]
fn i_section_bending_web_boundaries_and_epsilon_match_hand_calculation() {
    let epsilon = (235.0 / 355.0_f64).sqrt();
    for (ratio, expected) in [(72.0, 1), (72.01, 2), (83.0, 2), (83.01, 3), (124.0, 3), (124.01, 4)] {
        let classification =
            classify_i_section(&section_with_ratios(8.0, ratio * epsilon), 355.0e6, PlateStress::Bending, &Ntc2018).expect("valid plate geometry");
        assert_eq!(classification.web_class, expected, "web d/t={} epsilon", ratio);
        assert!((classification.epsilon - epsilon).abs() < 1.0e-12);
    }
}

#[test]
fn i_section_uses_the_worst_plate_and_rejects_invalid_geometry() {
    let classification = classify_i_section(&section_with_ratios(15.0, 30.0), 235.0e6, PlateStress::Compression, &Ntc2018).expect("valid plate geometry");
    assert_eq!(classification.flange_class, 4);
    assert_eq!(classification.web_class, 1);
    assert_eq!(classification.section_class, 4);
    assert!(matches!(
        classify_i_section(&IPlateSection { web_thickness: 0.0, ..steel::plate_section() }, 235.0e6, PlateStress::Bending, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(matches!(classify_i_section(&steel::plate_section(), f64::NAN, PlateStress::Bending, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn lateral_torsional_uniform_moment_matches_hand_calculation() {
    let material = steel::steel_material();
    let section = SteelLateralTorsionalSection { i_or_h_profile: true, ..steel::steel_lateral_torsional_section() };
    let critical = section.section_modulus * material.yield_strength;
    let phi = 0.5_f64 * (1.0 + 0.21 * (1.0 - 0.4) + 0.75);
    let reduction = 1.0 / (phi + (phi.powi(2) - 0.75).sqrt());
    let capacity = reduction * section.section_modulus * material.yield_strength / material.safety_factor;
    let check = check_steel_lateral_torsional(&section, &material, SteelBucklingCurve::A, critical, SteelMomentDiagram::Uniform, capacity, &Ntc2018)
        .expect("valid lateral-torsional check");
    assert!((check.normalized_slenderness - 1.0).abs() < 1.0e-12);
    assert_eq!(check.moment_factor, 1.0);
    assert!((check.reduction_factor - reduction).abs() < 1.0e-12);
    assert!((check.utilization - 1.0).abs() < 1.0e-12);
    assert!(check.required && check.satisfied);
}

#[test]
fn lateral_torsional_general_case_uses_ntc_plateau_and_beta() {
    // NTC 2018 §4.2.4.1.3.2, general (non I/H) case: λLT,0=0.2, β=1, f=1, KF=1.
    // W=2e-5 m³, fy=235 MPa, γ=1.05, Mcr=W·fy=4700 N·m → λLT=1; curve d, αLT=0.76.
    // ΦLT=0.5·(1 + 0.76·(1 − 0.2) + 1)=1.304; χLT=1/(1.304 + √(1.304² − 1))=0.467091;
    // Mb,Rd=0.467091·2e-5·235e6/1.05=2090.790 N·m. (The I/H constants gave χLT=0.559883, +20 %.)
    let material = steel::steel_material();
    let section = steel::steel_lateral_torsional_section();
    assert!(!section.i_or_h_profile);
    let critical = section.section_modulus * material.yield_strength;
    let check = check_steel_lateral_torsional(&section, &material, SteelBucklingCurve::D, critical, SteelMomentDiagram::Custom(0.86), 0.0, &Ntc2018)
        .expect("general-case lateral-torsional check");
    assert_eq!(check.moment_factor, 1.0);
    assert!((check.reduction_factor - 0.467_091_402_840_190_7).abs() < 1.0e-12);
    assert!((check.capacity - 2_090.790_088_903_710_5).abs() < 1.0e-6);
    let i_profile = check_steel_lateral_torsional(
        &SteelLateralTorsionalSection { i_or_h_profile: true, ..section },
        &material,
        SteelBucklingCurve::D,
        critical,
        SteelMomentDiagram::Uniform,
        0.0,
        &Ntc2018,
    )
    .expect("I-profile lateral-torsional check");
    // I/H: ΦLT=0.5·(1 + 0.76·0.6 + 0.75)=1.103; χLT=1/(1.103 + √(1.103² − 0.75))=0.559883.
    assert!((i_profile.reduction_factor - 0.559_882_877_224_237_6).abs() < 1.0e-12);
    // Low slenderness: the general-case plateau is 0.2, so λLT=0.3 still requires the check.
    let stocky =
        check_steel_lateral_torsional(&section, &material, SteelBucklingCurve::D, critical / 0.3_f64.powi(2), SteelMomentDiagram::Uniform, 0.0, &Ntc2018)
            .expect("stocky general-case beam");
    assert!(stocky.required);
    assert!(stocky.reduction_factor < 1.0);
}

#[test]
fn lateral_torsional_curves_follow_imperfection_factors() {
    let material = steel::steel_material();
    let section = SteelLateralTorsionalSection { i_or_h_profile: true, ..steel::steel_lateral_torsional_section() };
    let critical = section.section_modulus * material.yield_strength / 1.2_f64.powi(2);
    let mut previous = f64::INFINITY;
    for curve in [SteelBucklingCurve::A, SteelBucklingCurve::B, SteelBucklingCurve::C, SteelBucklingCurve::D] {
        let check = check_steel_lateral_torsional(&section, &material, curve, critical, SteelMomentDiagram::Uniform, 0.0, &Ntc2018).expect("valid curve");
        assert!(check.reduction_factor < previous);
        previous = check.reduction_factor;
    }
}

#[test]
fn lateral_torsional_linear_and_custom_diagrams_match_kc_and_f() {
    let material = steel::steel_material();
    let section = SteelLateralTorsionalSection { i_or_h_profile: true, ..steel::steel_lateral_torsional_section() };
    let critical = section.section_modulus * material.yield_strength;
    let linear = check_steel_lateral_torsional(&section, &material, SteelBucklingCurve::A, critical, SteelMomentDiagram::Linear(0.5), 0.0, &Ntc2018)
        .expect("valid linear diagram");
    let kc = 1.0 / (1.33 - 0.33 * 0.5);
    let f = 1.0 - 0.5 * (1.0 - kc) * (1.0 - 2.0 * (1.0_f64 - 0.8).powi(2));
    assert!((linear.moment_factor - f).abs() < 1.0e-12);
    let custom = check_steel_lateral_torsional(&section, &material, SteelBucklingCurve::A, critical, SteelMomentDiagram::Custom(0.86), 0.0, &Ntc2018)
        .expect("valid custom diagram");
    let expected = 1.0 - 0.5 * (1.0 - 0.86) * (1.0 - 2.0 * (1.0_f64 - 0.8).powi(2));
    assert!((custom.moment_factor - expected).abs() < 1.0e-12);
}

#[test]
fn lateral_torsional_low_slenderness_and_invalid_data_are_checked() {
    let material = steel::steel_material();
    let section = SteelLateralTorsionalSection { i_or_h_profile: true, ..steel::steel_lateral_torsional_section() };
    let critical = section.section_modulus * material.yield_strength / 0.3_f64.powi(2);
    let check = check_steel_lateral_torsional(&section, &material, SteelBucklingCurve::A, critical, SteelMomentDiagram::Uniform, 0.0, &Ntc2018)
        .expect("valid stocky beam");
    assert_eq!(check.reduction_factor, 1.0);
    assert!(!check.required);
    assert!(matches!(
        check_steel_lateral_torsional(&section, &material, SteelBucklingCurve::A, 0.0, SteelMomentDiagram::Uniform, 0.0, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(matches!(
        check_steel_lateral_torsional(&section, &material, SteelBucklingCurve::A, critical, SteelMomentDiagram::Linear(2.0), 0.0, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn stocky_shear_panel_uses_full_web_shear_strength() {
    let material = steel::steel_material();
    let section = steel::steel_shear_panel();
    let check = check_steel_shear_panel(&section, &material, SteelShearPanelDemand::default(), &Ntc2018).expect("valid stocky panel");
    assert!(!check.required);
    assert_eq!(check.reduction_factor, 1.0);
    assert!(
        (check.web_capacity - material.yield_strength * section.web_height * section.web_thickness / (3.0_f64.sqrt() * material.safety_factor)).abs() < 1.0e-6
    );
}

#[test]
fn slender_shear_panel_non_rigid_support_matches_hand_calculation() {
    let material = steel::steel_material();
    let section = SteelShearPanel { web_height: 0.60, ..steel::steel_shear_panel() };
    let euler = std::f64::consts::PI.powi(2) * section.elastic_modulus * section.web_thickness.powi(2)
        / (12.0 * (1.0 - section.poisson.powi(2)) * section.web_height.powi(2));
    let critical = section.buckling_coefficient * euler;
    let lambda = 0.76 * (material.yield_strength / critical).sqrt();
    let reduction = 0.83 / lambda;
    let check = check_steel_shear_panel(&section, &material, SteelShearPanelDemand::default(), &Ntc2018).expect("valid non-rigid panel");
    assert!(check.required && lambda > 1.08);
    assert!((check.critical_shear_stress - critical).abs() < 1.0e-3);
    assert!((check.slenderness - lambda).abs() < 1.0e-12);
    assert!((check.reduction_factor - reduction).abs() < 1.0e-12);
    assert!(
        (check.web_capacity - reduction * material.yield_strength * section.web_height * section.web_thickness / (3.0_f64.sqrt() * material.safety_factor))
            .abs()
            < 1.0e-6
    );
}

#[test]
fn slender_shear_panel_rigid_support_uses_the_other_branch() {
    let material = steel::steel_material();
    let section = SteelShearPanel { web_height: 0.60, rigid_support: true, ..steel::steel_shear_panel() };
    let euler = std::f64::consts::PI.powi(2) * section.elastic_modulus * section.web_thickness.powi(2)
        / (12.0 * (1.0 - section.poisson.powi(2)) * section.web_height.powi(2));
    let lambda = 0.76 * (material.yield_strength / (section.buckling_coefficient * euler)).sqrt();
    let reduction = 1.37 / (0.7 + lambda);
    let check = check_steel_shear_panel(&section, &material, SteelShearPanelDemand::default(), &Ntc2018).expect("valid rigid panel");
    assert!((check.reduction_factor - reduction).abs() < 1.0e-12);
    assert!(
        (check.web_capacity - reduction * material.yield_strength * section.web_height * section.web_thickness / (3.0_f64.sqrt() * material.safety_factor))
            .abs()
            < 1.0e-6
    );
}

#[test]
fn shear_panel_flange_contribution_matches_hand_calculation_and_validates_geometry() {
    let material = steel::steel_material();
    let section = SteelShearPanel { web_height: 0.60, ..steel::steel_shear_panel() };
    let demand = SteelShearPanelDemand { shear: 50_000.0, moment: 10_000.0, axial_compression: 100_000.0 };
    let flange_moment = section.flange_moment_characteristic / material.safety_factor
        * (1.0 - demand.axial_compression * material.safety_factor / ((section.flange_area_top + section.flange_area_bottom) * material.yield_strength));
    let flange = section.flange_width * section.flange_thickness.powi(2) * material.yield_strength
        / (section.panel_width
            * (0.25
                + 1.6 * section.flange_width * section.flange_thickness.powi(2) * material.yield_strength
                    / (section.web_thickness * section.web_height.powi(2) * material.yield_strength))
            * material.safety_factor)
        * (1.0 - (demand.moment.abs() / flange_moment).powi(2));
    let check = check_steel_shear_panel(&section, &material, demand, &Ntc2018).expect("valid flange contribution");
    assert!((check.flange_moment_capacity - flange_moment).abs() < 1.0e-6);
    assert!((check.flange_capacity - flange).abs() < 1.0e-6);
    // Hand calculation, EN 1993-1-5 eq. (5.8): fy=235 MPa, γM0=1.05, NEd=100 kN, Af=2·1500 mm².
    // Mf,Rd=70000/1.05·(1 − 100000·1.05/(0.003·235e6))=56737.589 N·m;
    // c=0.6·(0.25 + 1.6·0.15·0.010²/(0.005·0.60²))=0.158 m; bf·tf²·fy/(c·γM0)=21247.740 N;
    // [1 − (10000/56737.589)²]=0.968936 → Vbf,Rd=20587.698 N (the linear factor gave 17502.9 N).
    assert!((check.flange_moment_capacity - 56_737.588_652_482_26).abs() < 1.0e-6);
    assert!((check.flange_capacity - 20_587.698_491_184_45).abs() < 1.0e-6);
    // MEd=70 kN·m > Mf,Rd: the flanges give no contribution (EN 1993-1-5 §5.4(1)), never a negative one.
    let overloaded =
        check_steel_shear_panel(&section, &material, SteelShearPanelDemand { moment: 70_000.0, ..demand }, &Ntc2018).expect("flange moment above capacity");
    assert_eq!(overloaded.flange_capacity, 0.0);
    assert!((overloaded.capacity - overloaded.web_capacity).abs() < 1.0e-9);
    assert!(check.capacity > 0.0);
    assert!(matches!(
        check_steel_shear_panel(&SteelShearPanel { web_thickness: 0.0, ..steel::steel_shear_panel() }, &material, SteelShearPanelDemand::default(), &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn steel_checks_match_independent_numeric_examples() {
    let material = steel::steel_material();
    let elastic = check_steel_section(
        &steel::steel_section(),
        &material,
        SteelDemand { axial: 500_000.0, moment_y: 20_000.0, moment_z: 10_000.0, shear_y: 30_000.0, shear_z: 40_000.0 },
        &Ntc2018,
    )
    .expect("elastic example");
    assert!((elastic.maximum_normal_stress - 300.0e6).abs() < 1.0e-6);
    assert!((elastic.equivalent_stress - 300_347_021.515668).abs() < 1.0e-6);
    assert!((elastic.utilization - 1.341976053581).abs() < 1.0e-12);
    assert!(!elastic.satisfied);

    let stability =
        check_steel_stability(&steel::steel_stability_section(), &material, SteelBucklingCurve::A, 2.0, 2_000_000.0, &Ntc2018).expect("stability example");
    assert!((stability.critical_load - 12_953_855.776430).abs() < 1.0e-6);
    assert!((stability.normalized_slenderness - 0.425926245848).abs() < 1.0e-12);
    assert!((stability.reduction_factor - 0.945830839010).abs() < 1.0e-12);
    assert!((stability.capacity - 2_116_859.496832).abs() < 1.0e-6);
    assert!(stability.satisfied);

    let lateral = check_steel_lateral_torsional(
        // I/H profile: λLT=√(2e-5·235e6/4700)=1, ΦLT=0.5·(1+0.21·0.6+0.75)=0.938,
        // χLT=1/(0.938+√(0.938²−0.75))=0.770215, Mb,Rd=0.770215·4700/1.05=3447.629 N·m.
        &SteelLateralTorsionalSection { i_or_h_profile: true, ..steel::steel_lateral_torsional_section() },
        &material,
        SteelBucklingCurve::A,
        4_700.0,
        SteelMomentDiagram::Uniform,
        3_000.0,
        &Ntc2018,
    )
    .expect("lateral torsional example");
    assert!((lateral.reduction_factor - 0.770215027292).abs() < 1.0e-12);
    assert!((lateral.capacity - 3_447.629169783).abs() < 1.0e-9);
    assert!(lateral.satisfied);
}

/// E, ν and kτ that the project does not give are those of the code: 5.34 + 4·(300/600)² = 6.34 for NTC 2018.
#[test]
fn a_panel_asks_the_code_for_the_steel_that_is_not_given() {
    let bare = SteelShearPanel { elastic_modulus: 0.0, poisson: 0.0, buckling_coefficient: 0.0, ..steel::steel_shear_panel() };
    let values = |panel: SteelShearPanel| [panel.elastic_modulus, panel.poisson, panel.buckling_coefficient];
    assert_eq!(values(bare.completed(&Ntc2018).expect("NTC 2018")), [210.0e9, 0.3, 6.34]);
    assert_eq!(values(bare.completed(&SampleCode).expect("sample code")), [190.0e9, 0.25, 7.0]);
    assert!(matches!(bare.completed(&Eurocode::default()), Err(AnalysisError::Norm { .. })));
    let given = steel::steel_shear_panel();
    assert_eq!(given.completed(&Eurocode::default()), Ok(given));
    let check = |panel| check_steel_shear_panel(&panel, &steel::steel_material(), SteelShearPanelDemand::default(), &Ntc2018);
    assert_eq!(check(bare), check(SteelShearPanel { buckling_coefficient: 6.34, ..given }));
    let none = SteelShearPanel::default();
    assert_eq!(values(none), [0.0; 3]);
    assert_eq!([SteelMaterial::default().safety_factor, SteelStabilitySection::default().elastic_modulus], [0.0; 2]);
}

/// fyk/(√3·γM0) of NTC 2018 [4.2.17]; the sample takes half of the yield strength. 6000 mm² of section, 300×5 mm of web.
#[test]
fn the_shear_of_a_section_and_of_a_web_yield_by_the_code() {
    let (material, demand) = (steel::steel_material(), SteelShearPanelDemand::default());
    let close = |own: f64, expected: f64| assert!((own / expected - 1.0).abs() < 1.0e-9, "{own} instead of {expected}");
    let section = |norm| check_steel_plastic(&steel::plastic_steel_section(), &material, SteelDemand::default(), norm).expect("answered").shear_capacity;
    close(section(&Ntc2018), 775_298.933);
    close(section(&SampleCode), 671_428.571_4);
    let web = |rigid_support| {
        let panel = SteelShearPanel { rigid_support, ..steel::steel_shear_panel() };
        check_steel_shear_panel(&panel, &material, demand, &SampleCode).expect("answered").capacity
    };
    // 235·1500/(2·1.05) N: half of it, and the whole for a reduction of 2 with η = 1.
    close(web(false), 83_928.571_43);
    close(web(true), 167_857.142_9);
}

/// 100 MPa: ε = √(400/100) = 2 for the sample, √2.35 = 1.533 for NTC 2018. Outstand 80/12 = 6.67, web 276/8 = 34.5.
#[test]
fn the_slenderness_limits_grow_from_the_reference_steel_of_the_code() {
    let class = |norm: &dyn NormPlugin| classify_i_section(&steel::plate_section(), 100.0e6, PlateStress::Compression, norm).expect("answered");
    let (own, other) = (class(&Ntc2018), class(&SampleCode));
    assert_eq!(own.epsilon, 2.35_f64.sqrt());
    // Within 20·2; 20·1.533 = 30.7 would make the web of class 2.
    assert_eq!((other.epsilon, other.flange_class, other.web_class), (2.0, 1, 1));

    // λp = 34.5/(28.4·1.533·√4) and 34.5/(25·2·1).
    let slenderness = |norm: &dyn NormPlugin| effective_i_section_compression(&steel::plate_section(), 100.0e6, norm).expect("answered").web_slenderness;
    assert!((slenderness(&Ntc2018) - 34.5 / (56.8 * 2.35_f64.sqrt())).abs() < 1.0e-12);
    assert!((slenderness(&SampleCode) - 0.69).abs() < 1.0e-12);

    // Webs up to 50·ε = 100, and 10·ε of the flange, on each side, with them.
    assert_eq!([90.0, 110.0].map(|height| steel_web_shear_buckling_due(height, 1.0, 100.0e6, &SampleCode)), [Ok(false), Ok(true)]);
    let plates = IPlateSection { flange_outstand: 0.20, flange_thickness: 0.005, web_clear_depth: 1.1, web_thickness: 0.01 };
    let material = SteelMaterial { yield_strength: 100.0e6, safety_factor: 1.0 };
    let panel = steel_unstiffened_web_panel(&plates, 5.0, 210.0e9, 0.3, &material, &SampleCode).expect("answered").expect("slender");
    assert!((panel.flange_width - 0.21).abs() < 1.0e-12);

    // A stiffened web under no load is slender from 50·2.
    let due = |web_height| {
        let panel = SteelShearPanel { web_height, web_thickness: 0.01, ..steel::steel_shear_panel() };
        check_steel_shear_panel(&panel, &material, SteelShearPanelDemand::default(), &SampleCode).expect("answered").required
    };
    assert_eq!([0.9, 1.1].map(due), [false, true]);
}
