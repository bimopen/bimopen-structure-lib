// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! FRP on concrete against the worked examples of CNR-DT 200 R1/2013, Appendix G.
mod common;

use bimopen_structure::{
    AnalysisError, CompositeLayer, ConfinedShape, FibreExposure, FibreSystem, FibreType, FrpBond, FrpConfinement, FrpShearStrips, FrpSheet, FrpSupport,
    FrpSupportKind, FrpWrap, RcMaterials, RebarLayer, RectangularRcSection, StrengthenedMaterial, frp_bond, frp_bond_width, frp_confining_pressure,
    frp_effective_stress, frp_round_shear_resistance, frp_rupture_strain, frp_shear_resistance, frp_torsion_resistance, strengthened_bending_resistance,
};
use bimopen_structure_norm_api::{CompositeKind, CompositeRules, ConfinedCompression, Refusal, WebWrap};
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use common::close;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

/// Carbon in place, 0.167 mm a layer.
fn sheet(layers: f64, width: f64) -> FrpSheet {
    FrpSheet {
        elastic_modulus: 270.0e9,
        thickness: 0.167e-3 * layers,
        width,
        ultimate_strain: 0.01,
        environment_factor: 0.85,
        rupture_factor: 1.10,
        debonding_factor: 1.20,
    }
}

fn on_concrete(sheet: &FrpSheet, width: f64) -> FrpBond {
    let support = FrpSupport {
        kind: FrpSupportKind::Concrete,
        compression_strength: 20.0e6,
        tension_strength: 1.57e6,
        confidence_factor: 1.35,
        width,
        joint_spacing: None,
    };
    frp_bond(sheet, &support, FibreSystem::InSitu, 1.25, &Ntc2018).expect("bond")
}

#[test]
fn the_factors_follow_the_fibre_and_the_place() {
    // Tab. 3-2 and 3-3.
    let environment = |fibre, exposure| Ntc2018.composite_environment_factor(CompositeKind::Polymer, fibre, exposure);
    assert_eq!(environment(FibreType::CarbonHighStrength, FibreExposure::External), Ok(0.85));
    assert_eq!(environment(FibreType::GlassE, FibreExposure::Aggressive), Ok(0.50));
    assert_eq!(environment(FibreType::Aramid, FibreExposure::Internal), Ok(0.85));
    assert_eq!(Ntc2018.polymer_long_term_factor(FibreType::GlassS, false), Ok(0.30));
    assert_eq!(Ntc2018.polymer_long_term_factor(FibreType::CarbonHighModulus, true), Ok(0.50));
}

#[test]
fn debonding_of_the_beam_of_the_example() {
    // §13.3: ΓFd = 0.154 N/mm, fbd = 1.23 MPa, led = 120 mm, ffdd = 587.0 MPa, ffdd,2 = 1207.3 MPa, εfd = 0.0045.
    let sheet = sheet(1.0, 0.24);
    let bond = on_concrete(&sheet, 0.30);
    close(bond.shape_factor, 1.0, 0.0);
    close(bond.fracture_energy, 154.0, 4.0e-3);
    close(bond.bond_strength, 1.23e6, 4.0e-3);
    close(bond.optimal_length, 0.120, 4.0e-3);
    close(bond.end_stress, 587.0e6, 1.0e-3);
    close(bond.intermediate_stress, 1207.3e6, 1.0e-3);
    close(Ntc2018.polymer_design_strain(&sheet, &bond, 0.0014, 0.0007).expect("strain"), 0.0045, 1.0e-2);
    // (4.5) at half the length: 0.5·1.5; and no more than the whole beyond it.
    close(Ntc2018.polymer_end_stress(&bond, bond.optimal_length / 2.0).expect("half"), 0.75 * bond.end_stress, 1.0e-12);
    close(Ntc2018.polymer_end_stress(&bond, 1.0).expect("whole"), bond.end_stress, 0.0);
    // Without debonding ηa·εfk/γf = 0.85·0.01/1.10.
    close(frp_rupture_strain(&sheet, &Ntc2018).expect("rupture"), 0.007_727_27, 1.0e-6);
}

