// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 §4.5 and §7.8: masonry walls.

use crate::detailing::MASONRY_HORIZONTAL_BARS;
use bimopen_structure_norm_api::{
    Answer, BilinearRule, Clause, DriftLimitKind, MasonryBearing, MasonryBearingEnhancement, MasonryBehaviour, MasonryBeside, MasonryChord, MasonryCurve,
    MasonryCurveLimit, MasonryCurveRule, MasonryDiagonal, MasonryEccentricities, MasonryInterlocking, MasonryLintel, MasonryMechanism,
    MasonryReinforcedSection, MasonryReinforcedShear, MasonryResidual, MasonryShear, MasonryStepped, MasonrySystem, MasonryTension, MasonryWallLimits, Refusal,
    SeismicLimitState,
};

/// §4.5.4, and §4.5.6.2 for the eccentricity.
pub const WALL_LIMITS: MasonryWallLimits = MasonryWallLimits { slenderness: 20.0, eccentricity: 0.33 };

/// Share of fd in the compressed zone, §7.8.2.2.1.
pub const STRESS_BLOCK: f64 = 0.85;

/// Characteristic shear strength over the mean one, §7.8.2.2.2.
pub const MEAN_SHEAR_RATIO: f64 = 0.7;

/// fvk = fvk0 + 0.4·σn ≤ 0.065·fb, [11.10.4]–[11.10.6]. Without the strength of the blocks fb, that of the wall fk, always the
/// smaller, holds the increase on the safe side. Mean strengths have the limit over 0.7: §7.8.2.2.2, Circolare 7/2019 [C8.7.1.14].
pub fn shear_strength(wall: &MasonryShear) -> f64 {
    let share = if wall.mean { 0.065 / MEAN_SHEAR_RATIO } else { 0.065 };
    let limit = wall.block_strength.map_or_else(|| (share * wall.compression_strength).max(wall.shear_strength), |strength| share * strength);
    (wall.shear_strength + 0.4 * wall.axial_compression.max(0.0) / wall.area).min(limit)
}

/// ea = h/200, §4.5.6.2: also of a centred load.
pub fn execution_eccentricity(height: f64) -> f64 {
    height / 200.0
}

/// §4.5.6.2 [4.5.10]: e1 = |es| + ea and e2 = e1/2 + |ev|; the terms add in absolute value, so opposite signs never cancel.
pub fn eccentricities(height: f64, load: f64, moment: f64) -> MasonryEccentricities {
    let execution = execution_eccentricity(height);
    let end = load.abs() + execution;
    let middle = end / 2.0 + moment.abs();
    MasonryEccentricities { end, middle, design: end.max(middle).max(execution) }
}

/// Φ of tab. 4.5.III, interpolated; `eccentricity_ratio` is m = 6e/t.
pub fn reduction_factor(slenderness: f64, eccentricity_ratio: f64) -> Answer<f64> {
    const HEIGHTS: [f64; 5] = [0.0, 5.0, 10.0, 15.0, 20.0];
    const RATIOS: [f64; 5] = [0.0, 0.5, 1.0, 1.5, 2.0];
    const PHI: [[Option<f64>; 5]; 5] = [
        [Some(1.00), Some(0.74), Some(0.59), Some(0.44), Some(0.33)],
        [Some(0.97), Some(0.71), Some(0.55), Some(0.39), Some(0.27)],
        [Some(0.86), Some(0.61), Some(0.45), Some(0.27), Some(0.16)],
        [Some(0.69), Some(0.48), Some(0.32), Some(0.17), None],
        [Some(0.53), Some(0.36), Some(0.23), None, None],
    ];
    let outside = || Refusal::NotAdmitted {
        clause: Clause::new("NTC 2018 tab. 4.5.III"),
        why: format!("slenderness {slenderness}, eccentricity ratio {eccentricity_ratio}"),
    };
    if !(0.0..=20.0).contains(&slenderness) || !(0.0..=2.0).contains(&eccentricity_ratio) {
        return Err(outside());
    }
    let h = if slenderness >= 20.0 { 3 } else { (slenderness / 5.0).floor() as usize };
    let m = if eccentricity_ratio >= 2.0 { 3 } else { (eccentricity_ratio * 2.0).floor() as usize };
    let h_weight = (slenderness - HEIGHTS[h]) / (HEIGHTS[h + 1] - HEIGHTS[h]);
    let m_weight = (eccentricity_ratio - RATIOS[m]) / (RATIOS[m + 1] - RATIOS[m]);
    let values = [PHI[h][m], PHI[h + 1][m], PHI[h][m + 1], PHI[h + 1][m + 1]];
    let interpolate = |a: Option<f64>, b: Option<f64>, weight: f64| {
        if weight == 0.0 { a } else { Some(a? + (b? - a?) * weight) }
    };
    let lower = interpolate(values[0], values[2], m_weight);
    let upper = interpolate(values[1], values[3], m_weight);
    interpolate(lower, upper, h_weight).ok_or_else(outside)
}

