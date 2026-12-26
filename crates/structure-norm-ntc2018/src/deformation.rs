// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018: deflections and settlements.

use crate::Ntc2018;
use bimopen_structure_norm_api::{Answer, DeformationRules, Refusal};

impl DeformationRules for Ntc2018 {
    /// Twice the overhang: §4.2.4.2.1 for steel, §4.4.7 for timber. For concrete the library takes the same.
    fn cantilever_deflection_span(&self, length: f64) -> Answer<f64> {
        Ok(2.0 * length)
    }

    /// §6.4.2.2 and Circolare §C6.4.2.2 ask for the settlement in time and write no formula. This one is a choice of the library:
    /// Schmertmann's creep, 0.2·log10(t/0.1), with t in years and not less than 0.1.
    fn foundation_settlement_growth(&self, years: f64) -> Answer<f64> {
        if years.is_nan() || years < 0.1 {
            return Err(Refusal::out_of_range("years after loading", years, [0.1, f64::INFINITY], "the creep chosen for NTC 2018 §6.4.2.2"));
        }
        Ok(0.2 * (years / 0.1).log10())
    }
}
