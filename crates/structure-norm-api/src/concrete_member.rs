// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the checks of a concrete member take from the code to read its section, in SI units.

use crate::{Answer, Refusal, SeismicLimitState};

/// The vertical bars between the two edges of a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallWebRows {
    pub greatest_spacing: f64,
    pub greatest_diameter: f64,
}

/// The end section of an existing beam or column without diagonal bars, the strengths being means over the confidence factor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChordSection {
    /// Moment over shear.
    pub shear_span: f64,
    /// Side of the section in the plane of bending.
    pub height: f64,
    pub concrete_area: f64,
    pub axial_compression: f64,
    pub concrete_strength: f64,
    pub steel_strength: f64,
    pub stirrup_strength: f64,
    pub tension_area: f64,
    pub compression_area: f64,
    /// Of the stirrups in the plane of bending, over the width.
    pub transverse_ratio: f64,
    /// Share of the core that the stirrups confine.
    pub confined_share: f64,
    pub bar_diameter: f64,
    pub yield_curvature: f64,
    pub primary: bool,
    pub seismic_details: bool,
    pub smooth_bars: bool,
    /// Lap of the longitudinal bars from the end section.
    pub lap: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChordRotations {
    pub yielding: f64,
    pub ultimate: f64,
}

pub trait ConcreteMemberRules {
    /// Modulus of the steel over that of the concrete, for one check of the stresses in service whatever the time.
    fn concrete_modular_ratio(&self) -> Answer<f64> {
        Err(Refusal::not_covered("modular ratio of reinforced concrete in service"))
    }

    /// The ratio that the width of the cracks takes, from the modulus of the steel and the mean secant one of the concrete.
    fn crack_modular_ratio(&self, steel_modulus: f64, concrete_modulus: f64) -> Answer<f64> {
        let _ = (steel_modulus, concrete_modulus);
        Err(Refusal::not_covered("modular ratio of the cracks of reinforced concrete"))
    }

    /// Ultimate rotation from the curvature of the end section at its greatest strains, `yielding` being the rotation at yield.
    fn chord_rotation_by_curvature(&self, section: &ChordSection, yielding: f64, ultimate_curvature: f64) -> Answer<f64> {
        let _ = (section, yielding, ultimate_curvature);
        Err(Refusal::not_covered("chord rotations from the ultimate curvature"))
    }

    fn chord_rotations(&self, section: &ChordSection) -> Answer<ChordRotations> {
        let _ = section;
        Err(Refusal::not_covered("chord rotations of existing concrete members"))
    }

    /// The greatest rotation at a limit state.
    fn chord_rotation_limit(&self, rotations: ChordRotations, limit_state: SeismicLimitState) -> Answer<f64> {
        let _ = (rotations, limit_state);
        Err(Refusal::not_covered("chord rotations of existing concrete members"))
    }

    /// Share of a rectangular core that its stirrups confine; the core is measured between their centrelines and `tied_distances`
    /// are those between consecutive tied bars, all round.
    fn confined_share(&self, core: [f64; 2], tied_distances: &[f64], spacing: f64) -> Answer<f64> {
        let _ = (core, tied_distances, spacing);
        Err(Refusal::not_covered("confinement of concrete"))
    }

    /// Of a round core.
    fn round_confined_share(&self, diameter: f64, spacing: f64, spiral: bool) -> Answer<f64> {
        let _ = (diameter, spacing, spiral);
        Err(Refusal::not_covered("confinement of concrete"))
    }

    /// Length of the confined edge at each end of a wall.
    fn wall_edge_length(&self, length: f64, thickness: f64) -> Answer<f64> {
        let _ = (length, thickness);
        Err(Refusal::not_covered("edges of concrete walls"))
    }

    fn wall_web_rows(&self, thickness: f64) -> Answer<WallWebRows> {
        let _ = thickness;
        Err(Refusal::not_covered("vertical bars of concrete walls"))
    }

    /// How far up goes the straight line that covers the bending of the analysis, `None` where the analysis itself is the demand;
    /// `storeys` is their number and `storey_height` that of the lowest.
    fn wall_bending_shift(&self, height: f64, length: f64, storeys: u32, storey_height: f64) -> Answer<Option<f64>> {
        let _ = (height, length, storeys, storey_height);
        Err(Refusal::not_covered("bending of concrete walls along their height"))
    }
}
