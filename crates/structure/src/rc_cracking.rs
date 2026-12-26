// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reinforced-concrete crack spacing, width and environmental SLS checks in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{
    ChoiceId, NormPlugin, RcBondType, RcCrackCombination, RcCrackDemand, RcCrackLimit, RcCrackVerdict, RcCrackWidth, RcCrackedTie, RcReinforcementSensitivity,
    RcStrainDistribution,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RcEnvironment {
    #[default]
    Ordinary,
    Aggressive,
    VeryAggressive,
}

impl RcEnvironment {
    /// The id the module of the code knows it by.
    pub fn id(self) -> ChoiceId {
        match self {
            Self::Ordinary => "Ordinary",
            Self::Aggressive => "Aggressive",
            Self::VeryAggressive => "VeryAggressive",
        }
        .into()
    }
}

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcCrackingInput {
    pub width: f64,
    pub height: f64,
    pub effective_depth: f64,
    pub neutral_axis: f64,
    pub reinforcement_area: f64,
    pub cover: f64,
    pub bar_diameter: f64,
    pub steel_stress: f64,
    pub steel_elastic_modulus: f64,
    pub concrete_mean_tensile_strength: f64,
    /// Of the moduli of steel and concrete; in a report zero is that of the code.
    pub modular_ratio: f64,
    pub concrete_tensile_stress: f64,
}

impl Default for RcCrackingInput {
    fn default() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
            effective_depth: 0.0,
            neutral_axis: 0.0,
            reinforcement_area: 0.0,
            cover: 0.0,
            bar_diameter: 0.0,
            steel_stress: 0.0,
            steel_elastic_modulus: 0.0,
            concrete_mean_tensile_strength: 0.0,
            modular_ratio: 0.0,
            concrete_tensile_stress: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcCrackingCheck {
    pub effective_concrete_height: f64,
    pub effective_concrete_area: f64,
    pub effective_reinforcement_ratio: f64,
    pub maximum_crack_spacing: f64,
    pub strain_difference: f64,
    pub crack_width: f64,
    pub limit: RcCrackLimit,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_cracking(
    input: &RcCrackingInput,
    bond: RcBondType,
    distribution: RcStrainDistribution,
    environment: RcEnvironment,
    sensitivity: RcReinforcementSensitivity,
    combination: RcCrackCombination,
    norm: &dyn NormPlugin,
) -> Result<RcCrackingCheck, AnalysisError> {
    validate_cracking_input(input)?;
    let effective_concrete_height = norm.concrete_effective_tension_depth(input.height, input.effective_depth, input.neutral_axis)?;
    check_cracking_with_area(input, bond, distribution, environment, sensitivity, combination, effective_concrete_height, norm)
}

pub fn check_rc_pure_tension_cracking(
    input: &RcCrackingInput,
    bond: RcBondType,
    environment: RcEnvironment,
    sensitivity: RcReinforcementSensitivity,
    combination: RcCrackCombination,
    norm: &dyn NormPlugin,
) -> Result<RcCrackingCheck, AnalysisError> {
    let normalized = RcCrackingInput { effective_depth: input.height * 0.5, neutral_axis: input.height * 0.5, ..*input };
    validate_cracking_input(&normalized)?;
    check_cracking_with_area(&normalized, bond, RcStrainDistribution::PureTension, environment, sensitivity, combination, normalized.height, norm)
}

fn validate_cracking_input(input: &RcCrackingInput) -> Result<(), AnalysisError> {
    let valid = input.width.is_finite()
        && input.width > 0.0
        && input.height.is_finite()
        && input.height > 0.0
        && input.effective_depth.is_finite()
        && input.effective_depth > 0.0
        && input.effective_depth <= input.height
        && input.neutral_axis.is_finite()
        && input.neutral_axis > 0.0
        && input.neutral_axis < input.height
        && input.reinforcement_area.is_finite()
        && input.reinforcement_area > 0.0
        && input.cover.is_finite()
        && input.cover >= 0.0
        && input.bar_diameter.is_finite()
        && input.bar_diameter > 0.0
        && input.steel_stress.is_finite()
        && input.steel_stress >= 0.0
        && input.steel_elastic_modulus.is_finite()
        && input.steel_elastic_modulus > 0.0
        && input.concrete_mean_tensile_strength.is_finite()
        && input.concrete_mean_tensile_strength > 0.0
        && input.modular_ratio.is_finite()
        && input.modular_ratio > 0.0
        && input.concrete_tensile_stress.is_finite();
    if valid { Ok(()) } else { Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 }) }
}

fn check_cracking_with_area(
    input: &RcCrackingInput,
    bond: RcBondType,
    distribution: RcStrainDistribution,
    environment: RcEnvironment,
    sensitivity: RcReinforcementSensitivity,
    combination: RcCrackCombination,
    effective_concrete_height: f64,
    norm: &dyn NormPlugin,
) -> Result<RcCrackingCheck, AnalysisError> {
    let effective_concrete_area = input.width * effective_concrete_height;
    let effective_reinforcement_ratio = input.reinforcement_area / effective_concrete_area;
    let RcCrackWidth { maximum_spacing: maximum_crack_spacing, strain_difference, width: crack_width } = norm.concrete_crack_width(&RcCrackedTie {
        cover: input.cover,
        bar_diameter: input.bar_diameter,
        effective_ratio: effective_reinforcement_ratio,
        steel_stress: input.steel_stress,
        steel_elastic_modulus: input.steel_elastic_modulus,
        concrete_mean_tensile_strength: input.concrete_mean_tensile_strength,
        modular_ratio: input.modular_ratio,
        bond,
        distribution,
    })?;
    let RcCrackVerdict { limit, utilization, satisfied } = norm.concrete_crack_verdict(&RcCrackDemand {
        width: crack_width,
        concrete_tensile_stress: input.concrete_tensile_stress,
        concrete_mean_tensile_strength: input.concrete_mean_tensile_strength,
        environment: environment.id(),
        sensitivity,
        combination,
    })?;
    Ok(RcCrackingCheck {
        effective_concrete_height,
        effective_concrete_area,
        effective_reinforcement_ratio,
        maximum_crack_spacing,
        strain_difference,
        crack_width,
        limit,
        utilization,
        satisfied,
    })
}
