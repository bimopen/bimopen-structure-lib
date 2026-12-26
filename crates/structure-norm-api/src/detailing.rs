// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reinforcement of concrete members as laid, and the limits a code of practice puts on it.

use crate::{ChoiceId, Clause};
use serde::{Deserialize, Serialize};

/// What a limit is put on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RcDetailRule {
    BeamTensionMinimum,
    BeamTensionMaximum,
    BeamCompressionMaximum,
    BeamStirrupArea,
    BeamStirrupSpacing,
    BeamCompressedBarTies,
    ColumnBarDiameter,
    ColumnBarSpacing,
    ColumnMinimum,
    ColumnMaximum,
    ColumnStirrupSpacing,
    ColumnStirrupDiameter,
    SeismicBeamWidth,
    SeismicBeamWidthRatio,
    SeismicBeamTopBars,
    SeismicBeamBottomBars,
    SeismicBeamTensionMinimum,
    SeismicBeamTensionMaximum,
    SeismicBeamCompressionMinimum,
    SeismicBeamStirrupSpacing,
    SeismicBeamStirrupDiameter,
    SeismicBeamFirstStirrup,
    SeismicFlatBeamWidth,
    SeismicBeamJointBars,
    SeismicColumnSide,
    SeismicColumnBarSpacing,
    SeismicColumnMinimum,
    SeismicColumnMaximum,
    SeismicColumnTiedBarSpacing,
    SeismicColumnStirrupDiameter,
    SeismicColumnStirrupSpacing,
    SeismicColumnConfinement,
    SeismicColumnDuctility,
    SeismicWallThickness,
    SeismicWallVerticalMinimum,
    SeismicWallHorizontalMinimum,
    SeismicWallBarDiameter,
    SeismicWallBarSpacing,
    SeismicWallFaces,
    SeismicWallTies,
    SeismicWallDuctility,
    ConcreteJacketThickness,
    MasonryHorizontalMinimum,
    MasonryHorizontalMaximum,
    MasonryHorizontalSpacing,
    MasonryVerticalMinimum,
    MasonryVerticalMaximum,
    MasonryVerticalSpacing,
    MasonryEdgeBars,
}

/// One limit and what the member has; both in SI units, or ratios and counts.
#[derive(Clone, Debug, PartialEq)]
pub struct RcDetailCheck {
    pub rule: RcDetailRule,
    pub clause: Clause,
    pub provided: f64,
    pub limit: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

/// Rounding left by sums of bars and products of lengths, relative to the limit.
const ROUNDING: f64 = 1.0e-9;

impl RcDetailCheck {
    pub fn at_least(rule: RcDetailRule, clause: Clause, provided: f64, limit: f64) -> Self {
        let utilization = if limit <= 0.0 {
            0.0
        } else if provided > 0.0 {
            limit / provided
        } else {
            f64::INFINITY
        };
        Self { rule, clause, provided, limit, utilization, satisfied: utilization <= 1.0 + ROUNDING }
    }

    pub fn at_most(rule: RcDetailRule, clause: Clause, provided: f64, limit: f64) -> Self {
        let utilization = if provided <= 0.0 {
            0.0
        } else if limit > 0.0 {
            provided / limit
        } else {
            f64::INFINITY
        };
        Self { rule, clause, provided, limit, utilization, satisfied: utilization <= 1.0 + ROUNDING }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcBars {
    pub count: u32,
    pub diameter: f64,
}

impl RcBars {
    pub fn area(&self) -> f64 {
        f64::from(self.count) * std::f64::consts::PI * self.diameter.powi(2) / 4.0
    }
}

/// Closed stirrups: total area of the legs that cross the section at one position. All zero when there are none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RcStirrups {
    pub area: f64,
    pub spacing: f64,
    pub diameter: f64,
}

impl RcStirrups {
    pub fn present(&self) -> bool {
        self.area > 0.0 && self.spacing > 0.0
    }

