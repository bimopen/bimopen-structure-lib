// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a code writes of deflections and settlements, whatever the material.

use crate::{Answer, Refusal};

pub trait DeformationRules {
    /// The span to which the limits of a deflection refer, for a cantilever of this length.
    fn cantilever_deflection_span(&self, length: f64) -> Answer<f64> {
        let _ = length;
        Err(Refusal::not_covered("deflection of cantilevers"))
    }

    /// What the settlement of the layers has grown in these years, as a share of it.
    fn foundation_settlement_growth(&self, years: f64) -> Answer<f64> {
        let _ = years;
        Err(Refusal::not_covered("settlement of foundations in time"))
    }
}
