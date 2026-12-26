// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Three- and four-node flat shells: isoparametric membrane and thick plate with the transverse
//! shear tied at the mid-sides (Dvorkin and Bathe 1984 for four nodes, Lee and Bathe 2004 for
//! three), six degrees of freedom per node (local order u, v, w, θx, θy, θz). A small stiffness
//! ties the rotation about the normal to the membrane's own. Forces are in N/m.

use crate::geom::V3;
use crate::{AnalysisModel, Shell};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ShellResult<T = f64> {
    pub membrane_forces: [T; 3],
    /// The means over the shell of the membrane forces times the distance from its centre along the first and the second axis (N).
    pub membrane_moments: [[T; 3]; 2],
    pub plate_moments: [T; 3],
    pub transverse_shear: [T; 2],
    pub soil_pressure: [T; 3],
}

/// Rows and columns are laid out for four nodes; a triangle leaves the last ones at zero.
pub(crate) struct ShellData {
    nodes: Vec<usize>,
    pub(crate) material: usize,
    thickness: f64,
    rotation: [[f64; 3]; 3],
    load_shares: [f64; 4],
    mass: [[f64; 4]; 4],
    stiffness: Vec<[f64; 24]>,
    b_matrices: Vec<[[f64; 8]; 3]>,
    integration_weights: Vec<f64>,
    integration_points: Vec<[f64; 2]>,
    bending_matrices: Vec<[[f64; 24]; 3]>,
    shear_matrices: Vec<[[f64; 24]; 2]>,
    d: [[f64; 3]; 3],
    bending_d: [[f64; 3]; 3],
    shear_d: [[f64; 2]; 2],
}

/// The shape functions and their derivatives along the two natural axes.
fn shapes(count: usize, xi: f64, eta: f64) -> ([f64; 4], [f64; 4], [f64; 4]) {
    if count == 3 {
        return ([1.0 - xi - eta, xi, eta, 0.0], [-1.0, 1.0, 0.0, 0.0], [-1.0, 0.0, 1.0, 0.0]);
    }
    (
        [(1.0 - xi) * (1.0 - eta) / 4.0, (1.0 + xi) * (1.0 - eta) / 4.0, (1.0 + xi) * (1.0 + eta) / 4.0, (1.0 - xi) * (1.0 + eta) / 4.0],
        [-(1.0 - eta) / 4.0, (1.0 - eta) / 4.0, (1.0 + eta) / 4.0, -(1.0 + eta) / 4.0],
        [-(1.0 - xi) / 4.0, -(1.0 + xi) / 4.0, (1.0 + xi) / 4.0, (1.0 - xi) / 4.0],
    )
}

/// The covariant transverse shear along both natural axes at a point, as rows over the 24 local
/// degrees of freedom: w,s + x,s·θy − y,s·θx.
fn covariant_shear(coordinates: &[[f64; 2]], xi: f64, eta: f64) -> [[f64; 24]; 2] {
    let (shape, d_xi, d_eta) = shapes(coordinates.len(), xi, eta);
    [d_xi, d_eta].map(|derivative| {
        let x_s: f64 = coordinates.iter().zip(derivative).map(|(point, d)| point[0] * d).sum();
        let y_s: f64 = coordinates.iter().zip(derivative).map(|(point, d)| point[1] * d).sum();
        let mut row = [0.0; 24];
        for node in 0..coordinates.len() {
            row[node * 6 + 2] = derivative[node];
            row[node * 6 + 3] = -y_s * shape[node];
            row[node * 6 + 4] = x_s * shape[node];
        }
        row
    })
}

/// Local axes: x along the first edge, z the normal that sees the nodes counter-clockwise.
pub(crate) fn axes(positions: &[V3]) -> Option<[V3; 3]> {
    let [first, second, third, ..] = positions else { return None };
    let edge = *second - *first;
    let normal = edge.cross(*third - *first).normalized();
    if edge.len() <= 1.0e-10 || normal.len() < 0.5 {
        return None;
    }
    let x_axis = edge.normalized();
    Some([x_axis, normal.cross(x_axis).normalized(), normal])
}

