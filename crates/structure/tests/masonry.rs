// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/masonry.rs"]
mod masonry;

use bimopen_structure::{
    MasonryBearingSection, MasonryConcentratedLoad, MasonryCouplingBeamDemand, MasonryCouplingBeamSection, MasonryDemand, MasonryFlexuralDemand,
    MasonryFlexuralSection, MasonryInPlaneDemand, MasonryInPlaneSection, MasonrySection, check_masonry_concentrated_load, check_masonry_coupling_beam,
    check_masonry_flexural, check_masonry_in_plane, check_masonry_section,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn masonry_compression_capacity_matches_hand_calculation() {
    let check =
        check_masonry_section(&masonry::masonry_section(), &masonry::masonry_material(), MasonryDemand { axial_compression: 800_000.0, shear: 0.0 }, &Ntc2018)
            .expect("valid compression check");
    // NTC 2018 eq. 4.5.4 and 4.5.8: h = 3.00 m, t = 0.25 m → λ = 12, ea = 3.00/200 = 0.015 m,
    // m = 6·0.015/0.25 = 0.36; Tab. 4.5.III: Φ(10; 0.36) = 0.86 − 0.72·0.25 = 0.68,
    // Φ(15; 0.36) = 0.69 − 0.72·0.21 = 0.5388, Φ(12) = 0.68 − 0.4·0.1412 = 0.62352.
    // fd·A = 5.0/2.2 MPa · 0.40 m² = 909 090.909 N → NRd = 0.62352·909 090.909 = 566 836.364 N.
    assert!((check.reduction_factor - 0.62352).abs() < 1.0e-12);
    assert!((check.compression_capacity - 566_836.363_636).abs() < 1.0e-3);
    // 800 000 / 566 836.364 = 1.411342 > 1: without Φ the wall would have passed at 0.88.
    assert!((check.compression_utilization - 1.411_342_058).abs() < 1.0e-8);
    assert!(!check.satisfied);
}

#[test]
fn masonry_compression_never_uses_the_gross_section_without_slenderness_reduction() {
    // A squat wall (h = 0.5 m, t = 0.25 m): λ = 2, ea = 0.0025 m, m = 0.06;
    // Φ(0; 0.06) = 1 − 0.12·0.26 = 0.9688, Φ(5; 0.06) = 0.97 − 0.12·0.26 = 0.9388,
    // Φ(2) = 0.9688 − 0.4·0.03 = 0.9568 < 1, so NRd = 0.9568·909 090.909 = 869 818.18 N.
    let section = MasonrySection { free_height: 0.5, ..masonry::masonry_section() };
    let check = check_masonry_section(&section, &masonry::masonry_material(), MasonryDemand { axial_compression: 880_000.0, shear: 0.0 }, &Ntc2018)
        .expect("squat wall");
    assert!((check.reduction_factor - 0.9568).abs() < 1.0e-12);
    assert!((check.compression_capacity - 869_818.181_818).abs() < 1.0e-3);
    assert!(!check.satisfied);
}

#[test]
fn masonry_shear_capacity_matches_hand_calculation() {
    let check =
        check_masonry_section(&masonry::masonry_section(), &masonry::masonry_material(), MasonryDemand { axial_compression: 0.0, shear: 60_000.0 }, &Ntc2018)
            .expect("valid shear check");
    assert!((check.shear_capacity - 0.3e6 / 2.2 * 0.40).abs() < 1.0e-8);
    assert!((check.shear_utilization - 60_000.0 / (0.3e6 / 2.2 * 0.40)).abs() < 1.0e-12);
    assert!(!check.satisfied);
}

#[test]
fn masonry_slenderness_limit_is_enforced() {
    let section = MasonrySection { free_height: 6.0, ..masonry::masonry_section() };
    let check = check_masonry_section(&section, &masonry::masonry_material(), MasonryDemand::default(), &Ntc2018).expect("valid section");
    assert_eq!(check.slenderness, 24.0);
    assert!(!check.satisfied);
}

#[test]
fn masonry_flexural_reduction_matches_bilinear_interpolation() {
    let check = check_masonry_flexural(
        &masonry::masonry_flexural_section(),
        &masonry::masonry_material(),
        MasonryFlexuralDemand { axial_compression: 1.0, moment: 0.0, load_eccentricity: 0.0 },
        &Ntc2018,
    )
    .expect("valid flexural check");
    // lambda=12, m=0.36: phi=0.68 at lambda=10 and 0.5388 at lambda=15.
    assert!((check.eccentricity_ratio - 0.36).abs() < 1.0e-12);
    assert!((check.reduction_factor - 0.62352).abs() < 1.0e-12);
    assert!(check.within_table && check.satisfied);
}

#[test]
fn masonry_flexural_capacity_matches_tabulated_value() {
    let material = masonry::masonry_material();
    let section = MasonryFlexuralSection { free_height: 2.5, ..masonry::masonry_flexural_section() };
    let check = check_masonry_flexural(
        &section,
        &material,
        MasonryFlexuralDemand { axial_compression: 100_000.0, moment: 6_250.0, load_eccentricity: -0.015 },
        &Ntc2018,
    )
    .expect("valid tabulated check");
    // NTC 2018 eq. 4.5.10: ea = 3.00/200 = 0.015 m, e1 = |−0.015| + 0.015 = 0.030 m,
    // ev = 6.25 kN·m / 100 kN = 0.0625 m, e2 = 0.030/2 + 0.0625 = 0.0775 m → m = 6·0.0775/0.25 = 1.86.
    // λ = 2.5/0.25 = 10: Φ = 0.27 + (1.86 − 1.5)/0.5·(0.16 − 0.27) = 0.1908.
    assert!((check.end_eccentricity - 0.030).abs() < 1.0e-12);
    assert!((check.eccentricity - 0.0775).abs() < 1.0e-12);
    assert!((check.eccentricity_ratio - 1.86).abs() < 1.0e-12);
    assert!((check.reduction_factor - 0.1908).abs() < 1.0e-12, "phi={} m={} lambda={}", check.reduction_factor, check.eccentricity_ratio, check.slenderness);
    // NRd = 0.1908 · 5.0/2.2 MPa · 0.40 m² = 173 454.545 N.
    assert!((check.capacity - 173_454.545_454).abs() < 1.0e-3);
    assert!((check.utilization - 100_000.0 / 173_454.545_454_545).abs() < 1.0e-9);
}

#[test]
fn masonry_flexural_includes_execution_eccentricity_in_middle_section() {
    let check = check_masonry_flexural(
        &masonry::masonry_flexural_section(),
        &masonry::masonry_material(),
        MasonryFlexuralDemand { axial_compression: 100_000.0, moment: 6_250.0, load_eccentricity: 0.0 },
        &Ntc2018,
    )
    .expect("middle eccentricity example");
    assert!((check.end_eccentricity - 0.015).abs() < 1.0e-12);
    assert!((check.middle_eccentricity - 0.07).abs() < 1.0e-12);
    assert!((check.eccentricity - 0.07).abs() < 1.0e-12);
    assert!((check.eccentricity_ratio - 1.68).abs() < 1.0e-12);

    let bench_values = check_masonry_flexural(
        &masonry::masonry_flexural_section(),
        &masonry::masonry_material(),
        MasonryFlexuralDemand { axial_compression: 100_000.0, moment: 5_000.0, load_eccentricity: 0.0 },
        &Ntc2018,
    )
    .expect("bench input values");
    assert!((bench_values.middle_eccentricity - 0.0575).abs() < 1.0e-12);
    assert!((bench_values.eccentricity_ratio - 1.38).abs() < 1.0e-12);

    let reversed = check_masonry_flexural(
        &masonry::masonry_flexural_section(),
        &masonry::masonry_material(),
        MasonryFlexuralDemand { axial_compression: 100_000.0, moment: -6_250.0, load_eccentricity: 0.0 },
        &Ntc2018,
    )
    .expect("negative middle eccentricity example");
    // e2 = e1/2 + |ev| = 0.0075 + |−0.0625| = 0.070 m: the sign of Mv does not reduce e2.
    assert!((reversed.middle_eccentricity - 0.07).abs() < 1.0e-12);
    assert!((reversed.eccentricity_ratio - 1.68).abs() < 1.0e-12);
}

#[test]
fn masonry_flexural_adds_load_and_execution_eccentricities_in_absolute_value() {
    // es = −0.015 m, ea = 3.00/200 = 0.015 m: e1 = |es| + ea = 0.030 m (a signed sum would give 0);
    // Mv = 0 → e2 = 0.015 m, e = 0.030 m, m = 6·0.030/0.25 = 0.72.
    // λ = 12: Φ(10; 0.72) = 0.61 − 0.44·0.16 = 0.5396, Φ(15; 0.72) = 0.48 − 0.44·0.16 = 0.4096,
    // Φ(12) = 0.5396 − 0.4·0.13 = 0.4876.
    let check = check_masonry_flexural(
        &masonry::masonry_flexural_section(),
        &masonry::masonry_material(),
        MasonryFlexuralDemand { axial_compression: 100_000.0, moment: 0.0, load_eccentricity: -0.015 },
        &Ntc2018,
    )
    .expect("opposite eccentricities");
    assert!((check.end_eccentricity - 0.030).abs() < 1.0e-12);
    assert!((check.middle_eccentricity - 0.015).abs() < 1.0e-12);
    assert!((check.eccentricity_ratio - 0.72).abs() < 1.0e-12);
    assert!((check.reduction_factor - 0.4876).abs() < 1.0e-12);
}

#[test]
fn masonry_flexural_enforces_eccentricity_and_forbids_extrapolation() {
    let eccentric = check_masonry_flexural(
        &MasonryFlexuralSection { free_height: 0.001, ..masonry::masonry_flexural_section() },
        &masonry::masonry_material(),
        MasonryFlexuralDemand { axial_compression: 1.0, moment: 0.0, load_eccentricity: 0.068 },
        &Ntc2018,
    )
    .expect("valid table range");
    assert!(eccentric.within_table);
    assert!(!eccentric.satisfied);
    let slender = check_masonry_flexural(
        &MasonryFlexuralSection { free_height: 6.0, ..masonry::masonry_flexural_section() },
        &masonry::masonry_material(),
        MasonryFlexuralDemand { axial_compression: 1.0, moment: 0.0, load_eccentricity: 0.0 },
        &Ntc2018,
    )
    .expect("slender section");
    assert!(!slender.within_table);
    assert_eq!(slender.capacity, 0.0);
    assert!(!slender.satisfied);
}

#[test]
fn masonry_flexural_requires_positive_axial_compression() {
    assert!(matches!(
        check_masonry_flexural(&masonry::masonry_flexural_section(), &masonry::masonry_material(), MasonryFlexuralDemand::default(), &Ntc2018),
        Err(bimopen_structure::AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn masonry_in_plane_domain_matches_stress_block_hand_calculation() {
    let material = masonry::masonry_material();
    let section = masonry::masonry_in_plane_section();
    let design_strength = 0.85 * material.compression_strength / material.safety_factor;
    let axial = design_strength * section.length * section.thickness / 4.0;
    let moment = axial * (section.length - section.length / 4.0) / 2.0;
    let check = check_masonry_in_plane(&section, &material, MasonryInPlaneDemand { axial_compression: axial, moment }, &Ntc2018).expect("valid in-plane check");
    assert!((check.compressed_length - section.length / 4.0).abs() < 1.0e-12);
    assert!((check.moment_capacity - moment).abs() < 1.0e-6);
    assert!((check.moment_utilization - 1.0).abs() < 1.0e-12);
    assert!(check.satisfied);
}

#[test]
fn masonry_in_plane_checks_full_section_axial_capacity() {
    let material = masonry::masonry_material();
    let section = masonry::masonry_in_plane_section();
    let capacity = material.compression_strength / material.safety_factor * section.length * section.thickness;
    let full =
        check_masonry_in_plane(&section, &material, MasonryInPlaneDemand { axial_compression: capacity, moment: 0.0 }, &Ntc2018).expect("valid full section");
    assert!((full.compressed_length - section.length / 0.85).abs() < 1.0e-12);
    assert_eq!(full.moment_capacity, 0.0);
    assert!(full.satisfied);
    let excessive = check_masonry_in_plane(&section, &material, MasonryInPlaneDemand { axial_compression: 1.1 * capacity, moment: 0.0 }, &Ntc2018)
        .expect("valid excessive demand");
    assert!(excessive.axial_utilization > 1.0);
    assert!(!excessive.satisfied);
}

#[test]
fn masonry_in_plane_rejects_moment_above_domain() {
    let material = masonry::masonry_material();
    let section = masonry::masonry_in_plane_section();
    let design_strength = 0.85 * material.compression_strength / material.safety_factor;
    let axial = design_strength * section.length * section.thickness / 4.0;
    let capacity = axial * (section.length - section.length / 4.0) / 2.0;
    let check = check_masonry_in_plane(&section, &material, MasonryInPlaneDemand { axial_compression: axial, moment: 1.1 * capacity }, &Ntc2018)
        .expect("valid moment demand");
    assert!(check.moment_utilization > 1.0);
    assert!(!check.satisfied);
}

#[test]
fn masonry_in_plane_validates_geometry_and_zero_axial_force() {
    assert!(matches!(
        check_masonry_in_plane(
            &MasonryInPlaneSection { length: 0.0, ..masonry::masonry_in_plane_section() },
            &masonry::masonry_material(),
            MasonryInPlaneDemand::default(),
            &Ntc2018
        ),
        Err(bimopen_structure::AnalysisError::InvalidProperties { .. })
    ));
    let check = check_masonry_in_plane(
        &masonry::masonry_in_plane_section(),
        &masonry::masonry_material(),
        MasonryInPlaneDemand { axial_compression: 0.0, moment: 1.0 },
        &Ntc2018,
    )
    .expect("zero axial check");
    assert!(!check.satisfied);
}

#[test]
fn masonry_concentrated_load_uses_loaded_area_and_enhancement_factor() {
    let material = masonry::masonry_material();
    let section = masonry::masonry_bearing_section();
    let check = check_masonry_concentrated_load(&section, &material, masonry::masonry_concentrated_load(), &Ntc2018).expect("valid centered load");
    // EN 1996-1-1 §6.1.3 (via NTC 2018 §4.5.6.2): Ab = 0.20·0.10 = 0.020 m².
    // hc = 3.00 m, 60° spread per side hc/2/tan60° = 0.866025 m; a1 = 1.00 m on the near side,
    // 1.60 − 1.00 − 0.20 = 0.40 m on the far side → lefm = 0.20 + 0.866025 + 0.40 = 1.466025 m,
    // Aef = 1.466025·0.25 = 0.366506 m², Ab/Aef = 0.054569.
    // β = (1 + 0.3·1.0/3.0)·(1.5 − 1.1·0.054569) = 1.1·1.439974 = 1.583971,
    // capped at min(1.25 + 1.0/6.0; 1.5) = 1.416667.
    // NRdc = 1.416667·0.020 m²·5.0/2.2 MPa = 64 393.94 N (the old 45° spread gave 0.42 m², 954 545 N).
    assert!((check.effective_area - 0.020).abs() < 1.0e-12);
    assert!((check.spread_area - 0.366_506_351).abs() < 1.0e-9);
    assert!((check.enhancement_factor - (1.25 + 1.0 / 6.0)).abs() < 1.0e-12);
    assert!((check.capacity - 64_393.939_394).abs() < 1.0e-3);
    // 100 kN on a 0.20×0.10 m bearing exceeds the capacity.
    assert!((check.utilization - 100_000.0 / 64_393.939_394).abs() < 1.0e-9);
    assert!(!check.satisfied);
}

#[test]
fn masonry_concentrated_load_at_wall_end_caps_enhancement_at_one_and_a_quarter() {
    let check = check_masonry_concentrated_load(
        &masonry::masonry_bearing_section(),
        &masonry::masonry_material(),
        MasonryConcentratedLoad { edge_distance: 0.0, ..masonry::masonry_concentrated_load() },
        &Ntc2018,
    )
    .expect("valid edge load");
    // a1 = 0: lefm = 0.20 + 0 + min(0.866025; 1.40) = 1.066025 m, Aef = 0.266506 m², Ab/Aef = 0.075045;
    // β = 1.0·(1.5 − 1.1·0.075045) = 1.417450, capped at min(1.25 + 0; 1.5) = 1.25.
    // NRdc = 1.25·0.020·2 272 727.27 Pa = 56 818.18 N.
    assert!((check.spread_area - 0.266_506_351).abs() < 1.0e-9);
    assert!((check.enhancement_factor - 1.25).abs() < 1.0e-12);
    assert!((check.capacity - 56_818.181_818).abs() < 1.0e-3);
}

#[test]
fn masonry_concentrated_load_depth_is_limited_to_wall_thickness_and_beta_to_one() {
    // A bearing deeper than the wall: Ab = 0.30·min(0.40; 0.25) = 0.075 m².
    // Squat wall hc = 0.60 m: spread hc/2/tan60° = 0.173205 m per side, a1 = 0.10 m, far side 0.20 m
    // → lefm = 0.30 + 0.10 + 0.173205 = 0.573205 m, Aef = 0.143301 m², Ab/Aef = 0.523369 → 0.45;
    // β = (1 + 0.3·0.10/0.60)·(1.5 − 1.1·0.45) = 1.05·1.005 = 1.05525, cap min(1.25 + 0.0833; 1.5) → 1.05525.
    // NRdc = 1.05525·0.075·2 272 727.27 = 179 872.16 N.
    let section = MasonryBearingSection { wall_length: 0.60, wall_height: 0.60, ..masonry::masonry_bearing_section() };
    let load = MasonryConcentratedLoad { force: 100_000.0, width: 0.30, depth: 0.40, edge_distance: 0.10 };
    let check = check_masonry_concentrated_load(&section, &masonry::masonry_material(), load, &Ntc2018).expect("deep bearing");
    assert!((check.effective_depth - 0.25).abs() < 1.0e-12);
    assert!((check.effective_area - 0.075).abs() < 1.0e-12);
    assert!((check.enhancement_factor - 1.05525).abs() < 1.0e-12);
    assert!((check.capacity - 179_872.159_091).abs() < 1.0e-3);
    assert!(check.satisfied);
}

#[test]
fn masonry_concentrated_load_must_lie_on_the_wall() {
    let section = MasonryBearingSection { wall_length: 0.30, wall_height: 0.20, ..masonry::masonry_bearing_section() };
    assert!(check_masonry_concentrated_load(&section, &masonry::masonry_material(), masonry::masonry_concentrated_load(), &Ntc2018).is_err());
}

#[test]
fn masonry_concentrated_load_validates_geometry() {
    assert!(matches!(
        check_masonry_concentrated_load(
            &masonry::masonry_bearing_section(),
            &masonry::masonry_material(),
            MasonryConcentratedLoad { width: 0.0, ..masonry::masonry_concentrated_load() },
            &Ntc2018
        ),
        Err(bimopen_structure::AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn masonry_coupling_beam_checks_flexural_and_shear_capacity() {
    let material = masonry::masonry_material();
    let section = masonry::masonry_coupling_beam_section();
    let check = check_masonry_coupling_beam(
        &section,
        &material,
        MasonryCouplingBeamDemand { axial_compression: 100_000.0, moment: 5_000.0, shear: 20_000.0 },
        &Ntc2018,
    )
    .expect("valid coupling beam");
    assert!(check.flexural.satisfied);
    // NTC 2018 §7.8.2.2.4. fd = 5.0/2.2 = 2.2727 MPa, h = 1.60 m, t = 0.25 m, l = 1.20 m, N = 100 kN.
    // Vt = h·t·fvd0 = 1.60·0.25·0.3e6/2.2 = 54 545.45 N [7.8.4].
    // x = N/(0.85·fd·t) = 100 000/482 954.5 = 0.207059 m; Mu = N·(h − x)/2 = 69 647.06 N·m;
    // Vp = 2·Mu/l = 116 078.4 N [7.8.6]; V capacity = min(Vt, Vp) = 54 545.45 N.
    assert!((check.diagonal_shear_capacity - 54_545.454_5).abs() < 1.0e-3);
    assert!((check.flexural_shear_capacity - 116_078.43).abs() < 1.0e-1);
    assert!((check.shear_capacity - 54_545.454_5).abs() < 1.0e-3);
    assert!(check.satisfied);
}

#[test]
fn masonry_coupling_beam_shear_is_limited_by_the_flexural_mechanism() {
    // NTC 2018 §7.8.2.2.4: V capacity = min(Vt, Vp). h = 1.60 m, t = 0.25 m, l = 1.20 m, N = 20 kN,
    // fd = 5.0/2.2 = 2.2727 MPa. x = 20 000/(0.85·2.2727e6·0.25) = 0.0414118 m;
    // Mu = 20 000·(1.60 − 0.0414118)/2 = 15 585.88 N·m; Vp = 2·15 585.88/1.20 = 25 976.47 N [7.8.6]
    // < Vt = 54 545.45 N [7.8.4]. A 30 kN shear passes Vt alone but exceeds Vp.
    let check = check_masonry_coupling_beam(
        &masonry::masonry_coupling_beam_section(),
        &masonry::masonry_material(),
        MasonryCouplingBeamDemand { axial_compression: 20_000.0, moment: 5_000.0, shear: 30_000.0 },
        &Ntc2018,
    )
    .expect("valid coupling beam");
    assert!((check.flexural_shear_capacity - 25_976.47).abs() < 1.0e-1);
    assert!((check.shear_capacity - check.flexural_shear_capacity).abs() < 1.0e-9);
    assert!((check.shear_utilization - 30_000.0 / 25_976.47).abs() < 1.0e-5);
    assert!(!check.satisfied);
}

#[test]
fn masonry_coupling_beam_rejects_excessive_moment() {
    let check = check_masonry_coupling_beam(
        &masonry::masonry_coupling_beam_section(),
        &masonry::masonry_material(),
        MasonryCouplingBeamDemand { axial_compression: 100_000.0, moment: 1.0e9, shear: 0.0 },
        &Ntc2018,
    )
    .expect("excessive moment");
    assert!(!check.satisfied);
}

#[test]
fn masonry_coupling_beam_rejects_excessive_shear() {
    let check = check_masonry_coupling_beam(
        &masonry::masonry_coupling_beam_section(),
        &masonry::masonry_material(),
        MasonryCouplingBeamDemand { axial_compression: 100_000.0, moment: 5_000.0, shear: 60_000.0 },
        &Ntc2018,
    )
    .expect("excessive shear");
    assert!(check.shear_utilization > 1.0);
    assert!(!check.satisfied);
}

#[test]
fn masonry_coupling_beam_validates_geometry() {
    assert!(matches!(
        check_masonry_coupling_beam(
            &MasonryCouplingBeamSection { thickness: 0.0, ..masonry::masonry_coupling_beam_section() },
            &masonry::masonry_material(),
            MasonryCouplingBeamDemand::default(),
            &Ntc2018
        ),
        Err(bimopen_structure::AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn masonry_checks_match_independent_numeric_examples() {
    let material = masonry::masonry_material();
    let compression = check_masonry_section(&masonry::masonry_section(), &material, MasonryDemand { axial_compression: 800_000.0, shear: 0.0 }, &Ntc2018)
        .expect("compression example");
    // Φ(λ = 12; m = 0.36) = 0.62352 (eq. 4.5.4, 4.5.8): 0.62352 · 5.0/2.2 MPa · 0.40 m² = 566 836.364 N.
    assert!((compression.compression_capacity - 566_836.363_636).abs() < 1.0e-3);
    assert!(!compression.satisfied);
    let shear = check_masonry_section(&masonry::masonry_section(), &material, MasonryDemand { axial_compression: 0.0, shear: 60_000.0 }, &Ntc2018)
        .expect("shear example");
    assert!((shear.shear_capacity - 54_545.454545455).abs() < 1.0e-9);
    assert!(!shear.satisfied);

    let section = masonry::masonry_in_plane_section();
    // 0.85·fd·t = 0.85·2.2727 MPa·0.25 m, so x = 0.40/0.85 = 0.470588 m and Mu = N·(1.60 − x)/2 = 128 342.25 N·m.
    let in_plane = check_masonry_in_plane(&section, &material, MasonryInPlaneDemand { axial_compression: 227_272.727272727, moment: 128_342.24 }, &Ntc2018)
        .expect("in-plane example");
    assert!((in_plane.compressed_length - 0.40 / 0.85).abs() < 1.0e-12);
    assert!((in_plane.moment_capacity - 128_342.245989305).abs() < 1.0e-6);
    assert!((in_plane.moment_utilization - 1.0).abs() < 1.0e-6);
    assert!(in_plane.satisfied);
}

#[test]
fn masonry_in_plane_moment_matches_the_ntc_formula() {
    // l = 1.60 m, t = 0.25 m, fd = 5.0/2.2 MPa, σ0 = 0.5 MPa → N = 200 kN;
    // Mu = (1.60²·0.25·0.5/2)·(1 − 0.5/(0.85·2.2727)) MN·m = 0.16·0.741176 = 118.588 kN·m.
    let check = check_masonry_in_plane(
        &masonry::masonry_in_plane_section(),
        &masonry::masonry_material(),
        MasonryInPlaneDemand { axial_compression: 200_000.0, moment: 0.0 },
        &Ntc2018,
    )
    .expect("valid in-plane check");
    assert!((check.moment_capacity - 118_588.2).abs() < 1.0, "{}", check.moment_capacity);
}
