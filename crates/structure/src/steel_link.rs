// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rotation and overstrength homogeneity checks for eccentric-bracing links and concentric diagonals in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{Answer, NormPlugin, SteelLinkLimits};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SteelLinkKind {
    Short,
    Intermediate,
    Long,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SteelLinkRotationInput {
    pub length: f64,
    pub plastic_moment_capacity: f64,
    pub plastic_shear_capacity: f64,
    pub end_moment_ratio: f64,
    pub rotation_demand: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelLinkRotationCheck {
    pub kind: SteelLinkKind,
    pub short_length: f64,
    pub long_length: f64,
    pub demand: f64,
    pub limit: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

/// The lesser over the greater of the two end moments, in size: a link bent to and fro has them of opposite sign.
pub(crate) fn end_moment_ratio(moments: [f64; 2]) -> f64 {
    let [one, other] = moments.map(f64::abs);
    let greater = one.max(other);
    if greater > 1.0e-12 { one.min(other) / greater } else { 0.0 }
}

pub fn check_steel_link_rotation(input: &SteelLinkRotationInput, norm: &dyn NormPlugin) -> Result<SteelLinkRotationCheck, AnalysisError> {
    if !input.length.is_finite()
        || input.length <= 0.0
        || !input.plastic_moment_capacity.is_finite()
        || input.plastic_moment_capacity <= 0.0
        || !input.plastic_shear_capacity.is_finite()
        || input.plastic_shear_capacity <= 0.0
        || !input.end_moment_ratio.is_finite()
        || !(-1.0..=1.0).contains(&input.end_moment_ratio)
        || !input.rotation_demand.is_finite()
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let capacity_ratio = input.plastic_moment_capacity / input.plastic_shear_capacity;
    let SteelLinkLimits { short_length, long_length, rotation: limit } = norm.steel_link_limits(input.length, capacity_ratio, input.end_moment_ratio)?;
    let kind = if input.length <= short_length {
        SteelLinkKind::Short
    } else if input.length >= long_length {
        SteelLinkKind::Long
    } else {
        SteelLinkKind::Intermediate
    };
    let demand = input.rotation_demand.abs();
    let utilization = demand / limit;

    Ok(SteelLinkRotationCheck { kind, short_length, long_length, demand, limit, utilization, satisfied: utilization <= 1.0 })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelLinkHomogeneityCheck {
    pub minimum: f64,
    pub maximum: f64,
    pub ratio: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_steel_link_homogeneity(overstrength_factors: &[f64], norm: &dyn NormPlugin) -> Result<SteelLinkHomogeneityCheck, AnalysisError> {
    homogeneity(overstrength_factors, || norm.steel_link_spread())
}

/// Of the diagonals of a concentric bracing.
pub fn check_steel_brace_homogeneity(overstrength_factors: &[f64], norm: &dyn NormPlugin) -> Result<SteelLinkHomogeneityCheck, AnalysisError> {
    homogeneity(overstrength_factors, || norm.dissipative_brace_spread())
}

fn homogeneity(overstrength_factors: &[f64], greatest: impl Fn() -> Answer<f64>) -> Result<SteelLinkHomogeneityCheck, AnalysisError> {
    if overstrength_factors.is_empty() || !overstrength_factors.iter().all(|factor| factor.is_finite() && *factor > 0.0) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let minimum = overstrength_factors.iter().copied().fold(f64::INFINITY, f64::min);
    let maximum = overstrength_factors.iter().copied().fold(0.0_f64, f64::max);
    let ratio = maximum / minimum;
    let greatest = greatest()?;
    let utilization = ratio / greatest;

    Ok(SteelLinkHomogeneityCheck { minimum, maximum, ratio, utilization, satisfied: ratio <= greatest })
}
