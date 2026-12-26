// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 §4.1.2.3.5 and §4.1.2.3.6, Circolare 2019 §C8.7.2.3.5: shear and torsion of reinforced concrete.

use bimopen_structure_norm_api::{Clause, RcCyclicShear, RcCyclicShearResistance, RcOtherReading, RcShearWithoutBars, RcShearWithoutBarsResistance, RcTruss};

/// §4.1.2.3.5.2: z = 0.9 d, 1 ≤ cot θ ≤ 2.5, and at least half of the shear on stirrups.
/// The round section is that of §7.9.5.1.1.
pub const TRUSS: RcTruss =
    RcTruss { lever_arm: 0.9, cot_theta: [1.0, 2.5], proposed_cot_theta: 1.0, strut_strength_factor: 0.5, bent_bar_share: 0.5, round_lever_arm: 0.75 };

/// αc of the compressed struts for σcp/fcd, §4.1.2.3.5.2.
pub fn strut_factor(ratio: f64) -> f64 {
    if ratio == 0.0 {
        1.0
    } else if ratio < 0.25 {
        1.0 + ratio
    } else if ratio <= 0.5 {
        1.25
    } else {
        2.5 * (1.0 - ratio)
    }
}

/// k = 1 + √(200/d) ≤ 2 of concrete without shear bars, d in metres here: [4.1.23]; punching uses it too.
pub fn size_factor(depth: f64) -> f64 {
    (1.0 + (200.0 / (depth * 1000.0)).sqrt()).min(2.0)
}

/// vmin = 0.035·k^1.5·√fck, in MPa.
pub fn least_strength(size_factor: f64, fck: f64) -> f64 {
    0.035 * size_factor.powf(1.5) * fck.sqrt()
}

/// §4.1.2.3.5.1 [4.1.23].
pub fn without_bars(section: &RcShearWithoutBars) -> RcShearWithoutBarsResistance {
    let depth = section.effective_depth;
    let safety = section.concrete_safety_factor;
    let reinforcement_ratio = (section.reinforcement_area / (section.width * depth)).min(0.02);
    let depth_mm = depth * 1000.0;
    let width_mm = section.width * 1000.0;
    let fck = section.concrete_characteristic_strength / 1.0e6;
    // σcp counts up to 0.2 fcd. No shear resistance under a significant tension, taken here as a mean one above fctd; below it
    // σcp is negative, EN 1992-1-1 §6.2.2(1).
    let compression_stress = (section.axial_compression / (section.width * section.height)).min(0.2 * section.concrete_design_strength) / 1.0e6;
    let pulled_apart = -compression_stress > section.concrete_design_tensile_strength;
    let size_factor = size_factor(depth);
    let base = (0.18 * size_factor * (100.0 * reinforcement_ratio * fck).cbrt() / safety + 0.15 * compression_stress) * width_mm * depth_mm;
    let vmin = least_strength(size_factor, fck);
    let minimum_capacity = (vmin + 0.15 * compression_stress) * width_mm * depth_mm;
    let capacity = if pulled_apart { 0.0 } else { base.max(minimum_capacity).max(0.0) };
    RcShearWithoutBarsResistance { size_factor, reinforcement_ratio, compression_stress, capacity, minimum_capacity }
}

/// §4.1.2.3.6: t = Ac/u, and no less than twice the distance of the bars from the edge.
pub fn torsion_wall_thickness(area: f64, perimeter: f64, cover_to_bar_center: f64) -> f64 {
    (area / perimeter).max(2.0 * cover_to_bar_center)
}

/// [4.1.40]: the struts hold when it is at most 1.
pub fn strut_interaction(shear: f64, torsion: f64) -> f64 {
    shear + torsion
}

/// Circolare 2019 [C8.7.2.8], written in MN and m: √fc with fc in MPa gives MN. γel = 1.15 for primary elements.
pub fn cyclic(member: &RcCyclicShear) -> RcCyclicShearResistance {
    let axial = (member.height - member.neutral_axis_depth) / (2.0 * member.shear_span)
        * member.axial_compression.max(0.0).min(0.55 * member.area * member.concrete_strength);
    let concrete = 0.16
        * (0.5_f64).max(100.0 * member.longitudinal_ratio)
        * (1.0 - 0.16 * (5.0_f64).min(member.shear_span / member.height))
        * (member.concrete_strength / 1.0e6).sqrt()
        * member.area
        * 1.0e6;
    // Printed min(0.5; μΔ,pl), which takes away 2.5% at most: our doubt is a misprint for 5, as beside it in min(5; Lv/h).
    let factor = |bound: f64| 1.0 - 0.05 * bound.min(member.plastic_ductility);
    let ductility_factor = factor(0.5);
    let safety_factor = if member.primary { 1.15 } else { 1.0 };
    let resistance = |factor: f64| (axial + factor * (concrete + member.transverse_capacity)) / safety_factor;
    let capacity = resistance(ductility_factor);
    let other_reading = (member.plastic_ductility > 0.5)
        .then(|| RcOtherReading { clause: Clause::new("Circolare 2019 [C8.7.2.8] min(5; μΔ,pl)"), capacity: resistance(factor(5.0)) });
    RcCyclicShearResistance { axial, concrete, ductility_factor, safety_factor, capacity, other_reading }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// d = 0.45, 0.30 wide, Φ-less but 0.45%: k = 1.6667, (0.12·1.6667·(0.45·25)^(1/3))·135000 = 60.5 kN; pulled beyond fctd nothing.
    #[test]
    fn concrete_alone_carries_nothing_when_pulled_apart() {
        let section = RcShearWithoutBars {
            width: 0.30,
            height: 0.50,
            effective_depth: 0.45,
            reinforcement_area: 0.0045 * 0.30 * 0.45,
            concrete_characteristic_strength: 25.0e6,
            concrete_design_strength: 14.17e6,
            concrete_design_tensile_strength: 1.2,
            concrete_safety_factor: 1.5,
            axial_compression: 0.0,
        };
        assert!((without_bars(&section).capacity / 60.5e3 - 1.0).abs() < 2.0e-3, "{:?}", without_bars(&section));
        assert_eq!(without_bars(&RcShearWithoutBars { axial_compression: -0.15 * 1.3e6, ..section }).capacity, 0.0);
    }
}