/// §4.5.6.2 refers concentrated loads to codes of proven validity: EN 1996-1-1 §6.1.3, eq. 6.9-6.10 (Group 1 units).
/// N_Rdc = β·Ab·fd, with Ab the loaded area only and β = (1 + 0.3·a1/hc)·(1.5 − 1.1·Ab/Aef), 1 ≤ β ≤ min(1.25 + a1/(2·hc); 1.5),
/// Ab/Aef ≤ 0.45. Aef = lefm·t, lefm being the bearing length spread at 60° to the horizontal down to the mid-height of the wall
/// and cut by the wall ends (Fig. 6.2).
pub fn bearing_enhancement(load: &MasonryBearing) -> MasonryBearingEnhancement {
    let height = load.wall_height;
    let spread = height / 2.0 / 60.0_f64.to_radians().tan();
    let far_edge = load.wall_length - load.edge_distance - load.width;
    let mid_height_length = load.width + spread.min(load.edge_distance) + spread.min(far_edge);
    let spread_area = mid_height_length * load.thickness;
    let area_ratio = (load.width * load.depth / spread_area).min(0.45);
    let upper = (1.25 + load.edge_distance / (2.0 * height)).min(1.5);
    let factor = ((1.0 + 0.3 * load.edge_distance / height) * (1.5 - 1.1 * area_ratio)).clamp(1.0, upper);
    MasonryBearingEnhancement { spread_area, factor }
}

/// §7.8.2.2.4: Vt = h·t·fvd0 [7.8.4], and Vp = 2·Mu/l [7.8.6] of the flexural mechanism.
pub fn coupling_beam_shear(shear_strength: f64, height: f64, thickness: f64, moment_capacity: f64, span: f64) -> [f64; 2] {
    [shear_strength * height * thickness, 2.0 * moment_capacity / span]
}

/// §7.8.2.2.4: Hp, the least of the capacity of the element in tension and 0.4·fhd·h·t.
pub fn tied_compression(capacity: f64, strength: f64, height: f64, thickness: f64) -> f64 {
    capacity.min(0.4 * strength * height * thickness).max(0.0)
}

/// Circolare 7/2019 [C8.7.1.15]: the least of fbtd/2 and fv0d + μ·σy/φ, with fbt = 0.1·fb, μ = 0.577 and σy half the stress of the piers.
/// The masonries to which tab. C8.5.I gives no fv0 count none, as the text allows.
pub fn interlocking_tension(end: &MasonryInterlocking) -> Answer<MasonryTension> {
    let positive = [end.block_strength, end.ratio].into_iter().all(|value| value.is_finite() && value > 0.0);
    if !positive || ![end.shear_strength, end.pier_stress].into_iter().all(|value| value.is_finite() && value >= 0.0) {
        return Err(Refusal::invalid("interlocking of the blocks at the ends of a spandrel"));
    }
    let cohesion = crate::masonry_state::reference(&end.masonry)?.sliding_shear.map_or(0.0, |_| end.shear_strength);
    let blocks = 0.1 * end.block_strength / 2.0;
    let joints = cohesion + 0.577 * end.pier_stress / 2.0 / end.ratio;
    Ok(MasonryTension { strength: blocks.min(joints), brittle: blocks <= joints })
}

/// Circolare 7/2019 [C8.7.1.16]: Vt = l·t·(1.5·τ0d/b)·√(1 + σ0/(1.5·τ0d)), with b = h/l within 1 and 1.5.
pub fn diagonal_shear(panel: &MasonryDiagonal) -> Answer<f64> {
    let tension = 1.5 * panel.shear_strength;
    let sizes = [tension, panel.length, panel.thickness, panel.height];
    if !sizes.into_iter().all(|value| value.is_finite() && value > 0.0) || !panel.normal_stress.is_finite() {
        return Err(Refusal::invalid("panel of masonry in shear"));
    }
    Ok(cracked_area(panel) * tension * (1.0 + panel.normal_stress / tension).max(0.0).sqrt())
}

/// l·t/b, with b = h/l within 1 and 1.5.
fn cracked_area(panel: &MasonryDiagonal) -> f64 {
    panel.length * panel.thickness / (panel.height / panel.length).clamp(1.0, 1.5)
}

