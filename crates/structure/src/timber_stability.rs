// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Timber members in compression and biaxial bending with column buckling and lateral-torsional buckling together.

use crate::{
    AnalysisError, EntityKind, LoadDuration, TimberBeamCheck, TimberBeamSection, TimberColumnCheck, TimberColumnSection, TimberColumnType, TimberCombinedCheck,
    TimberCombinedDemand, TimberCombinedSection, TimberMaterial, TimberSectionShape, TimberServiceClass, check_timber_beam_stability, check_timber_column,
    check_timber_combined, timber_size_factor,
};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimberStabilityInput {
    /// Only rectangles and full circles.
    pub shape: TimberSectionShape,
    /// Side along y; the diameter of a circle.
    pub width: f64,
    /// Side along z; the diameter of a circle.
    pub height: f64,
    pub timber_type: TimberColumnType,
    pub service: TimberServiceClass,
    pub duration: LoadDuration,
    /// For bending about y and about z.
    pub effective_lengths: [f64; 2],
    /// Between torsional restraints; None when the compressed edge is held all along.
    pub lateral_effective_length: Option<f64>,
    /// The size factor on each bending strength, from the depth in its plane of bending.
    pub size_factor: bool,
    /// Axial force positive in tension.
    pub demand: TimberCombinedDemand,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimberStabilityCheck {
    pub column: TimberColumnCheck,
    /// None for a circle, which has no weak axis to buckle about, and for a beam held all along.
    pub beam: Option<TimberBeamCheck>,
    /// Without it the resistance checks of the section govern.
    pub required: bool,
    pub axial_term: f64,
    pub moment_terms: [f64; 2],
    pub utilization: f64,
    pub satisfied: bool,
}

/// Column buckling and lateral buckling, together as the code says.
pub fn check_timber_stability(input: &TimberStabilityInput, material: &TimberMaterial, norm: &dyn NormPlugin) -> Result<TimberStabilityCheck, AnalysisError> {
    let (b, h) = (input.width, input.height);
    let (area, moduli) = match input.shape {
        TimberSectionShape::Rectangular => (b * h, [b * h.powi(2) / 6.0, h * b.powi(2) / 6.0]),
        TimberSectionShape::Circular if b == h => (std::f64::consts::PI * b.powi(2) / 4.0, [std::f64::consts::PI * b.powi(3) / 32.0; 2]),
        _ => return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 }),
    };
    let radius = |modulus: f64, side: f64| (modulus * side / 2.0 / area).sqrt();
    let column = check_timber_column(
        &TimberColumnSection { area, radius_y: radius(moduli[0], h), radius_z: radius(moduli[1], b) },
        material,
        input.service,
        input.duration,
        input.timber_type,
        input.effective_lengths,
        (-input.demand.axial).max(0.0),
        norm,
    )?;
    // The section buckles laterally when bent about its strong axis, whichever of the two that is.
    let upright = h >= b;
    let beam = if let Some(length) = input.lateral_effective_length.filter(|_| input.shape == TimberSectionShape::Rectangular) {
        let (width, depth, section_modulus, moment, bending_strength) = if upright {
            (b, h, moduli[0], input.demand.moment_y, material.bending_strength)
        } else {
            (h, b, moduli[1], input.demand.moment_z, material.bending_strength_z)
        };
        let section = TimberBeamSection { width, depth, section_modulus };
        let material = TimberMaterial { bending_strength, ..*material };
        Some(check_timber_beam_stability(&section, &material, input.service, input.duration, length, moment, norm)?)
    } else {
        None
    };
    let resistance: TimberCombinedCheck = check_timber_combined(
        &TimberCombinedSection { area, section_modulus_y: moduli[0], section_modulus_z: moduli[1] },
        material,
        input.service,
        input.duration,
        input.shape,
        input.demand,
        norm,
    )?;
    let size_factor = |depth| if input.size_factor { timber_size_factor(depth, input.timber_type, norm) } else { Ok(1.0) };
    let lateral = beam.map_or(1.0, |beam| beam.reduction_factor);
    let mut moment_terms = [resistance.moment_utilization_y / size_factor(h)?, resistance.moment_utilization_z / size_factor(b)?];
    moment_terms[usize::from(!upright)] /= lateral;
    let axial_term = column.utilization;
    let utilization = norm.timber_buckling_interaction(axial_term, moment_terms, input.shape)?;
    Ok(TimberStabilityCheck {
        column,
        beam,
        required: (axial_term > 0.0 && column.required) || beam.is_some_and(|beam| beam.required),
        axial_term,
        moment_terms,
        utilization,
        satisfied: utilization <= 1.0,
    })
}
