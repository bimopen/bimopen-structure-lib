// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the core asks of a code for foundations.
use serde::{Deserialize, Serialize};

/// Of the bearing-capacity equation: overburden, cohesion and weight of the soil.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundationBearingFactors {
    pub nq: f64,
    pub nc: f64,
    pub n_gamma: f64,
}

/// An inclined load on the effective area of a footing; along the effective width, then along the length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InclinedFootingLoad {
    pub vertical: f64,
    /// Not both zero.
    pub horizontal: [f64; 2],
    pub sides: [f64; 2],
    pub cohesion: f64,
    pub friction_angle: f64,
    pub cohesion_factor: f64,
}

/// Of footings, and of the whole building on its base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundationResistanceFactors {
    /// Partial factor on the bearing resistance.
    pub bearing: f64,
    /// Partial factor on the resistance of the base to sliding.
    pub sliding: f64,
    /// Partial factor on the resistance of the lateral surfaces.
    pub lateral_surfaces: f64,
    /// Greatest share of the passive resistance.
    pub passive_share: f64,
    /// Least ratio of the stabilizing moment to the overturning one.
    pub overturning: f64,
}

/// Partial factors of a pile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PileResistanceFactors {
    pub base: f64,
    pub shaft_in_compression: f64,
    pub shaft_in_tension: f64,
}

/// Greatest pressure of the ground on a pile that is pushed across its axis.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PilePressure {
    /// Over the undrained cohesion, or over the passive pressure of Rankine.
    pub strength_factor: f64,
    /// Depth without pressure of a ground without friction, over the diameter.
    pub unloaded_diameters: f64,
}

/// From the resistances calculated on the investigated verticals to the characteristic one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PileCorrelationFactors {
    /// On the mean.
    pub mean: f64,
    /// On the least.
    pub least: f64,
}

/// Partial factors on the parameters of the soil, and on the variable actions that go with them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoilFactorSet {
    /// On the tangent of the angle of friction.
    pub friction: f64,
    pub cohesion: f64,
    pub variable_actions: f64,
}

/// Partial factors on the resistance of a pile, the one from load tests included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PileFactorSet {
    pub calculated: PileResistanceFactors,
    pub total_in_compression: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeotechnicalFactors {
    pub soil: [SoilFactorSet; 2],
    pub piles: [PileFactorSet; 4],
}