/// Circolare 7/2019 [C8.7.1.17]: Vt = l·t/b·(fv0d + μ·σ0)/(1 + μφ), μ = 0.577, within [C8.7.1.18] l·t/b·fbtd/2.3·√(1 + σ0/fbtd), fbt = 0.1·fb.
pub fn stepped_shear(wall: &MasonryStepped) -> Answer<f64> {
    const FRICTION: f64 = 0.577;
    let MasonryStepped { panel, block_strength, ratio } = wall;
    let sizes = [panel.shear_strength, panel.length, panel.thickness, panel.height, *block_strength, *ratio];
    if !sizes.into_iter().all(|value| value.is_finite() && value > 0.0) || !panel.normal_stress.is_finite() {
        return Err(Refusal::invalid("panel of regular masonry in shear"));
    }
    let joints = (panel.shear_strength + FRICTION * panel.normal_stress) / (1.0 + FRICTION * ratio);
    let tension = 0.1 * block_strength;
    let blocks = tension / 2.3 * (1.0 + panel.normal_stress / tension).max(0.0).sqrt();
    Ok(cracked_area(panel) * joints.min(blocks).max(0.0))
}

/// At the SLC. Existing: Circolare 7/2019 §C8.7.1.3.1.1, the blocks of modern hollow masonries crack at 0.004. New: §7.8.2.2.1, §7.8.2.2.2 and
/// §7.8.3.2, the bending less where the compression is over a fifth of the strength, §C7.8.2.2.1 and §C7.8.3.2.1.
pub fn chord_rotation(chord: &MasonryChord) -> Answer<f64> {
    let refused = || Refusal::invalid("rotation of the chord of a masonry");
    let Some(masonry) = &chord.masonry else {
        if !chord.stress_ratio.is_finite() || chord.hollow_blocks {
            return Err(refused());
        }
        let free = 1.0 - chord.stress_ratio.max(0.0);
        return match (chord.mechanism, chord.reinforced) {
            (MasonryMechanism::Bending, false) => Ok((0.0125 * free).min(0.01)),
            (MasonryMechanism::Bending, true) => Ok((0.02 * free).min(0.016)),
            (MasonryMechanism::Sliding, false) => Ok(0.005),
            (MasonryMechanism::Sliding, true) => Ok(0.008),
            (MasonryMechanism::DiagonalCracking, _) => Err(refused()),
        };
    };
    crate::masonry_state::reference(masonry)?;
    if chord.reinforced {
        return Err(Refusal::not_covered("reinforced masonry of an existing building"));
    }
    match (chord.mechanism, chord.spandrel) {
        (MasonryMechanism::Bending, false) => Ok(0.01),
        (MasonryMechanism::Bending, true) => Ok(if chord.tied { 0.02 } else { 0.015 }),
        (MasonryMechanism::DiagonalCracking, _) => Ok(if chord.hollow_blocks { 0.004 } else { 0.005 }),
        (MasonryMechanism::Sliding, false) => Ok(0.005),
        (MasonryMechanism::Sliding, true) => Err(refused()),
    }
}

/// The Circolare has the limits of the displacements and sends to another text for the strengths.
pub const CONFINED_STRENGTHS: &str = "strengths of a confined masonry, for which Circolare 7/2019 §C7.8.4 refers to EN 1996-1-1, a text not available here";

/// Tab. 7.3.II and §7.8.1.3: the greatest q0 of each system, and αu/α1 without a nonlinear analysis, never over 2.5. §7.3.1: that of a plan not regular is
/// half way to 1.
pub fn behaviour(behaviour: &MasonryBehaviour) -> Answer<f64> {
    let MasonryBehaviour { capacity_design, regular_plan, q0, overstrength_ratio, .. } = *behaviour;
    if behaviour.systems.contains(&MasonrySystem::Existing) {
        return existing_behaviour(behaviour);
    }
    let [system] = behaviour.systems[..] else {
        return Err(Refusal::not_covered("q0 of a building with walls of more systems of masonry, for which NTC 2018 tab. 7.3.II gives one each"));
    };
    let (name, greatest, ratio) = match (system, capacity_design) {
        (MasonrySystem::Ordinary, _) => ("q0 of an ordinary masonry", 1.75, 1.7),
        (MasonrySystem::Reinforced | MasonrySystem::Confined, true) => ("q0", 3.0, 1.3),
        (MasonrySystem::Reinforced, false) => ("q0 without capacity design", 2.5, 1.5),
        (MasonrySystem::Confined, false) => ("q0 without capacity design", 2.0, 1.6),
        (MasonrySystem::Existing, _) => return existing_behaviour(behaviour),
    };
    if !(1.0..=greatest).contains(&q0) {
        return Err(Refusal::out_of_range(name, q0, [1.0, greatest], "NTC 2018 §7.8.1.3, tab. 7.3.II"));
    }
    if !(1.0..=2.5).contains(&overstrength_ratio) {
        return Err(Refusal::out_of_range("αu/α1", overstrength_ratio, [1.0, 2.5], "NTC 2018 §7.8.1.3"));
    }
    Ok(if regular_plan { ratio } else { (1.0 + ratio) / 2.0 })
}

