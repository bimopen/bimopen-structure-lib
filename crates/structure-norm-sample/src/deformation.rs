// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Deflections and settlements of the sample code, invented.

use crate::SampleCode;
use bimopen_structure_norm_api::{Answer, DeformationRules};

impl DeformationRules for SampleCode {
    fn cantilever_deflection_span(&self, length: f64) -> Answer<f64> {
        Ok(3.0 * length)
    }

    fn foundation_settlement_growth(&self, _: f64) -> Answer<f64> {
        Ok(1.0)
    }
}
