// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Complete inputs of the reinforced-concrete checks, for tests that change one value at a time.
#![allow(dead_code)]
use bimopen_structure::{
    RcBentBars, RcCrackingInput, RcCyclicSection, RcDeformationInput, RcMaterials, RcServiceMaterials, RcShearReinforcement, RcStabilityInput,
    RcTorsionReinforcement,
};

pub fn cyclic_section() -> RcCyclicSection {
    RcCyclicSection { height: 0.40, area: 0.12, neutral_axis_depth: 0.04, shear_span: 1.0, longitudinal_ratio: 0.01 }
}

pub fn deformation() -> RcDeformationInput {
    RcDeformationInput {
        span: 6.0,
        concrete_elastic_modulus: 30.0e9,
        cracking_moment: 20_000.0,
        tension_stiffening_coefficient: 1.0,
        initial_rotation: 0.0,
        moments: vec![50_000.0; 20],
    }
}

pub fn cracking() -> RcCrackingInput {
    RcCrackingInput {
        width: 0.30,
        height: 0.40,
        effective_depth: 0.36,
        neutral_axis: 0.14,
        reinforcement_area: 0.0004,
        cover: 0.04,
        bar_diameter: 0.016,
        steel_stress: 200.0e6,
        steel_elastic_modulus: 200.0e9,
        concrete_mean_tensile_strength: 2.9e6,
        modular_ratio: 15.0,
        concrete_tensile_stress: 0.0,
    }
}

pub fn stability() -> RcStabilityInput {
    RcStabilityInput {
        effective_length: 3.0,
        column_height: 3.0,
        axial_compression: 1_000_000.0,
        end_moment_1: 10_000.0,
        end_moment_2: 20_000.0,
        concrete_characteristic_strength: 30.0e6,
        effective_creep_ratio: 1.2,
    }
}

pub fn torsion() -> RcTorsionReinforcement {
    RcTorsionReinforcement {
        stirrup_area: 0.000157,
        spacing: 0.10,
        longitudinal_area: 0.0012,
        cover_to_bar_center: 0.04,
        cot_theta: 1.0,
        strut_strength_factor: 0.5,
    }
}

pub fn service_materials() -> RcServiceMaterials {
    RcServiceMaterials { concrete_characteristic_strength: 30.0e6, steel_characteristic_strength: 450.0e6, modular_ratio: 15.0 }
}

pub fn bent_bars() -> RcBentBars {
    RcBentBars { area: 0.000157, spacing: 0.10, angle_degrees: 45.0 }
}

pub fn materials() -> RcMaterials {
    RcMaterials {
        concrete_design_strength: 14.17e6,
        steel_design_strength: 391.3e6,
        steel_elastic_modulus: 200.0e9,
        concrete_yield_strain: 0.002,
        concrete_ultimate_strain: 0.0035,
        steel_ultimate_strain: Some(0.01),
    }
}

pub fn stirrups() -> RcShearReinforcement {
    RcShearReinforcement {
        area: 0.000157,
        spacing: 0.10,
        angle_degrees: 90.0,
        cot_theta: 1.0,
        strut_strength_factor: 0.5,
        bent_bars: None,
        stirrup_diameter: 0.008,
        stirrup_legs_x: 2,
        stirrup_legs_y: 2,
    }
}
