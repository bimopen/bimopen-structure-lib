// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Expected values by hand from NTC 2018 §4.2.4.1 and Circolare 2019 §C4.2.4.1.3.3.1, method A.
use bimopen_structure::{
    AnalysisError, IPlateSection, SteelBeamColumnInput, SteelBucklingCurve, SteelMaterial, SteelMemberRole, check_steel_beam_column, check_steel_shear_panel,
    check_steel_slenderness, steel_critical_moment, steel_equivalent_moment, steel_equivalent_moment_linear, steel_i_warping_constant,
    steel_unstiffened_web_panel, steel_web_shear_buckling_due,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!((actual - expected).abs() <= tolerance * expected.abs(), "{actual} instead of {expected}");
}

/// A = 100 cm², iy = 0.10 m, iz = 0.05 m, Wy = 1000 cm³, Wz = 300 cm³, l0 = 4 m about both axes, S235.
fn input() -> SteelBeamColumnInput {
    SteelBeamColumnInput {
        area: 0.01,
        radii_of_gyration: [0.10, 0.05],
        section_moduli: [1.0e-3, 3.0e-4],
        section_class: 1,
        elastic_modulus: 210.0e9,
        effective_lengths: [4.0, 4.0],
        curves: [SteelBucklingCurve::B, SteelBucklingCurve::C],
        lateral_reductions: [1.0; 2],
        axial_compression: 500.0e3,
        equivalent_moments: [50.0e3, 10.0e3],
    }
}

fn steel() -> SteelMaterial {
    SteelMaterial { yield_strength: 235.0e6, safety_factor: 1.05 }
}

#[test]
fn compression_and_biaxial_bending_follow_method_a() {
    let check = check_steel_beam_column(&input(), &steel(), &Ntc2018).expect("beam column");
    // λy = 40, λz = 80: Ncr,y = π²·210e9·0.01/1600 = 12953.8 kN, Ncr,z = π²·210e9·0.01/6400 = 3238.46 kN.
    close(check.axes[0].critical_load, 12_953.8e3, 1.0e-5);
    close(check.axes[1].critical_load, 3_238.46e3, 1.0e-5);
    // λ̄z = √(2350/3238.46) = 0.851852; Φ = 0.5(1 + 0.49·0.651852 + 0.725653) = 1.022530;
    // χz = 1/(1.022530 + √(1.045568 − 0.725653)) = 1/1.588140 = 0.629667, below χy.
    close(check.minimum_reduction, 0.629_667, 1.0e-5);
    // N: 500·1.05/(0.629667·2350) = 0.354799.
    close(check.axial_term, 0.354_799, 1.0e-5);
    // My: 50·1.05/(235·(1 − 500/12953.8)) = 0.223404/0.961401 = 0.232374.
    close(check.moment_terms[0], 0.232_374, 1.0e-5);
    // Mz: 10·1.05/(70.5·(1 − 500/3238.46)) = 0.148936/0.845605 = 0.176129.
    close(check.moment_terms[1], 0.176_129, 1.0e-5);
    close(check.utilization, 0.763_302, 1.0e-5);
    assert!(check.satisfied);
}

#[test]
fn lateral_buckling_divides_the_strong_axis_term_alone() {
    let check = check_steel_beam_column(&SteelBeamColumnInput { lateral_reductions: [0.5, 1.0], ..input() }, &steel(), &Ntc2018).expect("beam column");
    close(check.moment_terms[0], 2.0 * 0.232_374, 1.0e-5);
    close(check.moment_terms[1], 0.176_129, 1.0e-5);
    close(check.utilization, 0.995_676, 1.0e-5);
}

