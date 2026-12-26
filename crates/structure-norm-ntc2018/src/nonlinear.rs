// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Nonlinear static analysis: Circolare 7/2019 §C7.3.4.2 for the equivalent system.

use crate::Ntc2018;
use bimopen_structure_norm_api::{Answer, BilinearRule, EquivalentDemand, NonlinearRules};

impl NonlinearRules for Ntc2018 {
    /// §C7.3.4.2: through 0.6·F*bu, up to a loss of 15 %.
    fn bilinear_rule(&self) -> Answer<BilinearRule> {
        Ok(BilinearRule { secant_share: 0.6, residual_strength: 0.85 })
    }

    /// [C7.3.7] from TC on, [C7.3.8] before it.
    fn inelastic_displacement(&self, demand: &EquivalentDemand) -> Answer<f64> {
        let EquivalentDemand { elastic, reduction, period, corner_period } = *demand;
        Ok(if period >= corner_period || reduction <= 1.0 {
            elastic
        } else {
            (elastic / reduction * (1.0 + (reduction - 1.0) * corner_period / period)).max(elastic)
        })
    }

    /// §C7.3.4.2: a torsional mode longer than at least one of the main ones.
    fn adaptive_distribution_due(&self, torsional_period: f64, main_periods: [f64; 2]) -> Answer<bool> {
        Ok(torsional_period > main_periods[0].min(main_periods[1]))
    }
}
