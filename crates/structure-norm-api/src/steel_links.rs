// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Links of eccentric bracings as more than one code has them: the formulas alone, the numbers are of each code.

use crate::{SteelLinkLimits, SteelLinkResistance, SteelLinkSection};

/// Of a double-T section, the flanges in bending and the web in shear, both on the arm between the middles of the flanges.
pub fn steel_link_plastic_resistance(section: &SteelLinkSection) -> SteelLinkResistance {
    let SteelLinkSection { height, width, flange, web, strength } = *section;
    let arm = height - flange;
    SteelLinkResistance { moment: strength * width * flange * arm, shear: strength / 3.0_f64.sqrt() * web * arm }
}

/// `lengths` of the short and of the long links are over (1 + α)·M/V; `rotations` are theirs, on a straight line between them.
pub fn steel_link_limits_between(length: f64, capacity_ratio: f64, end_moment_ratio: f64, lengths: [f64; 2], rotations: [f64; 2]) -> SteelLinkLimits {
    let [short_length, long_length] = lengths.map(|share| share * (1.0 + end_moment_ratio) * capacity_ratio);
    let rotation = if length <= short_length {
        rotations[0]
    } else if length >= long_length {
        rotations[1]
    } else {
        rotations[0] - (rotations[0] - rotations[1]) * ((length - short_length) / (long_length - short_length))
    };
    SteelLinkLimits { short_length, long_length, rotation }
}

/// Shares of the moment and of the shear beside an axial force over `threshold` of the plastic resistance.
pub fn steel_link_shares_left(axial_ratio: f64, threshold: f64) -> [f64; 2] {
    let ratio = axial_ratio.abs().min(1.0);
    if ratio > threshold { [1.0 - ratio, (1.0 - ratio * ratio).sqrt()] } else { [1.0; 2] }
}

/// Greatest length from `threshold` of the axial force on: 1.6·M/V, shortened where the axial force of the web is from 0.3 of the shear.
pub fn steel_link_length_left(axial_ratio: f64, axial_over_shear: f64, web_share: f64, capacity_ratio: f64, threshold: f64) -> Option<f64> {
    let r = axial_over_shear.abs() * web_share;
    let share = if r < 0.3 { 1.0 } else { 1.15 - 0.5 * r };
    (axial_ratio.abs() >= threshold).then_some(share * 1.6 * capacity_ratio)
}
