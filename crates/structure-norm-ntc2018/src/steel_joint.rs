// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 §4.2.8: bolted and welded joints. Block tearing, T-stubs and base plates follow EN 1993-1-8.

use bimopen_structure_norm_api::{
    Answer, Choice, ChoiceId, JointExposure, Refusal, SteelBearing, SteelBearingResistance, SteelBlockTearing, SteelBlockTearingResistance,
    SteelBoltInteraction, SteelBoltResistance, SteelBoltShear, SteelHoleDistances, SteelTStub, SteelTStubResistance,
};

/// αv with the thread in the plane of shear, [4.2.63]–[4.2.64]. The classes 4.8 and 5.8 of tab. 11.3.XIII.b are in neither: the lower value.
const BOLT_CLASSES: [(&str, f64); 7] = [("4.6", 0.6), ("4.8", 0.5), ("5.6", 0.6), ("5.8", 0.5), ("6.8", 0.5), ("8.8", 0.6), ("10.9", 0.5)];

/// βw of §4.2.8.2.4 by the yield strength of the grade, in Pa.
const WELD_FACTORS: [(f64, f64); 5] = [(235.0e6, 0.80), (275.0e6, 0.85), (355.0e6, 0.90), (420.0e6, 1.00), (460.0e6, 1.00)];

pub fn bolt_classes() -> Vec<Choice> {
    BOLT_CLASSES.iter().map(|(id, _)| Choice::new(id, id)).collect()
}

fn thread_factor(class: &ChoiceId) -> Answer<f64> {
    let row = BOLT_CLASSES.iter().find(|(id, _)| *id == class.as_str());
    row.map(|row| row.1).ok_or_else(|| Refusal::invalid(format!("bolt class {class}")))
}

/// §4.2.8.1.1: 1 mm at most up to 20 mm of diameter and 1.5 mm above.
pub fn hole_clearance(diameter: f64) -> f64 {
    if diameter <= 0.020 + 1.0e-9 { 0.001 } else { 0.0015 }
}

/// Tab. 4.2.XVIII; the staggered lines of Fig. 4.2.5. For weathering steel it prints 12 mm for e1 and 125 mm for e2.
pub fn hole_distances(hole: f64, thickness: f64, exposure: JointExposure) -> SteelHoleDistances {
    let t = thickness;
    let (greatest_edge, greatest_spacing) = match exposure {
        JointExposure::Exposed => ([4.0 * t + 0.040; 2], (14.0 * t).min(0.200)),
        JointExposure::NotExposed => ([f64::INFINITY; 2], (14.0 * t).min(0.200)),
        JointExposure::WeatheringSteel => ([(8.0 * t).max(0.012), (8.0 * t).max(0.125)], (14.0 * t).min(0.175)),
    };
    SteelHoleDistances {
        least_edge: [1.2 * hole; 2],
        least_spacing: [2.2 * hole, 2.4 * hole],
        staggered: [1.2 * hole, 2.4 * hole],
        greatest_edge,
        greatest_spacing,
        greatest_inner_spacing: if exposure == JointExposure::Exposed { 2.0 * greatest_spacing } else { greatest_spacing },
    }
}

/// [4.2.63]–[4.2.64] on Ares, [4.2.66] on the shank for every class.
pub fn bolt_shear(class: &ChoiceId, bolt: SteelBoltShear) -> Answer<SteelBoltResistance> {
    let (factor, area) = if bolt.threads_in_plane { (thread_factor(class)?, bolt.stressed_area) } else { (0.6, bolt.shank_area) };
    Ok(SteelBoltResistance { factor, resistance: factor * bolt.ultimate_strength * area / bolt.partial_factor })
}

/// [4.2.68].
pub fn bolt_tension(class: &ChoiceId, ultimate_strength: f64, stressed_area: f64, partial_factor: f64) -> Answer<SteelBoltResistance> {
    thread_factor(class)?;
    let factor = 0.9;
    Ok(SteelBoltResistance { factor, resistance: factor * ultimate_strength * stressed_area / partial_factor })
}

/// [4.2.71].
pub fn bolt_interaction(shear: f64, tension: f64) -> SteelBoltInteraction {
    let tension_ratio = tension / 1.4;
    SteelBoltInteraction { tension_ratio, utilization: shear + tension_ratio }
}

