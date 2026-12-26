// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The moment of a section of concrete by strips, apart from the solver of the crate: parabola-rectangle and bars of 450 MPa, elastic
//! then plastic.

const STRIPS: usize = 4000;

/// What a code gives: fcd, the two strains of the concrete, the strain at which the farthest bar stops the section.
#[derive(Clone, Copy)]
pub struct Limits {
    pub fcd: f64,
    pub strains: [f64; 2],
    pub bars: Option<f64>,
}

/// NTC 2018 §4.1.2.1.2: 0.2 % and 0.35 %, and bars of model (b) of fig. 4.1.3, plastic without end.
pub fn ntc(strength: f64) -> Limits {
    Limits { fcd: 0.85 * strength / 1.5, strains: [0.002, 0.0035], bars: None }
}

/// About mid-depth, in N·m, for the compression `axial` in N: `width` at a depth from the compressed edge, `bars` as (depth, area).
pub fn moment(depth: f64, width: impl Fn(f64) -> f64, bars: &[(f64, f64)], limits: Limits, axial: f64) -> f64 {
    let farthest = bars.iter().map(|(at, _)| *at).fold(0.0, f64::max);
    let [yielding, ultimate] = limits.strains;
    let resultant = |axis: f64| {
        let held = limits.bars.filter(|_| axis < farthest).map_or(f64::INFINITY, |strain| strain * axis / (farthest - axis));
        let strain = |at: f64| ultimate.min(held) * (1.0 - at / axis);
        let step = axis / STRIPS as f64;
        let concrete = (0..STRIPS).map(|strip| (strip as f64 + 0.5) * step).map(|at| {
            let share = (strain(at) / yielding).min(1.0);
            (at, limits.fcd * share * (2.0 - share) * width(at) * step)
        });
        let steel = bars.iter().map(|(at, area)| (*at, area * (200.0e9 * strain(*at)).clamp(-450.0e6 / 1.15, 450.0e6 / 1.15)));
        concrete.chain(steel).fold((0.0, 0.0), |(force, moment), (at, own)| (force + own, moment + own * (depth / 2.0 - at)))
    };
    let (mut low, mut high) = (1.0e-4 * depth, depth);
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        if resultant(middle).0 < axial { low = middle } else { high = middle }
    }
    resultant(low).1
}
