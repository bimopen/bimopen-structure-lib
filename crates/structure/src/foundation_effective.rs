// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Effective rectangular foundation dimensions under load eccentricity in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundationEffectiveInput {
    pub width: f64,
    pub length: f64,
    pub eccentricity_width: f64,
    pub eccentricity_length: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundationEffectiveDimensions {
    pub width: f64,
    pub length: f64,
    pub area: f64,
}

pub fn foundation_effective_dimensions(input: &FoundationEffectiveInput) -> Result<FoundationEffectiveDimensions, AnalysisError> {
    if !input.width.is_finite()
        || input.width <= 0.0
        || !input.length.is_finite()
        || input.length <= 0.0
        || !input.eccentricity_width.is_finite()
        || !input.eccentricity_length.is_finite()
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let width = input.width - 2.0 * input.eccentricity_width.abs();
    let length = input.length - 2.0 * input.eccentricity_length.abs();
    if width <= 0.0 || length <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    Ok(FoundationEffectiveDimensions { width, length, area: width * length })
}
