// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Static Gazetas stiffness components for rectangular rigid foundations in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GazetasFoundationInput {
    pub shear_modulus: f64,
    pub poisson_ratio: f64,
    pub half_width: f64,
    pub half_length: f64,
    pub embedment_depth: f64,
    pub contact_height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GazetasFoundationStiffness {
    pub aspect_ratio: f64,
    pub horizontal_y_surface: f64,
    pub rocking_x_surface: f64,
    pub rocking_y_surface: f64,
    pub torsion_surface: f64,
    pub embedment_factor_y: f64,
    pub horizontal_y_embedded: f64,
    pub coupling_y_rx: f64,
}

pub fn gazetas_rectangular_foundation(input: &GazetasFoundationInput) -> Result<GazetasFoundationStiffness, AnalysisError> {
    let valid_geometry = input.half_width.is_finite()
        && input.half_width > 0.0
        && input.half_length.is_finite()
        && input.half_length >= input.half_width
        && input.embedment_depth.is_finite()
        && input.embedment_depth >= 0.0
        && input.contact_height.is_finite()
        && input.contact_height >= 0.0
        && input.contact_height <= input.embedment_depth;
    if !valid_geometry
        || !input.shear_modulus.is_finite()
        || input.shear_modulus <= 0.0
        || !input.poisson_ratio.is_finite()
        || !(0.0..0.5).contains(&input.poisson_ratio)
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Node, index: 0 });
    }
    let b = input.half_width;
    let l = input.half_length;
    let g = input.shear_modulus;
    let nu = input.poisson_ratio;
    let aspect_ratio = b / l;
    let inertia_x = 4.0 * l * b.powi(3) / 3.0;
    let inertia_y = 4.0 * b * l.powi(3) / 3.0;
    let inertia_z = inertia_x + inertia_y;
    let horizontal_y_surface = 2.0 * g * l / (2.0 - nu) * (2.0 + 2.50 * aspect_ratio.powf(0.85));
    let rocking_x_surface = g / (1.0 - nu) * inertia_x.powf(0.75) * (l / b).powf(0.25) * (2.4 + 0.5 * b / l);
    let rocking_y_surface = g / (1.0 - nu) * inertia_y.powf(0.75) * 3.0 * (l / b).powf(0.15);
    let torsion_surface = 3.5 * g * inertia_z.powf(0.75) * (b / l).powf(0.4) * (inertia_z / b.powi(4)).powf(0.2);
    let d = input.embedment_depth;
    let contact = input.contact_height;
    let sidewall_area = 2.0 * contact * (2.0 * b + 2.0 * l);
    let wall_centroid_depth = d - contact / 2.0;
    let embedment_factor_y = if d == 0.0 && contact == 0.0 {
        1.0
    } else {
        (1.0 + 0.15 * (d / b).sqrt()) * (1.0 + 0.52 * ((wall_centroid_depth / b) * (sidewall_area / l.powi(2))).powf(0.4))
    };
    let horizontal_y_embedded = horizontal_y_surface * embedment_factor_y;
    let coupling_y_rx = contact * horizontal_y_embedded / 3.0;
    Ok(GazetasFoundationStiffness {
        aspect_ratio,
        horizontal_y_surface,
        rocking_x_surface,
        rocking_y_surface,
        torsion_surface,
        embedment_factor_y,
        horizontal_y_embedded,
        coupling_y_rx,
    })
}

pub fn translate_foundation_impedance(stiffness: [[f64; 6]; 6], offset: [f64; 3]) -> [[f64; 6]; 6] {
    let mut transform = [[0.0; 6]; 6];
    for (dof, row) in transform.iter_mut().enumerate() {
        row[dof] = 1.0;
    }
    for (axis, row) in transform.iter_mut().enumerate().take(3) {
        for rotation in 0..3 {
            let mut rotation_vector = [0.0; 3];
            rotation_vector[rotation] = 1.0;
            row[3 + rotation] = cross(rotation_vector, offset)[axis];
        }
    }
    let mut transposed_product = [[0.0; 6]; 6];
    for row in 0..6 {
        for column in 0..6 {
            transposed_product[row][column] = (0..6).map(|index| transform[index][row] * stiffness[index][column]).sum();
        }
    }
    let mut transformed = [[0.0; 6]; 6];
    for row in 0..6 {
        for column in 0..6 {
            transformed[row][column] = (0..6).map(|index| transposed_product[row][index] * transform[index][column]).sum();
        }
    }
    transformed
}

fn cross(vector: [f64; 3], point: [f64; 3]) -> [f64; 3] {
    [vector[1] * point[2] - vector[2] * point[1], vector[2] * point[0] - vector[0] * point[2], vector[0] * point[1] - vector[1] * point[0]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() <= expected.abs().max(1.0) * 1.0e-9, "actual={actual}, expected={expected}");
    }

    #[test]
    fn embedded_rectangular_foundation_matches_reference_vector() {
        let check = gazetas_rectangular_foundation(&GazetasFoundationInput {
            shear_modulus: 50_000_000.0,
            poisson_ratio: 0.30,
            half_width: 2.0,
            half_length: 3.0,
            embedment_depth: 1.5,
            contact_height: 1.5,
        })
        .expect("valid Gazetas input");
        close(check.aspect_ratio, 2.0 / 3.0);
        close(check.horizontal_y_surface, 665_502_165.046_119);
        close(check.embedment_factor_y, 1.772_308_677);
        close(check.horizontal_y_embedded, 1_179_475_261.594_046);
        close(check.coupling_y_rx, 589_737_630.797_023);
    }

    #[test]
    fn surface_foundation_has_no_embedment_amplification_or_coupling() {
        let check = gazetas_rectangular_foundation(&GazetasFoundationInput {
            shear_modulus: 50_000_000.0,
            poisson_ratio: 0.3,
            half_width: 2.0,
            half_length: 3.0,
            embedment_depth: 0.0,
            contact_height: 0.0,
        })
        .expect("surface foundation");
        assert_eq!(check.embedment_factor_y, 1.0);
        assert_eq!(check.coupling_y_rx, 0.0);
    }

    #[test]
    fn invalid_geometry_and_material_are_rejected() {
        let mut input = GazetasFoundationInput {
            shear_modulus: 50_000_000.0,
            poisson_ratio: 0.3,
            half_width: 2.0,
            half_length: 3.0,
            embedment_depth: 1.5,
            contact_height: 1.5,
        };
        input.half_length = 1.0;
        assert!(gazetas_rectangular_foundation(&input).is_err());
        input.half_length = 3.0;
        input.contact_height = 2.0;
        assert!(gazetas_rectangular_foundation(&input).is_err());
        input.contact_height = 1.5;
        input.poisson_ratio = 0.5;
        assert!(gazetas_rectangular_foundation(&input).is_err());
    }

    #[test]
    fn impedance_transport_is_symmetric_and_conserves_a_local_reference() {
        let mut stiffness = [[0.0; 6]; 6];
        stiffness[1][1] = 100.0;
        stiffness[3][3] = 20.0;
        stiffness[1][3] = 10.0;
        stiffness[3][1] = 10.0;
        let local = translate_foundation_impedance(stiffness, [0.0; 3]);
        assert_eq!(local, stiffness);
        let moved = translate_foundation_impedance(stiffness, [0.0, 0.0, -2.0]);
        close(moved[3][3], 460.0);
        close(moved[1][3], 210.0);
        let transposed = std::array::from_fn(|row| std::array::from_fn(|column| moved[column][row]));
        assert_eq!(moved, transposed);
    }
}
