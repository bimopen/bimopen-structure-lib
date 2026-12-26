// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Strengths of a wall of reinforced masonry, for its hinges and for its linear checks.

use crate::{AnalysisError, EntityKind, MasonryMaterial};
use bimopen_structure_norm_api::{MasonryReinforcedShear, MasonryWallBars, NormPlugin};
use serde::{Deserialize, Serialize};

/// The bars of a new wall, the same at its two edges.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasonryReinforcementData {
    /// Vertical bars at each edge.
    pub edge_area: f64,
    /// From the edge to their centre.
    pub edge_distance: f64,
    /// Horizontal bars at each level.
    pub shear_area: f64,
    pub shear_spacing: f64,
    /// Mean yield strength of the bars, for the hinges.
    pub yield_strength: f64,
    /// Characteristic one, for the linear checks.
    pub characteristic_yield_strength: Option<f64>,
    /// From each face to the centre of the vertical bars, half of them near each; half of the thickness for those in the middle.
    pub face_distance: Option<f64>,
    pub elastic_modulus: f64,
}

/// A wall `length` × `thickness` with the strengths of an analysis, mean or design ones.
pub(crate) struct ReinforcedWall {
    pub length: f64,
    pub thickness: f64,
    /// Its strengths with their factor.
    pub masonry: MasonryMaterial,
    /// The same in tension and in compression.
    pub steel_strength: f64,
    pub bars: MasonryReinforcementData,
}

impl MasonryReinforcementData {
    pub(crate) fn in_wall(&self, [length, thickness]: [f64; 2]) -> MasonryWallBars {
        let Self { edge_area, edge_distance, shear_area, shear_spacing, .. } = *self;
        MasonryWallBars { length, thickness, edge_area, edge_distance, shear_area, shear_spacing }
    }
}

impl ReinforcedWall {
    /// With design strengths; none where that of the bars is not given.
    pub fn designed(
        [length, thickness]: [f64; 2],
        masonry: MasonryMaterial,
        bars: MasonryReinforcementData,
        norm: &dyn NormPlugin,
    ) -> Result<Option<Self>, AnalysisError> {
        let Some(strength) = bars.characteristic_yield_strength else { return Ok(None) };
        let steel_strength = strength / norm.masonry_reinforced_section()?.steel_factor;
        Self { length, thickness, masonry, steel_strength, bars }.valid().map(Some)
    }

    pub fn is_valid(&self) -> bool {
        let bars = &self.bars;
        let sizes = [bars.edge_area, bars.edge_distance, bars.shear_area, bars.shear_spacing, self.steel_strength, bars.elastic_modulus];
        sizes.into_iter().all(|value| value.is_finite() && value > 0.0) && bars.edge_distance <= self.length / 2.0
    }

    fn valid(self) -> Result<Self, AnalysisError> {
        if self.is_valid() { Ok(self) } else { Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 }) }
    }

    /// Its section bent out of its plane; none where the place of the bars in the thickness is not given.
    pub fn across(&self) -> Result<Option<Self>, AnalysisError> {
        let Self { length, thickness, masonry, steel_strength, bars } = *self;
        let Some(edge_distance) = bars.face_distance else { return Ok(None) };
        Self { length: thickness, thickness: length, masonry, steel_strength, bars: MasonryReinforcementData { edge_distance, ..bars } }.valid().map(Some)
    }

    /// From the edge in compression to the bars in tension.
    fn depth(&self) -> f64 {
        self.length - self.bars.edge_distance
    }

    /// The moment under this compression, None where the section cannot carry it.
    pub fn moment(&self, compression: f64, norm: &dyn NormPlugin) -> Result<Option<f64>, AnalysisError> {
        let rule = norm.masonry_reinforced_section()?;
        let stress = norm.masonry_stress_block()? * self.masonry.compression_strength / self.masonry.safety_factor;
        let (bars, depth) = (&self.bars, self.depth());
        // Axial force and moment with the neutral axis at `axis` from the edge in compression.
        let forces = |axis: f64| {
            let strain = if axis < depth { rule.masonry_strain.min(rule.steel_strain * axis / (depth - axis)) } else { rule.masonry_strain };
            let steel = |distance: f64| {
                let stress = bars.elastic_modulus * strain * (axis - distance) / axis;
                bars.edge_area * stress.clamp(-self.steel_strength, self.steel_strength)
            };
            let block = (rule.block_depth * axis).min(self.length);
            let [masonry, near, far] = [stress * self.thickness * block, steel(bars.edge_distance), steel(depth)];
            (masonry + near + far, masonry * (self.length - block) / 2.0 + (near - far) * (self.length / 2.0 - bars.edge_distance))
        };
        let (mut low, mut high) = (1.0e-9 * self.length, 100.0 * self.length);
        if !(forces(low).0 <= compression && compression <= forces(high).0) {
            return Ok(None);
        }
        for _ in 0..80 {
            let middle = (low + high) / 2.0;
            if forces(middle).0 < compression { low = middle } else { high = middle }
        }
        Ok(Some(forces(high).1))
    }

    /// Pulled, the masonry gives nothing: the text has its friction alone, under a load that presses.
    pub fn shear(&self, compression: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
        let Self { thickness, masonry, bars, .. } = *self;
        let depth = self.depth();
        let strength = if compression < 0.0 { 0.0 } else { crate::masonry::shear_strength(&masonry, compression, depth * thickness, norm)? };
        Ok(norm.masonry_reinforced_shear(&MasonryReinforcedShear {
            depth,
            thickness,
            shear_strength: strength / masonry.safety_factor,
            compression_strength: masonry.compression_strength / masonry.safety_factor,
            steel_area: bars.shear_area,
            spacing: bars.shear_spacing,
            steel_strength: self.steel_strength,
        })?)
    }

    /// The shear with which the first of the two ends has its bending resistance, times the overstrength, and no less than that of the analysis.
    /// `ends` have their compression and moment, whose ratio to the shear is that of the analysis.
    pub fn capacity_shear(&self, shear: f64, ends: [[f64; 2]; 2], overstrength: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
        let greatest = ends.iter().map(|[_, moment]| moment.abs()).fold(0.0, f64::max);
        if greatest <= 1.0e-9 * shear.abs() * self.length {
            return if shear == 0.0 { Ok(0.0) } else { Err(AnalysisError::BendingNotFound) };
        }
        let mut share = f64::INFINITY;
        for [compression, moment] in ends.into_iter().filter(|[_, moment]| moment.abs() > 1.0e-9 * greatest) {
            share = share.min(self.moment(compression, norm)?.unwrap_or(0.0) / moment.abs());
        }
        Ok(shear.abs() * (overstrength * share).max(1.0))
    }
}