pub(crate) fn data(model: &AnalysisModel, shell: &Shell) -> Option<ShellData> {
    let count = shell.nodes.len();
    if !(3..=4).contains(&count) {
        return None;
    }
    let positions: Vec<V3> = shell.nodes.iter().map(|node| model.nodes[*node].position).collect();
    let [x_axis, y_axis, normal] = axes(&positions)?;
    let rotation = [[x_axis.x, x_axis.y, x_axis.z], [y_axis.x, y_axis.y, y_axis.z], [normal.x, normal.y, normal.z]];
    let coordinates: Vec<[f64; 2]> = positions
        .iter()
        .map(|point| {
            let relative = *point - positions[0];
            [relative.dot(x_axis), relative.dot(y_axis)]
        })
        .collect();
    let material = &model.materials[shell.material];
    let factor = material.elastic_modulus * shell.thickness / (1.0 - material.poisson.powi(2));
    let d = [[factor, factor * material.poisson, 0.0], [factor * material.poisson, factor, 0.0], [0.0, 0.0, factor * (1.0 - material.poisson) / 2.0]];
    let bending_factor = material.elastic_modulus * shell.thickness.powi(3) / (12.0 * (1.0 - material.poisson.powi(2)));
    let bending_d = [
        [bending_factor, bending_factor * material.poisson, 0.0],
        [bending_factor * material.poisson, bending_factor, 0.0],
        [0.0, 0.0, bending_factor * (1.0 - material.poisson) / 2.0],
    ];
    let shear_d = [[material.shear_modulus() * shell.thickness * 5.0 / 6.0, 0.0], [0.0, material.shear_modulus() * shell.thickness * 5.0 / 6.0]];
    let mut stiffness = vec![[0.0; 24]; count * 6];
    let mut load_shares = [0.0; 4];
    let mut mass = [[0.0; 4]; 4];
    let mut b_matrices = Vec::new();
    let mut integration_weights = Vec::new();
    let mut integration_points = Vec::new();
    let mut bending_matrices = Vec::new();
    let mut shear_matrices = Vec::new();
    // The mid-sides where the shear is tied, and the points of integration with their weight.
    let g = 1.0 / 3.0_f64.sqrt();
    let (tying, points) = if count == 3 {
        ([(0.5, 0.0), (0.0, 0.5), (0.5, 0.5), (0.5, 0.5)], vec![(1.0 / 6.0, 1.0 / 6.0), (2.0 / 3.0, 1.0 / 6.0), (1.0 / 6.0, 2.0 / 3.0)])
    } else {
        ([(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)], vec![(-g, -g), (g, -g), (g, g), (-g, g)])
    };
    let point_weight = if count == 3 { 1.0 / 6.0 } else { 1.0 };
    let tying = tying.map(|(xi, eta)| covariant_shear(&coordinates, xi, eta));
    let mut area = 0.0;
    for (xi, eta) in points {
        let (shape, d_xi, d_eta) = shapes(count, xi, eta);
        let mut j = [[0.0; 2]; 2];
        for node in 0..count {
            j[0][0] += coordinates[node][0] * d_xi[node];
            j[0][1] += coordinates[node][1] * d_xi[node];
            j[1][0] += coordinates[node][0] * d_eta[node];
            j[1][1] += coordinates[node][1] * d_eta[node];
        }
        let determinant = j[0][0] * j[1][1] - j[0][1] * j[1][0];
        if determinant <= 1.0e-12 || !determinant.is_finite() {
            return None;
        }
        let weight = determinant * point_weight;
        area += weight;
        integration_points.push(std::array::from_fn(|axis| (0..count).map(|node| shape[node] * coordinates[node][axis]).sum()));
        for row in 0..count {
            load_shares[row] += shape[row] * weight;
            for column in 0..count {
                mass[row][column] += shape[row] * shape[column] * weight;
            }
        }
        let mut b = [[0.0; 8]; 3];
        let mut bending = [[0.0; 24]; 3];
        for node in 0..count {
            let dx = (j[1][1] * d_xi[node] - j[0][1] * d_eta[node]) / determinant;
            let dy = (-j[1][0] * d_xi[node] + j[0][0] * d_eta[node]) / determinant;
            b[0][node * 2] = dx;
            b[1][node * 2 + 1] = dy;
            b[2][node * 2] = dy;
            b[2][node * 2 + 1] = dx;
            bending[0][node * 6 + 4] = dx;
            bending[1][node * 6 + 3] = -dy;
            bending[2][node * 6 + 3] = -dx;
            bending[2][node * 6 + 4] = dy;
        }
        // The shear interpolated from the mid-sides, then brought to the local axes.
        let mut shear = [[0.0; 24]; 2];
        for column in 0..24 {
            let [along_xi, along_eta] = if count == 3 {
                // Constant along every side: the third tie sets the turn c of the field.
                let (first, second) = (tying[0][0][column], tying[1][1][column]);
                let c = second - first - tying[2][1][column] + tying[2][0][column];
                [first + c * eta, second - c * xi]
            } else {
                [
                    ((1.0 - eta) * tying[0][0][column] + (1.0 + eta) * tying[1][0][column]) / 2.0,
                    ((1.0 - xi) * tying[2][1][column] + (1.0 + xi) * tying[3][1][column]) / 2.0,
                ]
            };
            shear[0][column] = (j[1][1] * along_xi - j[0][1] * along_eta) / determinant;
            shear[1][column] = (-j[1][0] * along_xi + j[0][0] * along_eta) / determinant;
        }
        let place = |index: usize| index / 2 * 6 + index % 2;
        for row in 0..count * 2 {
            for column in 0..count * 2 {
                stiffness[place(row)][place(column)] += (0..3).map(|r| (0..3).map(|c| b[r][row] * d[r][c] * b[c][column]).sum::<f64>()).sum::<f64>() * weight;
            }
        }
        for row in 0..count * 6 {
            for column in 0..count * 6 {
                stiffness[row][column] +=
                    (0..3).map(|r| (0..3).map(|c| bending[r][row] * bending_d[r][c] * bending[c][column]).sum::<f64>()).sum::<f64>() * weight;
                stiffness[row][column] += (0..2).map(|r| shear[r][row] * shear_d[r][r] * shear[r][column]).sum::<f64>() * weight;
            }
        }
        b_matrices.push(b);
        integration_weights.push(weight);
        bending_matrices.push(bending);
        shear_matrices.push(shear);
    }
    // The rotation about the normal has no stiffness of its own: it follows the membrane's mean one.
    let drilling = 1.0e-4 * material.elastic_modulus * shell.thickness * area;
    let mut mean_rotation = [0.0; 24];
    for (b, weight) in b_matrices.iter().zip(&integration_weights) {
        for node in 0..count {
            mean_rotation[node * 6] -= b[1][node * 2 + 1] * weight / (2.0 * area);
            mean_rotation[node * 6 + 1] += b[0][node * 2] * weight / (2.0 * area);
        }
    }
    for node in 0..count {
        let mut difference = mean_rotation.map(|value| -value);
        difference[node * 6 + 5] += 1.0;
        for row in 0..count * 6 {
            for column in 0..count * 6 {
                stiffness[row][column] += drilling * difference[row] * difference[column];
            }
        }
    }
    Some(ShellData {
        nodes: shell.nodes.clone(),
        material: shell.material,
        thickness: shell.thickness,
        rotation,
        load_shares,
        mass,
        stiffness,
        b_matrices,
        integration_weights,
        integration_points,
        bending_matrices,
        shear_matrices,
        d,
        bending_d,
        shear_d,
    })
}

