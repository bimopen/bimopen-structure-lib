// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Broms lateral capacity of a pile in uniform granular soil in SI units: the least of its mechanisms, each from its equilibrium.

use crate::pile_broms_cohesive::broms_input_is_valid;
use crate::{AnalysisError, EntityKind, PileBromsCheck, PileHead};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PileBromsGranularInput {
    pub passive_coefficient: f64,
    /// Greatest pressure over the passive one of Rankine.
    pub pressure_factor: f64,
    /// Effective.
    pub unit_weight: f64,
    pub diameter: f64,
    /// In the ground.
    pub length: f64,
    pub plastic_moment: f64,
    pub head: PileHead,
    /// Moment over force at a free head; a restrained one does not read it.
    pub arm: f64,
    pub demand: f64,
}

/// The ground gives 3·Kp·γ·d·z at the depth z. The force H is balanced at the depth f, where the moment is the greatest: H·(arm + 2f/3)
/// less that of the head. A pile that turns finds the reaction that is missing gathered at its foot.
pub fn check_pile_broms_granular(input: &PileBromsGranularInput) -> Result<PileBromsCheck, AnalysisError> {
    let PileBromsGranularInput { passive_coefficient, pressure_factor, unit_weight, diameter, length, plastic_moment, head, arm, demand } = *input;
    if !broms_input_is_valid(&[passive_coefficient, pressure_factor, unit_weight, diameter, length, plastic_moment], arm, demand) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let slope = pressure_factor * passive_coefficient * unit_weight * diameter;
    // Moments about the foot.
    let turning = |arm: f64, moment: f64| (moment + slope * length.powi(3) / 6.0) / (arm + length);
    let force = |depth: f64| slope * depth.powi(2) / 2.0;
    Ok(match head {
        PileHead::Restrained => {
            let hinge = (6.0 * plastic_moment / slope).cbrt();
            PileBromsCheck::of(force(length), Some(turning(0.0, plastic_moment)), force(hinge), demand)
        }
        PileHead::Free => {
            // slope·f²/2·(arm + 2f/3) = My has one positive root, no deeper than that without arm: there the function is convex.
            let mut hinge = (3.0 * plastic_moment / slope).cbrt();
            for _ in 0..100 {
                let excess = force(hinge) * (arm + 2.0 * hinge / 3.0) - plastic_moment;
                let step = excess / (slope * hinge * (arm + hinge));
                hinge -= step;
                if step.abs() <= 1.0e-14 * hinge {
                    break;
                }
            }
            PileBromsCheck::of(turning(arm, 0.0), None, force(hinge), demand)
        }
    })
}
