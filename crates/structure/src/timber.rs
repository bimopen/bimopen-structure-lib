// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Timber section resistance with service-class and load-duration factors in SI units.

use crate::{AnalysisError, EntityKind, MaterialData};
use bimopen_structure_norm_api::{ChoiceId, NormPlugin, Refusal, TimberColumnType, TimberInteraction, TimberReduction, TimberSectionShape, TimberStressRatios};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimberServiceClass {
    #[default]
    Class1,
    Class2,
    Class3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadDuration {
    #[default]
    Permanent,
    Long,
    Medium,
    Short,
    Instantaneous,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimberSection {
    pub area: f64,
    pub section_modulus: f64,
}

impl Default for TimberSection {
    fn default() -> Self {
        Self { area: 0.04, section_modulus: 0.0013333333333333333 }
    }
}

/// Zero means not given: the checks refuse it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TimberMaterial {
    pub tension_strength: f64,
    pub compression_strength: f64,
    pub bending_strength: f64,
    pub bending_strength_z: f64,
    pub shear_strength: f64,
    pub elastic_modulus_05: f64,
    pub safety_factor: f64,
}

impl TimberMaterial {
    /// The strengths and the partial factor that the project stores for a material.
    pub fn of(data: &MaterialData) -> Self {
        Self {
            tension_strength: data.timber_tension_strength,
            compression_strength: data.timber_compression_strength,
            bending_strength: data.timber_bending_strength,
            bending_strength_z: data.timber_bending_strength_z,
            shear_strength: data.timber_shear_strength,
            elastic_modulus_05: data.timber_elastic_modulus_05,
            safety_factor: data.timber_safety_factor,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TimberDemand {
    pub axial: f64,
    pub moment: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimberCheck {
    pub kmod: f64,
    pub tension_capacity: f64,
    pub compression_capacity: f64,
    pub moment_capacity: f64,
    pub tension_utilization: f64,
    pub compression_utilization: f64,
    pub moment_utilization: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

impl TimberServiceClass {
    /// Among `TimberRules::timber_service_classes`.
    pub fn id(self) -> ChoiceId {
        match self {
            Self::Class1 => "Class1",
            Self::Class2 => "Class2",
            Self::Class3 => "Class3",
        }
        .into()
    }
}

impl LoadDuration {
    /// Among `TimberRules::timber_load_durations`.
    pub fn id(self) -> ChoiceId {
        match self {
            Self::Permanent => "Permanent",
            Self::Long => "Long",
            Self::Medium => "Medium",
            Self::Short => "Short",
            Self::Instantaneous => "Instantaneous",
        }
        .into()
    }
}

pub fn check_timber_section(
    section: &TimberSection,
    material: &TimberMaterial,
    service: TimberServiceClass,
    duration: LoadDuration,
    demand: TimberDemand,
    norm: &dyn NormPlugin,
) -> Result<TimberCheck, AnalysisError> {
    let valid = section.area.is_finite()
        && section.area > 0.0
        && section.section_modulus.is_finite()
        && section.section_modulus > 0.0
        && material.tension_strength.is_finite()
        && material.tension_strength > 0.0
        && material.compression_strength.is_finite()
        && material.compression_strength > 0.0
        && material.bending_strength.is_finite()
        && material.bending_strength > 0.0
        && material.safety_factor.is_finite()
        && material.safety_factor > 0.0
        && demand.axial.is_finite()
        && demand.moment.is_finite();
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let kmod = norm.timber_strength_factor(&service.id(), &duration.id())?;
    let tension_capacity = kmod * material.tension_strength / material.safety_factor * section.area;
    let compression_capacity = kmod * material.compression_strength / material.safety_factor * section.area;
    let moment_capacity = kmod * material.bending_strength / material.safety_factor * section.section_modulus;
    let tension_utilization = demand.axial.max(0.0) / tension_capacity;
    let compression_utilization = (-demand.axial).max(0.0) / compression_capacity;
    let moment_utilization = demand.moment.abs() / moment_capacity;
    let utilization = tension_utilization.max(compression_utilization).max(moment_utilization);
    Ok(TimberCheck {
        kmod,
        tension_capacity,
        compression_capacity,
        moment_capacity,
        tension_utilization,
        compression_utilization,
        moment_utilization,
        utilization,
        satisfied: utilization <= 1.0,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimberCombinedSection {
    pub area: f64,
    pub section_modulus_y: f64,
    pub section_modulus_z: f64,
}

impl Default for TimberCombinedSection {
    fn default() -> Self {
        Self { area: 0.04, section_modulus_y: 0.0013333333333333333, section_modulus_z: 0.0013333333333333333 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TimberCombinedDemand {
    pub axial: f64,
    pub moment_y: f64,
    pub moment_z: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimberCombinedCheck {
    pub kmod: f64,
    pub bending_factor: f64,
    pub axial_utilization: f64,
    pub axial_interaction: f64,
    pub moment_utilization_y: f64,
    pub moment_utilization_z: f64,
    pub interaction_y: f64,
    pub interaction_z: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_timber_combined(
    section: &TimberCombinedSection,
    material: &TimberMaterial,
    service: TimberServiceClass,
    duration: LoadDuration,
    shape: TimberSectionShape,
    demand: TimberCombinedDemand,
    norm: &dyn NormPlugin,
) -> Result<TimberCombinedCheck, AnalysisError> {
    let valid = [section.area, section.section_modulus_y, section.section_modulus_z].into_iter().all(|value| value.is_finite() && value > 0.0)
        && [material.tension_strength, material.compression_strength, material.bending_strength, material.bending_strength_z, material.safety_factor]
            .into_iter()
            .all(|value| value.is_finite() && value > 0.0)
        && [demand.axial, demand.moment_y, demand.moment_z].into_iter().all(f64::is_finite);
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let kmod = norm.timber_strength_factor(&service.id(), &duration.id())?;
    let design_factor = kmod / material.safety_factor;
    let tension_strength = design_factor * material.tension_strength;
    let compression_strength = design_factor * material.compression_strength;
    let bending_strength_y = design_factor * material.bending_strength;
    let bending_strength_z = design_factor * material.bending_strength_z;
    let axial_utilization =
        if demand.axial >= 0.0 { demand.axial / section.area / tension_strength } else { -demand.axial / section.area / compression_strength };
    let moment_utilization_y = demand.moment_y.abs() / section.section_modulus_y / bending_strength_y;
    let moment_utilization_z = demand.moment_z.abs() / section.section_modulus_z / bending_strength_z;
    let ratios = TimberStressRatios { axial: axial_utilization.copysign(demand.axial), bending: [moment_utilization_y, moment_utilization_z] };
    let TimberInteraction { bending_factor, axial_term: axial_interaction, expressions: [interaction_y, interaction_z] } =
        norm.timber_interaction(ratios, shape)?;
    let utilization = interaction_y.max(interaction_z);
    Ok(TimberCombinedCheck {
        kmod,
        bending_factor,
        axial_utilization,
        axial_interaction,
        moment_utilization_y,
        moment_utilization_z,
        interaction_y,
        interaction_z,
        utilization,
        satisfied: utilization <= 1.0,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimberShearSection {
    pub shape: TimberSectionShape,
    pub width: f64,
    pub depth: f64,
}

impl Default for TimberShearSection {
    fn default() -> Self {
        Self { shape: TimberSectionShape::Rectangular, width: 0.20, depth: 0.20 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TimberShearDemand {
    pub shear_stress: f64,
    pub torsional_stress: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimberShearCheck {
    pub kmod: f64,
    pub shape_factor: f64,
    pub design_shear_strength: f64,
    pub shear_utilization: f64,
    pub torsion_utilization: f64,
    pub interaction: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_timber_shear_torsion(
    section: &TimberShearSection,
    material: &TimberMaterial,
    service: TimberServiceClass,
    duration: LoadDuration,
    demand: TimberShearDemand,
    norm: &dyn NormPlugin,
) -> Result<TimberShearCheck, AnalysisError> {
    let valid_material =
        material.shear_strength.is_finite() && material.shear_strength > 0.0 && material.safety_factor.is_finite() && material.safety_factor > 0.0;
    let valid_geometry = match section.shape {
        TimberSectionShape::Rectangular => section.width.is_finite() && section.width > 0.0 && section.depth.is_finite() && section.depth >= section.width,
        TimberSectionShape::Circular | TimberSectionShape::Other => true,
    };
    if !valid_material || !valid_geometry || ![demand.shear_stress, demand.torsional_stress].into_iter().all(f64::is_finite) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let kmod = norm.timber_strength_factor(&service.id(), &duration.id())?;
    let design_shear_strength = kmod * material.shear_strength / material.safety_factor;
    let shape_factor = norm.timber_torsion_factor(section.shape, section.width, section.depth)?;
    let shear_utilization = demand.shear_stress.abs() / design_shear_strength;
    let torsion_utilization = demand.torsional_stress.abs() / (shape_factor * design_shear_strength);
    let interaction = norm.timber_shear_torsion(shear_utilization, torsion_utilization)?;
    let utilization = shear_utilization.max(torsion_utilization).max(interaction);
    Ok(TimberShearCheck {
        kmod,
        shape_factor,
        design_shear_strength,
        shear_utilization,
        torsion_utilization,
        interaction,
        utilization,
        satisfied: utilization <= 1.0,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimberColumnSection {
    pub area: f64,
    pub radius_y: f64,
    pub radius_z: f64,
}

impl Default for TimberColumnSection {
    fn default() -> Self {
        Self { area: 0.04, radius_y: 0.06, radius_z: 0.06 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimberColumnCheck {
    pub kmod: f64,
    pub critical_stress_y: f64,
    pub critical_stress_z: f64,
    pub relative_slenderness_y: f64,
    pub relative_slenderness_z: f64,
    pub reduction_y: f64,
    pub reduction_z: f64,
    pub reduction_factor: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub required: bool,
    pub satisfied: bool,
}

pub fn check_timber_column(
    section: &TimberColumnSection,
    material: &TimberMaterial,
    service: TimberServiceClass,
    duration: LoadDuration,
    column_type: TimberColumnType,
    effective_lengths: [f64; 2],
    axial_compression: f64,
    norm: &dyn NormPlugin,
) -> Result<TimberColumnCheck, AnalysisError> {
    let valid = [section.area, section.radius_y, section.radius_z, material.compression_strength, material.elastic_modulus_05, material.safety_factor]
        .into_iter()
        .all(|value| value.is_finite() && value > 0.0)
        && effective_lengths.into_iter().all(|value| value.is_finite() && value > 0.0)
        && axial_compression.is_finite()
        && axial_compression >= 0.0;
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let (critical_stress_y, relative_slenderness_y, about_y) = column_axis(section.radius_y, effective_lengths[0], material, column_type, norm)?;
    let (critical_stress_z, relative_slenderness_z, about_z) = column_axis(section.radius_z, effective_lengths[1], material, column_type, norm)?;
    let (reduction_y, reduction_z) = (about_y.factor, about_z.factor);
    let reduction_factor = reduction_y.min(reduction_z);
    let kmod = norm.timber_strength_factor(&service.id(), &duration.id())?;
    let capacity = reduction_factor * kmod * material.compression_strength / material.safety_factor * section.area;
    let utilization = axial_compression / capacity;
    let required = about_y.required || about_z.required;
    Ok(TimberColumnCheck {
        kmod,
        critical_stress_y,
        critical_stress_z,
        relative_slenderness_y,
        relative_slenderness_z,
        reduction_y,
        reduction_z,
        reduction_factor,
        capacity,
        utilization,
        required,
        satisfied: utilization <= 1.0,
    })
}

/// Critical stress, relative slenderness and reduction about one axis.
fn column_axis(
    radius: f64,
    effective_length: f64,
    material: &TimberMaterial,
    kind: TimberColumnType,
    norm: &dyn NormPlugin,
) -> Result<(f64, f64, TimberReduction), AnalysisError> {
    let slenderness = effective_length / radius;
    let critical_stress = std::f64::consts::PI.powi(2) * material.elastic_modulus_05 / slenderness.powi(2);
    let relative_slenderness = (material.compression_strength / critical_stress).sqrt();
    Ok((critical_stress, relative_slenderness, norm.timber_column_reduction(relative_slenderness, kind)?))
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimberBeamSection {
    pub width: f64,
    pub depth: f64,
    pub section_modulus: f64,
}

impl Default for TimberBeamSection {
    fn default() -> Self {
        Self { width: 0.20, depth: 0.20, section_modulus: 0.0013333333333333333 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimberBeamCheck {
    pub kmod: f64,
    pub critical_stress: f64,
    pub relative_slenderness: f64,
    pub reduction_factor: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub required: bool,
    pub satisfied: bool,
}

pub fn check_timber_beam_stability(
    section: &TimberBeamSection,
    material: &TimberMaterial,
    service: TimberServiceClass,
    duration: LoadDuration,
    effective_length: f64,
    moment: f64,
    norm: &dyn NormPlugin,
) -> Result<TimberBeamCheck, AnalysisError> {
    let valid = [
        section.width,
        section.depth,
        section.section_modulus,
        material.bending_strength,
        material.elastic_modulus_05,
        material.safety_factor,
        effective_length,
    ]
    .into_iter()
    .all(|value| value.is_finite() && value > 0.0)
        && moment.is_finite();
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let critical_stress = norm.timber_beam_critical_stress(section.width, section.depth, material.elastic_modulus_05, effective_length)?;
    let relative_slenderness = (material.bending_strength / critical_stress).sqrt();
    let TimberReduction { factor: reduction_factor, required } = norm.timber_beam_reduction(relative_slenderness)?;
    let kmod = norm.timber_strength_factor(&service.id(), &duration.id())?;
    let capacity = reduction_factor * kmod * material.bending_strength / material.safety_factor * section.section_modulus;
    let utilization = moment.abs() / capacity;
    Ok(TimberBeamCheck { kmod, critical_stress, relative_slenderness, reduction_factor, capacity, utilization, required, satisfied: utilization <= 1.0 })
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimberServiceabilityInput {
    pub span: f64,
    pub permanent_deflection: f64,
    pub variable_deflection: f64,
    pub camber: f64,
    /// Span over the instantaneous, final and net final deflection; without them, those of the code.
    pub limit_ratios: Option<[f64; 3]>,
    /// ψ2 of the leading variable action, for its creep share in the final deflection: the check wants it.
    pub variable_psi2: Option<f64>,
}

impl Default for TimberServiceabilityInput {
    fn default() -> Self {
        Self { span: 6.0, permanent_deflection: 0.005, variable_deflection: 0.003, camber: 0.0, limit_ratios: None, variable_psi2: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimberServiceabilityCheck {
    pub kdef: f64,
    pub instantaneous_deflection: f64,
    pub final_deflection: f64,
    pub net_final_deflection: f64,
    pub instantaneous_limit: f64,
    pub final_limit: f64,
    pub net_final_limit: f64,
    pub instantaneous_utilization: f64,
    pub final_utilization: f64,
    pub net_final_utilization: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_timber_serviceability(
    input: &TimberServiceabilityInput,
    service: TimberServiceClass,
    norm: &dyn NormPlugin,
) -> Result<TimberServiceabilityCheck, AnalysisError> {
    let valid = input.span.is_finite()
        && input.span > 0.0
        && [input.permanent_deflection, input.variable_deflection, input.camber].into_iter().all(f64::is_finite)
        && input.variable_psi2.is_none_or(|psi2| (0.0..=1.0).contains(&psi2))
        && input.limit_ratios.into_iter().flatten().all(|value| value.is_finite() && value > 0.0);
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let psi2 = input.variable_psi2.ok_or_else(|| Refusal::missing("ψ2"))?;
    let kdef = norm.timber_creep_factor(&service.id())?;
    let [instantaneous_deflection, final_deflection, net_final_deflection] =
        norm.timber_deflections(input.permanent_deflection, input.variable_deflection, input.camber, psi2, kdef)?;
    let [instantaneous_ratio, final_ratio, net_final_ratio] = input.limit_ratios.map_or_else(|| norm.timber_deflection_limits(), Ok)?;
    let instantaneous_limit = input.span / instantaneous_ratio;
    let final_limit = input.span / final_ratio;
    let net_final_limit = input.span / net_final_ratio;
    let instantaneous_utilization = instantaneous_deflection.abs() / instantaneous_limit;
    let final_utilization = final_deflection.abs() / final_limit;
    let net_final_utilization = net_final_deflection.abs() / net_final_limit;
    let utilization = instantaneous_utilization.max(final_utilization).max(net_final_utilization);
    Ok(TimberServiceabilityCheck {
        kdef,
        instantaneous_deflection,
        final_deflection,
        net_final_deflection,
        instantaneous_limit,
        final_limit,
        net_final_limit,
        instantaneous_utilization,
        final_utilization,
        net_final_utilization,
        utilization,
        satisfied: utilization <= 1.0,
    })
}
