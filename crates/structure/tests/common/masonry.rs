// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Complete inputs of the masonry checks, for tests that change one value at a time.
#![allow(dead_code)]
use bimopen_structure::{
    MasonryBearingSection, MasonryConcentratedLoad, MasonryCouplingBeamSection, MasonryFlexuralSection, MasonryInPlaneSection, MasonryMaterial, MasonrySection,
};

pub fn masonry_section() -> MasonrySection {
    MasonrySection { area: 0.40, thickness: 0.25, free_height: 3.0 }
}

pub fn masonry_material() -> MasonryMaterial {
    MasonryMaterial { compression_strength: 5.0e6, shear_strength: 0.3e6, safety_factor: 2.2, ..Default::default() }
}

pub fn masonry_flexural_section() -> MasonryFlexuralSection {
    MasonryFlexuralSection { area: 0.40, thickness: 0.25, free_height: 3.0, story_height: 3.0 }
}

pub fn masonry_in_plane_section() -> MasonryInPlaneSection {
    MasonryInPlaneSection { length: 1.60, thickness: 0.25 }
}

pub fn masonry_bearing_section() -> MasonryBearingSection {
    MasonryBearingSection { wall_length: 1.60, wall_height: 3.0, thickness: 0.25 }
}

pub fn masonry_concentrated_load() -> MasonryConcentratedLoad {
    MasonryConcentratedLoad { force: 100_000.0, width: 0.20, depth: 0.10, edge_distance: 1.0 }
}

pub fn masonry_coupling_beam_section() -> MasonryCouplingBeamSection {
    MasonryCouplingBeamSection { length: 1.60, thickness: 0.25, span: 1.20 }
}
