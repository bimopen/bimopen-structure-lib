// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bending of sections with a composite glued on, polymer (CNR-DT 200 R1/2013) or mortar (CNR-DT 215/2018): plane
//! sections, perfect bond, no composite in compression.

use crate::InvalidSection;
use crate::rc::{RcDemand, RcMaterials, RectangularRcSection, capacity, validate};
use crate::rc_polygon::root;

fn positive(values: &[f64]) -> Result<(), InvalidSection> {
    if values.iter().all(|value| value.is_finite() && *value > 0.0) { Ok(()) } else { Err(InvalidSection) }
}

/// A composite on the tension side of a section.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompositeLayer {
    pub elastic_modulus: f64,
    pub area: f64,
    /// From the compressed edge.
    pub depth: f64,
    /// εfd.
    pub design_strain: f64,
    /// ε0, the strain of the concrete there when the composite was glued.
    pub initial_strain: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrengthenedBendingCheck {
    pub neutral_axis: f64,
    pub composite_strain: f64,
    pub concrete_strain: f64,
    /// The composite reaches its design strain before the concrete its own.
    pub composite_governs: bool,
    /// About the middle of the height, at the given axial force.
    pub moment: f64,
}

/// Bending resistance of a rectangular section with a composite on the tension side: plane sections, perfect bond
/// (CNR-DT 200 R1/2013 §4.2.2.3 and CNR-DT 215/2018 §5.1.1).
pub fn strengthened_bending_resistance(
    section: &RectangularRcSection,
    materials: &RcMaterials,
    layer: &CompositeLayer,
    axial_compression: f64,
) -> Result<StrengthenedBendingCheck, InvalidSection> {
    validate(section, materials, RcDemand { axial_compression, moment: 0.0 })?;
    positive(&[layer.elastic_modulus, layer.area, layer.depth, layer.design_strain])?;
    if !(layer.initial_strain.is_finite() && layer.initial_strain >= 0.0) || layer.depth < section.height / 2.0 {
        return Err(InvalidSection);
    }
    let limit = layer.design_strain + layer.initial_strain;
    let state = |x: f64| {
        let below = layer.depth - x;
        let composite_governs = limit * x <= materials.concrete_ultimate_strain * below;
        let curvature = if composite_governs { limit / below } else { materials.concrete_ultimate_strain / x };
        // With a deep neutral axis the face can be less strained than when the composite was glued.
        let strain = (curvature * below - layer.initial_strain).max(0.0);
        let own = capacity(section, materials, -curvature * x, curvature);
        let pull = layer.elastic_modulus * strain * layer.area;
        let moment = own.moment + pull * (layer.depth - section.height / 2.0);
        (composite_governs, curvature * x, strain, own.axial_compression - pull, moment)
    };
    let excess = |x: f64| state(x).3 - axial_compression;
    let (low, high) = (1.0e-6 * layer.depth, (1.0 - 1.0e-9) * layer.depth);
    let (least, greatest) = (excess(low), excess(high));
    if least > 0.0 || greatest < 0.0 {
        return Err(InvalidSection);
    }
    let scale = materials.concrete_design_strength * section.width * section.height;
    let neutral_axis = root((low, least), (high, greatest), scale, excess);
    let (composite_governs, concrete_strain, composite_strain, _, moment) = state(neutral_axis);
    Ok(StrengthenedBendingCheck { neutral_axis, composite_strain, concrete_strain, composite_governs, moment })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WallStress {
    /// Constant over a share of the depth of the neutral axis: 0.85·fmd over 0.6 to 0.8.
    Block { stress: f64, share: f64 },
    /// Linear up to the strength at a strain, then constant.
    ElasticPlastic { strength: f64, strain: f64 },
}

/// Composite spread between two distances from the compressed edge; at one distance when they are equal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompositeBand {
    pub from: f64,
    pub to: f64,
    /// Of the fibres on both faces.
    pub area: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StrengthenedWall {
    /// Height of the section in the plane of bending.
    pub depth: f64,
    pub width: f64,
    pub stress: WallStress,
    /// εmu, 0.0035 without tests.
    pub ultimate_strain: f64,
    pub bands: Vec<CompositeBand>,
    pub composite_modulus: f64,
    /// εfd.
    pub composite_strain: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrengthenedWallCheck {
    pub neutral_axis: f64,
    pub masonry_strain: f64,
    /// Of the band farthest from the compressed edge.
    pub composite_strain: f64,
    pub composite_governs: bool,
    /// Resultant in the masonry; over the compressed area it is the mean stress σn of the shear strength.
    pub compression: f64,
    /// About the middle of the section, at the given axial force.
    pub moment: f64,
}

impl StrengthenedWall {
    /// Resultant of the masonry and its moment about the middle, for a neutral axis x and a strain at the edge.
    fn masonry(&self, x: f64, top: f64) -> (f64, f64) {
        let inside = x.min(self.depth);
        let part = |from: f64, to: f64, start: f64, end: f64| {
            let force = self.width * (to - from) * (start + end) / 2.0;
            let centre = from + (to - from) * if start + end > 0.0 { (start + 2.0 * end) / (3.0 * (start + end)) } else { 0.5 };
            (force, force * (self.depth / 2.0 - centre))
        };
        match self.stress {
            WallStress::Block { stress, share } => part(0.0, (share * x).min(self.depth), stress, stress),
            WallStress::ElasticPlastic { strength, strain } => {
                let at = |y: f64| strength * (top * (1.0 - y / x) / strain).clamp(0.0, 1.0);
                let flat = (x * (1.0 - strain / top)).clamp(0.0, inside);
                let (upper, lower) = (part(0.0, flat, strength, strength), part(flat, inside, at(flat), at(inside)));
                (upper.0 + lower.0, upper.1 + lower.1)
            }
        }
    }

    /// Resultant of the composite in tension and its moment about the middle, for a curvature.
    fn composite(&self, x: f64, curvature: f64) -> (f64, f64) {
        let (mut force, mut moment) = (0.0, 0.0);
        for band in &self.bands {
            let from = band.from.max(x);
            if band.to <= x {
                continue;
            }
            let (near, far) = (from - x, band.to - x);
            let area = if band.to > band.from { band.area * (band.to - from) / (band.to - band.from) } else { band.area };
            let pull = self.composite_modulus * curvature * area * (near + far) / 2.0;
            let centre = from + (band.to - from) * (near + 2.0 * far) / (3.0 * (near + far));
            force += pull;
            moment += pull * (centre - self.depth / 2.0);
        }
        (force, moment)
    }

    /// Resistance at an axial compression, the masonry or the composite at its limit.
    pub fn resistance(&self, axial_compression: f64) -> Result<StrengthenedWallCheck, InvalidSection> {
        positive(&[self.depth, self.width, self.ultimate_strain])?;
        let reach = match self.stress {
            WallStress::Block { stress, share } => {
                positive(&[stress, share])?;
                if share > 1.0 {
                    return Err(InvalidSection);
                }
                self.depth / share
            }
            WallStress::ElasticPlastic { strength, strain } => {
                positive(&[strength, strain, self.ultimate_strain - strain])?;
                self.depth / (1.0 - strain / self.ultimate_strain)
            }
        };
        if !self.bands.is_empty() {
            positive(&[self.composite_modulus, self.composite_strain])?;
        }
        let fits = |band: &CompositeBand| band.from.is_finite() && band.from >= 0.0 && band.from <= band.to && band.to <= self.depth * (1.0 + 1.0e-12);
        if !self.bands.iter().all(|band| fits(band) && positive(&[band.to, band.area]).is_ok()) || !(axial_compression.is_finite() && axial_compression >= 0.0)
        {
            return Err(InvalidSection);
        }
        let far = self.bands.iter().map(|band| band.to).fold(0.0, f64::max);
        let state = |x: f64| {
            let composite_governs = far > x && self.composite_strain * x < self.ultimate_strain * (far - x);
            let curvature = if composite_governs { self.composite_strain / (far - x) } else { self.ultimate_strain / x };
            let ((push, own), (pull, added)) = (self.masonry(x, curvature * x), self.composite(x, curvature));
            (composite_governs, curvature, push, push - pull, own + added)
        };
        let excess = |x: f64| state(x).3 - axial_compression;
        let (low, high) = (1.0e-9 * self.depth, reach);
        let (least, greatest) = (excess(low), excess(high));
        if least > 0.0 || greatest < 0.0 {
            return Err(InvalidSection);
        }
        let neutral_axis = root((low, least), (high, greatest), greatest - least, excess);
        let (composite_governs, curvature, compression, _, moment) = state(neutral_axis);
        Ok(StrengthenedWallCheck {
            neutral_axis,
            masonry_strain: curvature * neutral_axis,
            composite_strain: (curvature * (far - neutral_axis)).max(0.0),
            composite_governs,
            compression,
            moment,
        })
    }
}