#[test]
fn the_strengthened_beam_balances_its_forces() {
    // §13.3: 300 × 500 mm, d1 = d2 = 30 mm, As1 = 14.60 cm², As2 = 4.02 cm², fcd = 0.85·14.81, fyd = 281.48 MPa, ε0 = 0.0007.
    let concrete = 0.85 * 14.81e6;
    let bars = vec![RebarLayer { area: 4.02e-4, depth: 0.03 }, RebarLayer { area: 14.60e-4, depth: 0.47 }];
    let section = RectangularRcSection { width: 0.30, height: 0.50, reinforcement: bars };
    let materials = RcMaterials {
        concrete_design_strength: concrete,
        steel_design_strength: 281.48e6,
        steel_elastic_modulus: 210.0e9,
        concrete_yield_strain: 0.002,
        concrete_ultimate_strain: 0.0035,
        steel_ultimate_strain: Some(0.01),
    };
    let sheet = sheet(1.0, 0.24);
    let strain = Ntc2018.polymer_design_strain(&sheet, &on_concrete(&sheet, 0.30), 0.0014, 0.0007).expect("strain");
    let layer = CompositeLayer { elastic_modulus: 270.0e9, area: sheet.area(), depth: 0.50, design_strain: strain, initial_strain: 0.0007 };
    let check = strengthened_bending_resistance(&section, &materials, &layer, 0.0).expect("bending");
    // Region 1: the concrete strain follows the sheet's, and is a hair under 0.002, where the parabola gives
    // C = b·x·fcd·(r − r²/3) at x·(1/3 − r/12)/(1 − r/3) from the edge, r = εc/0.002.
    assert!(check.composite_governs);
    close(check.composite_strain, strain, 1.0e-9);
    let x = check.neutral_axis;
    let top = (strain + 0.0007) * x / (0.50 - x);
    close(check.concrete_strain, top, 1.0e-9);
    let r = top / 0.002;
    assert!(r < 1.0);
    let compression = 0.30 * x * concrete * (r - r * r / 3.0);
    let centre = x * (1.0 / 3.0 - r / 12.0) / (1.0 - r / 3.0);
    let (tension, upper, pull) = (14.60e-4 * 281.48e6, 4.02e-4 * 281.48e6, sheet.area() * 270.0e9 * strain);
    close(compression + upper, tension + pull, 1.0e-6);
    // (4.16), about the bars in tension.
    let moment = compression * (0.47 - centre) + upper * 0.44 + pull * 0.03;
    close(check.moment, moment, 1.0e-6);
    // The demand of the example, over the 179.5 kN·m of the bare section. Its 214 kN·m do not follow from (4.16).
    assert!(check.moment > 182.0e3);
}

#[test]
fn the_column_of_the_example_needs_two_layers() {
    // §13.5.2: 200 × 300 mm, 2 φ18 a side, fccd = 15.10 MPa, N = 204 and 198 kN; mRd = 0.3267 and 0.3272 by the closed
    // forms of Appendix E, which round the parabola off.
    let bars = vec![RebarLayer { area: 5.09e-4, depth: 0.03 }, RebarLayer { area: 5.09e-4, depth: 0.27 }];
    let section = RectangularRcSection { width: 0.20, height: 0.30, reinforcement: bars };
    let materials = RcMaterials {
        concrete_design_strength: 15.10e6,
        steel_design_strength: 281.48e6,
        steel_elastic_modulus: 210.0e9,
        concrete_yield_strain: 0.002,
        concrete_ultimate_strain: 0.0035,
        steel_ultimate_strain: Some(0.01),
    };
    let unit = 15.10e6 * 0.20 * 0.27 * 0.27;
    let resistance = |layers: f64, axial: f64| {
        let sheet = sheet(layers, 0.16);
        let design_strain = frp_rupture_strain(&sheet, &Ntc2018).expect("rupture");
        let layer = CompositeLayer { elastic_modulus: 270.0e9, area: sheet.area(), depth: 0.30, design_strain, initial_strain: 0.0 };
        strengthened_bending_resistance(&section, &materials, &layer, axial).expect("bending")
    };
    for (axial, demand, expected) in [(204.0e3, 66.0e3, 0.3267), (198.0e3, 67.0e3, 0.3272)] {
        let check = resistance(2.0, axial);
        assert!(!check.composite_governs, "region 2, as in the example");
        close(check.moment, expected * unit, 0.05);
        assert!(check.moment > demand);
    }
}