/// Circolare 7/2019 §C8.5.5.1: 2.0 for stone and solid bricks, 1.75 for blocks with more than 15 % of holes, αu/α1 within 1.5 without a better
/// evaluation, by the definition of §7.8.1.3 that has 2.5 in any case. Nothing is said of the plan.
fn existing_behaviour(behaviour: &MasonryBehaviour) -> Answer<f64> {
    const CLAUSE: &str = "Circolare 7/2019 §C8.5.5.1";
    const HOLLOW: f64 = 1.75;
    const SOLID: f64 = 2.0;
    let MasonryBehaviour { q0, overstrength_ratio, .. } = *behaviour;
    if !(1.0..=SOLID).contains(&q0) {
        return Err(Refusal::out_of_range("q0 of an existing masonry", q0, [1.0, SOLID], CLAUSE));
    }
    if q0 > HOLLOW {
        for wall in &behaviour.existing {
            if wall.hollow_blocks || wall.masonry.as_ref().is_some_and(crate::masonry_state::is_hollow) {
                return Err(Refusal::out_of_range("q0 of an existing masonry of hollow blocks", q0, [1.0, HOLLOW], CLAUSE));
            }
        }
        if behaviour.existing.iter().any(|wall| wall.masonry.is_none()) {
            return Err(Refusal::missing("type of every masonry of the building, for a q0 over 1.75"));
        }
    }
    if !(1.0..=2.5).contains(&overstrength_ratio) {
        return Err(Refusal::out_of_range("αu/α1", overstrength_ratio, [1.0, 2.5], "NTC 2018 §7.8.1.3"));
    }
    Ok(1.5)
}

/// §7.8.5: together they ask for a nonlinear analysis; one storey over the masonry has a q of its own, within 2.5. §8.7.3 and §C8.7.3 give none.
pub fn beside(beside: &MasonryBeside) -> Answer<f64> {
    const ABOVE: f64 = 2.5;
    if beside.existing {
        return Err(Refusal::not_covered("q of an existing masonry with another structure, for which NTC 2018 §8.7.3 and Circolare 7/2019 §C8.7.3 give none"));
    }
    if !beside.above {
        let why = "masonry and another structure that resist the earthquake together ask for a nonlinear analysis";
        return Err(Refusal::NotAdmitted { clause: Clause::new("NTC 2018 §7.8.5"), why: why.into() });
    }
    match beside.behaviour.into_iter().find(|q| q.is_nan() || *q > ABOVE) {
        Some(q) => Err(Refusal::out_of_range("q of the storey over the masonry", q, [1.0, ABOVE], "NTC 2018 §7.8.5")),
        None => Ok(ABOVE),
    }
}

/// §7.8.3.2.1.
pub const REINFORCED_SECTION: MasonryReinforcedSection =
    MasonryReinforcedSection { block_depth: 0.8, masonry_strain: 0.0035, steel_strain: 0.01, steel_factor: 1.15 };

/// §7.8.3.2.2: Vt = d·t·fvd + 0.6·d·Asw·fyd/s [7.8.7]-[7.8.9], within 0.3·fd·t·d [7.8.10]. By §4.5.7 the bars count from their least share on.
pub fn reinforced_shear(wall: &MasonryReinforcedShear) -> Answer<f64> {
    let MasonryReinforcedShear { depth, thickness, shear_strength, compression_strength, steel_area, spacing, steel_strength } = *wall;
    if ![depth, thickness, compression_strength, steel_area, spacing, steel_strength].into_iter().all(|value| value.is_finite() && value > 0.0)
        || !(shear_strength.is_finite() && shear_strength >= 0.0)
    {
        return Err(Refusal::invalid("wall of reinforced masonry in shear"));
    }
    let counted = if steel_area / (spacing * thickness) >= MASONRY_HORIZONTAL_BARS * (1.0 - 1.0e-9) { steel_area } else { 0.0 };
    let resisted = depth * thickness * shear_strength + 0.6 * depth * counted * steel_strength / spacing;
    Ok(resisted.min(0.3 * compression_strength * thickness * depth))
}

/// The curve ends at 80 % of its greatest force, Circolare 7/2019 §C7.8.1.5.4 and §C8.7.1.3.1. The elastic line goes through 0.7 of it in a new
/// building, §7.8.1.6, and through 0.6 in an existing one, whose text sends to §C7.3.4.2.
pub fn curve_rule(existing: bool) -> MasonryCurveRule {
    let bilinear = BilinearRule { secant_share: if existing { 0.6 } else { 0.7 }, residual_strength: 0.8 };
    MasonryCurveRule { bilinear, piers_share: 0.75 }
}

