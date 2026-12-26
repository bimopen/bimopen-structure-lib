// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Broms lateral capacity of a pile in uniform cohesive soil in SI units: the least of its mechanisms, each from its equilibrium.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::PilePressure;
use serde::{Deserialize, Serialize};

/// What the structure does to the head of a pile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PileHead {
    /// Moves without turning.
    Restrained,
    /// Turns freely, under the force and the moment of the structure.
    Free,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PileBromsMechanism {
    /// No plastic hinge: the ground gives way along the whole pile.
    Short,
    /// One hinge, at the restrained head: the pile turns about it.
    Intermediate,
    /// A hinge in the ground, and one at the head if restrained.
    Long,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PileBromsCohesiveInput {
    pub undrained_shear_strength: f64,
    pub pressure: PilePressure,
    pub diameter: f64,
    /// In the ground.
    pub length: f64,
    pub plastic_moment: f64,
    pub head: PileHead,
    /// Moment over force at a free head; a restrained one does not read it.
    pub arm: f64,
    pub demand: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PileBromsCheck {
    pub short_capacity: f64,
    /// Of a restrained head only.
    pub intermediate_capacity: Option<f64>,
    pub long_capacity: f64,
    pub capacity: f64,
    pub mechanism: PileBromsMechanism,
    pub utilization: f64,
    pub satisfied: bool,
}

impl PileBromsCheck {
    /// The least capacity governs: each mechanism is an upper bound.
    pub(crate) fn of(short_capacity: f64, intermediate_capacity: Option<f64>, long_capacity: f64, demand: f64) -> Self {
        let mut governing = (short_capacity, PileBromsMechanism::Short);
        let others = [(intermediate_capacity, PileBromsMechanism::Intermediate), (Some(long_capacity), PileBromsMechanism::Long)];
        for (capacity, mechanism) in others {
            if let Some(capacity) = capacity.filter(|capacity| *capacity < governing.0) {
                governing = (capacity, mechanism);
            }
        }
        let (capacity, mechanism) = governing;
        let utilization = demand / capacity;
        Self { short_capacity, intermediate_capacity, long_capacity, capacity, mechanism, utilization, satisfied: utilization <= 1.0 }
    }
}

/// Whether all are positive, and the arm and the demand not negative.
pub(crate) fn broms_input_is_valid(positive: &[f64], arm: f64, demand: f64) -> bool {
    positive.iter().all(|value| value.is_finite() && *value > 0.0) && [arm, demand].iter().all(|value| value.is_finite() && *value >= 0.0)
}

/// The ground gives nothing down to 1.5 d and 9·cu·d below. The force H is balanced at the depth f under there, where the moment is the
/// greatest: H·(arm + 1.5 d + f/2) less that of the head.
pub fn check_pile_broms_cohesive(input: &PileBromsCohesiveInput) -> Result<PileBromsCheck, AnalysisError> {
    let PileBromsCohesiveInput {
        undrained_shear_strength,
        pressure: PilePressure { strength_factor, unloaded_diameters },
        diameter,
        length,
        plastic_moment,
        head,
        arm,
        demand,
    } = *input;
    let unloaded = unloaded_diameters * diameter;
    let loaded = length - unloaded;
    if !broms_input_is_valid(&[undrained_shear_strength, strength_factor, diameter, loaded, plastic_moment], arm, demand) || unloaded.is_nan() || unloaded < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let pressure = strength_factor * undrained_shear_strength * diameter;
    // The positive f of f²/2 + (arm + unloaded)·f = moment/pressure.
    let hinged_at = |arm: f64, moment: f64| {
        let arm = arm + unloaded;
        pressure * ((arm.powi(2) + 2.0 * moment / pressure).sqrt() - arm)
    };
    // Under f the ground pushes one way along half of the rest and the other way along the other half, which holds the moment
    // pressure·(loaded − f)²/4: f²/4 + (arm + unloaded + loaded/2)·f = head/pressure + loaded²/4.
    let turning = |arm: f64, moment: f64| {
        let arm = arm + unloaded + loaded / 2.0;
        2.0 * pressure * ((arm.powi(2) + moment / pressure + loaded.powi(2) / 4.0).sqrt() - arm)
    };
    Ok(match head {
        PileHead::Restrained => PileBromsCheck::of(pressure * loaded, Some(turning(0.0, plastic_moment)), hinged_at(0.0, 2.0 * plastic_moment), demand),
        PileHead::Free => PileBromsCheck::of(turning(arm, 0.0), None, hinged_at(arm, plastic_moment), demand),
    })
}
