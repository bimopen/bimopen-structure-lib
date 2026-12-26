// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Size factor for solid and glued-laminated timber in SI units.

use crate::{
    AnalysisError, EntityKind, LoadDuration, TimberBeamCheck, TimberBeamSection, TimberCheck, TimberColumnType, TimberCombinedCheck, TimberCombinedDemand,
    TimberCombinedSection, TimberDemand, TimberMaterial, TimberSection, TimberSectionShape, TimberServiceClass, check_timber_beam_stability,
    check_timber_combined, check_timber_section,
};
use bimopen_structure_norm_api::{NormPlugin, TimberStressRatios};

pub fn timber_size_factor(depth: f64, kind: TimberColumnType, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    if !depth.is_finite() || depth <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    Ok(norm.timber_size_factor(depth, kind)?)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimberBeamSizeCheck {
    pub base: TimberBeamCheck,
    pub size_factor: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_timber_beam_stability_with_size_factor(
    section: &TimberBeamSection,
    material: &TimberMaterial,
    service: TimberServiceClass,
    duration: LoadDuration,
    effective_length: f64,
    moment: f64,
    kind: TimberColumnType,
    norm: &dyn NormPlugin,
) -> Result<TimberBeamSizeCheck, AnalysisError> {
    let base = check_timber_beam_stability(section, material, service, duration, effective_length, moment, norm)?;
    let size_factor = timber_size_factor(section.depth, kind, norm)?;
    let capacity = base.capacity * size_factor;
    let utilization = moment.abs() / capacity;
    Ok(TimberBeamSizeCheck { base, size_factor, capacity, utilization, satisfied: utilization <= 1.0 })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimberSectionSizeCheck {
    pub base: TimberCheck,
    pub size_factor: f64,
    pub moment_capacity: f64,
    pub moment_utilization: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_timber_section_with_size_factor(
    section: &TimberSection,
    material: &TimberMaterial,
    service: TimberServiceClass,
    duration: LoadDuration,
    demand: TimberDemand,
    depth: f64,
    kind: TimberColumnType,
    norm: &dyn NormPlugin,
) -> Result<TimberSectionSizeCheck, AnalysisError> {
    let base = check_timber_section(section, material, service, duration, demand, norm)?;
    let size_factor = timber_size_factor(depth, kind, norm)?;
    let moment_capacity = base.moment_capacity * size_factor;
    let moment_utilization = demand.moment.abs() / moment_capacity;
    let utilization = base.tension_utilization.max(base.compression_utilization).max(moment_utilization);
    Ok(TimberSectionSizeCheck { base, size_factor, moment_capacity, moment_utilization, utilization, satisfied: utilization <= 1.0 })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimberCombinedSizeCheck {
    pub base: TimberCombinedCheck,
    /// On the strength about y, then about z.
    pub size_factor: f64,
    pub size_factor_z: f64,
    pub moment_utilization_y: f64,
    pub moment_utilization_z: f64,
    pub interaction_y: f64,
    pub interaction_z: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

/// The size factor is that of the depth in the plane of each moment: `depth` for the one about y; about z the
/// width, 6Wz/A in a rectangle, the diameter in a circle and unknown (kh = 1) in other shapes.
pub fn check_timber_combined_with_size_factor(
    section: &TimberCombinedSection,
    material: &TimberMaterial,
    service: TimberServiceClass,
    duration: LoadDuration,
    shape: TimberSectionShape,
    demand: TimberCombinedDemand,
    depth: f64,
    kind: TimberColumnType,
    norm: &dyn NormPlugin,
) -> Result<TimberCombinedSizeCheck, AnalysisError> {
    let base = check_timber_combined(section, material, service, duration, shape, demand, norm)?;
    let size_factor = timber_size_factor(depth, kind, norm)?;
    let size_factor_z = match shape {
        TimberSectionShape::Rectangular => timber_size_factor(6.0 * section.section_modulus_z / section.area, kind, norm)?,
        TimberSectionShape::Circular => size_factor,
        TimberSectionShape::Other => 1.0,
    };
    let moment_utilization_y = base.moment_utilization_y / size_factor;
    let moment_utilization_z = base.moment_utilization_z / size_factor_z;
    let ratios = TimberStressRatios { axial: base.axial_utilization.copysign(demand.axial), bending: [moment_utilization_y, moment_utilization_z] };
    let [interaction_y, interaction_z] = norm.timber_interaction(ratios, shape)?.expressions;
    let utilization = interaction_y.max(interaction_z);
    Ok(TimberCombinedSizeCheck {
        base,
        size_factor,
        size_factor_z,
        moment_utilization_y,
        moment_utilization_z,
        interaction_y,
        interaction_z,
        utilization,
        satisfied: utilization <= 1.0,
    })
}