/// [4.2.67], the lesser of the edge and inner bolt in each direction.
pub fn bearing(plate: SteelBearing) -> SteelBearingResistance {
    let ([e1, e2], [p1, p2], hole) = (plate.edges, plate.spacings, plate.hole);
    let along = (e1 / (3.0 * hole)).min(p1 / (3.0 * hole) - 0.25).min(plate.bolt_strength / plate.plate_strength).min(1.0);
    let across = (2.8 * e2 / hole - 1.7).min(1.4 * p2 / hole - 1.7).min(2.5);
    let resistance = across * along * plate.plate_strength * plate.diameter * plate.thickness / plate.partial_factor;
    SteelBearingResistance { along, across, resistance }
}

/// dm of [4.2.70] on the hexagon of the nut: the mean of its flats, s, and of its corners, 2·s/√3. The text wants the lesser of
/// nut and head, and the head is not among the data.
pub fn punching_diameter(across_flats: f64) -> f64 {
    0.5 * (1.0 + 2.0 / 3.0_f64.sqrt()) * across_flats
}

/// [4.2.70].
pub fn plate_punching(diameter: f64, thickness: f64, ultimate_strength: f64, partial_factor: f64) -> f64 {
    0.6 * std::f64::consts::PI * diameter * thickness * ultimate_strength / partial_factor
}

/// [4.2.7].
pub fn net_tension(net_area: f64, ultimate_strength: f64, partial_factor: f64) -> f64 {
    0.9 * net_area * ultimate_strength / partial_factor
}

/// [4.2.7] over √3, as [4.2.17] is [4.2.6] over √3: §4.2.4.1.2.4 gives no resistance in shear of a section short of its holes.
pub fn net_shear(net_area: f64, ultimate_strength: f64, partial_factor: f64) -> f64 {
    net_tension(net_area, ultimate_strength, partial_factor) / 3.0_f64.sqrt()
}

/// [4.2.6].
pub fn plate_tension(area: f64, yield_strength: f64, partial_factor: f64) -> f64 {
    area * yield_strength / partial_factor
}

/// [4.2.17].
pub fn plate_shear(area: f64, yield_strength: f64, partial_factor: f64) -> f64 {
    area * yield_strength / (3.0_f64.sqrt() * partial_factor)
}

/// EN 1993-1-8 §6.2.5, (6.5), c = t·√(fy/(3·fjd·γM0)), solved for t: a strip of the plate takes fjd·c²/2 within its elastic
/// moment t²·fy/(6·γM0), [4.2.13].
pub fn base_plate_thickness(cantilever: f64, pressure: f64, yield_strength: f64, partial_factor: f64) -> f64 {
    cantilever * (3.0 * pressure * partial_factor / yield_strength).sqrt()
}

/// EN 1993-1-8 §3.10.2, (3.10): a group loaded off its centre. The net section across the force loses a hole for each station
/// beyond the first, Ant = (gauge − (n − 1)·d0)·t; each of the two planes along it runs from the edge to the last bolt,
/// Anv = 2·(e1 + gauge − (n − 0.5)·d0)·t.
pub fn block_tearing(block: SteelBlockTearing) -> SteelBlockTearingResistance {
    let ([along, across], [yielding, joints]) = (block.gauges, block.partial_factors);
    let [stations_along, stations_across] = block.stations.map(f64::from);
    let tension_area = (across - (stations_across - 1.0) * block.hole) * block.thickness;
    let shear_length = block.edge + along - (stations_along - 0.5) * block.hole;
    let shear_area = 2.0 * shear_length * block.thickness;
    let resistance = 0.5 * block.ultimate_strength * tension_area / joints + block.yield_strength * shear_area / (3.0_f64.sqrt() * yielding);
    SteelBlockTearingResistance { tension_area, shear_area, resistance }
}

pub fn weld_factor(yield_strength: f64) -> Answer<f64> {
    let row = WELD_FACTORS.iter().find(|(grade, _)| (yield_strength - grade).abs() < 0.5e6);
    row.map(|row| row.1).ok_or_else(|| Refusal::not_covered("fillet welds of a steel of this grade"))
}

/// [4.2.83] on the whole throat.
pub fn fillet_weld(throat_area: f64, ultimate_strength: f64, weld_factor: f64, partial_factor: f64) -> f64 {
    throat_area * ultimate_strength / (3.0_f64.sqrt() * weld_factor * partial_factor)
}

