// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The lowest positive eigenvalues of K·x = λ·B·x, K positive definite, B symmetric: a mass or a geometric stiffness.
//!
//! Block Lanczos on K⁻¹·B, symmetric in the product x·K·y, with every vector kept orthogonal to all the others.
//! K is factored once. The answer stands only if a Sturm count finds as many eigenvalues below it as were computed.

use crate::error::AnalysisError;
use crate::sparse::{Factor, Skyline, SparseMatrix, dot};
use std::collections::BTreeMap;

const BLOCK: usize = 4;
/// Error of a vector in the norm of K; that of its eigenvalue goes with the square.
const RESIDUAL: f64 = 1.0e-9;

pub(crate) struct Eigen {
    /// Ascending, each with its vector, x·B·x = 1.
    pub pairs: Vec<(f64, Vec<f64>)>,
    /// Vectors of the basis it took.
    pub iterations: usize,
}

struct Basis<'a> {
    stiffness: &'a SparseMatrix,
    other: &'a SparseMatrix,
    factor: Factor<'a>,
    vectors: Vec<Vec<f64>>,
    /// K times each vector.
    images: Vec<Vec<f64>>,
    /// vᵢ·B·vⱼ.
    projected: Vec<Vec<f64>>,
    seed: u64,
}

impl Basis<'_> {
    fn length(&self, vector: &[f64]) -> f64 {
        dot(vector, &self.stiffness.multiply(vector)).max(0.0).sqrt()
    }

    fn clear_of_the_others(&self, vector: &mut [f64]) {
        for (own, image) in self.vectors.iter().zip(&self.images) {
            let share = dot(image, vector);
            vector.iter_mut().zip(own).for_each(|(value, own)| *value -= share * own);
        }
    }

    /// Adds the part of a vector that the basis lacks, unless it is noise on the given scale.
    fn add(&mut self, mut vector: Vec<f64>, scale: f64) {
        let mut before = scale;
        for _ in 0..5 {
            self.clear_of_the_others(&mut vector);
            let length = self.length(&vector);
            if !length.is_finite() || length <= 1.0e-12 * scale {
                return;
            }
            if length > 0.5 * before {
                vector.iter_mut().for_each(|value| *value /= length);
                self.images.push(self.stiffness.multiply(&vector));
                self.vectors.push(vector);
                return;
            }
            before = length;
        }
    }

    /// Fresh directions, free of what B does not see.
    fn add_random(&mut self, count: usize) {
        for _ in 0..count {
            let vector = (0..self.stiffness.rows)
                .map(|_| {
                    self.seed ^= self.seed << 13;
                    self.seed ^= self.seed >> 7;
                    self.seed ^= self.seed << 17;
                    (self.seed >> 11) as f64 / (1_u64 << 53) as f64 - 0.5
                })
                .collect::<Vec<_>>();
            let seen = self.factor.solve(&self.other.multiply(&vector));
            let length = self.length(&seen);
            if length > 0.0 {
                self.add(seen.into_iter().map(|value| value / length).collect(), 1.0);
            }
        }
    }

    /// Extends the projected matrix to the vectors from `start` on; returns K⁻¹·B times them, clear of the basis.
    fn advance(&mut self, start: usize) -> Vec<Vec<f64>> {
        let mut beyond = Vec::new();
        for index in start..self.vectors.len() {
            let seen = self.other.multiply(&self.vectors[index]);
            let row = self.vectors[..=index].iter().map(|vector| dot(vector, &seen)).collect::<Vec<_>>();
            self.projected.push(row);
            beyond.push(self.factor.solve(&seen));
        }
        for vector in &mut beyond {
            self.clear_of_the_others(vector);
            self.clear_of_the_others(vector);
        }
        beyond
    }

    fn combine(&self, weights: &[f64]) -> Vec<f64> {
        let mut sum = vec![0.0; self.stiffness.rows];
        for (vector, weight) in self.vectors.iter().zip(weights) {
            sum.iter_mut().zip(vector).for_each(|(sum, value)| *sum += weight * value);
        }
        sum
    }
}

