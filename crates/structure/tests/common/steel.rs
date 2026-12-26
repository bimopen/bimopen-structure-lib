// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Complete inputs of the steel checks, for tests that change one value at a time.
#![allow(dead_code)]
use bimopen_structure::{
    IPlateSection, PlasticSteelSection, SteelLateralTorsionalSection, SteelMaterial, SteelSection, SteelShearPanel, SteelStabilitySection,
};

pub fn steel_section() -> SteelSection {
    SteelSection { area: 0.01, iy: 2.0e-5, iz: 1.0e-5, depth_y: 0.20, depth_z: 0.30, shear_area: 0.006 }
}

pub fn steel_material() -> SteelMaterial {
    SteelMaterial { yield_strength: 235.0e6, safety_factor: 1.05 }
}

pub fn plastic_steel_section() -> PlasticSteelSection {
    PlasticSteelSection { area: 0.01, plastic_modulus_y: 3.0e-5, plastic_modulus_z: 2.0e-5, shear_area: 0.006 }
}

pub fn steel_stability_section() -> SteelStabilitySection {
    SteelStabilitySection { area: 0.01, radius_of_gyration: 0.05, elastic_modulus: 210.0e9 }
}

pub fn plate_section() -> IPlateSection {
    IPlateSection { flange_outstand: 0.08, flange_thickness: 0.012, web_clear_depth: 0.276, web_thickness: 0.008 }
}

pub fn steel_lateral_torsional_section() -> SteelLateralTorsionalSection {
    SteelLateralTorsionalSection { section_modulus: 2.0e-5, i_or_h_profile: false }
}

pub fn steel_shear_panel() -> SteelShearPanel {
    SteelShearPanel {
        web_height: 0.30,
        web_thickness: 0.005,
        panel_width: 0.60,
        flange_width: 0.15,
        flange_thickness: 0.010,
        flange_area_top: 0.0015,
        flange_area_bottom: 0.0015,
        elastic_modulus: 210.0e9,
        poisson: 0.30,
        buckling_coefficient: 5.34,
        eta: 1.0,
        rigid_support: false,
        stiffened: false,
        longitudinal_stiffener_count: 0,
        longitudinal_inertia: 0.0,
        flange_moment_characteristic: 70_000.0,
    }
}