    pub fn is_valid(&self) -> bool {
        [self.area, self.spacing, self.diameter].into_iter().all(|value| value.is_finite() && value >= 0.0)
    }
}

/// A member of a dissipative structure and whether the section lies in one of its dissipative zones.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RcSeismicZone {
    pub ductility_class: ChoiceId,
    pub dissipative_zone: bool,
}

/// The column a beam runs into or through.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcBeamJoint {
    /// Across the axis of the beam.
    pub column_width: f64,
    /// Along the axis of the beam.
    pub column_depth: f64,
    /// Design axial force of the column over Ac·fcd.
    pub normalized_axial: f64,
    /// The beam goes on beyond the column.
    pub interior: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcBeamDetailingInput {
    /// Width of the web.
    pub width: f64,
    pub height: f64,
    /// Mean width of the zone in tension; the web alone when a flange is compressed.
    pub tension_width: f64,
    pub effective_depth: f64,
    pub concrete_area: f64,
    pub concrete_tensile_strength: f64,
    pub steel_yield_strength: f64,
    pub top: Vec<RcBars>,
    pub bottom: Vec<RcBars>,
    /// Which face the design moment puts in tension.
    pub top_in_tension: bool,
    /// The bars in compression are counted in the bending resistance.
    pub compression_bars_counted: bool,
    pub stirrups: RcStirrups,
    pub seismic: Option<RcSeismicZone>,
    pub steel_design_strength: f64,
    /// As deep as the floor it carries: "trave a spessore di solaio".
    pub flat: bool,
    /// Due for flat beams and in the dissipative zone at a column.
    pub joint: Option<RcBeamJoint>,
    /// From the face of the column to the first stirrup; due in dissipative zones.
    pub first_stirrup: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcColumnDetailingInput {
    /// Lesser side of the section; the diameter of a round one.
    pub least_side: f64,
    pub concrete_area: f64,
    /// Design compression, positive.
    pub axial_compression: f64,
    pub longitudinal_design_strength: f64,
    pub stirrup_design_strength: f64,
    pub bars: Vec<RcBars>,
    /// Greatest distance between neighbouring bars along the perimeter.
    pub bar_spacing: f64,
    /// Greatest distance between consecutive bars held by a stirrup or a tie; only in dissipative zones.
    pub tied_bar_spacing: Option<f64>,
    /// ωwd, the mechanical ratio of the confining stirrups; only in dissipative zones.
    pub confinement_ratio: Option<f64>,
    pub stirrups: RcStirrups,
    pub seismic: Option<RcSeismicZone>,
    /// Primary columns alone have a least ωwd; the edges of primary walls count as primary.
    pub primary: bool,
    /// The dissipative zone is the one at the base of the building.
    pub base_zone: bool,
}

/// The two layers of web reinforcement of a wall, alike on its two faces.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcWallDetailingInput {
    pub thickness: f64,
    pub storey_clear_height: f64,
    /// The coupling beams carry inclined bars.
    pub inclined_coupling_bars: bool,
    /// The concrete strain exceeds 0.2% in the seismic combination.
    pub compressed_beyond_two_per_mille: bool,
    pub vertical_diameter: f64,
    pub vertical_spacing: f64,
    pub horizontal_diameter: f64,
    pub horizontal_spacing: f64,
    pub faces: u32,
    pub ties_per_square_metre: f64,
}

/// Where a bar lies in the pour of a member or of a slab.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcBarPlace {
    /// Depth of the section.
    pub height: f64,
    /// From the upper face to the centre of the bar.
    pub from_top: f64,
    /// Sine of the slope of the bar: 0 lying flat, 1 upright.
    pub slope: f64,
}

/// A ribbed bar to anchor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcAnchoredBar {
    pub diameter: f64,
    /// By `DetailingRules::bar_well_bonded`.
    pub well_bonded: bool,
    pub concrete_mean_tensile_strength: f64,
    pub concrete_safety_factor: f64,
    pub steel_design_strength: f64,
}

/// The lengths that anchor and lap a bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcAnchorage {
    /// Design bond stress (Pa).
    pub bond_stress: f64,
    /// For the bar at its design strength.
    pub basic: f64,
    /// Of a straight bar.
    pub straight: f64,
    /// Through a bend or hook, measured along the bar.
    pub bent: f64,
    /// Least straight end beyond a bend.
    pub bend_end: f64,
    /// With every bar lapped at the same section.
    pub lap: f64,
}

/// What the members and the joints of concrete without bars start from; the areas and the spacings are those of the least the code asks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcStartingBars {
    /// Diameters of the bars of a beam and of a column.
    pub beam_bar: f64,
    pub column_bar: f64,
    /// Bars of a face at least.
    pub least_bars: u32,
    pub stirrup: f64,
    /// Along each direction, in a member and in a joint.
    pub stirrup_legs: u32,
    /// What the spacing of the stirrups is rounded down to, outside the dissipative zones and in them; never under it.
    pub spacing_steps: [f64; 2],
}

/// How stirrups are laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcStirrupLayout {
    /// Straight end of their hooks, in diameters.
    pub hook_diameters: f64,
    /// Greatest distance of the first one from the face of the support.
    pub first: f64,
}