/// Circolare 7/2019 §C8.7.1.3.1 for an existing building, §C7.8.1.5.4 for a new one; q* within 4 at the SLC, §7.8.1.6 and §C7.8.1.6, and
/// within 3 at the SLV, that for a new one is a recommendation. The drift of a new one is within §7.3.6.1 at the SLD and two thirds of it at the SLO,
/// the least of the limits of its walls and of what stands between them.
pub fn curve_limit(curve: &MasonryCurve) -> MasonryCurveLimit {
    let damage = if curve.existing { curve.piers.map_or(curve.elastic, |piers| curve.elastic.min(piers)) } else { curve.greatest };
    let (displacement, reduction) = match curve.limit_state {
        SeismicLimitState::Collapse => (curve.ultimate, Some(4.0)),
        SeismicLimitState::LifeSafety => (0.75 * curve.ultimate, Some(3.0)),
        SeismicLimitState::Damage => (damage, None),
        SeismicLimitState::Operational => (if curve.existing { 2.0 / 3.0 * damage } else { damage }, None),
    };
    let walls = if curve.reinforced { DriftLimitKind::ReinforcedMasonry } else { DriftLimitKind::OrdinaryMasonry };
    let drift = crate::drift_ratio(walls).min(crate::drift_ratio(curve.infill));
    let drift = match curve.limit_state {
        SeismicLimitState::Damage if !curve.existing => Some(drift),
        SeismicLimitState::Operational if !curve.existing => Some(2.0 / 3.0 * drift),
        _ => None,
    };
    MasonryCurveLimit { displacement, reduction, drift }
}

