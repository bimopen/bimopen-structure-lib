// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Compressed-row sparse matrices, a Jacobi-preconditioned conjugate-gradient solver and a skyline LDLᵀ factorisation.

use crate::error::AnalysisError;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub(crate) struct SparseMatrix {
    pub rows: usize,
    pub offsets: Vec<usize>,
    pub columns: Vec<usize>,
    pub values: Vec<f64>,
}

impl SparseMatrix {
    pub fn assemble(rows: Vec<BTreeMap<usize, f64>>) -> Self {
        let mut offsets = Vec::with_capacity(rows.len() + 1);
        let mut columns = Vec::new();
        let mut values = Vec::new();
        offsets.push(0);
        for row in &rows {
            columns.extend(row.keys().copied());
            values.extend(row.values().copied());
            offsets.push(columns.len());
        }
        Self { rows: rows.len(), offsets, columns, values }
    }

    pub fn multiply(&self, vector: &[f64]) -> Vec<f64> {
        let mut result = vec![0.0; self.rows];
        for (row, output) in result.iter_mut().enumerate() {
            *output = (self.offsets[row]..self.offsets[row + 1]).map(|entry| self.values[entry] * vector[self.columns[entry]]).sum();
        }
        result
    }

    pub fn diagonal(&self) -> Vec<f64> {
        let own = |row: usize| (self.offsets[row]..self.offsets[row + 1]).find(|entry| self.columns[*entry] == row);
        (0..self.rows).map(|row| own(row).map_or(0.0, |entry| self.values[entry])).collect()
    }

    /// The rows and columns given, in their order.
    pub fn part(&self, chosen: &[usize]) -> Self {
        let place = chosen.iter().enumerate().map(|(place, row)| (*row, place)).collect::<BTreeMap<_, _>>();
        let entries = |row: usize| (self.offsets[row]..self.offsets[row + 1]).filter_map(|entry| Some((*place.get(&self.columns[entry])?, self.values[entry])));
        Self::assemble(chosen.iter().map(|row| entries(*row).collect()).collect())
    }

    pub fn plus(&self, other: &Self, factor: f64) -> Self {
        let mut rows = vec![BTreeMap::new(); self.rows];
        for (matrix, factor) in [(self, 1.0), (other, factor)] {
            for (row, sums) in rows.iter_mut().enumerate() {
                for entry in matrix.offsets[row]..matrix.offsets[row + 1] {
                    *sums.entry(matrix.columns[entry]).or_insert(0.0) += factor * matrix.values[entry];
                }
            }
        }
        Self::assemble(rows)
    }

    pub fn solve_spd(&self, rhs: &[f64], tolerance: f64, max_iterations: usize, free: &[usize]) -> Result<Vec<f64>, AnalysisError> {
        let n = rhs.len();
        if n == 0 {
            return Ok(Vec::new());
        }
        let rhs_norm = norm(rhs);
        if rhs_norm == 0.0 {
            return Ok(vec![0.0; n]);
        }
        let scale = self.values.iter().fold(0.0_f64, |maximum, value| maximum.max(value.abs()));
        if scale == 0.0 || !scale.is_finite() {
            return Err(AnalysisError::Singular { dof: free[0] });
        }
        let diagonal = self.diagonal();
        for row in 0..n {
            if diagonal[row] <= scale * 1.0e-14 || !diagonal[row].is_finite() {
                return Err(AnalysisError::Singular { dof: free[row] });
            }
        }

        let mut solution = vec![0.0; n];
        let mut residual = rhs.to_vec();
        let mut preconditioned: Vec<f64> = residual.iter().zip(&diagonal).map(|(r, d)| r / d).collect();
        let mut direction = preconditioned.clone();
        let mut rho = dot(&residual, &preconditioned);
        for iteration in 0..max_iterations {
            if norm(&residual) / rhs_norm <= tolerance {
                return Ok(solution);
            }
            let product = self.multiply(&direction);
            let curvature = dot(&direction, &product);
            if curvature <= 0.0 || !curvature.is_finite() {
                let dof = direction.iter().position(|value| value.abs() > tolerance).and_then(|row| free.get(row).copied()).unwrap_or(free[0]);
                return Err(AnalysisError::Singular { dof });
            }
            let alpha = rho / curvature;
            for i in 0..n {
                solution[i] += alpha * direction[i];
                residual[i] -= alpha * product[i];
            }
            if !solution.iter().all(|value| value.is_finite()) {
                return Err(AnalysisError::NotConverged { iterations: iteration + 1 });
            }
            if norm(&residual) / rhs_norm <= tolerance {
                return Ok(solution);
            }
            for i in 0..n {
                preconditioned[i] = residual[i] / diagonal[i];
            }
            let next_rho = dot(&residual, &preconditioned);
            let beta = next_rho / rho;
            for i in 0..n {
                direction[i] = preconditioned[i] + beta * direction[i];
            }
            rho = next_rho;
        }
        Err(AnalysisError::NotConverged { iterations: max_iterations })
    }
}

