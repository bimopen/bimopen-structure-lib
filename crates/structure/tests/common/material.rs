// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Complete material data, for tests that change one value at a time.
use bimopen_structure::*;

pub fn data() -> MaterialData {
    MaterialData {
        kind: MaterialKind::Steel,
        existing_material: true,
        confidence_factor_override: None,
        yield_strength: 235.0e6,
        ultimate_strength: 360.0e6,
        gamma_m0: 1.05,
        gamma_m1: 1.05,
        gamma_m2: 1.25,
        concrete_strength: 30.0e6,
        concrete_tensile_strength: 2.0e6,
        gamma_concrete: 1.5,
        gamma_rebar: 1.15,
        rebar_elastic_modulus: 200.0e9,
        timber_tension_strength: 14.0e6,
        timber_compression_strength: 16.0e6,
        timber_bending_strength: 24.0e6,
        timber_bending_strength_z: 24.0e6,
        timber_shear_strength: 4.0e6,
        timber_elastic_modulus_05: 9.4e9,
        timber_shear_modulus: None,
        timber_safety_factor: 1.5,
        masonry_compression_strength: 5.0e6,
        masonry_shear_strength: 0.3e6,
        masonry_block_strength: None,
        masonry_horizontal_strength: None,
        masonry_diagonal_strength: None,
        masonry_mean_compression_strength: None,
        masonry_mean_shear_strength: None,
        masonry_mean_horizontal_strength: None,
        masonry_safety_factor: 2.2,
        fibre_system: FibreSystem::default(),
        fibre_elastic_modulus: 230.0e9,
        fibre_environment_factor: 0.95,
        fibre_gamma: 1.5,
        fibre_gamma_delamination: 1.2,
        fibre_thickness: 0.00015,
        fibre_strength: 3000.0e6,
        fibre_strain: 0.015,
        frcm_conventional_limit: 1200.0e6,
        frcm_ultimate_stress: 2000.0e6,
    }
}