#[test]
fn the_strips_across_the_beams_of_the_example() {
    // §13.4: strips of 150 mm at 45°, U-shaped, d = 0.47 m. Layers, pf, led, ffdd, ffed, VRd,f of Tab. 13-4 and 13-6.
    let rows = [
        (1.0, 0.150, 0.120, 587.0e6, 548.0e6, 129.0e3),
        (2.0, 0.150, 0.170, 415.0e6, 376.0e6, 177.0e3),
        (3.0, 0.150, 0.208, 339.0e6, 300.0e6, 212.0e3),
        (1.0, 0.200, 0.120, 587.0e6, 548.0e6, 97.0e3),
        (2.0, 0.200, 0.170, 415.0e6, 376.0e6, 133.0e3),
    ];
    for (layers, spacing, length, end, effective, shear) in rows {
        let sheet = sheet(layers, 0.15);
        // For strips side by side the example takes b = bf.
        let bond = on_concrete(&sheet, spacing);
        close(bond.optimal_length, length, 5.0e-3);
        close(bond.end_stress, end, 2.0e-3);
        let strips = FrpShearStrips {
            wrap: FrpWrap::U,
            spacing,
            fibre_angle: FRAC_PI_4,
            strut_angle: FRAC_PI_4,
            web_width: 0.30,
            web_height: 0.50,
            effective_depth: 0.47,
        };
        close(frp_effective_stress(&strips, &sheet, &bond, &Ntc2018).expect("stress"), effective, 2.0e-3);
        close(frp_shear_resistance(&strips, &sheet, &bond, &Ntc2018).expect("shear"), shear, 4.0e-3);
        // Tab. 13-5: a U does not resist torsion.
        assert!(frp_torsion_resistance(&strips, &sheet, &bond, 0.50, &Ntc2018).is_err());
    }
}

#[test]
fn a_closed_wrap_works_beyond_debonding() {
    // led known, arm 0.9·0.50 = 0.45 m, fibres at 90°. φR = 0.2 + 1.6·20/300 = 0.30667.
    let sheet = sheet(1.0, 0.15);
    let bond = FrpBond {
        shape_factor: 1.0,
        fracture_energy: 150.0,
        bond_strength: 1.2e6,
        optimal_length: 0.135,
        end_stress: 500.0e6,
        intermediate_stress: 0.0,
        joint_factor: 1.0,
        joints_assumed: false,
    };
    let strips = FrpShearStrips {
        wrap: FrpWrap::Closed { corner_radius: 0.020 },
        spacing: 0.15,
        fibre_angle: FRAC_PI_2,
        strut_angle: FRAC_PI_4,
        web_width: 0.30,
        web_height: 0.60,
        effective_depth: 0.50,
    };
    // led/arm = 0.3: 500·(1 − 0.05) + ½·(0.30667·2086.36 − 500)·0.7 = 475 + 48.935 MPa.
    let stress = 475.0e6 + 0.35 * ((0.2 + 0.032 / 0.30) * 270.0e9 * 0.0085 / 1.1 - 500.0e6);
    close(frp_effective_stress(&strips, &sheet, &bond, &Ntc2018).expect("stress"), stress, 1.0e-12);
    // (4.27): 2·ffed·tf·b·h/1.2 at 45°; (4.19): 0.9·d·ffed·2·tf/1.2.
    close(frp_torsion_resistance(&strips, &sheet, &bond, 0.60, &Ntc2018).expect("torsion"), 2.0 * stress * 0.167e-3 * 0.30 * 0.60 / 1.2, 1.0e-12);
    close(frp_shear_resistance(&strips, &sheet, &bond, &Ntc2018).expect("shear"), 0.45 * stress * 2.0 * 0.167e-3 / 1.2, 1.0e-12);
    // Strips further apart than half the depth are refused.
    let far = frp_shear_resistance(&FrpShearStrips { spacing: 0.30, ..strips }, &sheet, &bond, &Ntc2018);
    assert!(matches!(&far, Err(AnalysisError::Norm { refusal }) if refusal.contains("spacing of the strips")), "{far:?}");
    // (4.20): D·Ef·0.005·π/2·tf/1.2 at 45°.
    close(frp_round_shear_resistance(0.40, &sheet, FRAC_PI_4, &Ntc2018).expect("round"), 0.40 * 1350.0e6 * FRAC_PI_2 * 0.167e-3 / 1.2, 1.0e-12);
}