/// The lowest modes of a structure; what nothing holds moves as a body, with eigenvalue zero. `turning` are the rotations that
/// move no node: the joints of a pinned structure may spin through them without any strain, which is not one of its modes.
pub(crate) fn lowest_with_bodies(
    stiffness: &SparseMatrix,
    mass: &SparseMatrix,
    count: usize,
    free: &[usize],
    turning: &[usize],
) -> Result<Eigen, AnalysisError> {
    match lowest(stiffness, mass, count, free) {
        Ok(found) if !found.pairs.iter().any(|(_, vector)| strains_nothing(stiffness, vector)) => return Ok(found),
        Ok(_) | Err(AnalysisError::Singular { .. }) => {}
        refused => return refused,
    }
    let (held, spins) = idle_spins(stiffness, mass, turning);
    let regular = if spins.is_empty() { lowest(&held, mass, count, free) } else { Err(AnalysisError::Singular { dof: 0 }) };
    let mut found = match regular {
        Err(AnalysisError::Singular { .. }) => {
            // K + α·M has the same vectors and eigenvalues greater by α, of the size of the least of K's own.
            let ratios = held.diagonal().into_iter().zip(mass.diagonal()).filter(|(elastic, inertia)| *elastic > 0.0 && *inertia > 0.0);
            let least = ratios.map(|(elastic, inertia)| elastic / inertia).fold(f64::INFINITY, f64::min);
            let raise = if least.is_finite() { least } else { 1.0 };
            let mut found = lowest(&held.plus(mass, raise), mass, count + spins.len(), free)?;
            found.pairs.iter_mut().for_each(|(value, _)| *value = (*value - raise).max(0.0));
            found
        }
        found => found?,
    };
    found.pairs.iter_mut().filter(|(_, vector)| strains_nothing(stiffness, vector)).for_each(|(value, _)| *value = 0.0);
    let images = spins.iter().map(|spin| mass.multiply(spin)).collect::<Vec<_>>();
    let spinning = |vector: &[f64]| images.iter().map(|image| dot(image, vector).powi(2)).sum::<f64>() > 1.0 - 1.0e-6;
    found.pairs.retain(|(value, vector)| *value > 0.0 || !spinning(vector));
    found.pairs.truncate(count);
    Ok(found)
}

/// The rotations without strain and without displacement: K with those that have no mass held, and the others with x·M·x = 1.
fn idle_spins(stiffness: &SparseMatrix, mass: &SparseMatrix, turning: &[usize]) -> (SparseMatrix, Vec<Vec<f64>>) {
    let part = stiffness.part(turning);
    let skyline = Skyline::new([&part, &part]);
    let (factor, idle) = skyline.factor_held(&part);
    let own = part.diagonal();
    let (mut held, mut spins) = (vec![BTreeMap::new(); stiffness.rows], Vec::<Vec<f64>>::new());
    for index in idle {
        // Unit rotation at this freedom, none at the others found idle.
        let mut load = vec![0.0; turning.len()];
        load[index] = own[index];
        let mut spin = vec![0.0; stiffness.rows];
        turning.iter().zip(factor.solve(&load)).for_each(|(row, value)| spin[*row] = value);
        if !strains_nothing(stiffness, &spin) {
            continue;
        }
        let whole = dot(&spin, &mass.multiply(&spin));
        for other in &spins {
            let share = dot(other, &mass.multiply(&spin));
            spin.iter_mut().zip(other).for_each(|(value, other)| *value -= share * other);
        }
        let own_mass = dot(&spin, &mass.multiply(&spin));
        if own_mass <= 1.0e-10 * whole {
            held[turning[index]].insert(turning[index], own[index]);
        } else {
            spin.iter_mut().for_each(|value| *value /= own_mass.sqrt());
            spins.push(spin);
        }
    }
    (stiffness.plus(&SparseMatrix::assemble(held), 1.0), spins)
}