pub(crate) fn assemble(data: &ShellData, rows: &mut [BTreeMap<usize, f64>]) {
    // Translations and rotations turn with the same matrix.
    let turn = |local: usize, global: usize| if local / 3 == global / 3 { data.rotation[local % 3][global % 3] } else { 0.0 };
    for node_i in 0..data.nodes.len() {
        for node_j in 0..data.nodes.len() {
            for i in 0..6 {
                for j in 0..6 {
                    let value = (0..6)
                        .flat_map(|r| (0..6).map(move |c| (r, c)))
                        .map(|(r, c)| turn(r, i) * data.stiffness[node_i * 6 + r][node_j * 6 + c] * turn(c, j))
                        .sum::<f64>();
                    if value != 0.0 {
                        *rows[data.nodes[node_i] * 6 + i].entry(data.nodes[node_j] * 6 + j).or_insert(0.0) += value;
                    }
                }
            }
        }
    }
}

pub(crate) fn foundation(data: &ShellData, rows: &mut [BTreeMap<usize, f64>], foundation: crate::ElasticFoundation) {
    for (i, node_i) in data.nodes.iter().enumerate() {
        for (j, node_j) in data.nodes.iter().enumerate() {
            for a in 0..3 {
                for b in 0..3 {
                    // The soil's moduli act along the shell's own axes.
                    let modulus: f64 = (0..3)
                        .map(|local| if local == 2 { foundation.normal_modulus } else { foundation.tangent_modulus } * data.rotation[local][a] * data.rotation[local][b])
                        .sum();
                    let stiffness = modulus * data.mass[i][j];
                    if stiffness != 0.0 {
                        *rows[node_i * 6 + a].entry(node_j * 6 + b).or_insert(0.0) += stiffness;
                    }
                }
            }
        }
    }
}

