// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Nonlinear static analysis: the equivalent system of one degree of freedom and its demand. Metres and newtons.

use crate::{Answer, Refusal};

/// How a capacity curve becomes an elastic, perfectly plastic one of equal area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BilinearRule {
    /// The elastic branch crosses the curve at this share of its greatest force.
    pub secant_share: f64,
    /// The curve ends where this share of the greatest force is left.
    pub residual_strength: f64,
}

/// The equivalent system under an elastic spectrum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EquivalentDemand {
    /// Displacement of the elastic system of the same period.
    pub elastic: f64,
    /// q*, the elastic force over the strength.
    pub reduction: f64,
    /// T*
    pub period: f64,
    /// End of the constant acceleration, TC.
    pub corner_period: f64,
}

pub trait NonlinearRules {
    fn bilinear_rule(&self) -> Answer<BilinearRule> {
        Err(Refusal::not_covered("equivalent system of the nonlinear static analysis"))
    }

    /// The greatest displacement of the inelastic system.
    fn inelastic_displacement(&self, demand: &EquivalentDemand) -> Answer<f64> {
        let _ = demand;
        Err(Refusal::not_covered("displacement demand of the nonlinear static analysis"))
    }

    /// Whether the forces have to follow the yielding, from the longest torsional period and the main periods along x and y;
    /// infinite where there is none.
    fn adaptive_distribution_due(&self, torsional_period: f64, main_periods: [f64; 2]) -> Answer<bool> {
        let _ = (torsional_period, main_periods);
        Err(Refusal::not_covered("adaptive distribution of the nonlinear static analysis"))
    }
}