/// Whether the terms of φᵀ·K·φ cancel to within their rounding: the motion is that of a body.
fn strains_nothing(stiffness: &SparseMatrix, vector: &[f64]) -> bool {
    let (mut energy, mut sizes) = (0.0, 0.0);
    for (row, own) in vector.iter().enumerate() {
        for entry in stiffness.offsets[row]..stiffness.offsets[row + 1] {
            let term = own * stiffness.values[entry] * vector[stiffness.columns[entry]];
            energy += term;
            sizes += term.abs();
        }
    }
    energy <= 1.0e-13 * sizes
}

pub(crate) fn lowest(stiffness: &SparseMatrix, other: &SparseMatrix, count: usize, free: &[usize]) -> Result<Eigen, AnalysisError> {
    let size = stiffness.rows;
    let skyline = Skyline::new([stiffness, other]);
    let factor = skyline.factor(stiffness, other, 0.0, free)?;
    if let Some(dof) = factor.weak {
        return Err(AnalysisError::Singular { dof });
    }
    let limit = size.min(20 * count + 400);
    let mut basis = Basis { stiffness, other, factor, vectors: Vec::new(), images: Vec::new(), projected: Vec::new(), seed: 0x9E37_79B9_7F4A_7C15 };
    basis.add_random(BLOCK);
    let (mut start, mut next_check) = (0, 2 * count + 2 * BLOCK);
    loop {
        let reached = basis.vectors.len();
        let beyond = basis.advance(start);
        let closed = reached == start;
        if closed || reached >= next_check || reached >= limit {
            next_check = reached + reached / 4 + BLOCK;
            let (values, weights) = symmetric_eigen(&basis.projected);
            let greatest = values.iter().fold(0.0_f64, |greatest, value| greatest.max(value.abs()));
            // Descending, the positive ones: 1/λ.
            let mut ranks = (0..values.len()).filter(|rank| values[*rank] > 1.0e-13 * greatest).collect::<Vec<_>>();
            ranks.sort_by(|a, b| values[*b].total_cmp(&values[*a]));
            let settled = |rank: &usize| {
                let mut rest = vec![0.0; size];
                for (vector, weight) in beyond.iter().zip(&weights[*rank][start..]) {
                    rest.iter_mut().zip(vector).for_each(|(sum, value)| *sum += weight * value);
                }
                basis.length(&rest) <= RESIDUAL * values[*rank]
            };
            if ranks.len() >= count && ranks[..count].iter().all(settled) {
                let eigenvalues = ranks.iter().map(|rank| 1.0 / values[*rank]).collect::<Vec<_>>();
                if all_found(&skyline, stiffness, other, &eigenvalues, count, free)? {
                    let unit = |rank: &usize| weights[*rank].iter().map(|weight| weight / values[*rank].sqrt()).collect::<Vec<_>>();
                    let pairs = ranks[..count].iter().zip(eigenvalues).map(|(rank, value)| (value, basis.combine(&unit(rank)))).collect();
                    return Ok(Eigen { pairs: steady(pairs, other), iterations: reached });
                }
                basis.add_random(BLOCK);
            }
            if reached >= limit {
                return Err(AnalysisError::NotConverged { iterations: reached });
            }
            if closed {
                basis.add_random(1);
                if basis.vectors.len() == reached {
                    return Err(AnalysisError::NotConverged { iterations: reached });
                }
            }
            start = reached;
            let scale = greatest;
            beyond.into_iter().for_each(|vector| basis.add(vector, scale));
        } else {
            start = reached;
            let scale = basis.projected.iter().enumerate().fold(0.0_f64, |greatest, (index, row)| greatest.max(row[index].abs()));
            beyond.into_iter().for_each(|vector| basis.add(vector, scale));
        }
    }
}

