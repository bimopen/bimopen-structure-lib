// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reinforcement limits and bar detailing of reinforced-concrete beams, columns and walls: one entry per rule of the code that applies.

use crate::{AnalysisError, EntityKind, PolygonBar};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_api::{RcBars, RcBeamDetailingInput, RcColumnDetailingInput, RcDetailCheck, RcWallDetailingInput};

/// Diameters tried by the designs, in increasing order (m).
pub(crate) const BAR_DIAMETERS: [f64; 10] = [0.008, 0.010, 0.012, 0.014, 0.016, 0.020, 0.024, 0.026, 0.030, 0.032];
/// Those bent into stirrups.
pub(crate) const STIRRUP_DIAMETERS: [f64; 6] = [0.008, 0.010, 0.012, 0.014, 0.016, 0.020];

fn positive(values: &[f64]) -> bool {
    values.iter().all(|value| value.is_finite() && *value > 0.0)
}

fn bars_valid(groups: &[RcBars]) -> bool {
    groups.iter().all(|group| group.count == 0 || (group.diameter.is_finite() && group.diameter > 0.0))
}

fn invalid() -> AnalysisError {
    AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 }
}

/// The rules that its data do not allow to check are left out of the result.
pub fn check_rc_beam_detailing(input: &RcBeamDetailingInput, norm: &dyn NormPlugin) -> Result<Vec<RcDetailCheck>, AnalysisError> {
    let valid = positive(&[
        input.width,
        input.height,
        input.tension_width,
        input.effective_depth,
        input.concrete_area,
        input.concrete_tensile_strength,
        input.steel_yield_strength,
        input.steel_design_strength,
    ]) && input.effective_depth < input.height
        && input.joint.is_none_or(|joint| positive(&[joint.column_width, joint.column_depth]) && joint.normalized_axial.is_finite())
        && input.first_stirrup.is_none_or(|distance| distance.is_finite() && distance >= 0.0)
        && bars_valid(&input.top)
        && bars_valid(&input.bottom)
        && input.stirrups.is_valid();
    if !valid {
        return Err(invalid());
    }
    Ok(norm.beam_detailing(input)?)
}

/// Columns, and the boundary elements of dissipative walls; the rules that its data do not allow to check are left out.
pub fn check_rc_column_detailing(input: &RcColumnDetailingInput, norm: &dyn NormPlugin) -> Result<Vec<RcDetailCheck>, AnalysisError> {
    let valid = positive(&[input.least_side, input.concrete_area, input.longitudinal_design_strength, input.stirrup_design_strength])
        && input.axial_compression.is_finite()
        && bars_valid(&input.bars)
        && [Some(input.bar_spacing), input.tied_bar_spacing, input.confinement_ratio].into_iter().flatten().all(|value| value.is_finite() && value >= 0.0)
        && input.stirrups.is_valid();
    if !valid {
        return Err(invalid());
    }
    Ok(norm.column_detailing(input)?)
}

/// Walls of dissipative structures.
pub fn check_rc_wall_detailing(input: &RcWallDetailingInput, norm: &dyn NormPlugin) -> Result<Vec<RcDetailCheck>, AnalysisError> {
    let valid = positive(&[
        input.thickness,
        input.storey_clear_height,
        input.vertical_diameter,
        input.vertical_spacing,
        input.horizontal_diameter,
        input.horizontal_spacing,
    ]) && input.ties_per_square_metre.is_finite()
        && input.ties_per_square_metre >= 0.0;
    if !valid {
        return Err(invalid());
    }
    Ok(norm.wall_detailing(input)?)
}

/// Mechanical ratio of the confining stirrups. `core` is measured between the centrelines of the
/// stirrups; `legs[i]` counts the legs as long as `core[i]`.
pub fn rc_confinement_mechanical_ratio(core: [f64; 2], legs: [u32; 2], leg_area: f64, spacing: f64, stirrup_strength: f64, concrete_strength: f64) -> f64 {
    let volume = leg_area * (f64::from(legs[0]) * core[0] + f64::from(legs[1]) * core[1]);
    volume / (core[0] * core[1] * spacing) * stirrup_strength / concrete_strength
}

/// Rounding of the turns of the hull, relative to its size.
const ROUNDING: f64 = 1.0e-9;

/// Greatest distance between neighbouring bars along the perimeter of the cage: the convex hull of the bars, those on
/// its sides included. None with fewer than three bars on it.
pub fn rc_greatest_bar_spacing(bars: &[PolygonBar]) -> Option<f64> {
    let mut points: Vec<[f64; 2]> = bars.iter().map(|bar| [bar.x, bar.y]).collect();
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    let size = points.iter().flatten().fold(0.0_f64, |size, value| size.max(value.abs()));
    let turn = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let chain = |points: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut chain: Vec<[f64; 2]> = Vec::new();
        for point in points {
            while chain.len() >= 2 && turn(chain[chain.len() - 2], chain[chain.len() - 1], point) < -ROUNDING * size.powi(2) {
                chain.pop();
            }
            chain.push(point);
        }
        chain
    };
    let lower = chain(&mut points.iter().copied());
    let upper = chain(&mut points.iter().rev().copied());
    if points.len() < 3 || (lower.len() == points.len() && upper.len() == points.len()) {
        return None;
    }
    let distance = |pair: &[[f64; 2]]| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
    lower.windows(2).chain(upper.windows(2)).map(distance).max_by(f64::total_cmp)
}