pub(crate) fn results(data: &ShellData, foundation: Option<crate::ElasticFoundation>, displacement: &[f64], thermal_delta: f64) -> ShellResult {
    ShellResult {
        membrane_forces: forces(data, displacement, thermal_delta),
        membrane_moments: membrane_moments(data, displacement),
        plate_moments: plate_moments(data, displacement),
        transverse_shear: transverse_shear(data, displacement),
        soil_pressure: soil_pressure(data, foundation, displacement),
    }
}

fn soil_pressure(data: &ShellData, foundation: Option<crate::ElasticFoundation>, displacement: &[f64]) -> [f64; 3] {
    let Some(foundation) = foundation else { return [0.0; 3] };
    let mut local = [0.0; 3];
    for &node in &data.nodes {
        for (axis, value) in local.iter_mut().enumerate() {
            *value += (0..3).map(|global| data.rotation[axis][global] * displacement[node * 6 + global]).sum::<f64>() / data.nodes.len() as f64;
        }
    }
    [-foundation.tangent_modulus * local[0], -foundation.tangent_modulus * local[1], -foundation.normal_modulus * local[2]]
}

pub(crate) fn self_weight(data: &ShellData, force: &mut [f64], density: f64, factor: f64) {
    for (node, share) in data.nodes.iter().zip(data.load_shares) {
        force[node * 6 + 2] -= density * data.thickness * 9.81 * factor * share;
    }
}

pub(crate) fn mass(data: &ShellData, rows: &mut [BTreeMap<usize, f64>], density: f64) {
    let factor = density * data.thickness;
    for (i, node_i) in data.nodes.iter().enumerate() {
        for (j, node_j) in data.nodes.iter().enumerate() {
            let value = factor * data.mass[i][j];
            for axis in 0..3 {
                *rows[node_i * 6 + axis].entry(node_j * 6 + axis).or_insert(0.0) += value;
            }
        }
    }
}

pub(crate) fn thermal(data: &ShellData, force: &mut [f64], delta: f64) {
    // The nodal forces of the free thermal strain (delta, delta, 0): ∫ Bᵀ·D·ε.
    for (b, weight) in data.b_matrices.iter().zip(&data.integration_weights) {
        for node in 0..data.nodes.len() {
            for axis in 0..2 {
                let local: f64 =
                    b.iter().enumerate().map(|(strain, row)| row[node * 2 + axis] * (data.d[strain][0] + data.d[strain][1]) * delta * weight).sum();
                for global in 0..3 {
                    force[data.nodes[node] * 6 + global] += local * data.rotation[axis][global];
                }
            }
        }
    }
}

fn forces(data: &ShellData, displacement: &[f64], thermal_delta: f64) -> [f64; 3] {
    let mut local = [0.0; 8];
    for node in 0..data.nodes.len() {
        for axis in 0..2 {
            local[node * 2 + axis] = (0..3).map(|global| data.rotation[axis][global] * displacement[data.nodes[node] * 6 + global]).sum();
        }
    }
    let mut resultant = [0.0; 3];
    for b in &data.b_matrices {
        let mut strain = [0.0; 3];
        for (row, value) in strain.iter_mut().enumerate() {
            *value = (0..8).map(|column| b[row][column] * local[column]).sum();
        }
        for (row, value) in resultant.iter_mut().enumerate() {
            *value += (0..3).map(|column| data.d[row][column] * strain[column]).sum::<f64>() / data.b_matrices.len() as f64
                - if row < 2 { (data.d[row][0] + data.d[row][1]) * thermal_delta / data.b_matrices.len() as f64 } else { 0.0 };
        }
    }
    resultant
}

