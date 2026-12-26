// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integrals and cuts of a closed outline.

/// Least and greatest value of a coordinate.
pub fn extent(outline: &[[f64; 2]], axis: usize) -> [f64; 2] {
    outline.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], point| [low.min(point[axis]), high.max(point[axis])])
}

/// Length of material on the line where the given coordinate has the given value.
pub fn chord(outline: &[[f64; 2]], axis: usize, at: f64) -> f64 {
    chord_ends(outline, axis, at).as_chunks::<2>().0.iter().map(|pair| pair[1] - pair[0]).sum()
}

/// Where that line enters and leaves the material, in order.
pub fn chord_ends(outline: &[[f64; 2]], axis: usize, at: f64) -> Vec<f64> {
    let count = outline.len();
    let mut crossings: Vec<f64> = (0..count)
        .filter_map(|index| {
            let (a, b) = (outline[index], outline[(index + 1) % count]);
            ((a[axis] > at) != (b[axis] > at)).then(|| a[1 - axis] + (at - a[axis]) / (b[axis] - a[axis]) * (b[1 - axis] - a[1 - axis]))
        })
        .collect();
    crossings.sort_by(f64::total_cmp);
    crossings
}

/// Integrals over a counter-clockwise outline by Green's theorem.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moments {
    pub area: f64,
    pub first: [f64; 2],
    pub second: [f64; 2],
    pub product: f64,
}

impl Moments {
    pub fn of(outline: &[[f64; 2]]) -> Self {
        let mut sum = Self::default();
        for index in 0..outline.len() {
            let (a, b) = (outline[index], outline[(index + 1) % outline.len()]);
            let cross = a[0] * b[1] - b[0] * a[1];
            sum.area += cross / 2.0;
            for axis in 0..2 {
                sum.first[axis] += (a[axis] + b[axis]) * cross / 6.0;
                sum.second[axis] += (a[axis] * a[axis] + a[axis] * b[axis] + b[axis] * b[axis]) * cross / 12.0;
            }
            sum.product += (a[0] * b[1] + 2.0 * a[0] * a[1] + 2.0 * b[0] * b[1] + b[0] * a[1]) * cross / 24.0;
        }
        sum
    }
}

/// The part of the outline whose coordinate exceeds the given value.
pub fn beyond(outline: &[[f64; 2]], axis: usize, at: f64) -> Moments {
    let mut kept = Vec::with_capacity(outline.len() + 4);
    for index in 0..outline.len() {
        let (a, b) = (outline[index], outline[(index + 1) % outline.len()]);
        if a[axis] > at {
            kept.push(a);
        }
        if (a[axis] > at) != (b[axis] > at) {
            let fraction = (at - a[axis]) / (b[axis] - a[axis]);
            kept.push([a[0] + fraction * (b[0] - a[0]), a[1] + fraction * (b[1] - a[1])]);
        }
    }
    Moments::of(&kept)
}
