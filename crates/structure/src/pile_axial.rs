// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Axial capacity of a single pile from base, shaft and self-weight contributions in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::ChoiceId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PileAxialAction {
    Compression,
    Tension,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PileAxialInput {
    pub base_capacity: f64,
    pub shaft_capacity: f64,
    pub self_weight: f64,
    pub demand: f64,
    pub action: PileAxialAction,
}

/// How the pile is made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PileInstallation {
    Driven,
    #[default]
    Bored,
    ContinuousFlightAuger,
}

impl PileInstallation {
    /// Among `FoundationRules::pile_installations`.
    pub fn id(self) -> ChoiceId {
        match self {
            Self::Driven => "Driven",
            Self::Bored => "Bored",
            Self::ContinuousFlightAuger => "ContinuousFlightAuger",
        }
        .into()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PileAxialCheck {
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_pile_axial_capacity(input: &PileAxialInput) -> Result<PileAxialCheck, AnalysisError> {
    if !input.base_capacity.is_finite()
        || input.base_capacity < 0.0
        || !input.shaft_capacity.is_finite()
        || input.shaft_capacity < 0.0
        || !input.self_weight.is_finite()
        || input.self_weight < 0.0
        || !input.demand.is_finite()
        || input.demand < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let capacity = match input.action {
        PileAxialAction::Compression => input.base_capacity + input.shaft_capacity - input.self_weight,
        PileAxialAction::Tension => input.shaft_capacity + input.self_weight,
    };
    if !capacity.is_finite() || capacity < 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let utilization = if capacity > 0.0 {
        input.demand / capacity
    } else if input.demand == 0.0 {
        0.0
    } else {
        f64::INFINITY
    };

    Ok(PileAxialCheck { capacity, utilization, satisfied: input.demand <= capacity })
}
