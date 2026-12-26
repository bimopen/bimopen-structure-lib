// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the core asks of a code for masonry walls.

use crate::{BilinearRule, ChoiceId, DriftLimitKind, SeismicLimitState};
use serde::{Deserialize, Serialize};

/// Strengths of a wall and the vertical force on the area that resists the shear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryShear {
    /// The strengths are mean values, of an existing masonry or of a nonlinear analysis; characteristic ones otherwise.
    pub mean: bool,
    /// Without vertical load.
    pub shear_strength: f64,
    pub compression_strength: f64,
    /// Of the blocks, when it is known.
    pub block_strength: Option<f64>,
    pub axial_compression: f64,
    pub area: f64,
}

/// The end of a spandrel in an existing wall, whose blocks go on into the pier beside it. Design strengths.
#[derive(Clone, Debug, PartialEq)]
pub struct MasonryInterlocking {
    /// Type of the masonry, by the ids of the code.
    pub masonry: ChoiceId,
    /// Of the blocks, in compression.
    pub block_strength: f64,
    /// Without vertical stress, along the joints.
    pub shear_strength: f64,
    /// Height of a block over its least overlap with those of the next course.
    pub ratio: f64,
    /// Mean vertical stress of the piers beside the spandrel.
    pub pier_stress: f64,
}

/// Strength of a masonry in tension along its courses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryTension {
    pub strength: f64,
    /// It is lost where it is passed; if not, it stays while the joints slide.
    pub brittle: bool,
}

/// A panel of an existing masonry that may crack along its diagonal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryDiagonal {
    /// Design value without normal stress.
    pub shear_strength: f64,
    /// Of the section, along the shear.
    pub length: f64,
    pub thickness: f64,
    /// Between the end sections.
    pub height: f64,
    /// Mean normal stress, compression positive.
    pub normal_stress: f64,
}

/// The same in a regular masonry, whose cracks go down the joints or through the blocks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryStepped {
    /// With the strength of the joints without normal stress.
    pub panel: MasonryDiagonal,
    /// Of the blocks, in compression: design value.
    pub block_strength: f64,
    /// Height of a block over its least overlap with those of the next course.
    pub ratio: f64,
}

/// How a pier or a spandrel gives way in its plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MasonryMechanism {
    Bending,
    Sliding,
    DiagonalCracking,
}

/// An end of a pier or of a spandrel, at the end of its strength.
#[derive(Clone, Debug, PartialEq)]
pub struct MasonryChord {
    /// Type of an existing masonry, by the ids of the code; none for a new one.
    pub masonry: Option<ChoiceId>,
    /// An existing masonry of modern hollow blocks.
    pub hollow_blocks: bool,
    /// With bars in it.
    pub reinforced: bool,
    /// Mean compression over the compressive strength.
    pub stress_ratio: f64,
    pub mechanism: MasonryMechanism,
    pub spandrel: bool,
    /// A spandrel with an element in tension beside it.
    pub tied: bool,
}

/// What stands under a spandrel, with a good hold in the masonry at both ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MasonryLintel {
    ConcreteOrSteel,
    Timber,
    Arch,
}

/// What a cracked spandrel keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryResidual {
    /// Of its greatest shear.
    pub share: f64,
    /// Rotation of the chord up to which it lasts.
    pub rotation: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryEccentricities {
    pub end: f64,
    pub middle: f64,
    /// The one of the check.
    pub design: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryWallLimits {
    pub slenderness: f64,
    /// Greatest eccentricity over the thickness.
    pub eccentricity: f64,
}

/// A load on `width` along the wall and `depth` across it, at `edge_distance` from the nearer end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryBearing {
    pub wall_length: f64,
    pub wall_height: f64,
    pub thickness: f64,
    pub width: f64,
    pub depth: f64,
    pub edge_distance: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryBearingEnhancement {
    /// At mid-height of the wall.
    pub spread_area: f64,
    /// Of the compression strength on the loaded area.
    pub factor: f64,
}

/// How the section of a reinforced masonry bends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryReinforcedSection {
    /// Depth of the uniform stress over that of the neutral axis.
    pub block_depth: f64,
    /// Greatest strains of the masonry and of the bars in tension.
    pub masonry_strain: f64,
    pub steel_strain: f64,
    /// Partial factor of the bars in a linear analysis.
    pub steel_factor: f64,
}

/// The bars of a wall of masonry, the same at its two edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryWallBars {
    pub length: f64,
    pub thickness: f64,
    /// Vertical bars at each edge, and from the edge to their centre.
    pub edge_area: f64,
    pub edge_distance: f64,
    /// Horizontal bars at each level, and the distance of the levels.
    pub shear_area: f64,
    pub shear_spacing: f64,
}

/// A wall with horizontal bars. The strengths are those of the analysis, mean or design ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryReinforcedShear {
    /// From the edge in compression to the vertical bars in tension.
    pub depth: f64,
    pub thickness: f64,
    /// Of the masonry in shear under the vertical load; zero where it is pulled.
    pub shear_strength: f64,
    pub compression_strength: f64,
    /// Of the bars at each level, and the distance of the levels.
    pub steel_area: f64,
    pub spacing: f64,
    pub steel_strength: f64,
}

/// How the walls of a building of masonry are built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MasonrySystem {
    Ordinary,
    Reinforced,
    Confined,
    /// Of an existing building, however it is built.
    Existing,
}

/// A masonry of an existing building.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExistingMasonry {
    /// One of `masonry_types`, where it is given.
    pub masonry: Option<ChoiceId>,
    /// Told of modern hollow blocks.
    pub hollow_blocks: bool,
}

/// Another structure that resists the earthquake with walls of masonry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryBeside {
    /// The masonry is of an existing building.
    pub existing: bool,
    /// It is the one storey that stands over the masonry.
    pub above: bool,
    /// q of the analysis along x and y.
    pub behaviour: [f64; 2],
}

/// The behaviour factor that a project declares for a building of masonry.
#[derive(Clone, Debug, PartialEq)]
pub struct MasonryBehaviour {
    /// Those of its walls, each once.
    pub systems: Vec<MasonrySystem>,
    /// Those of the walls of an existing building, each once.
    pub existing: Vec<ExistingMasonry>,
    /// Whether the building is designed by capacity.
    pub capacity_design: bool,
    pub regular_plan: bool,
    /// Without αu/α1 and the regularity in elevation.
    pub q0: f64,
    /// αu/α1.
    pub overstrength_ratio: f64,
}

/// How the capacity curve of a building of masonry is read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryCurveRule {
    pub bilinear: BilinearRule,
    /// The strength that all the piers of a storey have reached counts from this share of the greatest base shear.
    pub piers_share: f64,
}

/// The capacity curve of a building of masonry, by displacements of its control point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryCurve {
    pub existing: bool,
    pub limit_state: SeismicLimitState,
    /// What stands in the storeys, and whether every wall has its bars: for the drift.
    pub infill: DriftLimitKind,
    pub reinforced: bool,
    /// Where the curve ends.
    pub ultimate: f64,
    /// Elastic limit of the equivalent bilinear curve.
    pub elastic: f64,
    /// Where the base shear is the greatest.
    pub greatest: f64,
    /// Where all the piers of a storey in a wall have reached their strength.
    pub piers: Option<f64>,
}

/// What a limit state admits on that curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryCurveLimit {
    pub displacement: f64,
    /// Greatest elastic force over the strength, q*.
    pub reduction: Option<f64>,
    /// Greatest drift of a storey over its height, that bounds the displacement too.
    pub drift: Option<f64>,
}