#[test]
fn a_wrapped_column_carries_more() {
    let concrete = StrengthenedMaterial::Concrete;
    let efficiency = |column: &FrpConfinement, sheet: &FrpSheet| Ntc2018.polymer_confinement(column, sheet, concrete).map(|pressure| pressure.efficiency);
    let confined = |design_strength, effective_pressure| {
        let core = ConfinedCompression { kind: CompositeKind::Polymer, material: concrete, design_strength, density: 0.0, effective_pressure };
        let confined = Ntc2018.confined_strength(&core).expect("strength");
        (confined.strength, confined.model_factor)
    };
    // §13.5.1: εfd,rid = 0.004; fcd = 14.81 and fl,eff = 0.74 MPa give fccd = 20.03 MPa.
    let sheet = sheet(1.0, 1.0);
    assert_eq!(Ntc2018.polymer_confinement_strain(&sheet), Ok(0.004));
    close(confined(14.81e6, 0.7406e6).0, 20.03e6, 1.0e-3);
    // Its kH and ρf do not follow from (4.40) and (4.39). By hand for 200 × 300 mm and corners of 20 mm, all wrapped:
    // kH = 1 − (160² + 260²)/(3·60000) = 0.48222, ρf = 2·0.167·500/60000 = 0.0027833, fl,eff = 0.72478 MPa.
    let shape = ConfinedShape::Rectangular { sides: [0.20, 0.30], corner_radius: 0.020 };
    let column = FrpConfinement { shape, spacing: 1.0, fibre_angle: 0.0 };
    close(efficiency(&column, &sheet).expect("efficiency"), 0.482_222, 1.0e-6);
    close(frp_confining_pressure(&column, &sheet, 0.004, concrete, &Ntc2018).expect("pressure"), 0.724_78e6, 1.0e-5);
    // Round, 400 mm, strips of 100 every 200 mm: kV = (1 − 100/800)², ρf = 4·0.167/400·½.
    let strips = FrpSheet { width: 0.10, ..sheet };
    let round = FrpConfinement { shape: ConfinedShape::Round { diameter: 0.40 }, spacing: 0.20, fibre_angle: 0.0 };
    close(frp_confining_pressure(&round, &strips, 0.004, concrete, &Ntc2018).expect("pressure"), 0.765_625 * 0.5 * 0.000_835 * 270.0e9 * 0.004, 1.0e-12);
    // Fibres at 45° work by half, (4.36).
    close(efficiency(&FrpConfinement { fibre_angle: FRAC_PI_4, ..round }, &strips).expect("efficiency"), 0.765_625 / 2.0, 1.0e-12);
    // (4.31) with fl,eff = fcd/8: fccd = 20·(1 + 2.6/4) = 33 MPa, and γRd = 1.10 of (4.30).
    let (strength, factor) = confined(20.0e6, 2.5e6);
    close(strength, 33.0e6, 1.0e-12);
    close(factor, 1.10, 0.0);
    // Under 0.05·fcd the wrap does not count; (4.41) and (4.42).
    assert_eq!(confined(20.0e6, 0.9e6), (20.0e6, 1.10));
    close(Ntc2018.confined_ultimate_strain(20.0e6, 0.8e6).expect("strain"), 0.0065, 1.0e-12);
    close(Ntc2018.polymer_ductility_strain(&sheet).expect("strain"), 0.006, 1.0e-12);
    // A section longer than twice its width, one beyond 900 mm and strips too far apart have no proven effect.
    for (sides, spacing) in [([0.20, 0.50], 1.0), ([0.60, 1.00], 1.0), ([0.20, 0.30], 1.05)] {
        let column = FrpConfinement { shape: ConfinedShape::Rectangular { sides, corner_radius: 0.020 }, spacing, ..column };
        assert!(frp_confining_pressure(&column, &sheet, 0.004, concrete, &Ntc2018).is_err());
    }
}