/// Counts the eigenvalues below a value that lies in a gap just over the ones asked for (Sturm).
fn all_found(
    skyline: &Skyline,
    stiffness: &SparseMatrix,
    other: &SparseMatrix,
    eigenvalues: &[f64],
    count: usize,
    free: &[usize],
) -> Result<bool, AnalysisError> {
    let mut last = count - 1;
    while last + 1 < eigenvalues.len() && eigenvalues[last + 1] < eigenvalues[last] * 1.001 {
        last += 1;
    }
    let gap = eigenvalues.get(last + 1).map_or(0.02, |next| (next / eigenvalues[last] - 1.0).min(0.02));
    let mut refused = None;
    for share in [0.5, 0.4, 0.3] {
        match skyline.factor(stiffness, other, eigenvalues[last] * (1.0 + share * gap), free) {
            Ok(factor) => return Ok(factor.negative == last + 1),
            Err(error) => refused = Some(error),
        }
    }
    refused.map_or(Ok(false), Err)
}

/// One choice of sign and, for a repeated eigenvalue, of its vectors: a unit displacement of every freedom excites only the first.
fn steady(mut pairs: Vec<(f64, Vec<f64>)>, other: &SparseMatrix) -> Vec<(f64, Vec<f64>)> {
    let excited = other.multiply(&vec![1.0; other.rows]);
    let mut start = 0;
    while start < pairs.len() {
        let end = (start..pairs.len()).find(|index| pairs[*index].0 > pairs[start].0 * (1.0 + 1.0e-8)).unwrap_or(pairs.len());
        for index in (start + 1..end).rev() {
            let (first, second) = (dot(&excited, &pairs[start].1), dot(&excited, &pairs[index].1));
            let length = first.hypot(second);
            if length > 0.0 {
                let (cos, sin) = (first / length, second / length);
                let (left, right) = pairs.split_at_mut(index);
                for (a, b) in left[start].1.iter_mut().zip(&mut right[0].1) {
                    (*a, *b) = (cos * *a + sin * *b, cos * *b - sin * *a);
                }
            }
        }
        start = end;
    }
    for (_, vector) in &mut pairs {
        let sum = dot(&excited, vector);
        let sizes = excited.iter().zip(&*vector).map(|(a, b)| (a * b).abs()).sum::<f64>();
        let greatest = vector.iter().fold(0.0_f64, |greatest, value| greatest.max(value.abs()));
        let first = vector.iter().copied().find(|value| value.abs() > 0.999 * greatest).unwrap_or(0.0);
        if (if sum.abs() > 1.0e-6 * sizes { sum } else { first }) < 0.0 {
            vector.iter_mut().for_each(|value| *value = -*value);
        }
    }
    pairs
}