#[test]
fn an_action_alone_gives_its_own_check_back() {
    let compressed = check_steel_beam_column(&SteelBeamColumnInput { equivalent_moments: [0.0; 2], ..input() }, &steel(), &Ntc2018).expect("column");
    close(compressed.utilization, compressed.axes[1].utilization, 1.0e-12);
    let bent = check_steel_beam_column(&SteelBeamColumnInput { axial_compression: 0.0, equivalent_moments: [-50.0e3, 0.0], ..input() }, &steel(), &Ntc2018)
        .expect("beam");
    close(bent.utilization, 0.223_404, 1.0e-5);
}

#[test]
fn compression_beyond_the_critical_load_fails_without_an_error() {
    let check = check_steel_beam_column(&SteelBeamColumnInput { axial_compression: 4.0e6, ..input() }, &steel(), &Ntc2018).expect("beam column");
    assert!(check.utilization.is_infinite() && !check.satisfied);
}

#[test]
fn class_four_tension_and_broken_data_are_refused() {
    for wrong in [
        SteelBeamColumnInput { section_class: 4, ..input() },
        SteelBeamColumnInput { axial_compression: -1.0, ..input() },
        SteelBeamColumnInput { lateral_reductions: [0.0, 1.0], ..input() },
        SteelBeamColumnInput { section_moduli: [f64::NAN, 1.0], ..input() },
        SteelBeamColumnInput { effective_lengths: [0.0, 4.0], ..input() },
    ] {
        assert!(check_steel_beam_column(&wrong, &steel(), &Ntc2018).is_err());
    }
}

#[test]
fn equivalent_moments() {
    // Parabola of a simply supported beam, 0 – 100 – 0: mean 66.67, ·1.3 = 86.67 kNm.
    let parabola: Vec<_> = (0..=200).map(|step| f64::from(step) / 200.0).map(|x| (6.0 * x, 400.0e3 * x * (1.0 - x))).collect();
    close(steel_equivalent_moment(&parabola, &Ntc2018).expect("diagram"), 86.667e3, 1.0e-4);
    // Uniform: 1.3·M held at M. Triangle 100 – 0: 65 raised to 75. Antisymmetric: mean 0 raised to 75.
    close(steel_equivalent_moment(&[(0.0, -100.0), (4.0, -100.0)], &Ntc2018).expect("diagram"), 100.0, 1.0e-12);
    close(steel_equivalent_moment(&[(0.0, 100.0), (4.0, 0.0)], &Ntc2018).expect("diagram"), 75.0, 1.0e-12);
    close(steel_equivalent_moment(&[(0.0, 100.0), (4.0, -100.0)], &Ntc2018).expect("diagram"), 75.0, 1.0e-12);
    assert!(steel_equivalent_moment(&[(0.0, 1.0)], &Ntc2018).is_err());
    // [C4.2.35]: uniform M, triangle 0.6 M, double curvature 0.6 − 0.4 = 0.2 raised to 0.4 M.
    close(steel_equivalent_moment_linear(-100.0, -100.0, &Ntc2018).expect("ends"), 100.0, 1.0e-12);
    close(steel_equivalent_moment_linear(0.0, 100.0, &Ntc2018).expect("ends"), 60.0, 1.0e-12);
    close(steel_equivalent_moment_linear(100.0, -100.0, &Ntc2018).expect("ends"), 40.0, 1.0e-12);
    close(steel_equivalent_moment_linear(-50.0, 100.0, &Ntc2018).expect("ends"), 40.0, 1.0e-12);
}

#[test]
fn critical_moment_under_uniform_bending() {
    // Iz = 600 cm⁴, It = 20 cm⁴, h − tf = 290 mm, Lcr = 5 m, E = 210, G = 80.769 GPa. Iω = 6e-6·0.29²/4 = 1.2615e-7 m⁶.
    // EIz = 1.26e6 N·m², GIt = 16153.8 N·m², π/L = 0.628319 /m: √(EIz·GIt) = 142667.6; warping 0.394784·26491.5/16153.8 = 0.647429.
    // Mcr = 0.628319·142667.6·√1.647429 = 115056 N·m.
    let warping = steel_i_warping_constant(6.0e-6, 0.30, 0.01);
    close(warping, 1.2615e-7, 1.0e-9);
    close(steel_critical_moment(210.0e9, 80.769e9, 6.0e-6, 2.0e-7, warping, 5.0, &Ntc2018).expect("moment"), 115_056.0, 1.0e-4);
    assert!(steel_critical_moment(210.0e9, 80.769e9, 6.0e-6, 2.0e-7, warping, 0.0, &Ntc2018).is_err());
}