/// A uniform change of temperature gives none.
fn membrane_moments(data: &ShellData, displacement: &[f64]) -> [[f64; 3]; 2] {
    let mut local = [0.0; 8];
    for (index, value) in local.iter_mut().enumerate().take(data.nodes.len() * 2) {
        *value = (0..3).map(|global| data.rotation[index % 2][global] * displacement[data.nodes[index / 2] * 6 + global]).sum();
    }
    let area: f64 = data.integration_weights.iter().sum();
    let points = || data.integration_points.iter().zip(&data.integration_weights);
    let centre: [f64; 2] = std::array::from_fn(|axis| points().map(|(point, weight)| point[axis] * weight).sum::<f64>() / area);
    let mut moments = [[0.0; 3]; 2];
    for ((point, weight), b) in points().zip(&data.b_matrices) {
        let strain: [f64; 3] = std::array::from_fn(|row| (0..8).map(|column| b[row][column] * local[column]).sum());
        for (axis, moment) in moments.iter_mut().enumerate() {
            for (row, value) in moment.iter_mut().enumerate() {
                let force: f64 = (0..3).map(|column| data.d[row][column] * strain[column]).sum();
                *value += force * (point[axis] - centre[axis]) * weight / area;
            }
        }
    }
    moments
}

/// Geometric stiffness of the membrane forces at a displacement, the same along the three axes; positive in compression.
fn geometric(model: &AnalysisModel, index: usize, data: &ShellData, displacement: &[f64], case: usize) -> [[f64; 4]; 4] {
    let thermal_delta: f64 = model
        .shell_thermal_loads
        .iter()
        .filter(|load| load.shell == index && load.case == case)
        .map(|load| load.uniform * model.materials[data.material].thermal_expansion)
        .sum();
    let mut membrane_displacement = [[0.0; 2]; 4];
    for (local, node) in membrane_displacement.iter_mut().zip(&data.nodes) {
        *local = std::array::from_fn(|axis| (0..3).map(|global| data.rotation[axis][global] * displacement[node * 6 + global]).sum());
    }
    let mut matrix = [[0.0; 4]; 4];
    for (b, weight) in data.b_matrices.iter().zip(&data.integration_weights) {
        let strain: [f64; 3] = std::array::from_fn(|row| {
            (0..4).flat_map(|node| (0..2).map(move |axis| (node, axis))).map(|(node, axis)| b[row][node * 2 + axis] * membrane_displacement[node][axis]).sum()
        });
        let stress: [f64; 3] = std::array::from_fn(|row| {
            let thermal = if row < 2 { (data.d[row][0] + data.d[row][1]) * thermal_delta } else { 0.0 };
            thermal - (0..3).map(|column| data.d[row][column] * strain[column]).sum::<f64>()
        });
        for node_i in 0..data.nodes.len() {
            let gi = [b[0][node_i * 2], b[1][node_i * 2 + 1]];
            for node_j in 0..data.nodes.len() {
                let gj = [b[0][node_j * 2], b[1][node_j * 2 + 1]];
                matrix[node_i][node_j] += weight * (gi[0] * (stress[0] * gj[0] + stress[2] * gj[1]) + gi[1] * (stress[2] * gj[0] + stress[1] * gj[1]));
            }
        }
    }
    matrix
}

pub(crate) fn geometric_loads(model: &AnalysisModel, index: usize, displacement: &[f64], case: usize) -> Result<Vec<[f64; 6]>, crate::AnalysisError> {
    let data = data(model, &model.shells[index]).ok_or(crate::AnalysisError::InvalidProperties { entity: crate::EntityKind::Shell, index })?;
    let matrix = geometric(model, index, &data, displacement, case);
    let mut loads = vec![[0.0; 6]; model.nodes.len()];
    for (row, node_i) in matrix.iter().zip(&data.nodes) {
        for (coefficient, node_j) in row.iter().zip(&data.nodes) {
            for axis in 0..3 {
                loads[*node_i][axis] += coefficient * displacement[node_j * 6 + axis];
            }
        }
    }
    Ok(loads)
}