/// Circolare 7/2019 §C8.7.1.3.1.1: with the residual strength from the start, up to 0.015.
pub fn residual_shear(lintel: MasonryLintel) -> MasonryResidual {
    let share = match lintel {
        MasonryLintel::ConcreteOrSteel => 0.6,
        MasonryLintel::Timber => 0.4,
        MasonryLintel::Arch => 0.1,
    };
    MasonryResidual { share, rotation: 0.015 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_structure_norm_api::{ExistingMasonry, PrincipalForces, PushoverBuilding, PushoverMode, SeismicRules};

    fn asked(systems: &[MasonrySystem], capacity_design: bool, q0: f64, overstrength_ratio: f64) -> Answer<f64> {
        behaviour(&MasonryBehaviour { systems: systems.to_vec(), existing: Vec::new(), capacity_design, regular_plan: true, q0, overstrength_ratio })
    }

    fn beyond(answer: Answer<f64>, value: f64, greatest: f64) -> bool {
        matches!(answer, Err(Refusal::OutOfRange { value: found, limits, .. }) if found == value && limits == [1.0, greatest])
    }

    /// 1.75, 2.5 and 2.0 without capacity design, 3.0 with it for the last two; αu/α1 up to 2.5, and 1.7, 1.5, 1.6 and 1.3 without an analysis.
    #[test]
    fn the_greatest_behaviour_factor_goes_by_the_system_and_the_capacity_design() {
        let new = [
            (MasonrySystem::Ordinary, [1.75, 1.75], [1.7, 1.7]),
            (MasonrySystem::Reinforced, [2.5, 3.0], [1.5, 1.3]),
            (MasonrySystem::Confined, [2.0, 3.0], [1.6, 1.3]),
        ];
        for (system, greatest, ratio) in new {
            for (capacity_design, greatest, ratio) in [(false, greatest[0], ratio[0]), (true, greatest[1], ratio[1])] {
                assert_eq!(asked(&[system], capacity_design, greatest, 2.5), Ok(ratio));
                assert!(beyond(asked(&[system], capacity_design, greatest + 0.01, 1.3), greatest + 0.01, greatest));
                assert!(beyond(asked(&[system], capacity_design, greatest, 2.51), 2.51, 2.5));
            }
        }
        assert!(matches!(asked(&[MasonrySystem::Ordinary, MasonrySystem::Reinforced], false, 1.0, 1.0), Err(Refusal::NotCovered { .. })));
        // (1 + 1.7)/2.
        let irregular = MasonryBehaviour {
            systems: vec![MasonrySystem::Ordinary],
            existing: Vec::new(),
            capacity_design: false,
            regular_plan: false,
            q0: 1.75,
            overstrength_ratio: 1.35,
        };
        assert!((behaviour(&irregular).expect("ordinary") - 1.35).abs() < 1.0e-12);
    }

    /// 2.0 for stone and solid bricks, 1.75 for hollow blocks, asked for where the type is not given; 1.5 without a better αu/α1, whatever the plan.
    #[test]
    fn the_behaviour_factor_of_an_existing_masonry_goes_by_its_blocks() {
        let asked = |walls: &[(Option<&str>, bool)], q0, overstrength_ratio| {
            let existing = walls.iter().map(|(masonry, hollow_blocks)| ExistingMasonry { masonry: masonry.map(Into::into), hollow_blocks: *hollow_blocks });
            let systems = vec![MasonrySystem::Existing, MasonrySystem::Ordinary];
            behaviour(&MasonryBehaviour { systems, existing: existing.collect(), capacity_design: true, regular_plan: false, q0, overstrength_ratio })
        };
        let (stone, hollow, told, unknown) = ((Some("SquaredStone"), false), (Some("HollowBricks"), false), (Some("SolidBricks"), true), (None, false));
        assert_eq!(asked(&[stone], 2.0, 2.5), Ok(1.5));
        assert!(beyond(asked(&[stone], 2.01, 1.5), 2.01, 2.0));
        for walls in [[stone, hollow], [told, stone], [unknown, hollow]] {
            assert_eq!(asked(&walls, 1.75, 1.5), Ok(1.5));
            assert!(beyond(asked(&walls, 1.76, 1.5), 1.76, 1.75));
        }
        assert_eq!(asked(&[unknown], 1.75, 1.5), Ok(1.5));
        assert!(matches!(asked(&[stone, unknown], 1.76, 1.5), Err(Refusal::MissingDatum { .. })));
        assert!(beyond(asked(&[stone], 2.0, 2.6), 2.6, 2.5));
    }

    /// λ = 12.5, m = 0.25: rows 10 and 15 at the middle, 0.5·(0.86 + 0.61) = 0.735 and 0.5·(0.69 + 0.48) = 0.585; mean 0.66.
    #[test]
    fn reduction_factor_interpolates_and_refuses_what_the_table_does_not_admit() {
        assert!((reduction_factor(12.5, 0.25).expect("inside") - 0.66).abs() < 1.0e-12);
        assert_eq!(reduction_factor(15.0, 1.5), Ok(0.17));
        for (slenderness, ratio) in [(20.1, 0.0), (10.0, 2.1), (15.0, 2.0), (f64::NAN, 0.0)] {
            assert!(matches!(reduction_factor(slenderness, ratio), Err(Refusal::NotAdmitted { .. })), "{slenderness} {ratio}");
        }
    }

    /// fvk0 = 0.1, σn = 0.5: 0.1 + 0.2 = 0.3 MPa; cap with fb = 4: 0.26; with fk = 2 only: 0.13.
    #[test]
    fn shear_strength_grows_with_the_load_up_to_the_cap_of_the_blocks() {
        let wall =
            MasonryShear { mean: false, shear_strength: 0.1e6, compression_strength: 2.0e6, block_strength: Some(10.0e6), axial_compression: 0.5e6, area: 1.0 };
        assert!((shear_strength(&wall) - 0.3e6).abs() < 1.0e-6);
        assert!((shear_strength(&MasonryShear { block_strength: Some(4.0e6), ..wall }) - 0.26e6).abs() < 1.0e-6);
        assert!((shear_strength(&MasonryShear { block_strength: None, ..wall }) - 0.13e6).abs() < 1.0e-6);
        // Mean strengths: 0.065·2.8/0.7 = 0.26, and 0.065·2/0.7 = 0.185714 MPa of the wall alone.
        let mean = MasonryShear { mean: true, ..wall };
        assert!((shear_strength(&MasonryShear { block_strength: Some(2.8e6), ..mean }) - 0.26e6).abs() < 1.0e-6);
        assert!((shear_strength(&MasonryShear { block_strength: None, ..mean }) - 0.185714e6).abs() < 1.0);
    }

    /// 0.4·1.25·1·0.25 = 125 kN at most.
    #[test]
    fn a_tie_presses_a_spandrel_up_to_four_tenths_of_its_strength() {
        for (capacity, expected) in [(80.0e3, 80.0e3), (200.0e3, 125.0e3), (-5.0e3, 0.0)] {
            assert!((tied_compression(capacity, 1.25e6, 1.0, 0.25) - expected).abs() < 1.0e-6);
        }
    }

    /// Blocks 0.1·4/2 = 0.2 MPa; joints 0.05 + 0.577·0.2/0.8 = 0.19425 MPa, and 0.05 less for a masonry without fv0; under 0.8 MPa, 0.3385.
    #[test]
    fn the_blocks_or_the_joints_hold_the_ends_of_a_spandrel() {
        let end = |masonry: &str, pier_stress| MasonryInterlocking {
            masonry: masonry.into(),
            block_strength: 4.0e6,
            shear_strength: 0.05e6,
            ratio: 0.8,
            pier_stress,
        };
        for (masonry, stress, strength, brittle) in
            [("SolidBricks", 0.4e6, 0.19425e6, false), ("Rubble", 0.4e6, 0.14425e6, false), ("SolidBricks", 0.8e6, 0.2e6, true)]
        {
            let tension = interlocking_tension(&end(masonry, stress)).expect("valid");
            assert!((tension.strength - strength).abs() < 1.0e-6 && tension.brittle == brittle, "{tension:?}");
        }
        assert!(interlocking_tension(&MasonryInterlocking { ratio: 0.0, ..end("SolidBricks", 0.4e6) }).is_err());
        assert!(interlocking_tension(&end("none", 0.4e6)).is_err());
    }

    /// 1.5·τ0d = 60 kPa on 1 × 0.25 m: 15 kN when square, 12 with b = 1.25, 10 at the most slender, and √(1 + 75/60) = 1.5 times under 75 kPa.
    #[test]
    fn diagonal_cracking_goes_by_the_slenderness_and_the_stress() {
        let panel = MasonryDiagonal { shear_strength: 40.0e3, length: 1.0, thickness: 0.25, height: 1.0, normal_stress: 0.0 };
        for (height, stress, expected) in [(0.5, 0.0, 15.0e3), (1.25, 0.0, 12.0e3), (3.0, 0.0, 10.0e3), (1.0, 75.0e3, 22.5e3), (1.0, -80.0e3, 0.0)] {
            let shear = diagonal_shear(&MasonryDiagonal { height, normal_stress: stress, ..panel }).expect("valid");
            assert!((shear - expected).abs() < 1.0e-6, "{shear} {expected}");
        }
        assert!(diagonal_shear(&MasonryDiagonal { shear_strength: 0.0, ..panel }).is_err());
    }

    /// Under 0.2 MPa with φ = 1 on 1 × 0.25 m, square: (0.1 + 0.1154)/1.577 = 0.136589 MPa, 34.147 kN, and a third less at the most slender.
    /// Blocks of 2 MPa have 0.2/2.3·√2 = 0.122975 MPa, 30.744 kN. A pull of 0.2 MPa leaves nothing.
    #[test]
    fn stepped_cracks_follow_the_joints_or_go_through_the_blocks() {
        let panel = MasonryDiagonal { shear_strength: 0.1e6, length: 1.0, thickness: 0.25, height: 1.0, normal_stress: 0.2e6 };
        let wall = |blocks, height, stress| {
            stepped_shear(&MasonryStepped { panel: MasonryDiagonal { height, normal_stress: stress, ..panel }, block_strength: blocks, ratio: 1.0 })
        };
        for (blocks, height, stress, expected) in
            [(10.0e6, 1.0, 0.2e6, 34_147.1), (10.0e6, 3.0, 0.2e6, 22_764.7), (2.0e6, 1.0, 0.2e6, 30_743.8), (10.0e6, 1.0, -0.2e6, 0.0)]
        {
            let shear = wall(blocks, height, stress).expect("valid");
            assert!((shear - expected).abs() < 0.1, "{shear} {expected}");
        }
        assert!(wall(0.0, 1.0, 0.0).is_err());
    }

    #[test]
    fn the_limits_of_the_rotations_go_by_the_mechanism() {
        use MasonryMechanism::{Bending, DiagonalCracking, Sliding};
        let rubble = MasonryChord {
            masonry: Some("Rubble".into()),
            hollow_blocks: false,
            reinforced: false,
            stress_ratio: 0.5,
            mechanism: Bending,
            spandrel: false,
            tied: false,
        };
        let limit = |mechanism, spandrel, tied| chord_rotation(&MasonryChord { mechanism, spandrel, tied, ..rubble.clone() });
        let hollow = |mechanism| chord_rotation(&MasonryChord { mechanism, hollow_blocks: true, ..rubble.clone() });
        assert_eq!([hollow(DiagonalCracking), hollow(Sliding)], [Ok(0.004), Ok(0.005)]);
        // New: 1.25 % and 2 % of what the compression leaves, within 1 % and 1.6 %.
        let new = |mechanism, reinforced, stress_ratio| chord_rotation(&MasonryChord { masonry: None, mechanism, reinforced, stress_ratio, ..rubble.clone() });
        for (mechanism, reinforced, ratio, expected) in [
            (Bending, false, 0.1, 0.01),
            (Bending, false, 0.4, 0.0075),
            (Bending, true, 0.1, 0.016),
            (Bending, true, 0.4, 0.012),
            (Sliding, false, 0.4, 0.005),
            (Sliding, true, 0.4, 0.008),
        ] {
            assert!((new(mechanism, reinforced, ratio).expect("new") - expected).abs() < 1.0e-12, "{mechanism:?} {reinforced} {ratio}");
        }
        assert!(new(DiagonalCracking, false, 0.1).is_err());
        assert_eq!([Bending, Sliding, DiagonalCracking].map(|mechanism| limit(mechanism, false, false)), [Ok(0.01), Ok(0.005), Ok(0.005)]);
        assert_eq!([limit(Bending, true, true), limit(Bending, true, false), limit(DiagonalCracking, true, true)], [Ok(0.02), Ok(0.015), Ok(0.005)]);
        assert!(limit(Sliding, true, false).is_err());
        assert!(chord_rotation(&MasonryChord { masonry: Some("none".into()), ..rubble.clone() }).is_err());
        let shares = [MasonryLintel::ConcreteOrSteel, MasonryLintel::Timber, MasonryLintel::Arch].map(|lintel| residual_shear(lintel).share);
        assert_eq!((shares, residual_shear(MasonryLintel::Arch).rotation), ([0.6, 0.4, 0.1], 0.015));
    }

    /// 1.8·0.25·0.3 = 135 kN of the masonry and 0.6·1.8·1e-4·450/0.5 = 97.2 of the bars, within 0.3·fd·t·d = 202.5 kN when fd is 1.5 MPa.
    #[test]
    fn the_bars_of_a_reinforced_wall_add_to_its_shear() {
        let wall = MasonryReinforcedShear {
            depth: 1.8,
            thickness: 0.25,
            shear_strength: 0.3e6,
            compression_strength: 5.0e6,
            steel_area: 1.0e-4,
            spacing: 0.5,
            steel_strength: 450.0e6,
        };
        assert!((reinforced_shear(&wall).expect("valid") - 232.2e3).abs() < 1.0e-6);
        assert!((reinforced_shear(&MasonryReinforcedShear { compression_strength: 1.5e6, ..wall }).expect("valid") - 202.5e3).abs() < 1.0e-6);
        assert!(reinforced_shear(&MasonryReinforcedShear { spacing: 0.0, ..wall }).is_err());
    }

    /// 1.3·0.4 = 0.52 s.
    #[test]
    fn a_masonry_has_its_own_principal_forces() {
        use PrincipalForces::{FundamentalMode, StaticForces, StoreyForces};
        use PushoverBuilding::{ExistingMasonry, NewMasonry, Other};
        for (building, mass, period, forces) in [
            (NewMasonry, 0.60, 0.5, FundamentalMode),
            (NewMasonry, 0.59, 0.5, StoreyForces),
            (NewMasonry, 0.90, 0.53, StoreyForces),
            (Other, 0.75, 0.5, FundamentalMode),
            (Other, 0.74, 0.5, StoreyForces),
            (ExistingMasonry, 0.30, 0.5, StaticForces),
            (ExistingMasonry, 0.90, 0.5, StaticForces),
            (ExistingMasonry, 0.90, 0.53, StoreyForces),
        ] {
            let mode = PushoverMode { building, mass, period, corner_period: 0.4 };
            assert_eq!(crate::Ntc2018.pushover_forces(&mode), Ok(forces), "{mode:?}");
        }
    }

    #[test]
    fn the_limit_states_of_a_building_are_on_its_curve() {
        use SeismicLimitState::{Collapse, Damage, LifeSafety, Operational};
        let curve = MasonryCurve {
            existing: true,
            limit_state: Collapse,
            infill: DriftLimitKind::FragileRigid,
            reinforced: false,
            ultimate: 0.04,
            elastic: 0.012,
            greatest: 0.02,
            piers: Some(0.009),
        };
        let limits = |curve: MasonryCurve| {
            [Collapse, LifeSafety, Damage, Operational].map(|limit_state| {
                let limit = curve_limit(&MasonryCurve { limit_state, ..curve });
                ((limit.displacement * 1.0e6).round() / 1.0e6, limit.reduction, limit.drift.map(|drift| (drift * 1.0e6).round() / 1.0e6))
            })
        };
        assert_eq!(limits(curve), [(0.04, Some(4.0), None), (0.03, Some(3.0), None), (0.009, None, None), (0.006, None, None)]);
        assert_eq!(limits(MasonryCurve { piers: None, ..curve })[2..], [(0.012, None, None), (0.008, None, None)]);
        assert_eq!(limits(MasonryCurve { existing: false, ..curve })[1..], [(0.03, Some(3.0), None), (0.02, None, Some(0.002)), (0.02, None, Some(0.001333))]);
        // Walls all with bars, and what stands between them that takes less.
        let drift = |reinforced, infill| curve_limit(&MasonryCurve { existing: false, limit_state: Damage, reinforced, infill, ..curve }).drift;
        assert_eq!(drift(true, DriftLimitKind::FragileRigid), Some(0.003));
        assert_eq!(drift(true, DriftLimitKind::OrdinaryMasonry), Some(0.002));
        assert_eq!([true, false].map(|existing| curve_rule(existing).bilinear.secant_share), [0.6, 0.7]);
    }
}
