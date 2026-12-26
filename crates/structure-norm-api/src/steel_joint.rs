// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the rules on bolted and welded steel joints take and give. SI units; `partial_factor` is that of joints unless said.

use serde::{Deserialize, Serialize};

/// Surroundings of a joint, for the largest distances of its holes. The exposed joint has the most limits, and stands when nothing is said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum JointExposure {
    #[default]
    Exposed,
    NotExposed,
    /// Steel resistant to corrosion.
    WeatheringSteel,
}

/// Distances between holes and from the edges, each pair along the force and across it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelHoleDistances {
    pub least_edge: [f64; 2],
    pub least_spacing: [f64; 2],
    /// Of staggered lines: between the lines, when the holes are at least the second value apart.
    pub staggered: [f64; 2],
    /// Infinite where there is no limit.
    pub greatest_edge: [f64; 2],
    pub greatest_spacing: f64,
    /// Along an inner line, staggered with its neighbours.
    pub greatest_inner_spacing: f64,
}

/// One plane of shear of a bolt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelBoltShear {
    pub ultimate_strength: f64,
    /// Ares.
    pub stressed_area: f64,
    /// Of the shank without thread.
    pub shank_area: f64,
    pub threads_in_plane: bool,
    pub partial_factor: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelBoltResistance {
    /// Share of the ultimate strength.
    pub factor: f64,
    pub resistance: f64,
}

/// A plate against the shank of a bolt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelBearing {
    /// e1 and e2: from the edge along the force and across it.
    pub edges: [f64; 2],
    /// p1 and p2, infinite without another bolt.
    pub spacings: [f64; 2],
    pub hole: f64,
    pub diameter: f64,
    pub thickness: f64,
    pub bolt_strength: f64,
    pub plate_strength: f64,
    pub partial_factor: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelBearingResistance {
    /// α.
    pub along: f64,
    /// k.
    pub across: f64,
    pub resistance: f64,
}

/// A group of bolts that tears its block out of the plate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelBlockTearing {
    /// Between the outer bolts, along the force and across it.
    pub gauges: [f64; 2],
    /// Stations of the bolts along the force and across it.
    pub stations: [u32; 2],
    /// From the last bolt to the edge along the force, the lesser of the two ends.
    pub edge: f64,
    pub hole: f64,
    pub thickness: f64,
    pub ultimate_strength: f64,
    pub yield_strength: f64,
    /// Of yielding and of joints.
    pub partial_factors: [f64; 2],
}

/// An area not above zero is a plate without the block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelBlockTearingResistance {
    pub tension_area: f64,
    pub shear_area: f64,
    pub resistance: f64,
}

/// An equivalent T-stub in tension with a bolt on each side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelTStub {
    /// Between the axes of the two bolts.
    pub gauge: f64,
    pub web_thickness: f64,
    pub edge_distance: f64,
    pub flange_thickness: f64,
    /// Of the first and of the second mode.
    pub effective_lengths: [f64; 2],
    pub yield_strength: f64,
    /// Of yielding.
    pub partial_factor: f64,
    /// Of the two bolts together.
    pub bolts: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelTStubResistance {
    /// m; not above zero is a bolt on the web.
    pub lever_arm: f64,
    /// n.
    pub edge_distance: f64,
    pub plastic_moments: [f64; 2],
    /// Yielding of the flange, of the flange with the bolts, failure of the bolts.
    pub modes: [f64; 3],
}

/// Of a bolt in shear and tension: it holds up to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelBoltInteraction {
    pub tension_ratio: f64,
    pub utilization: f64,
}
