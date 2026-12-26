// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ductility requirements for dissipative steel members in SI units.

use crate::verification::missing;
use crate::{AnalysisError, AnalysisModel, EntityKind, Member, MemberVerificationData, ProfileKind, SectionShape};
use bimopen_structure_norm_api::{BraceSlenderness, ChoiceId, DissipativeSteelMember, NormPlugin, SteelBracing};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SteelDuctilityClass {
    A,
    B,
}

impl SteelDuctilityClass {
    /// As the module of the code takes it.
    pub fn id(self) -> ChoiceId {
        match self {
            Self::A => "High",
            Self::B => "Medium",
        }
        .into()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SteelDuctilityInput {
    pub axial_demand: f64,
    pub axial_capacity: f64,
    pub section_class: u8,
    pub ductility_class: SteelDuctilityClass,
    pub q0: f64,
    /// Of a brace.
    pub bracing: Option<SteelBracing>,
}

/// A ratio of a brace and its bounds in the code.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoundedRatio {
    pub value: f64,
    pub least: Option<f64>,
    pub greatest: Option<f64>,
}

impl BoundedRatio {
    /// Over one when it is out of a bound.
    fn utilization(&self) -> f64 {
        let below = self.greatest.map_or(0.0, |greatest| self.value / greatest);
        below.max(self.least.map_or(0.0, |least| least / self.value))
    }
}

/// The dissipative member and what the code bounds of it besides its axial force and its class.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SteelDuctileMember {
    Beam,
    Column,
    Brace {
        /// √(A·fy/Ncr), where the code bounds it.
        slenderness: Option<BoundedRatio>,
        /// Diameter of a round tube, or widest wall of a rectangular one, over its thickness.
        tube: Option<BoundedRatio>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelDuctilityCheck {
    pub axial_ratio: f64,
    /// None where the code sets none.
    pub axial_limit: Option<f64>,
    pub required_section_class: u8,
    pub axial_satisfied: bool,
    pub class_satisfied: bool,
    /// The worst of the ratios over their bounds, and of the class over the one asked for when it is not enough.
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_steel_ductility(input: &SteelDuctilityInput, member: SteelDuctileMember, norm: &dyn NormPlugin) -> Result<SteelDuctilityCheck, AnalysisError> {
    let bounded = match member {
        SteelDuctileMember::Brace { slenderness, tube } => [slenderness, tube],
        _ => [None; 2],
    };
    if !input.axial_demand.is_finite()
        || input.axial_demand < 0.0
        || !input.axial_capacity.is_finite()
        || input.axial_capacity <= 0.0
        || !(1..=4).contains(&input.section_class)
        || !input.q0.is_finite()
        || input.q0 <= 0.0
        || bounded.iter().flatten().any(|ratio| !ratio.value.is_finite() || ratio.value <= 0.0)
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let kind = match member {
        SteelDuctileMember::Beam => DissipativeSteelMember::Beam,
        SteelDuctileMember::Column => DissipativeSteelMember::Column,
        SteelDuctileMember::Brace { .. } => DissipativeSteelMember::Brace,
    };
    let required_section_class = norm.dissipative_steel_class(&input.ductility_class.id(), input.q0)?;
    let axial_ratio = input.axial_demand / input.axial_capacity;
    let axial_limit = norm.dissipative_steel_axial_ratio(kind)?;
    let axial_satisfied = axial_limit.is_none_or(|limit| axial_ratio <= limit);
    let class_satisfied = input.section_class <= required_section_class;
    let of_class = if class_satisfied { 0.0 } else { f64::from(input.section_class) / f64::from(required_section_class) };
    let of_axial = axial_limit.map_or(0.0, |limit| axial_ratio / limit);
    let of_brace = bounded.iter().flatten().map(BoundedRatio::utilization).fold(0.0, f64::max);
    let utilization = of_class.max(of_axial).max(of_brace);
    let satisfied = axial_satisfied && class_satisfied && of_brace <= 1.0;
    Ok(SteelDuctilityCheck { axial_ratio, axial_limit, required_section_class, axial_satisfied, class_satisfied, utilization, satisfied })
}

/// √(A·fy/Ncr) about the worse axis.
pub(crate) fn relative_slenderness(
    model: &AnalysisModel,
    member: &Member,
    shape: &SectionShape,
    yield_strength: f64,
    design: &MemberVerificationData,
) -> Result<f64, AnalysisError> {
    let length = design.steel_effective_length.ok_or_else(|| missing(member, "lunghezza libera di inflessione"))?;
    let elastic_modulus = model.materials[member.material].elastic_modulus;
    let about = |inertia: f64, length: f64| length / std::f64::consts::PI * (shape.area * yield_strength / (elastic_modulus * inertia)).sqrt();
    let strong = design.steel_strong_axis_buckling.map_or(0.0, |strong| about(shape.iy.max(shape.iz), strong.effective_length));
    Ok(about(shape.minimum_inertia(), length).max(strong))
}

/// What the code bounds of a brace of the model, measured on it.
pub(crate) fn brace_of(
    model: &AnalysisModel,
    member: &Member,
    shape: &SectionShape,
    yield_strength: f64,
    design: &MemberVerificationData,
    bracing: Option<SteelBracing>,
    norm: &dyn NormPlugin,
) -> Result<SteelDuctileMember, AnalysisError> {
    let storeys = crate::static_seismic::storey_elevations(model).len() as u32;
    let bounds = match bracing {
        Some(bracing) => norm.dissipative_brace_slenderness(bracing, storeys)?,
        None => {
            // Its layout matters only where some layout has a bound.
            for bracing in [SteelBracing::Crossed, SteelBracing::Chevron, SteelBracing::Single] {
                if norm.dissipative_brace_slenderness(bracing, storeys)? != BraceSlenderness::default() {
                    return Err(missing(member, "schema dei controventi"));
                }
            }
            BraceSlenderness::default()
        }
    };
    let slenderness = if bounds == BraceSlenderness::default() {
        None
    } else {
        let BraceSlenderness { least, greatest } = bounds;
        Some(BoundedRatio { value: relative_slenderness(model, member, shape, yield_strength, design)?, least, greatest })
    };
    let (height, width, flange, web) = (shape.height, shape.width, shape.flange, shape.web);
    let tube = match shape.kind {
        ProfileKind::CircularTube => Some((width / web, norm.dissipative_brace_tubes()?.round)),
        // The flat part of each wall, as in the classes of the sections.
        ProfileKind::RectangularTube => Some((((height - 2.0 * flange) / web).max((width - 2.0 * web) / flange), norm.dissipative_brace_tubes()?.rectangular)),
        _ => None,
    };
    Ok(SteelDuctileMember::Brace { slenderness, tube: tube.map(|(value, greatest)| BoundedRatio { value, least: None, greatest }) })
}
