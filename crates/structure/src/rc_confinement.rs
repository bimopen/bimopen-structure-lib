// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Confined cores of reinforced-concrete columns and wall edges, and the stirrups that stand in for the ductility check.

use crate::{AnalysisError, EntityKind, rc_confinement_mechanical_ratio};
use bimopen_structure_norm_api::{Answer, NormPlugin, RcDetailCheck, RcDetailRule};
use serde::{Deserialize, Serialize};

/// A core measured between the centrelines of its stirrups.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RcConfinedCore {
    /// `legs[i]` counts the legs as long as `sides[i]`; the distances between consecutive tied bars go all round.
    Rectangular {
        sides: [f64; 2],
        legs: [u32; 2],
        tied_distances: Vec<f64>,
    },
    Circular {
        diameter: f64,
        spiral: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcConfinement {
    pub core: RcConfinedCore,
    pub stirrup_diameter: f64,
    pub spacing: f64,
}

impl RcConfinement {
    fn is_valid(&self) -> bool {
        let positive = |value: f64| value.is_finite() && value > 0.0;
        positive(self.stirrup_diameter)
            && positive(self.spacing)
            && match &self.core {
                RcConfinedCore::Rectangular { sides, tied_distances, .. } => {
                    sides.iter().all(|side| positive(*side)) && tied_distances.len() >= 4 && tied_distances.iter().all(|distance| positive(*distance))
                }
                RcConfinedCore::Circular { diameter, .. } => positive(*diameter),
            }
    }

    /// α: the share of the core that is confined.
    pub fn effectiveness(&self, norm: &dyn NormPlugin) -> Answer<f64> {
        match &self.core {
            RcConfinedCore::Rectangular { sides, tied_distances, .. } => norm.confined_share(*sides, tied_distances, self.spacing),
            RcConfinedCore::Circular { diameter, spiral } => norm.round_confined_share(*diameter, self.spacing, *spiral),
        }
    }

    /// ωwd.
    pub fn mechanical_ratio(&self, stirrup_strength: f64, concrete_strength: f64) -> f64 {
        let leg_area = std::f64::consts::PI * self.stirrup_diameter.powi(2) / 4.0;
        match &self.core {
            RcConfinedCore::Rectangular { sides, legs, .. } => {
                rc_confinement_mechanical_ratio(*sides, *legs, leg_area, self.spacing, stirrup_strength, concrete_strength)
            }
            // One hoop πD0 long in a slice πD0²/4 · s of core.
            RcConfinedCore::Circular { diameter, .. } => 4.0 * leg_area / (diameter * self.spacing) * stirrup_strength / concrete_strength,
        }
    }

    /// b0: the lesser side of the core.
    pub fn width(&self) -> f64 {
        match &self.core {
            RcConfinedCore::Rectangular { sides, .. } => sides[0].min(sides[1]),
            RcConfinedCore::Circular { diameter, .. } => *diameter,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcConfinementDuctilityInput {
    pub confinement: RcConfinement,
    /// bc: the least width of the gross section.
    pub gross_width: f64,
    /// μφ at the collapse-prevention limit state.
    pub curvature_demand: f64,
    /// νd = NEd/(Ac·fcd) in the seismic combination, positive in compression.
    pub normalized_axial: f64,
    /// ωv = ρv·fyd,v/fcd of the vertical bars outside the edges of a wall; None for a column.
    pub web_mechanical_ratio: Option<f64>,
    /// εsy,d
    pub yield_strain: f64,
    pub stirrup_strength: f64,
    pub concrete_strength: f64,
}

/// The stirrups that make the curvature-ductility check of a dissipative zone unnecessary, at the base
/// of primary columns, at both ends of secondary ones and at the edges of primary walls. A failure here is not one
/// of the member: its ductility check is then due. Precast columns with hinged floors must have that check in any case.
pub fn check_rc_confinement_ductility(input: &RcConfinementDuctilityInput, norm: &dyn NormPlugin) -> Result<RcDetailCheck, AnalysisError> {
    let core_width = input.confinement.width();
    let valid = input.confinement.is_valid()
        && [input.gross_width, input.curvature_demand, input.yield_strain, input.stirrup_strength, input.concrete_strength]
            .into_iter()
            .all(|value| value.is_finite() && value > 0.0)
        && core_width <= input.gross_width
        && input.normalized_axial.is_finite()
        && input.web_mechanical_ratio.is_none_or(|ratio| ratio.is_finite() && ratio >= 0.0);
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let axial = input.normalized_axial + input.web_mechanical_ratio.unwrap_or(0.0);
    let required =
        norm.confinement_requirement(input.web_mechanical_ratio.is_some(), input.curvature_demand, axial, input.yield_strain, input.gross_width / core_width)?;
    let provided = input.confinement.effectiveness(norm)? * input.confinement.mechanical_ratio(input.stirrup_strength, input.concrete_strength);
    let rule = if input.web_mechanical_ratio.is_some() { RcDetailRule::SeismicWallDuctility } else { RcDetailRule::SeismicColumnDuctility };
    Ok(RcDetailCheck::at_least(rule, required.clause, provided, required.value))
}
