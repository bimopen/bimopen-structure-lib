// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::{AnalysisError, DurabilityData, DurabilityEnvironment, EntityKind, ExposureClass};
use bimopen_structure_norm_api::{Answer, ChoiceId, NormPlugin};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DurabilityCheck {
    pub minimum_cover: f64,
    pub satisfied: bool,
}

/// The environment of the exposure class. Without an exact one the most severe class of the family is
/// assumed (carbonation XC4, chlorides XD3, sea water XS3), since the family alone spans two conditions.
pub fn environment_for_cracking(data: &DurabilityData, norm: &dyn NormPlugin) -> Answer<ChoiceId> {
    let class = data.exposure_class.unwrap_or(match data.environment {
        DurabilityEnvironment::NoRisk => ExposureClass::X0,
        DurabilityEnvironment::Carbonation => ExposureClass::XC4,
        DurabilityEnvironment::Chlorides => ExposureClass::XD3,
        DurabilityEnvironment::SeaWater => ExposureClass::XS3,
    });
    norm.exposure_environment(&class.id())
}

pub fn check_durability(data: &DurabilityData, cover: f64) -> Result<DurabilityCheck, AnalysisError> {
    if !data.minimum_cover.is_finite() || data.minimum_cover <= 0.0 || !cover.is_finite() || cover < 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Material, index: 0 });
    }
    Ok(DurabilityCheck { minimum_cover: data.minimum_cover, satisfied: cover >= data.minimum_cover })
}