/// Eight running sums, so that the processor adds them together.
pub(crate) fn dot(a: &[f64], b: &[f64]) -> f64 {
    let (wide_a, rest_a) = a.as_chunks::<8>();
    let (wide_b, rest_b) = b.as_chunks::<8>();
    let mut sums = [0.0; 8];
    for (a, b) in wide_a.iter().zip(wide_b) {
        for lane in 0..8 {
            sums[lane] += a[lane] * b[lane];
        }
    }
    sums.iter().sum::<f64>() + rest_a.iter().zip(rest_b).map(|(a, b)| a * b).sum::<f64>()
}

fn norm(vector: &[f64]) -> f64 {
    dot(vector, vector).sqrt()
}

/// The shape of the factor of any combination of two symmetric matrices: the unknowns renumbered by
/// reverse Cuthill–McKee, and for each row the first column that is not zero. Fill never leaves it.
pub(crate) struct Skyline {
    /// The unknown that stands at each place.
    order: Vec<usize>,
    place: Vec<usize>,
    first: Vec<usize>,
    starts: Vec<usize>,
}

impl Skyline {
    pub fn new(matrices: [&SparseMatrix; 2]) -> Self {
        let n = matrices[0].rows;
        let neighbours = (0..n)
            .map(|row| {
                let mut near = matrices.iter().flat_map(|matrix| &matrix.columns[matrix.offsets[row]..matrix.offsets[row + 1]]).copied().collect::<Vec<_>>();
                near.sort_unstable();
                near.dedup();
                near
            })
            .collect::<Vec<_>>();
        let order = reverse_cuthill_mckee(&neighbours);
        let mut place = vec![0; n];
        for (position, unknown) in order.iter().enumerate() {
            place[*unknown] = position;
        }
        let first =
            order.iter().enumerate().map(|(row, unknown)| neighbours[*unknown].iter().map(|near| place[*near]).fold(row, usize::min)).collect::<Vec<_>>();
        let mut starts = vec![0; n + 1];
        for row in 0..n {
            starts[row + 1] = starts[row] + row - first[row];
        }
        Self { order, place, first, starts }
    }

    /// L·D·Lᵀ = stiffness − shift·other, without exchanges of rows.
    pub fn factor(&self, stiffness: &SparseMatrix, other: &SparseMatrix, shift: f64, free: &[usize]) -> Result<Factor<'_>, AnalysisError> {
        let mut weak = None;
        let mut factor = self.eliminate(stiffness, other, shift, |unknown, pivot, assembled| {
            if !pivot.is_finite() || pivot == 0.0 {
                return Err(AnalysisError::Singular { dof: free[unknown] });
            }
            if pivot <= 1.0e-14 * assembled && weak.is_none() {
                weak = Some(free[unknown]);
            }
            Ok(pivot)
        })?;
        factor.weak = weak;
        Ok(factor)
    }

    /// The factor of a matrix without negative eigenvalues, each unknown left without stiffness held with that of its own row;
    /// returns those unknowns.
    pub fn factor_held(&self, stiffness: &SparseMatrix) -> (Factor<'_>, Vec<usize>) {
        let mut held = Vec::new();
        let factor = self.eliminate(stiffness, stiffness, 0.0, |unknown, pivot, assembled| {
            if pivot > 1.0e-10 * assembled {
                return Ok(pivot);
            }
            held.push(unknown);
            Ok(pivot + if assembled > 0.0 { assembled } else { 1.0 })
        });
        (factor.expect("every pivot is held"), held)
    }

    fn eliminate(
        &self,
        stiffness: &SparseMatrix,
        other: &SparseMatrix,
        shift: f64,
        mut accept: impl FnMut(usize, f64, f64) -> Result<f64, AnalysisError>,
    ) -> Result<Factor<'_>, AnalysisError> {
        let n = self.order.len();
        let mut lower = vec![0.0; self.starts[n]];
        let mut diagonal = vec![0.0; n];
        let mut negative = 0;
        for row in 0..n {
            let (unknown, first) = (self.order[row], self.first[row]);
            let (above, own) = lower.split_at_mut(self.starts[row]);
            let own = &mut own[..row - first];
            let mut pivot = 0.0;
            for (matrix, factor) in [(stiffness, 1.0), (other, -shift)] {
                for entry in matrix.offsets[unknown]..matrix.offsets[unknown + 1] {
                    let column = self.place[matrix.columns[entry]];
                    if column < row {
                        own[column - first] += factor * matrix.values[entry];
                    } else if column == row {
                        pivot += factor * matrix.values[entry];
                    }
                }
            }
            let assembled = pivot;
            for column in first..row {
                let (start, end) = (self.first[column].max(first), column);
                if start < end {
                    let offset = self.starts[column];
                    let line = &above[offset + start - self.first[column]..offset + end - self.first[column]];
                    own[column - first] -= dot(&own[start - first..end - first], line);
                }
            }
            for (value, pivot_above) in own.iter_mut().zip(&diagonal[first..row]) {
                let factor = *value / pivot_above;
                pivot -= factor * *value;
                *value = factor;
            }
            let pivot = accept(unknown, pivot, assembled)?;
            negative += usize::from(pivot < 0.0);
            diagonal[row] = pivot;
        }
        Ok(Factor { skyline: self, lower, diagonal, weak: None, negative })
    }
}

