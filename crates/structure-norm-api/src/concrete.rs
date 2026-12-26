// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the core asks of a code for reinforced concrete.

use crate::{ChoiceId, Clause};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RcServiceCombination {
    #[default]
    Characteristic,
    QuasiPermanent,
}

/// Shares of the characteristic strengths that the stresses in service may reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcServiceStressLimits {
    pub concrete: f64,
    /// None where the code sets no limit.
    pub steel: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RcBondType {
    #[default]
    HighBond,
    Plain,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RcStrainDistribution {
    #[default]
    Bending,
    PureTension,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RcReinforcementSensitivity {
    #[default]
    Sensitive,
    LessSensitive,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RcCrackCombination {
    #[default]
    Frequent,
    QuasiPermanent,
}

/// The bars in tension and the concrete around them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcCrackedTie {
    pub cover: f64,
    pub bar_diameter: f64,
    /// Bars over the concrete area effective in tension.
    pub effective_ratio: f64,
    pub steel_stress: f64,
    pub steel_elastic_modulus: f64,
    pub concrete_mean_tensile_strength: f64,
    pub modular_ratio: f64,
    pub bond: RcBondType,
    pub distribution: RcStrainDistribution,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcCrackWidth {
    pub maximum_spacing: f64,
    /// Mean strain of the steel less that of the concrete.
    pub strain_difference: f64,
    pub width: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcCrackDemand {
    pub width: f64,
    /// At the edge of the uncracked section.
    pub concrete_tensile_stress: f64,
    pub concrete_mean_tensile_strength: f64,
    /// One of `concrete_environments`.
    pub environment: ChoiceId,
    pub sensitivity: RcReinforcementSensitivity,
    pub combination: RcCrackCombination,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RcCrackLimit {
    Width(f64),
    Decompression,
    CrackFormation,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcCrackVerdict {
    pub limit: RcCrackLimit,
    pub utilization: f64,
    pub satisfied: bool,
}

/// The truss that carries the shear of a member with stirrups.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcTruss {
    /// Over the effective depth.
    pub lever_arm: f64,
    /// Least and greatest cotangent of the angle of the struts.
    pub cot_theta: [f64; 2],
    /// Of the struts of a member that gives none.
    pub proposed_cot_theta: f64,
    /// Share of the strength of the concrete left to the struts, for a member that gives none.
    pub strut_strength_factor: f64,
    /// Greatest share of the shear on bent bars.
    pub bent_bar_share: f64,
    /// Lever arm of a round section, over its effective depth.
    pub round_lever_arm: f64,
}

/// A rectangular section, or the part of one, without bars for the shear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcShearWithoutBars {
    pub width: f64,
    pub height: f64,
    pub effective_depth: f64,
    /// Of the bars in tension.
    pub reinforcement_area: f64,
    pub concrete_characteristic_strength: f64,
    pub concrete_design_strength: f64,
    /// MPa.
    pub concrete_design_tensile_strength: f64,
    pub concrete_safety_factor: f64,
    pub axial_compression: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcShearWithoutBarsResistance {
    pub size_factor: f64,
    pub reinforcement_ratio: f64,
    /// As it counts, MPa.
    pub compression_stress: f64,
    pub capacity: f64,
    pub minimum_capacity: f64,
}

/// A member of an existing building under cyclic loads; strengths are those of the check.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcCyclicShear {
    pub height: f64,
    pub area: f64,
    pub neutral_axis_depth: f64,
    pub shear_span: f64,
    pub longitudinal_ratio: f64,
    pub concrete_strength: f64,
    pub axial_compression: f64,
    /// Plastic part of the ductility demand.
    pub plastic_ductility: f64,
    /// Of the stirrups.
    pub transverse_capacity: f64,
    pub primary: bool,
}

/// What a clause gives when what is printed is read otherwise: only to warn.
#[derive(Clone, Debug, PartialEq)]
pub struct RcOtherReading {
    pub clause: Clause,
    pub capacity: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcCyclicShearResistance {
    pub axial: f64,
    pub concrete: f64,
    /// Of the parts of concrete and stirrups.
    pub ductility_factor: f64,
    pub safety_factor: f64,
    pub capacity: f64,
    /// Only where the code has a doubtful print that counts.
    pub other_reading: Option<RcOtherReading>,
}

/// A slab over an interior column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcPunchingSection {
    /// The sides of the column.
    pub column: [f64; 2],
    pub effective_depth: f64,
    /// Of the bars in tension, along the two directions.
    pub reinforcement_ratios: [f64; 2],
    pub average_compression: f64,
    pub concrete_characteristic_strength: f64,
    pub concrete_design_strength: f64,
    pub concrete_safety_factor: f64,
}

/// Stresses on a perimeter times the effective depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcPunchingFaceResistance {
    pub perimeter: f64,
    pub capacity: f64,
    /// Of the force, for the moment that comes with it.
    pub eccentricity_factor: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcPunchingResistance {
    pub perimeter: f64,
    pub size_factor: f64,
    pub reinforcement_ratio: f64,
    pub capacity: f64,
    pub minimum_capacity: f64,
    pub eccentricity_factor: f64,
}

/// How bars across the thickness add to the resistance of the concrete.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcPunchingBars {
    /// Of the resistance of the concrete alone.
    pub concrete_share: f64,
    /// Rows of bars that work, for each effective depth over their spacing.
    pub row_factor: f64,
    /// That the bars reach.
    pub steel_strength: f64,
}

/// A compressed column and its bending in one plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcSlenderColumn {
    pub effective_length: f64,
    /// Effective length over the radius of gyration of the concrete.
    pub slenderness: f64,
    /// Between the floors.
    pub height: f64,
    pub effective_depth: f64,
    pub axial_compression: f64,
    /// Over the design resistance of the concrete.
    pub normalized_axial: f64,
    /// Design resistance of the bars over that of the concrete.
    pub mechanical_ratio: f64,
    pub steel_yield_strain: f64,
    pub concrete_characteristic_strength: f64,
    pub effective_creep_ratio: f64,
    /// Of the first order, with their signs.
    pub end_moments: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcSecondOrder {
    pub slenderness_limit: f64,
    pub required: bool,
    /// Of the curvature, for the axial force and for the creep.
    pub axial_factor: f64,
    pub creep_factor: f64,
    pub curvature: f64,
    pub equivalent_first_order_moment: f64,
    pub imperfection_moment: f64,
    pub second_order_moment: f64,
    pub design_moment: f64,
}

/// A beam-column joint of an existing building, without stirrups.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcExistingJoint {
    pub concrete_tensile_strength: f64,
    pub concrete_strength: f64,
    /// Of the column, over the concrete strength.
    pub normalized_axial: f64,
    /// Of the horizontal bars across the joint.
    pub normal_stress: f64,
}

/// Shares of an action that may move from one element to the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcRedistributionLimits {
    pub walls: f64,
    pub coupling_beams: f64,
}
