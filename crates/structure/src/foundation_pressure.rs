// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Contact pressure under a rectangular footing, plane where it presses and zero where it lifts, in SI units.

use crate::section_shape::Moments;
use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

const PARTIAL_CONTACT_STEPS: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundationPressureInput {
    pub axial_force: f64,
    pub width: f64,
    pub length: f64,
    pub moment_width: f64,
    pub moment_length: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundationPressureCheck {
    pub eccentricity_width: f64,
    pub eccentricity_length: f64,
    pub average_pressure: f64,
    /// Infinite when the resultant falls out of the footing.
    pub maximum_pressure: f64,
    pub minimum_pressure: f64,
    /// Part of the base is not pressed.
    pub uplift: bool,
}

pub fn foundation_contact_pressure(input: &FoundationPressureInput) -> Result<FoundationPressureCheck, AnalysisError> {
    if !input.axial_force.is_finite()
        || input.axial_force <= 0.0
        || !input.width.is_finite()
        || input.width <= 0.0
        || !input.length.is_finite()
        || input.length <= 0.0
        || !input.moment_width.is_finite()
        || !input.moment_length.is_finite()
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let eccentricity_width = input.moment_width / input.axial_force;
    let eccentricity_length = input.moment_length / input.axial_force;
    let average_pressure = input.axial_force / (input.width * input.length);
    let width_factor = 6.0 * eccentricity_width.abs() / input.width;
    let length_factor = 6.0 * eccentricity_length.abs() / input.length;
    let minimum = 1.0 - width_factor - length_factor;
    let uplift = minimum < -1.0e-9;
    let maximum = if uplift { partial_contact(width_factor / 6.0, length_factor / 6.0)? } else { 1.0 + width_factor + length_factor };

    Ok(FoundationPressureCheck {
        eccentricity_width,
        eccentricity_length,
        average_pressure,
        maximum_pressure: average_pressure * maximum,
        minimum_pressure: average_pressure * minimum.max(0.0),
        uplift,
    })
}

/// The greatest pressure over the average one on a base that cannot be pulled, for eccentricities over the sides:
/// the plane field c·(1, u, v)⁺ on the base whose resultant is the load, by Newton's method on its energy.
fn partial_contact(width: f64, length: f64) -> Result<f64, AnalysisError> {
    if width >= 0.5 || length >= 0.5 {
        return Ok(f64::INFINITY);
    }
    // Measured from the resultant, in units of its distance from the pressed corner: the load is a pure force.
    let reach = [0.5 - width, 0.5 - length];
    let [left, bottom] = [-(0.5 + width) / reach[0], -(0.5 + length) / reach[1]];
    let load = [1.0, 0.0, 0.0];
    let pressure = |field: &[f64; 3], [u, v]: [f64; 2]| field[0] + field[1] * u + field[2] * v;
    let system = |field: &[f64; 3]| {
        let square = [[left, bottom], [1.0, bottom], [1.0, 1.0], [left, 1.0]];
        let mut pressed = Vec::with_capacity(5);
        for index in 0..4 {
            let (a, b) = (square[index], square[(index + 1) % 4]);
            let (at_a, at_b) = (pressure(field, a), pressure(field, b));
            if at_a > 0.0 {
                pressed.push(a);
            }
            if (at_a > 0.0) != (at_b > 0.0) {
                let place = at_a / (at_a - at_b);
                pressed.push([a[0] + place * (b[0] - a[0]), a[1] + place * (b[1] - a[1])]);
            }
        }
        let Moments { area, first: [u, v], second: [uu, vv], product } = Moments::of(&pressed);
        [[area, u, v], [u, uu, product], [v, product, vv]]
    };
    let energy = |matrix: &[[f64; 3]; 3], field: &[f64; 3]| {
        (0..3).map(|row| field[row] * ((0..3).map(|column| matrix[row][column] * field[column]).sum::<f64>() / 2.0 - load[row])).sum::<f64>()
    };
    let area = reach[0] * reach[1];
    let full = [1.0 + 12.0 * (width * width + length * length), 12.0 * width * reach[0], 12.0 * length * reach[1]];
    let mut field = full.map(|value| value * area);
    let mut matrix = system(&field);
    for _ in 0..PARTIAL_CONTACT_STEPS {
        let target = crate::nonlinear_time_history::dense_solve(matrix.iter().map(|row| row.to_vec()).collect(), load.to_vec())?;
        let present = energy(&matrix, &field);
        let mut share = 1.0;
        let (next, next_matrix) = loop {
            let next: [f64; 3] = std::array::from_fn(|index| field[index] + share * (target[index] - field[index]));
            let next_matrix = system(&next);
            if energy(&next_matrix, &next) <= present + 1.0e-12 * present.abs() || share < 1.0e-6 {
                break (next, next_matrix);
            }
            share /= 2.0;
        };
        let (before, after) = (pressure(&field, [1.0, 1.0]), pressure(&next, [1.0, 1.0]));
        (field, matrix) = (next, next_matrix);
        if share == 1.0 && (after - before).abs() <= 1.0e-10 * after {
            return Ok(after / area);
        }
    }
    Err(AnalysisError::NotConverged { iterations: PARTIAL_CONTACT_STEPS })
}

/// Weight of a block width × length × height, for a density; `FoundationData::weight` for the other footings.
pub fn footing_weight([width, length, height]: [f64; 3], density: f64) -> f64 {
    weight(width * length * height, density)
}

pub(crate) fn weight(volume: f64, density: f64) -> f64 {
    volume * density * 9.81
}

/// The ground's reaction at the base of a footing, from the one at its top: the horizontal force acts at the height of
/// the footing, M − r × R with r = (0, 0, −h), and the ground carries its weight.
pub fn footing_base_reaction([x, y, vertical, moment_x, moment_y, torsion]: [f64; 6], height: f64, weight: f64) -> [f64; 6] {
    [x, y, vertical + weight, moment_x - height * y, moment_y + height * x, torsion]
}
