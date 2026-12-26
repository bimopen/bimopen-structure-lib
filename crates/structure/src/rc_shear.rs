// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ultimate shear check for reinforced-concrete members with transverse reinforcement.

use crate::{AnalysisError, EntityKind, RcMaterials, RectangularRcSection};
use bimopen_structure_norm_api::{NormPlugin, RcTruss};
use serde::{Deserialize, Serialize};

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcBentBars {
    pub area: f64,
    pub spacing: f64,
    pub angle_degrees: f64,
}

impl Default for RcBentBars {
    fn default() -> Self {
        Self { area: 0.0, spacing: 0.0, angle_degrees: 0.0 }
    }
}

/// Zero means not given: the check refuses it, and takes the struts from the code. Vertical stirrups.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcShearReinforcement {
    pub area: f64,
    pub spacing: f64,
    pub angle_degrees: f64,
    pub cot_theta: f64,
    pub strut_strength_factor: f64,
    pub bent_bars: Option<RcBentBars>,
    pub stirrup_diameter: f64,
    pub stirrup_legs_x: u32,
    pub stirrup_legs_y: u32,
}

impl Default for RcShearReinforcement {
    fn default() -> Self {
        Self {
            area: 0.0,
            spacing: 0.0,
            angle_degrees: 90.0,
            cot_theta: 0.0,
            strut_strength_factor: 0.0,
            bent_bars: None,
            stirrup_diameter: 0.0,
            stirrup_legs_x: default_stirrup_legs(),
            stirrup_legs_y: default_stirrup_legs(),
        }
    }
}

impl RcShearReinforcement {
    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        Self {
            area: 0.000157,
            spacing: 0.10,
            angle_degrees: 90.0,
            cot_theta: 1.0,
            strut_strength_factor: 0.5,
            bent_bars: None,
            stirrup_diameter: 0.008,
            stirrup_legs_x: 2,
            stirrup_legs_y: 2,
        }
    }
}

/// Cotangent of the angle of the struts and the share of their strength, each given or, when zero, that of the code.
pub(crate) fn struts(cot_theta: f64, strength_factor: f64, truss: &RcTruss) -> [f64; 2] {
    let or = |given: f64, code: f64| if given == 0.0 { code } else { given };
    [or(cot_theta, truss.proposed_cot_theta), or(strength_factor, truss.strut_strength_factor)]
}

/// A closed stirrup.
fn default_stirrup_legs() -> u32 {
    2
}

impl RcShearReinforcement {
    /// Diameter of the stirrups: the given one, or that of the legs in one direction making up the area.
    pub fn stirrup_bar_diameter(&self) -> f64 {
        if self.stirrup_diameter > 0.0 {
            return self.stirrup_diameter;
        }
        let legs = f64::from(self.stirrup_legs_x.min(self.stirrup_legs_y).max(1));
        (4.0 * self.area.max(0.0) / (std::f64::consts::PI * legs)).sqrt()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcShearCheck {
    pub stirrup_capacity: f64,
    pub bent_bar_capacity: f64,
    pub transverse_capacity: f64,
    pub concrete_capacity: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub compression_coefficient: f64,
    pub moment_shift: f64,
    /// Of the struts, as given or as the code proposes it.
    pub cot_theta: f64,
    pub satisfied: bool,
}

pub fn check_rc_shear(
    section: &RectangularRcSection,
    materials: &RcMaterials,
    reinforcement: &RcShearReinforcement,
    axial_compression: f64,
    shear_demand: f64,
    norm: &dyn NormPlugin,
) -> Result<RcShearCheck, AnalysisError> {
    let depth = section.reinforcement.iter().map(|layer| layer.depth).fold(0.0_f64, f64::max);
    let area = section.width * section.height;
    let truss = norm.concrete_truss()?;
    let [cot_theta, strength_factor] = struts(reinforcement.cot_theta, reinforcement.strut_strength_factor, &truss);
    let bent_bars_valid = reinforcement.bent_bars.as_ref().is_none_or(|bent| {
        bent.area.is_finite()
            && bent.area > 0.0
            && bent.spacing.is_finite()
            && bent.spacing > 0.0
            && bent.angle_degrees.is_finite()
            && bent.angle_degrees > 0.0
            && bent.angle_degrees <= 90.0
    });
    let valid = bent_bars_valid
        && section.width.is_finite()
        && section.width > 0.0
        && depth.is_finite()
        && depth > 0.0
        && materials.concrete_design_strength.is_finite()
        && materials.concrete_design_strength > 0.0
        && materials.steel_design_strength.is_finite()
        && materials.steel_design_strength > 0.0
        && reinforcement.area.is_finite()
        && reinforcement.area > 0.0
        && reinforcement.spacing.is_finite()
        && reinforcement.spacing > 0.0
        && reinforcement.angle_degrees.is_finite()
        && reinforcement.angle_degrees > 0.0
        && reinforcement.angle_degrees <= 90.0
        && cot_theta.is_finite()
        && (truss.cot_theta[0]..=truss.cot_theta[1]).contains(&cot_theta)
        && strength_factor.is_finite()
        && strength_factor > 0.0
        && strength_factor <= 1.0
        && axial_compression.is_finite()
        && shear_demand.is_finite()
        && axial_compression <= area * materials.concrete_design_strength;
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let angle = reinforcement.angle_degrees.to_radians();
    let stirrup = truss.lever_arm * depth * reinforcement.area / reinforcement.spacing
        * materials.steel_design_strength
        * (angle.cos() / angle.sin() + cot_theta)
        * angle.sin();
    let bent_bar = reinforcement.bent_bars.map_or(0.0, |bent| {
        let angle = bent.angle_degrees.to_radians();
        let capacity =
            truss.lever_arm * depth * bent.area / bent.spacing * materials.steel_design_strength * (angle.cos() / angle.sin() + cot_theta) * angle.sin();
        capacity.min(truss.bent_bar_share * shear_demand.abs())
    });
    let transverse = stirrup + bent_bar;
    let average_compression = (axial_compression / area).max(0.0);
    let ratio = average_compression / materials.concrete_design_strength;
    let alpha = norm.concrete_strut_factor(ratio)?;
    let concrete =
        truss.lever_arm * depth * section.width * alpha * strength_factor * materials.concrete_design_strength * (angle.cos() / angle.sin() + cot_theta)
            / (1.0 + cot_theta * cot_theta);
    let capacity = transverse.min(concrete);
    let utilization = shear_demand.abs() / capacity;
    Ok(RcShearCheck {
        stirrup_capacity: stirrup,
        bent_bar_capacity: bent_bar,
        transverse_capacity: transverse,
        concrete_capacity: concrete,
        capacity,
        utilization,
        compression_coefficient: alpha,
        moment_shift: truss.lever_arm * depth * cot_theta / 2.0,
        cot_theta,
        satisfied: utilization <= 1.0,
    })
}