pub(crate) struct Factor<'a> {
    skyline: &'a Skyline,
    lower: Vec<f64>,
    diagonal: Vec<f64>,
    /// The first degree of freedom left without stiffness: none in a positive definite matrix.
    pub weak: Option<usize>,
    /// Negative pivots: as many as the negative eigenvalues (Sylvester), so the eigenvalues below the shift.
    pub negative: usize,
}

impl Factor<'_> {
    pub fn solve(&self, rhs: &[f64]) -> Vec<f64> {
        let Skyline { order, place, first, starts } = self.skyline;
        let mut values = order.iter().map(|unknown| rhs[*unknown]).collect::<Vec<_>>();
        for row in 0..values.len() {
            values[row] -= dot(&self.lower[starts[row]..starts[row + 1]], &values[first[row]..row]);
        }
        values.iter_mut().zip(&self.diagonal).for_each(|(value, pivot)| *value /= pivot);
        for row in (0..values.len()).rev() {
            let known = values[row];
            let line = &self.lower[starts[row]..starts[row + 1]];
            values[first[row]..row].iter_mut().zip(line).for_each(|(value, factor)| *value -= factor * known);
        }
        place.iter().map(|position| values[*position]).collect()
    }
}

/// Each part of the graph is numbered in rings from one of its far ends, the least connected first, then all is reversed.
fn reverse_cuthill_mckee(neighbours: &[Vec<usize>]) -> Vec<usize> {
    let n = neighbours.len();
    let mut order = Vec::with_capacity(n);
    let mut taken = vec![false; n];
    let rings = |start: usize, taken: &[bool]| {
        let mut seen = taken.to_vec();
        let mut found = vec![start];
        let (mut begin, mut depth) = (0, 0);
        seen[start] = true;
        loop {
            let end = found.len();
            for at in begin..end {
                let mut next = neighbours[found[at]].iter().copied().filter(|near| !seen[*near]).collect::<Vec<_>>();
                next.sort_by_key(|near| neighbours[*near].len());
                for near in next {
                    seen[near] = true;
                    found.push(near);
                }
            }
            if found.len() == end {
                return (found, begin, depth);
            }
            (begin, depth) = (end, depth + 1);
        }
    };
    for unknown in 0..n {
        if taken[unknown] {
            continue;
        }
        let (mut found, mut last, mut depth) = rings(unknown, &taken);
        loop {
            let far = found[last..].iter().copied().min_by_key(|near| neighbours[*near].len()).unwrap_or(unknown);
            let next = rings(far, &taken);
            let deeper = next.2 > depth;
            (found, last, depth) = next;
            if !deeper {
                break;
            }
        }
        found.iter().for_each(|unknown| taken[*unknown] = true);
        order.extend(found);
    }
    order.reverse();
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A chain of springs k = 1 fixed at one end, its nodes numbered at random: K⁻¹ is min(i, j).
    #[test]
    fn a_shuffled_chain_is_factored_without_fill() {
        let n = 101;
        let name = |place: usize| place * 37 % n;
        let mut rows = vec![BTreeMap::new(); n];
        for place in 0..n {
            rows[name(place)].insert(name(place), if place + 1 == n { 1.0 } else { 2.0 });
            if place + 1 < n {
                rows[name(place)].insert(name(place + 1), -1.0);
                rows[name(place + 1)].insert(name(place), -1.0);
            }
        }
        let chain = SparseMatrix::assemble(rows);
        let unit = SparseMatrix::assemble((0..n).map(|row| BTreeMap::from([(row, 1.0)])).collect());
        let free = (0..n).collect::<Vec<_>>();
        let skyline = Skyline::new([&chain, &unit]);
        assert_eq!(skyline.starts[n], n - 1);
        let factor = skyline.factor(&chain, &unit, 0.0, &free).expect("factor");
        assert_eq!((factor.weak, factor.negative), (None, 0));
        let mut load = vec![0.0; n];
        load[name(40)] = 1.0;
        let moved = factor.solve(&load);
        for place in 0..n {
            assert!((moved[name(place)] - (place.min(40) + 1) as f64).abs() < 1.0e-9);
        }
        // λj = 4·sin²((2j − 1)·π/(4n + 2)): below 1, one third of them, (2j − 1)/(4n + 2) < 1/6.
        let below = (1..=n).filter(|j| 6 * (2 * j - 1) < 4 * n + 2).count();
        assert_eq!(skyline.factor(&chain, &unit, 1.0 - 1.0e-6, &free).expect("shifted").negative, below);
    }
}
