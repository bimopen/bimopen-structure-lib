// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A code of practice loaded at run time answers like the compiled one, to the last bit.
#[path = "../../structure/tests/common/braced.rs"]
mod braced;
#[path = "../../structure/tests/common/buildings.rs"]
mod buildings;
mod common;
#[path = "../../structure/tests/common/oracle.rs"]
mod oracle;

use bimopen_structure::{VerificationKind, verify_all};
use bimopen_structure_norm_api::{
    ActionRules, CompositeKind, ConfinedCompression, ConfinedShape, FrcmConfinement, FrcmCore, FrcmShearJacket, FrcmSystem, FrpConfinement, FrpSheet,
    InclinedFootingLoad, NormPlugin, NormRegistry, RcPunchingSection, RcShearWithoutBars, SeismicRules, SiteHazard, SteelLongitudinalStiffeners, SteelRules,
    SteelWebPanel, StrengthenedMaterial, TimberColumnType, WindInput,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use std::sync::Arc;

#[test]
fn a_loaded_code_is_registered_as_a_compiled_one() {
    let mut registry = NormRegistry::default();
    registry.register(common::loaded("ntc2018")).expect("registered");
    let code: Arc<dyn NormPlugin> = registry.require("it.ntc2018").expect("found");
    assert_eq!(code.descriptor(), Ntc2018.descriptor());
    assert_eq!(code.snow_zones(), Ntc2018.snow_zones());
    assert_eq!(code.soil_categories(), Ntc2018.soil_categories());
    assert_eq!(code.steel_weld_factor(235.0e6), Ntc2018.steel_weld_factor(235.0e6));
    assert_eq!(code.steel_weld_factor(f64::NAN), Ntc2018.steel_weld_factor(f64::NAN));
}

#[test]
fn the_reports_of_the_loaded_module_are_the_same_to_the_last_bit() {
    oracle::compare(&common::loaded("ntc2018"));
}

/// Its numbers and its silences are those that `sample_code.rs` of the library checks one by one.
#[test]
fn an_invented_code_gives_its_own_numbers_and_leaves_the_rest_open() {
    let loaded = common::loaded("sample");
    assert_eq!(loaded.descriptor().id, "zz.sample");
    for model in [buildings::concrete().model, buildings::shed().model, buildings::house().model] {
        let solved = buildings::all(&model);
        let report = |norm: &dyn NormPlugin| verify_all(&model, &solved, norm).expect("report");
        let (through, compiled) = (report(&loaded), report(&SampleCode));
        assert_eq!(format!("{through:?}"), format!("{compiled:?}"));
        assert!(through.not_verified.iter().any(|check| check.reason.message().contains("not covered by the code")));
        assert!(!through.satisfied());
    }
    let concrete = buildings::concrete().model;
    let report = verify_all(&concrete, &buildings::all(&concrete), &loaded).expect("report");
    assert!(report.entries.iter().any(|entry| entry.kind == VerificationKind::RcDetailing && entry.formula.ends_with("Sample 5.2")));
}

const SHEET: FrpSheet = FrpSheet {
    elastic_modulus: 230.0e9,
    thickness: 0.167e-3,
    width: 0.2,
    ultimate_strain: 0.015,
    environment_factor: 0.95,
    rupture_factor: 1.1,
    debonding_factor: 1.2,
};

const MESH: FrcmSystem = FrcmSystem {
    elastic_modulus: 200.0e9,
    thickness: 0.05e-3,
    conventional_stress: 1.0e9,
    ultimate_stress: 1.5e9,
    fabric_strain: 0.015,
    environment_factor: 0.9,
    partial_factor: 1.5,
};

/// Every rule with a power, a logarithm, an exponential, a cube root or an angle, on many values: the text of a number is the
/// shortest that reads back to the same bits.
fn elementary(norm: &dyn NormPlugin) -> Vec<String> {
    let mut answers = Vec::new();
    for step in 1..4000_u32 {
        let x = f64::from(step) / 4000.0 * 0.999_7;
        let mut add = |rule: &str, answer: &dyn std::fmt::Debug| answers.push(format!("{rule} {step} {answer:?}"));
        for soil in ["B", "C", "D", "E"] {
            add("spectrum", &norm.horizontal_spectrum_shape(SiteHazard { ag: 2.0, f0: 2.4, tc_star: 0.1 + 0.6 * x }, &soil.into(), 1.0));
        }
        add("solid timber", &norm.timber_size_factor(0.7 * x, TimberColumnType::Solid));
        add("glued timber", &norm.timber_size_factor(0.7 * x, TimberColumnType::Glulam));
        add("bearing", &norm.foundation_bearing_factors(0.8 * x));
        let load = InclinedFootingLoad {
            vertical: 1.0e6,
            horizontal: [3.0e5 * x, 1.0e5],
            sides: [2.0, 3.0],
            cohesion: 5.0e3,
            friction_angle: 0.1 + 0.6 * x,
            cohesion_factor: 30.0,
        };
        add("inclination", &norm.foundation_inclination_factors(&load));
        let section = RcShearWithoutBars {
            width: 0.3,
            height: 0.1 + x,
            effective_depth: 0.07 + 0.95 * x,
            reinforcement_area: 0.001,
            concrete_characteristic_strength: 25.0e6,
            concrete_design_strength: 14.17e6,
            concrete_design_tensile_strength: 1.2,
            concrete_safety_factor: 1.5,
            axial_compression: 0.0,
        };
        add("shear", &norm.concrete_shear_without_bars(&section));
        let slab = RcPunchingSection {
            column: [0.3, 0.4],
            effective_depth: 0.1 + 0.4 * x,
            reinforcement_ratios: [0.001 + 0.015 * x, 0.006],
            average_compression: 0.0,
            concrete_characteristic_strength: 30.0e6,
            concrete_design_strength: 17.0e6,
            concrete_safety_factor: 1.5,
        };
        add("punching", &norm.concrete_punching_interior(&slab));
        for count in [1, 3] {
            let longitudinal = Some(SteelLongitudinalStiffeners { count, web_thickness: 0.01, inertia: 1.0e-6 * (1.0 + 40.0 * x) });
            add("web", &norm.steel_web_shear_coefficient(SteelWebPanel { height: 1.2, length: 1.0 + 4.0 * x, longitudinal }));
        }
        for (kind, material) in [(CompositeKind::Polymer, StrengthenedMaterial::Concrete), (CompositeKind::Mortar, StrengthenedMaterial::Masonry)] {
            let core = ConfinedCompression { kind, material, design_strength: 14.17e6, density: 1800.0, effective_pressure: 5.0e6 * x };
            add("confined core", &norm.confined_strength(&core));
        }
        let jacket = FrcmShearJacket { effective_depth: 0.4, web_height: 0.45, fibre_angle: 1.5 * x, strut_angle: 0.7, covered: 1.0 };
        add("mortar on a web", &norm.mortar_web_share(&jacket));
        let shape = ConfinedShape::Rectangular { sides: [0.3, 0.3 + 0.2 * x], corner_radius: 0.03 };
        add("wrap", &norm.polymer_confinement(&FrpConfinement { shape, spacing: 0.2, fibre_angle: x }, &SHEET, StrengthenedMaterial::Concrete));
        let confinement = FrcmConfinement { shape, layers: 2, mortar_thickness: 0.02 * x, mortar_strength: 20.0e6 };
        for core in [FrcmCore::Masonry(3.0e6), FrcmCore::Concrete(14.17e6)] {
            add("jacket", &norm.mortar_confinement_strain(&confinement, &MESH, core));
        }
        let wind = WindInput { height: 5.0 + 60.0 * x, width: 20.0, depth: 12.0, return_period: 2.0 + 500.0 * x, ..Default::default() };
        add("wind velocity", &norm.wind_reference_velocity(&wind));
        add("wind exposure", &norm.wind_exposure_coefficient(&wind));
    }
    for class in 8..=90 {
        answers.push(format!("{:?}", norm.material_class(&format!("C{class}/{}", class + 5))));
    }
    answers
}

#[test]
fn the_elementary_functions_are_the_same_to_the_last_bit() {
    let (compiled, loaded) = (elementary(&Ntc2018), elementary(&common::loaded("ntc2018")));
    assert!(
        compiled.iter().filter(|answer| answer.contains("Err(")).count() < compiled.len() / 10,
        "{:?}",
        compiled.iter().find(|answer| answer.contains("Err("))
    );
    let different: Vec<(&String, &String)> = compiled.iter().zip(&loaded).filter(|(compiled, loaded)| compiled != loaded).collect();
    let mut rules = std::collections::BTreeMap::<&str, usize>::new();
    different.iter().for_each(|(answer, _)| *rules.entry(answer.split(char::is_numeric).next().unwrap_or_default()).or_default() += 1);
    assert!(different.is_empty(), "{} of {}, by rule: {rules:?}; the first: {:#?}", different.len(), compiled.len(), different[0]);
}
