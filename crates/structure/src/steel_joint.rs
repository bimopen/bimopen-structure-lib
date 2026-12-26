// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the joint at an end of a dissipative steel member can bear, in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

/// Design resistances of the joint at an end of a member; one not given leaves open the checks that need it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SteelJoint {
    /// Along the member, N.
    pub axial: Option<f64>,
    /// Across it, N.
    pub shear: Option<f64>,
    /// About the axis that the frame bends, N·m.
    pub moment: Option<f64>,
    pub holes: SteelJointHoles,
    /// On the web of the column that a beam reaches at this end.
    pub panel_plates: Option<SteelJointPlates>,
}

/// Plates of the steel of the column on its web, from the top to the bottom of the beam at least.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SteelJointPlates {
    /// Of each, m.
    pub thickness: f64,
    /// Across the column, m.
    pub width: f64,
    pub both_sides: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum SteelJointHoles {
    /// Welded.
    #[default]
    None,
    /// Net area of the member at its holes with what reinforces it, m².
    Bolted { net_area: f64 },
}

/// What the joint of a diagonal has against what its yielding asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelBraceJointCheck {
    pub required_resistance: f64,
    pub utilization: f64,
    /// Net over gross area and the least that the code admits.
    pub net_area: Option<[f64; 2]>,
}

/// `resistance` is that of the joint along the diagonal.
pub fn check_steel_brace_joint(
    resistance: f64,
    holes: SteelJointHoles,
    plastic_resistance: f64,
    area: f64,
    [yield_strength, ultimate_strength]: [f64; 2],
    [gamma_m0, gamma_m2]: [f64; 2],
    norm: &dyn NormPlugin,
) -> Result<SteelBraceJointCheck, AnalysisError> {
    let net_area = match holes {
        SteelJointHoles::None => None,
        SteelJointHoles::Bolted { net_area } => Some(net_area),
    };
    if [resistance, plastic_resistance, area, net_area.unwrap_or(1.0)].iter().any(|value| !value.is_finite() || *value <= 0.0) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let required_resistance = norm.dissipative_steel_overstrength(yield_strength)? * plastic_resistance;
    let least = net_area.map(|_| norm.bolted_brace_net_area(yield_strength, ultimate_strength, [gamma_m0, gamma_m2])).transpose()?;
    Ok(SteelBraceJointCheck {
        required_resistance,
        utilization: required_resistance / resistance,
        net_area: net_area.zip(least).map(|(net, least)| [net / area, least]),
    })
}
