// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Elastic point checks for steel sections in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{ChoiceId, NormPlugin, SteelLateralBuckling, SteelLongitudinalStiffeners, SteelPlate, SteelWebBuckling, SteelWebPanel};
use serde::{Deserialize, Serialize};

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SteelSection {
    pub area: f64,
    pub iy: f64,
    pub iz: f64,
    pub depth_y: f64,
    pub depth_z: f64,
    pub shear_area: f64,
}

impl Default for SteelSection {
    fn default() -> Self {
        Self { area: 0.0, iy: 0.0, iz: 0.0, depth_y: 0.0, depth_z: 0.0, shear_area: 0.0 }
    }
}

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SteelMaterial {
    pub yield_strength: f64,
    pub safety_factor: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SteelDemand {
    pub axial: f64,
    pub moment_y: f64,
    pub moment_z: f64,
    pub shear_y: f64,
    pub shear_z: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelCheck {
    pub design_strength: f64,
    pub maximum_normal_stress: f64,
    pub maximum_shear_stress: f64,
    pub equivalent_stress: f64,
    pub axial_utilization: f64,
    pub bending_utilization: f64,
    pub shear_utilization: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_steel_section(section: &SteelSection, material: &SteelMaterial, demand: SteelDemand, norm: &dyn NormPlugin) -> Result<SteelCheck, AnalysisError> {
    let valid = section.area.is_finite()
        && section.area > 0.0
        && section.iy.is_finite()
        && section.iy > 0.0
        && section.iz.is_finite()
        && section.iz > 0.0
        && section.depth_y.is_finite()
        && section.depth_y > 0.0
        && section.depth_z.is_finite()
        && section.depth_z > 0.0
        && section.shear_area.is_finite()
        && section.shear_area > 0.0
        && material.yield_strength.is_finite()
        && material.yield_strength > 0.0
        && material.safety_factor.is_finite()
        && material.safety_factor > 0.0
        && [demand.axial, demand.moment_y, demand.moment_z, demand.shear_y, demand.shear_z].into_iter().all(f64::is_finite);
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let bending_y = demand.moment_y.abs() * section.depth_z / (2.0 * section.iy);
    let bending_z = demand.moment_z.abs() * section.depth_y / (2.0 * section.iz);
    let shear = demand.shear_y.hypot(demand.shear_z) / section.shear_area;
    steel_elastic_check(material, demand.axial.abs() / section.area, bending_y + bending_z, shear, norm)
}

/// Von Mises point check from the greatest stresses of a section.
pub(crate) fn steel_elastic_check(
    material: &SteelMaterial,
    axial: f64,
    bending: f64,
    maximum_shear_stress: f64,
    norm: &dyn NormPlugin,
) -> Result<SteelCheck, AnalysisError> {
    let design_strength = material.yield_strength / material.safety_factor;
    let maximum_normal_stress = axial + bending;
    let equivalent_stress = norm.steel_equivalent_stress(maximum_normal_stress, maximum_shear_stress)?;
    let utilization = equivalent_stress / design_strength;
    Ok(SteelCheck {
        design_strength,
        maximum_normal_stress,
        maximum_shear_stress,
        equivalent_stress,
        axial_utilization: axial / design_strength,
        bending_utilization: bending / design_strength,
        shear_utilization: maximum_shear_stress / design_strength,
        utilization,
        satisfied: utilization <= 1.0,
    })
}

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlasticSteelSection {
    pub area: f64,
    pub plastic_modulus_y: f64,
    pub plastic_modulus_z: f64,
    pub shear_area: f64,
}

impl Default for PlasticSteelSection {
    fn default() -> Self {
        Self { area: 0.0, plastic_modulus_y: 0.0, plastic_modulus_z: 0.0, shear_area: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelPlasticCheck {
    pub axial_capacity: f64,
    pub moment_capacity_y: f64,
    pub moment_capacity_z: f64,
    pub shear_capacity: f64,
    pub reduced_moment_capacity_y: f64,
    pub reduced_moment_capacity_z: f64,
    pub shear_ratio: f64,
    pub interaction: f64,
    pub satisfied: bool,
}

pub fn check_steel_plastic(
    section: &PlasticSteelSection,
    material: &SteelMaterial,
    demand: SteelDemand,
    norm: &dyn NormPlugin,
) -> Result<SteelPlasticCheck, AnalysisError> {
    let valid = section.area.is_finite()
        && section.area > 0.0
        && section.plastic_modulus_y.is_finite()
        && section.plastic_modulus_y > 0.0
        && section.plastic_modulus_z.is_finite()
        && section.plastic_modulus_z > 0.0
        && section.shear_area.is_finite()
        && section.shear_area > 0.0
        && material.yield_strength.is_finite()
        && material.yield_strength > 0.0
        && material.safety_factor.is_finite()
        && material.safety_factor > 0.0
        && [demand.axial, demand.moment_y, demand.moment_z, demand.shear_y, demand.shear_z].into_iter().all(f64::is_finite);
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let shear_capacity = norm.steel_plate_shear(section.shear_area, material.yield_strength, material.safety_factor)?;
    steel_plastic_check(section, material, demand, shear_capacity, demand.shear_y.hypot(demand.shear_z) / shear_capacity, norm)
}

/// Plastic resistance of classes 1 and 2.
pub(crate) fn steel_plastic_check(
    section: &PlasticSteelSection,
    material: &SteelMaterial,
    demand: SteelDemand,
    shear_capacity: f64,
    shear_ratio: f64,
    norm: &dyn NormPlugin,
) -> Result<SteelPlasticCheck, AnalysisError> {
    let design_strength = material.yield_strength / material.safety_factor;
    let axial_capacity = design_strength * section.area;
    let moment_capacity_y = design_strength * section.plastic_modulus_y;
    let moment_capacity_z = design_strength * section.plastic_modulus_z;
    let left = norm.steel_moment_left_by_shear(shear_ratio)?;
    let reduced_moment_capacity_y = left * moment_capacity_y;
    let reduced_moment_capacity_z = left * moment_capacity_z;
    let bending = |moment: f64, capacity: f64| if moment == 0.0 { 0.0 } else { moment.abs() / capacity };
    let interaction = norm.steel_plastic_interaction(
        demand.axial.abs() / axial_capacity,
        [bending(demand.moment_y, reduced_moment_capacity_y), bending(demand.moment_z, reduced_moment_capacity_z)],
    )?;
    Ok(SteelPlasticCheck {
        axial_capacity,
        moment_capacity_y,
        moment_capacity_z,
        shear_capacity,
        reduced_moment_capacity_y,
        reduced_moment_capacity_z,
        shear_ratio,
        interaction,
        satisfied: interaction <= 1.0 && shear_ratio <= 1.0,
    })
}

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SteelStabilitySection {
    pub area: f64,
    pub radius_of_gyration: f64,
    pub elastic_modulus: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SteelBucklingCurve {
    #[default]
    A,
    B,
    C,
    D,
    /// a0.
    A0,
}

/// Among `SteelRules::steel_buckling_curves`.
impl From<SteelBucklingCurve> for ChoiceId {
    fn from(curve: SteelBucklingCurve) -> Self {
        match curve {
            SteelBucklingCurve::A0 => "A0",
            SteelBucklingCurve::A => "A",
            SteelBucklingCurve::B => "B",
            SteelBucklingCurve::C => "C",
            SteelBucklingCurve::D => "D",
        }
        .into()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelStabilityCheck {
    pub critical_load: f64,
    pub normalized_slenderness: f64,
    pub reduction_factor: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub required: bool,
    pub satisfied: bool,
}

pub fn check_steel_stability(
    section: &SteelStabilitySection,
    material: &SteelMaterial,
    curve: SteelBucklingCurve,
    effective_length: f64,
    axial_compression: f64,
    norm: &dyn NormPlugin,
) -> Result<SteelStabilityCheck, AnalysisError> {
    let valid = section.area.is_finite()
        && section.area > 0.0
        && section.radius_of_gyration.is_finite()
        && section.radius_of_gyration > 0.0
        && section.elastic_modulus.is_finite()
        && section.elastic_modulus > 0.0
        && material.yield_strength.is_finite()
        && material.yield_strength > 0.0
        && material.safety_factor.is_finite()
        && material.safety_factor > 0.0
        && effective_length.is_finite()
        && effective_length > 0.0
        && axial_compression.is_finite();
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let critical_load = std::f64::consts::PI.powi(2) * section.elastic_modulus * section.area * section.radius_of_gyration.powi(2) / effective_length.powi(2);
    let normalized_slenderness = (section.area * material.yield_strength / critical_load).sqrt();
    let reduction_factor = norm.steel_column_reduction(&curve.into(), normalized_slenderness)?;
    let capacity = reduction_factor * section.area * material.yield_strength / material.safety_factor;
    let required = norm.steel_column_buckling_due(normalized_slenderness, axial_compression / critical_load)?;
    let utilization = if required { axial_compression / capacity } else { 0.0 };
    Ok(SteelStabilityCheck { critical_load, normalized_slenderness, reduction_factor, capacity, utilization, required, satisfied: utilization <= 1.0 })
}

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct IPlateSection {
    pub flange_outstand: f64,
    pub flange_thickness: f64,
    pub web_clear_depth: f64,
    pub web_thickness: f64,
}

impl Default for IPlateSection {
    fn default() -> Self {
        Self { flange_outstand: 0.0, flange_thickness: 0.0, web_clear_depth: 0.0, web_thickness: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlateStress {
    Compression,
    #[default]
    Bending,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelClassification {
    pub epsilon: f64,
    pub flange_class: u8,
    pub web_class: u8,
    pub section_class: u8,
}

/// ε, by which the slenderness limits of a steel grow from those of the reference steel of the code.
pub(crate) fn steel_epsilon(yield_strength: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    Ok((norm.steel_reference()?.yield_strength / yield_strength).sqrt())
}

pub fn classify_i_section(
    section: &IPlateSection,
    yield_strength: f64,
    stress: PlateStress,
    norm: &dyn NormPlugin,
) -> Result<SteelClassification, AnalysisError> {
    let dimensions = [section.flange_outstand, section.flange_thickness, section.web_clear_depth, section.web_thickness, yield_strength];
    if !dimensions.into_iter().all(|value| value.is_finite() && value > 0.0) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let outstand = norm.steel_plate_limits(SteelPlate::Outstand)?;
    let epsilon = steel_epsilon(yield_strength, norm)?;
    let flange_class = plate_class(section.flange_outstand / section.flange_thickness, outstand, epsilon);
    let web = match stress {
        PlateStress::Compression => SteelPlate::Internal { compressed: 1.0, stress_ratio: 1.0 },
        PlateStress::Bending => SteelPlate::Internal { compressed: 0.5, stress_ratio: -1.0 },
    };
    let web_class = plate_class(section.web_clear_depth / section.web_thickness, norm.steel_plate_limits(web)?, epsilon);
    Ok(SteelClassification { epsilon, flange_class, web_class, section_class: flange_class.max(web_class) })
}

fn plate_class(ratio: f64, limits: [f64; 3], epsilon: f64) -> u8 {
    let tolerance = 16.0 * f64::EPSILON * ratio;
    if ratio <= limits[0] * epsilon + tolerance {
        1
    } else if ratio <= limits[1] * epsilon + tolerance {
        2
    } else if ratio <= limits[2] * epsilon + tolerance {
        3
    } else {
        4
    }
}

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SteelLateralTorsionalSection {
    pub section_modulus: f64,
    /// Rolled or welded I or H, which has a rule of its own.
    pub i_or_h_profile: bool,
}

impl Default for SteelLateralTorsionalSection {
    fn default() -> Self {
        Self { section_modulus: 0.0, i_or_h_profile: false }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum SteelMomentDiagram {
    #[default]
    Uniform,
    Linear(f64),
    Custom(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelLateralTorsionalCheck {
    pub critical_moment: f64,
    pub normalized_slenderness: f64,
    pub moment_factor: f64,
    pub reduction_factor: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub required: bool,
    pub satisfied: bool,
}

pub fn check_steel_lateral_torsional(
    section: &SteelLateralTorsionalSection,
    material: &SteelMaterial,
    curve: impl Into<ChoiceId>,
    critical_moment: f64,
    diagram: SteelMomentDiagram,
    moment: f64,
    norm: &dyn NormPlugin,
) -> Result<SteelLateralTorsionalCheck, AnalysisError> {
    let valid = section.section_modulus.is_finite()
        && section.section_modulus > 0.0
        && material.yield_strength.is_finite()
        && material.yield_strength > 0.0
        && material.safety_factor.is_finite()
        && material.safety_factor > 0.0
        && critical_moment.is_finite()
        && critical_moment > 0.0
        && moment.is_finite()
        && match diagram {
            SteelMomentDiagram::Uniform => true,
            SteelMomentDiagram::Linear(ratio) => ratio.is_finite() && (-1.0..=1.0).contains(&ratio),
            SteelMomentDiagram::Custom(kc) => kc.is_finite() && kc > 0.0 && kc <= 1.0,
        };
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let kc = match diagram {
        SteelMomentDiagram::Uniform => 1.0,
        SteelMomentDiagram::Linear(ratio) => norm.steel_moment_shape(ratio)?,
        SteelMomentDiagram::Custom(value) => value,
    };
    let normalized_slenderness = (section.section_modulus * material.yield_strength / critical_moment).sqrt();
    let lateral = SteelLateralBuckling { slenderness: normalized_slenderness, i_or_h_profile: section.i_or_h_profile, moment_shape: kc };
    let lateral = norm.steel_lateral_reduction(&curve.into(), lateral)?;
    let (moment_factor, reduction_factor) = (lateral.moment_factor, lateral.reduction);
    let capacity = reduction_factor * section.section_modulus * material.yield_strength / material.safety_factor;
    let utilization = moment.abs() / capacity;
    Ok(SteelLateralTorsionalCheck {
        critical_moment,
        normalized_slenderness,
        moment_factor,
        reduction_factor,
        capacity,
        utilization,
        required: lateral.due,
        satisfied: utilization <= 1.0,
    })
}

/// Zero means not given: the check refuses it, but E, ν and kτ are then asked to the code.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SteelShearPanel {
    pub web_height: f64,
    pub web_thickness: f64,
    pub panel_width: f64,
    pub flange_width: f64,
    pub flange_thickness: f64,
    pub flange_area_top: f64,
    pub flange_area_bottom: f64,
    pub elastic_modulus: f64,
    pub poisson: f64,
    pub buckling_coefficient: f64,
    pub eta: f64,
    pub rigid_support: bool,
    pub stiffened: bool,
    pub longitudinal_stiffener_count: u32,
    pub longitudinal_inertia: f64,
    pub flange_moment_characteristic: f64,
}

impl Default for SteelShearPanel {
    fn default() -> Self {
        Self {
            web_height: 0.0,
            web_thickness: 0.0,
            panel_width: 0.0,
            flange_width: 0.0,
            flange_thickness: 0.0,
            flange_area_top: 0.0,
            flange_area_bottom: 0.0,
            elastic_modulus: 0.0,
            poisson: 0.0,
            buckling_coefficient: 0.0,
            eta: 1.0,
            rigid_support: false,
            stiffened: false,
            longitudinal_stiffener_count: 0,
            longitudinal_inertia: 0.0,
            flange_moment_characteristic: 0.0,
        }
    }
}

impl SteelShearPanel {
    /// E and ν of the code where they are not given, and kτ from the sizes and the stiffeners of the panel.
    pub fn completed(mut self, norm: &dyn NormPlugin) -> Result<Self, AnalysisError> {
        if self.elastic_modulus == 0.0 || self.poisson == 0.0 {
            let steel = norm.steel_constants()?;
            for (own, code) in [(&mut self.elastic_modulus, steel.elastic_modulus), (&mut self.poisson, steel.poisson)] {
                if *own == 0.0 {
                    *own = code;
                }
            }
        }
        if self.buckling_coefficient == 0.0 {
            let (height, width, count) = (self.web_height, self.panel_width, self.longitudinal_stiffener_count);
            self.buckling_coefficient = if count > 0 {
                longitudinal_shear_buckling_coefficient(height, self.web_thickness, width, count, self.longitudinal_inertia, norm)?
            } else {
                transverse_shear_buckling_coefficient(height, width, norm)?
            };
        }
        Ok(self)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SteelShearPanelDemand {
    pub shear: f64,
    pub moment: f64,
    pub axial_compression: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelShearPanelCheck {
    pub critical_shear_stress: f64,
    pub slenderness: f64,
    pub reduction_factor: f64,
    pub web_capacity: f64,
    pub flange_capacity: f64,
    pub flange_moment_capacity: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub required: bool,
    pub satisfied: bool,
}

pub fn check_steel_shear_panel(
    section: &SteelShearPanel,
    material: &SteelMaterial,
    demand: SteelShearPanelDemand,
    norm: &dyn NormPlugin,
) -> Result<SteelShearPanelCheck, AnalysisError> {
    let section = &section.completed(norm)?;
    let valid = [
        section.web_height,
        section.web_thickness,
        section.panel_width,
        section.flange_width,
        section.flange_thickness,
        section.flange_area_top,
        section.flange_area_bottom,
        section.elastic_modulus,
        section.buckling_coefficient,
        section.eta,
        section.flange_moment_characteristic,
        material.yield_strength,
        material.safety_factor,
    ]
    .into_iter()
    .all(|value| value.is_finite() && value > 0.0)
        && section.poisson.is_finite()
        && section.poisson > 0.0
        && section.poisson < 0.5
        && [demand.shear, demand.moment, demand.axial_compression].into_iter().all(f64::is_finite)
        && demand.axial_compression >= 0.0;
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let euler_stress = std::f64::consts::PI.powi(2) * section.elastic_modulus * section.web_thickness.powi(2)
        / (12.0 * (1.0 - section.poisson.powi(2)) * section.web_height.powi(2));
    let critical_shear_stress = section.buckling_coefficient * euler_stress;
    let limit = norm.steel_web_slenderness_limit(section.eta, section.stiffened.then_some(section.buckling_coefficient))?;
    let required = section.web_height / section.web_thickness >= limit * steel_epsilon(material.yield_strength, norm)?;
    let web = norm.steel_web_reduction(SteelWebBuckling {
        strength_ratio: material.yield_strength / critical_shear_stress,
        hardening: section.eta,
        rigid_end_posts: section.rigid_support,
    })?;
    let (slenderness, reduction_factor) = (web.slenderness, web.reduction);
    let yielding = norm.steel_plate_shear(section.web_height * section.web_thickness, material.yield_strength, material.safety_factor)?;
    let web_capacity = reduction_factor * yielding;
    let flange_moment_capacity = section.flange_moment_characteristic / material.safety_factor
        * (1.0 - demand.axial_compression * material.safety_factor / ((section.flange_area_top + section.flange_area_bottom) * material.yield_strength));
    let moment_ratio = if flange_moment_capacity > 0.0 { demand.moment.abs() / flange_moment_capacity } else { f64::INFINITY };
    let stiffness = section.flange_width * section.flange_thickness.powi(2) / (section.web_thickness * section.web_height.powi(2));
    let flange = norm.steel_flange_shear(stiffness, moment_ratio)?;
    let flange_capacity = section.flange_width * section.flange_thickness.powi(2) * material.yield_strength
        / (section.panel_width * flange.hinge_distance * material.safety_factor)
        * flange.share;
    let capacity = (web_capacity + flange_capacity).max(0.0).min(section.eta * yielding);
    let utilization = if capacity > 0.0 { demand.shear.abs() / capacity } else { f64::INFINITY };
    Ok(SteelShearPanelCheck {
        critical_shear_stress,
        slenderness,
        reduction_factor,
        web_capacity,
        flange_capacity,
        flange_moment_capacity,
        capacity,
        utilization,
        required,
        satisfied: utilization <= 1.0,
    })
}

pub fn transverse_shear_buckling_coefficient(web_height: f64, panel_width: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    if !web_height.is_finite() || web_height <= 0.0 || !panel_width.is_finite() || panel_width <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    Ok(norm.steel_web_shear_coefficient(SteelWebPanel { height: web_height, length: panel_width, longitudinal: None })?)
}

pub fn longitudinal_shear_buckling_coefficient(
    web_height: f64,
    web_thickness: f64,
    panel_width: f64,
    stiffener_count: u32,
    inertia: f64,
    norm: &dyn NormPlugin,
) -> Result<f64, AnalysisError> {
    if !web_height.is_finite()
        || web_height <= 0.0
        || !web_thickness.is_finite()
        || web_thickness <= 0.0
        || !panel_width.is_finite()
        || panel_width <= 0.0
        || stiffener_count == 0
        || !inertia.is_finite()
        || inertia <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let longitudinal = Some(SteelLongitudinalStiffeners { count: stiffener_count, web_thickness, inertia });
    Ok(norm.steel_web_shear_coefficient(SteelWebPanel { height: web_height, length: panel_width, longitudinal })?)
}