/// EN 1993-1-8 §6.2.4, tab. 6.2. m of its fig. 6.2 goes from the bolt to the face of the web less 0.8·a·√2: the throat of the
/// weld is not among the data, and without it m is greater, on the safe side.
pub fn t_stub(stub: SteelTStub) -> SteelTStubResistance {
    let lever_arm = 0.5 * (stub.gauge - stub.web_thickness);
    let edge_distance = stub.edge_distance.min(1.25 * lever_arm);
    let plastic_moments = stub.effective_lengths.map(|length| 0.25 * length * stub.flange_thickness.powi(2) * stub.yield_strength / stub.partial_factor);
    let first = 4.0 * plastic_moments[0] / lever_arm;
    let second = (2.0 * plastic_moments[1] + edge_distance * stub.bolts) / (lever_arm + edge_distance);
    SteelTStubResistance { lever_arm, edge_distance, plastic_moments, modes: [first, second, stub.bolts] }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// t = 10 mm, d0 = 22 mm: 4·10 + 40 = 80 and 14·10 = 140 mm; an inner line twice as much.
    #[test]
    fn holes_stand_within_the_table() {
        let exposed = hole_distances(0.022, 0.010, JointExposure::Exposed);
        for (own, printed) in [
            (exposed.least_edge[0], 0.0264),
            (exposed.least_spacing[0], 0.0484),
            (exposed.least_spacing[1], 0.0528),
            (exposed.greatest_edge[0], 0.080),
            (exposed.greatest_spacing, 0.140),
            (exposed.greatest_inner_spacing, 0.280),
        ] {
            assert!((own - printed).abs() < 1.0e-12, "{own} {printed}");
        }
        let weathering = hole_distances(0.022, 0.010, JointExposure::WeatheringSteel);
        assert_eq!((weathering.greatest_edge, weathering.greatest_inner_spacing), ([0.080, 0.125], 0.140));
        assert_eq!([0.020, 0.024].map(hole_clearance), [0.001, 0.0015]);
    }

    /// M20 8.8: 0.6·800·245/1.25 = 94.08 kN and 0.9·800·245/1.25 = 141.12 kN; half of each: 0.5 + 0.5/1.4 = 0.857.
    #[test]
    fn bolts_go_by_the_classes_the_module_lists() {
        let bolt = SteelBoltShear { ultimate_strength: 800.0e6, stressed_area: 245.0e-6, shank_area: 314.0e-6, threads_in_plane: true, partial_factor: 1.25 };
        assert!((bolt_shear(&"8.8".into(), bolt).expect("listed").resistance - 94_080.0).abs() < 1.0e-6);
        assert!((bolt_tension(&"8.8".into(), 800.0e6, 245.0e-6, 1.25).expect("listed").resistance - 141_120.0).abs() < 1.0e-6);
        assert!((bolt_interaction(0.5, 0.5).utilization - 6.0 / 7.0).abs() < 1.0e-12);
        assert!(bolt_classes().iter().all(|class| bolt_shear(&class.id, bolt).is_ok()));
        assert_eq!(bolt_shear(&"12.9".into(), bolt), Err(Refusal::invalid("bolt class 12.9")));
    }

    /// [4.2.63] lists 4.6, 5.6 and 8.8, [4.2.64] 6.8 and 10.9; out of the thread 0.6 holds for all, [4.2.66].
    #[test]
    fn a_class_out_of_both_formulas_keeps_the_lower_factor() {
        let factors = |threads_in_plane| {
            let bolt = SteelBoltShear { ultimate_strength: 1.0, stressed_area: 1.0, shank_area: 1.0, threads_in_plane, partial_factor: 1.0 };
            ["4.6", "5.6", "8.8", "6.8", "10.9", "4.8", "5.8"].map(|class| bolt_shear(&class.into(), bolt).expect("listed").resistance)
        };
        assert_eq!(factors(true), [0.6, 0.6, 0.6, 0.5, 0.5, 0.5, 0.5]);
        assert_eq!(factors(false), [0.6; 7]);
    }

    #[test]
    fn welds_go_by_the_grade() {
        assert_eq!([235.0e6, 275.0e6, 355.0e6, 420.0e6, 460.0e6].map(weld_factor), [0.80, 0.85, 0.90, 1.00, 1.00].map(Ok));
        assert!(weld_factor(440.0e6).is_err());
    }
}