/// Eigenvalues and unit eigenvectors of a small symmetric matrix given by its lower rows (cyclic Jacobi).
fn symmetric_eigen(lower: &[Vec<f64>]) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = lower.len();
    let mut matrix = (0..n).map(|row| (0..n).map(|column| lower[row.max(column)][row.min(column)]).collect::<Vec<_>>()).collect::<Vec<_>>();
    let mut vectors = (0..n).map(|row| (0..n).map(|column| if row == column { 1.0 } else { 0.0 }).collect::<Vec<f64>>()).collect::<Vec<_>>();
    let size = matrix.iter().flatten().map(|value| value * value).sum::<f64>().sqrt();
    for _ in 0..60 {
        let off = (0..n).flat_map(|row| (0..row).map(move |column| (row, column))).map(|(row, column)| matrix[row][column].powi(2)).sum::<f64>().sqrt();
        if off <= 1.0e-16 * size {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let apq = matrix[p][q];
                if apq.abs() <= 1.0e-18 * size {
                    continue;
                }
                let theta = (matrix[q][q] - matrix[p][p]) / (2.0 * apq);
                let tangent = theta.signum() / (theta.abs() + theta.hypot(1.0));
                let cos = 1.0 / tangent.hypot(1.0);
                let sin = tangent * cos;
                for row in &mut matrix {
                    (row[p], row[q]) = (cos * row[p] - sin * row[q], sin * row[p] + cos * row[q]);
                }
                for table in [&mut matrix, &mut vectors] {
                    let (left, right) = table.split_at_mut(q);
                    for (a, b) in left[p].iter_mut().zip(&mut right[0]) {
                        (*a, *b) = (cos * *a - sin * *b, sin * *a + cos * *b);
                    }
                }
            }
        }
    }
    ((0..n).map(|index| matrix[index][index]).collect(), vectors)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matrix(n: usize, entry: impl Fn(usize, usize) -> f64) -> SparseMatrix {
        let row = |row: usize| (0..n).map(|column| (column, entry(row, column))).filter(|(_, value)| *value != 0.0).collect::<BTreeMap<_, _>>();
        SparseMatrix::assemble((0..n).map(row).collect())
    }

    /// A square net of n x n strings: λ = 4·sin²(iπ/2(n + 1)) + 4·sin²(jπ/2(n + 1)), every i ≠ j twice.
    #[test]
    fn repeated_eigenvalues_are_all_found() {
        let side = 12;
        let net = matrix(side * side, |a, b| {
            let distance = (a / side).abs_diff(b / side) + (a % side).abs_diff(b % side);
            [4.0, -1.0, 0.0][distance.min(2)]
        });
        let unit = matrix(side * side, |a, b| f64::from(u8::from(a == b)));
        let wave = |index: usize| 4.0 * (index as f64 * std::f64::consts::PI / 2.0 / (side + 1) as f64).sin().powi(2);
        let mut expected = (1..=side).flat_map(|i| (1..=side).map(move |j| (i, j))).map(|(i, j)| wave(i) + wave(j)).collect::<Vec<_>>();
        expected.sort_by(f64::total_cmp);
        let free = (0..side * side).collect::<Vec<_>>();
        for count in [1, 2, 5, 30] {
            let found = lowest(&net, &unit, count, &free).expect("modes").pairs;
            assert_eq!(found.len(), count);
            for ((value, vector), expected) in found.iter().zip(&expected) {
                assert!((value / expected - 1.0).abs() < 1.0e-12, "{value} against {expected}");
                let image = net.multiply(vector);
                assert!(image.iter().zip(vector).all(|(image, own)| (image - value * own).abs() < 1.0e-7));
            }
        }
    }

    /// Only the positive ones count: diagonal K and B give λ = k/b, here 5/1 and 9/1 beyond greater negative ones.
    #[test]
    fn negative_eigenvalues_are_passed_over() {
        let stiffness = matrix(6, |a, b| if a == b { [2.0, 5.0, 3.0, 9.0, 4.0, 7.0][a] } else { 0.0 });
        let other = matrix(6, |a, b| if a == b { [-100.0, 1.0, -50.0, 1.0, 0.0, 0.0][a] } else { 0.0 });
        let free = [0, 1, 2, 3, 4, 5];
        let found = lowest(&stiffness, &other, 2, &free).expect("two").pairs;
        assert!((found[0].0 - 5.0).abs() < 1.0e-12 && (found[1].0 - 9.0).abs() < 1.0e-12);
        assert!(matches!(lowest(&stiffness, &other, 3, &free), Err(AnalysisError::NotConverged { .. })));
    }

    /// Two equal masses joined by a spring and held by nothing: λ = 0 and 2k/m.
    #[test]
    fn a_free_body_has_a_mode_at_zero() {
        let stiffness = matrix(2, |a, b| if a == b { 3.0 } else { -3.0 });
        let mass = matrix(2, |a, b| if a == b { 2.0 } else { 0.0 });
        assert!(matches!(lowest(&stiffness, &mass, 1, &[0, 1]), Err(AnalysisError::Singular { .. })));
        let found = lowest_with_bodies(&stiffness, &mass, 2, &[0, 1], &[]).expect("two modes").pairs;
        assert!(found[0].0 == 0.0 && (found[1].0 - 3.0).abs() < 1.0e-12);
        assert!(found[0].1.iter().all(|value| (value - 0.5).abs() < 1.0e-12));
    }
}
