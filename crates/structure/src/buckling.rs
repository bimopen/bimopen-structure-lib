// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Euler critical-load checks for isolated prismatic members, in SI units.

use crate::{AnalysisError, AnalysisModel};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BucklingResult {
    pub critical_load: f64,
    pub multiplier: f64,
    pub effective_length: f64,
}

pub fn euler_buckling(model: &AnalysisModel, member: usize, applied_compression: f64) -> Result<BucklingResult, AnalysisError> {
    let data = model.members.get(member).ok_or(AnalysisError::InvalidReference { entity: crate::EntityKind::Member, index: member })?;
    if !applied_compression.is_finite() || applied_compression <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: crate::EntityKind::Member, index: member });
    }
    let start = model.nodes.get(data.start).ok_or(AnalysisError::InvalidReference { entity: crate::EntityKind::Member, index: member })?;
    let end = model.nodes.get(data.end).ok_or(AnalysisError::InvalidReference { entity: crate::EntityKind::Member, index: member })?;
    let length = (end.position - start.position).len();
    if length <= 1.0e-8 || !length.is_finite() {
        return Err(AnalysisError::ZeroLength { member });
    }
    let material = model.materials.get(data.material).ok_or(AnalysisError::InvalidReference { entity: crate::EntityKind::Member, index: member })?;
    let section = model.sections.get(data.section).ok_or(AnalysisError::InvalidReference { entity: crate::EntityKind::Member, index: member })?;
    let inertia = section.iy.min(section.iz);
    if inertia <= 0.0 || !inertia.is_finite() || material.elastic_modulus <= 0.0 || !material.elastic_modulus.is_finite() {
        return Err(AnalysisError::InvalidProperties { entity: crate::EntityKind::Member, index: member });
    }

    let lateral = |node: &crate::Node| node.support.ux && node.support.uy;
    let rotational = |node: &crate::Node| node.support.rx && node.support.ry;
    let start_fixed = lateral(start) && rotational(start);
    let start_pinned = lateral(start) && !rotational(start);
    let end_fixed = lateral(end) && rotational(end);
    let end_pinned = lateral(end) && !rotational(end);
    let end_free = end.support.count() == 0;
    // Fixed-pinned column: the lowest root of tan(kL) = kL is kL = 4.493409, so
    // N_cr = (4.493409 / L)^2 EI = 2.045749 pi^2 EI / L^2 (beta = 0.6992), whichever end is fixed.
    const FIXED_PINNED: f64 = 4.493_409_457_909_064 * 4.493_409_457_909_064 / (std::f64::consts::PI * std::f64::consts::PI);
    let factor = if start_fixed && end_free {
        0.25
    } else if (start_fixed && end_pinned) || (start_pinned && end_fixed) {
        FIXED_PINNED
    } else if start_pinned && end_pinned {
        1.0
    } else if start_fixed && end_fixed {
        4.0
    } else {
        return Err(AnalysisError::UnsupportedBuckling { member });
    };
    let critical_load = factor * std::f64::consts::PI.powi(2) * material.elastic_modulus * inertia / length.powi(2);
    Ok(BucklingResult { critical_load, multiplier: critical_load / applied_compression, effective_length: length / factor.sqrt() })
}
