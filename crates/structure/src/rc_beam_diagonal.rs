// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cyclic-shear diagonal reinforcement for reinforced-concrete beams in SI units.

use crate::{AnalysisError, EntityKind, RcDuctilityClass};
use bimopen_structure_norm_api::{BeamDiagonals, CyclicBeamShear, NormPlugin};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcBeamDiagonalInput {
    pub minimum_shear: f64,
    pub maximum_shear: f64,
    pub concrete_tensile_strength: f64,
    pub web_width: f64,
    pub effective_depth: f64,
    pub diagonal_area: f64,
    pub longitudinal_strength: f64,
    pub ductility_class: RcDuctilityClass,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcBeamDiagonalCheck {
    pub shear_ratio: f64,
    pub threshold: f64,
    pub demand: f64,
    pub diagonal_required: bool,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_beam_diagonal(input: &RcBeamDiagonalInput, norm: &dyn NormPlugin) -> Result<RcBeamDiagonalCheck, AnalysisError> {
    if !input.minimum_shear.is_finite()
        || !input.maximum_shear.is_finite()
        || !input.concrete_tensile_strength.is_finite()
        || input.concrete_tensile_strength <= 0.0
        || !input.web_width.is_finite()
        || input.web_width <= 0.0
        || !input.effective_depth.is_finite()
        || input.effective_depth <= 0.0
        || !input.diagonal_area.is_finite()
        || input.diagonal_area < 0.0
        || !input.longitudinal_strength.is_finite()
        || input.longitudinal_strength <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let shear_ratio = if input.maximum_shear == 0.0 { 0.0 } else { input.minimum_shear / input.maximum_shear };
    let demand = input.minimum_shear.abs().max(input.maximum_shear.abs());
    let zone = CyclicBeamShear {
        shear_ratio,
        shear: demand,
        tensile_strength: input.concrete_tensile_strength,
        web_width: input.web_width,
        effective_depth: input.effective_depth,
        diagonal_area: input.diagonal_area,
        bar_strength: input.longitudinal_strength,
    };
    let BeamDiagonals { threshold, due: diagonal_required, capacity } = norm.beam_diagonals(&zone, &input.ductility_class.id())?;
    let utilization = if diagonal_required { if capacity > 0.0 { demand / capacity } else { f64::INFINITY } } else { 0.0 };
    let satisfied = !diagonal_required || demand <= capacity;

    Ok(RcBeamDiagonalCheck { shear_ratio, threshold, demand, diagonal_required, capacity, utilization, satisfied })
}