#[test]
fn how_a_wrap_holds_the_web_is_of_the_code() {
    let wrap = |closed, beam, anchored| WebWrap { kind: CompositeKind::Polymer, closed, beam, compressed_below: true, anchored };
    // With the compressed side below, FRP §4.3.3.2(2).
    assert!(matches!(Ntc2018.composite_web_closed(&wrap(false, true, false)), Err(Refusal::NotAdmitted { .. })));
    assert_eq!(Ntc2018.composite_web_closed(&wrap(false, true, true)), Ok(false));
    assert_eq!(Ntc2018.composite_web_closed(&wrap(true, true, false)), Ok(false));
    assert_eq!(Ntc2018.composite_web_closed(&wrap(true, false, false)), Ok(true));
    assert_eq!(SampleCode.composite_web_closed(&wrap(false, true, false)), Ok(true));
}

/// The core adds the forces of the strips up; how much they carry, and their factors, are those of the code.
#[test]
fn another_code_gives_another_shear() {
    let sheet = sheet(1.0, 0.15);
    let strips = FrpShearStrips {
        wrap: FrpWrap::U,
        spacing: 0.15,
        fibre_angle: FRAC_PI_2,
        strut_angle: FRAC_PI_4,
        web_width: 0.30,
        web_height: 0.50,
        effective_depth: 0.40,
    };
    // Lever arm 0.8·d, end debonding at 1 ‰, half of it on average, γRd = 1.6.
    let width = frp_bond_width(&strips, &sheet, &SampleCode).expect("width");
    close(width, 0.32, 1.0e-12);
    let support = FrpSupport {
        kind: FrpSupportKind::Concrete,
        compression_strength: 20.0e6,
        tension_strength: 1.57e6,
        confidence_factor: 1.35,
        width: 0.32,
        joint_spacing: None,
    };
    let bond = frp_bond(&sheet, &support, FibreSystem::InSitu, 1.0, &SampleCode).expect("bond");
    let shear = frp_shear_resistance(&strips, &sheet, &bond, &SampleCode).expect("shear");
    close(shear, 0.32 * 0.5 * 270.0e6 * 2.0 * 0.167e-3 / 1.6, 1.0e-12);
    close(frp_rupture_strain(&sheet, &SampleCode).expect("rupture"), 0.5 * 0.0085 / 1.1, 1.0e-12);
    // It says nothing of torsion, nor of round sections.
    let silent = [frp_torsion_resistance(&strips, &sheet, &bond, 0.50, &SampleCode), frp_round_shear_resistance(0.40, &sheet, FRAC_PI_4, &SampleCode)];
    assert!(silent.iter().all(|answer| matches!(answer, Err(AnalysisError::Norm { refusal }) if refusal.starts_with("not covered by the code"))));
}