pub(crate) fn assemble_geometric(model: &AnalysisModel, index: usize, data: &ShellData, displacement: &[f64], case: usize, rows: &mut [BTreeMap<usize, f64>]) {
    for (row, node_i) in geometric(model, index, data, displacement, case).iter().zip(&data.nodes) {
        for (coefficient, node_j) in row.iter().zip(&data.nodes) {
            for axis in 0..3 {
                *rows[node_i * 6 + axis].entry(node_j * 6 + axis).or_insert(0.0) += coefficient;
            }
        }
    }
}

fn plate_moments(data: &ShellData, displacement: &[f64]) -> [f64; 3] {
    let local = plate_displacement(data, displacement);
    let mut resultant = [0.0; 3];
    for bending in &data.bending_matrices {
        // Positive when it pulls the z− face, as the reinforcement reads it.
        let curvature: [f64; 3] = std::array::from_fn(|row| -(0..24).map(|column| bending[row][column] * local[column]).sum::<f64>());
        for (row, value) in resultant.iter_mut().enumerate() {
            *value += (0..3).map(|column| data.bending_d[row][column] * curvature[column]).sum::<f64>() / data.bending_matrices.len() as f64;
        }
    }
    resultant
}

fn transverse_shear(data: &ShellData, displacement: &[f64]) -> [f64; 2] {
    let local = plate_displacement(data, displacement);
    let mut resultant = [0.0; 2];
    for shear in &data.shear_matrices {
        let strain: [f64; 2] = std::array::from_fn(|row| (0..24).map(|column| shear[row][column] * local[column]).sum::<f64>());
        for (row, value) in resultant.iter_mut().enumerate() {
            *value += data.shear_d[row][row] * strain[row] / data.shear_matrices.len() as f64;
        }
    }
    resultant
}

/// The nodal displacements in the shell's axes: u, v, w, θx, θy, θz for each node.
fn plate_displacement(data: &ShellData, displacement: &[f64]) -> [f64; 24] {
    let mut local = [0.0; 24];
    for node in 0..data.nodes.len() {
        for dof in 0..6 {
            local[node * 6 + dof] = (0..3).map(|global| data.rotation[dof % 3][global] * displacement[data.nodes[node] * 6 + dof / 3 * 3 + global]).sum();
        }
    }
    local
}

pub(crate) fn edge_load(data: &ShellData, force: &mut [f64], load: &crate::ShellEdgeLoad, start_position: V3, end_position: V3) {
    let length = (end_position - start_position).len();
    let start = local_vector(data.rotation, load.global_start) + load.local_start;
    let end = local_vector(data.rotation, load.global_end) + load.local_end.unwrap_or(load.local_start);
    let start = [start.x, start.y, start.z];
    let end = [end.x, end.y, end.z];
    for (node, start_factor, end_factor) in
        [(data.nodes[load.edge], length / 3.0, length / 6.0), (data.nodes[(load.edge + 1) % data.nodes.len()], length / 6.0, length / 3.0)]
    {
        for axis in 0..3 {
            // From the shell's axes back to the global ones.
            force[node * 6 + axis] += (0..3).map(|local| data.rotation[local][axis] * (start[local] * start_factor + end[local] * end_factor)).sum::<f64>();
        }
    }
}

fn local_vector(rotation: [[f64; 3]; 3], point: V3) -> V3 {
    V3::new(
        rotation[0][0] * point.x + rotation[0][1] * point.y + rotation[0][2] * point.z,
        rotation[1][0] * point.x + rotation[1][1] * point.y + rotation[1][2] * point.z,
        rotation[2][0] * point.x + rotation[2][1] * point.y + rotation[2][2] * point.z,
    )
}

pub(crate) fn pressure_vector(data: &ShellData, force: &mut [f64], pressure: f64, direction: V3) {
    let direction = direction.normalized();
    for (node, share) in data.nodes.iter().zip(data.load_shares) {
        for (axis, component) in [direction.x, direction.y, direction.z].into_iter().enumerate() {
            force[node * 6 + axis] += pressure * share * component;
        }
    }
}

pub(crate) fn pressure(data: &ShellData, force: &mut [f64], pressure: f64) {
    for (node, share) in data.nodes.iter().zip(data.load_shares) {
        for axis in 0..3 {
            force[node * 6 + axis] += pressure * share * data.rotation[2][axis];
        }
    }
}