#[test]
fn slenderness_limits_of_primary_and_secondary_members() {
    // 11/0.10 = 110, 11/0.05 = 220: over 200, under 250.
    let primary = check_steel_slenderness([11.0, 11.0], [0.10, 0.05], SteelMemberRole::Primary, &Ntc2018).expect("slenderness");
    close(primary.slenderness[1], 220.0, 1.0e-12);
    close(primary.utilization, 1.1, 1.0e-12);
    assert!(!primary.satisfied);
    let secondary = check_steel_slenderness([11.0, 11.0], [0.10, 0.05], SteelMemberRole::Secondary, &Ntc2018).expect("slenderness");
    close(secondary.utilization, 0.88, 1.0e-12);
    assert!(secondary.satisfied);
    assert!(check_steel_slenderness([0.0, 1.0], [0.1, 0.1], SteelMemberRole::Primary, &Ntc2018).is_err());
}

#[test]
fn slender_web_is_reduced_for_shear_buckling() {
    // S235, tw 8 mm: 72·8 = 576 mm is the greatest depth without the check.
    assert!(!steel_web_shear_buckling_due(0.576, 0.008, 235.0e6, &Ntc2018).expect("limit"));
    assert!(steel_web_shear_buckling_due(0.580, 0.008, 235.0e6, &Ntc2018).expect("limit"));
    let plates = |web_clear_depth| IPlateSection { flange_outstand: 0.146, flange_thickness: 0.020, web_clear_depth, web_thickness: 0.008 };
    assert_eq!(steel_unstiffened_web_panel(&plates(0.50), 8.0, 210.0e9, 0.3, &steel(), &Ntc2018).expect("panel"), None);
    let panel = steel_unstiffened_web_panel(&plates(1.0), 8.0, 210.0e9, 0.3, &steel(), &Ntc2018).expect("panel").expect("slender web");
    // kτ = 5.34 + 4·(1/8)² = 5.4025. Mf,k = 300·20·235·1020 = 1438.2 kNm.
    close(panel.buckling_coefficient, 5.4025, 1.0e-12);
    close(panel.flange_moment_characteristic, 1438.2e3, 1.0e-9);
    let demand = bimopen_structure::SteelShearPanelDemand { shear: 500.0e3, moment: 2.0e6, axial_compression: 0.0 };
    let check = check_steel_shear_panel(&panel, &steel(), demand, &Ntc2018).expect("shear");
    // σE = π²·210e3·64/(12·0.91·1e6) = 12.1471 MPa; τcr = 65.625 MPa; λw = 0.76·√(235/65.625) = 1.438173;
    // χw = 0.83/1.438173 = 0.577121; Vbw = 0.577121·235·1000·8/(√3·1.05) = 596.59 kN; no flange share since MEd > Mf,Rd.
    close(check.capacity, 596.59e3, 2.0e-4);
}

#[test]
fn the_code_multiplies_the_critical_moment() {
    let moment = |norm: &dyn NormPlugin| steel_critical_moment(210.0e9, 80.769e9, 6.0e-6, 2.0e-7, 1.2e-7, 5.0, norm);
    let uniform = moment(&Ntc2018).expect("NTC 2018");
    close(moment(&SampleCode).expect("sample code"), 1.5 * uniform, 1.0e-6);
    assert!(matches!(moment(&Eurocode::default()), Err(AnalysisError::Norm { .. })));
}
