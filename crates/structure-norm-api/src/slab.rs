// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the core asks of a code for slabs and walls of reinforced concrete with a mesh of two directions, per metre of width and in SI
//! units. The core has checked that the sizes, areas and strengths are positive; a face without bars has no area.

use crate::{Answer, Refusal};

/// Design moments along the two directions of the mesh: positive for the bars of the lower face, negative for those of the upper one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlabMoments {
    pub bottom: [f64; 2],
    pub top: [f64; 2],
}

/// The part of a slab without bars on the face in tension.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlabPlainSection {
    pub thickness: f64,
    pub concrete_design_strength: f64,
    pub axial_compression: f64,
}

/// The bars of the face in tension over a column: two crossed layers of one diameter, the first at the cover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlabPunchedMesh {
    pub thickness: f64,
    pub cover: f64,
    pub diameter: f64,
    /// Per metre, along the two directions.
    pub area: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlabPunchedDepth {
    pub effective_depth: f64,
    /// ρl.
    pub reinforcement_ratios: [f64; 2],
}

pub trait SlabRules {
    /// The moments that the bars resist, from mx, my and mxy along the mesh, positive when they pull the lower face.
    fn slab_design_moments(&self, moments: [f64; 3]) -> Answer<SlabMoments> {
        let _ = moments;
        Err(Refusal::not_covered("design moments of a slab with twisting moment"))
    }

    /// The axial forces along the mesh that stand for nx, ny and nxy, positive in tension.
    fn slab_design_membrane(&self, forces: [f64; 3]) -> Answer<[f64; 2]> {
        let _ = forces;
        Err(Refusal::not_covered("design forces of a slab with shear in its plane"))
    }

    /// Resistance to a moment that pulls a face without bars.
    fn slab_plain_moment(&self, section: &SlabPlainSection) -> Answer<f64> {
        let _ = section;
        Err(Refusal::not_covered("bending of a slab without bars in tension"))
    }

    /// The diameter that stands for different bars in the check of cracks, from the sums of their areas and perimeters.
    fn slab_equivalent_diameter(&self, area: f64, perimeter: f64) -> Answer<f64> {
        let _ = (area, perimeter);
        Err(Refusal::not_covered("cracks of a slab with different bars"))
    }

    fn slab_punched_depth(&self, mesh: &SlabPunchedMesh) -> Answer<SlabPunchedDepth> {
        let _ = mesh;
        Err(Refusal::not_covered("depth of a slab for punching"))
    }

    /// The width of slab whose bars count for the punching of a column with a side.
    fn slab_punched_width(&self, side: f64, effective_depth: f64) -> Answer<f64> {
        let _ = (side, effective_depth);
        Err(Refusal::not_covered("bars that count for punching"))
    }
}
