// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Full-contact rectangular foundation stiffness with SI units.

use crate::{AnalysisError, EntityKind};

pub fn full_contact_foundation_stiffness(
    length: f64,
    width: f64,
    height: f64,
    normal_modulus: f64,
    tangent_modulus: f64,
) -> Result<[[f64; 12]; 12], AnalysisError> {
    full_contact_foundation_stiffness_with_faces(length, width, height, normal_modulus, tangent_modulus, [true; 6])
}

pub fn full_contact_foundation_stiffness_with_faces(
    length: f64,
    width: f64,
    height: f64,
    normal_modulus: f64,
    tangent_modulus: f64,
    active_faces: [bool; 6],
) -> Result<[[f64; 12]; 12], AnalysisError> {
    let valid = [length, width, height].into_iter().all(|value| value.is_finite() && value > 0.0)
        && [normal_modulus, tangent_modulus].into_iter().all(|value| value.is_finite() && value >= 0.0);
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let mut stiffness = [[0.0; 12]; 12];
    let gauss = 1.0 / 3.0_f64.sqrt();
    for (face, active) in active_faces.iter().enumerate() {
        if !active {
            continue;
        }
        let (first_span, second_span, moduli) = match face {
            0 | 1 => (length, width, [tangent_modulus, tangent_modulus, normal_modulus]),
            2 | 3 => (length, height, [tangent_modulus, normal_modulus, tangent_modulus]),
            _ => (width, height, [normal_modulus, tangent_modulus, tangent_modulus]),
        };
        for first in [-gauss, gauss] {
            for second in [-gauss, gauss] {
                let u = (first + 1.0) * 0.5;
                let v = (second + 1.0) * 0.5;
                let (x, y, z) = match face {
                    0 => (u * length, (v - 0.5) * width, -0.5 * height),
                    1 => (u * length, (v - 0.5) * width, 0.5 * height),
                    2 => (u * length, -0.5 * width, (v - 0.5) * height),
                    3 => (u * length, 0.5 * width, (v - 0.5) * height),
                    4 => (0.0, (u - 0.5) * width, (v - 0.5) * height),
                    _ => (length, (u - 0.5) * width, (v - 0.5) * height),
                };
                let point = [x, y, z];
                let end_factors = [1.0 - x / length, x / length];
                let mut basis = [[0.0; 3]; 12];
                for end in 0..2 {
                    for axis in 0..3 {
                        basis[end * 6 + axis][axis] = end_factors[end];
                        let rotational = cross(axis, point);
                        for component in 0..3 {
                            basis[end * 6 + 3 + axis][component] = end_factors[end] * rotational[component];
                        }
                    }
                }
                let weight = first_span * second_span * 0.25;
                for row in 0..12 {
                    for column in 0..12 {
                        stiffness[row][column] += weight * (0..3).map(|axis| moduli[axis] * basis[row][axis] * basis[column][axis]).sum::<f64>();
                    }
                }
            }
        }
    }
    Ok(stiffness)
}

fn cross(axis: usize, point: [f64; 3]) -> [f64; 3] {
    match axis {
        0 => [0.0, -point[2], point[1]],
        1 => [point[2], 0.0, -point[0]],
        _ => [-point[1], point[0], 0.0],
    }
}
