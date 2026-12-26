// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 §4.2.3 and §4.2.4 with Circolare 2019 §C4.2.4: steel sections and members. Effective plates and webs in shear follow
//! EN 1993-1-5, to which both send.

use crate::{Ntc2018, steel_joint};
use bimopen_structure_norm_api::{
    Answer, Choice, ChoiceId, JointExposure, Refusal, SteelAngleLimits, SteelBeamColumnInteraction, SteelBeamColumnRatios, SteelBearing,
    SteelBearingResistance, SteelBlockTearing, SteelBlockTearingResistance, SteelBoltInteraction, SteelBoltResistance, SteelBoltShear, SteelFlangeShear,
    SteelHoleDistances, SteelLateralBuckling, SteelLateralReduction, SteelLongitudinalStiffeners, SteelPlate, SteelReference, SteelRules, SteelShearSection,
    SteelShearShape, SteelTStub, SteelTStubResistance, SteelWebBuckling, SteelWebPanel, SteelWebReduction,
};

/// α of tab. 4.2.VIII; a0 is only for S460 in compression, tab. 4.2.IX(a) leaves it out.
const CURVES: [(&str, &str, f64); 5] = [("A0", "a0", 0.13), ("A", "a", 0.21), ("B", "b", 0.34), ("C", "c", 0.49), ("D", "d", 0.76)];

fn imperfection(curve: &ChoiceId) -> Answer<f64> {
    let row = CURVES.iter().find(|(id, _, _)| *id == curve.as_str());
    row.map(|row| row.2).ok_or_else(|| Refusal::invalid(format!("buckling curve {curve}")))
}

impl SteelRules for Ntc2018 {
    /// ε = √(235/fyk) of tab. 4.2.III; 28.4 of EN 1993-1-5 §4.4.
    fn steel_reference(&self) -> Answer<SteelReference> {
        Ok(SteelReference { yield_strength: 235.0e6, plate_slenderness: 28.4 })
    }

    /// Tab. 4.2.III and 4.2.IV; tab. 4.2.V for the tube.
    fn steel_plate_limits(&self, plate: SteelPlate) -> Answer<[f64; 3]> {
        Ok(match plate {
            SteelPlate::Outstand => [9.0, 10.0, 14.0],
            SteelPlate::RoundTube => [50.0, 70.0, 90.0],
            SteelPlate::Internal { compressed, stress_ratio: ratio } => {
                let plastic = |over: f64, under: f64| if compressed > 0.5 { over / (13.0 * compressed - 1.0) } else { under / compressed.max(1.0e-9) };
                let elastic = if ratio > -1.0 { 42.0 / (0.67 + 0.33 * ratio) } else { 62.0 * (1.0 - ratio) * (-ratio).sqrt() };
                [plastic(396.0, 36.0), plastic(456.0, 41.5), elastic]
            }
        })
    }

    /// Tab. 4.2.V.
    fn steel_angle_limits(&self) -> Answer<SteelAngleLimits> {
        Ok(SteelAngleLimits { leg: 15.0, mean: 11.5 })
    }

    /// EN 1993-1-5 §4.4, for an outstand and an internal plate in uniform compression or bent from ψ = 0 to −1.
    fn steel_plate_buckling_coefficient(&self, plate: SteelPlate) -> Answer<f64> {
        match plate {
            SteelPlate::Outstand => Ok(0.43),
            SteelPlate::Internal { stress_ratio: 1.0, .. } => Ok(4.0),
            SteelPlate::Internal { stress_ratio, .. } if (-1.0 - 1.0e-9..=1.0e-9).contains(&stress_ratio) => {
                Ok(7.81 - 6.29 * stress_ratio + 9.78 * stress_ratio.powi(2))
            }
            SteelPlate::Internal { .. } | SteelPlate::RoundTube => Err(Refusal::not_covered("buckling of a steel plate under this stress")),
        }
    }

    /// EN 1993-1-5 §4.4: ρ of a plate in class 4.
    fn steel_plate_reduction(&self, plate: SteelPlate, slenderness: f64) -> Answer<f64> {
        let shift = match plate {
            SteelPlate::Outstand => 0.188,
            SteelPlate::Internal { stress_ratio, .. } => 0.055 * (3.0 + stress_ratio),
            SteelPlate::RoundTube => return Err(Refusal::not_covered("effective wall of a round tube")),
        };
        Ok(((slenderness - shift) / slenderness.powi(2)).clamp(0.0, 1.0))
    }

    /// EN 1993-1-5 tab. 4.1, a plate partly in tension: 0.4 of the effective width at the compressed edge.
    fn steel_effective_edge_share(&self) -> Answer<f64> {
        Ok(0.4)
    }

    /// [4.2.4].
    fn steel_equivalent_stress(&self, normal: f64, shear: f64) -> Answer<f64> {
        Ok((normal.powi(2) + 3.0 * shear.powi(2)).sqrt())
    }

    /// [4.2.31]: 1 − ρ with ρ = (2·VEd/Vc,Rd − 1)², beyond half of the shear resistance.
    fn steel_moment_left_by_shear(&self, shear: f64) -> Answer<f64> {
        Ok(1.0 - if shear > 0.5 { (2.0 * shear.min(1.0) - 1.0).powi(2) } else { 0.0 })
    }

    /// [4.2.33] in the plane of the web and [4.2.34]–[4.2.35] in that of the flanges; for the sections they do not cover the linear
    /// domain, on their safe side.
    fn steel_moment_left_by_axial(&self, axial: f64, weak_axis: bool, web_share: Option<f64>) -> Answer<f64> {
        let left = (1.0 - axial.abs()).max(0.0);
        // a of [4.2.37].
        let Some(a) = web_share.map(|share| share.clamp(0.0, 0.5)) else { return Ok(left) };
        Ok(if weak_axis { 1.0 - ((1.0 - a - left) / (1.0 - a)).max(0.0).powi(2) } else { (left / (1.0 - 0.5 * a)).min(1.0) })
    }

    /// The linear domain, on the safe side of [4.2.33]–[4.2.38].
    fn steel_plastic_interaction(&self, axial: f64, bending: [f64; 2]) -> Answer<f64> {
        Ok(axial + bending[0] + bending[1])
    }

    fn steel_buckling_curves(&self) -> Vec<Choice> {
        CURVES.iter().map(|(id, name, _)| Choice::new(id, name)).collect()
    }

    /// [4.2.44].
    fn steel_column_reduction(&self, curve: &ChoiceId, slenderness: f64) -> Answer<f64> {
        let phi = 0.5 * (1.0 + imperfection(curve)? * (slenderness - 0.2) + slenderness.powi(2));
        Ok((1.0 / (phi + (phi * phi - slenderness.powi(2)).sqrt())).min(1.0))
    }

    /// §4.2.4.1.3.1: nothing under λ = 0.2 or NEd = 0.04·Ncr.
    fn steel_column_buckling_due(&self, slenderness: f64, critical_ratio: f64) -> Answer<bool> {
        Ok(slenderness >= 0.2 && critical_ratio >= 0.04)
    }

    /// [4.2.47]: 200 for primary and 250 for secondary members.
    fn steel_slenderness_limit(&self, secondary: bool) -> Answer<f64> {
        Ok(if secondary { 250.0 } else { 200.0 })
    }

    /// kc of tab. 4.2.X for a linear diagram, ψ from −1 to 1.
    fn steel_moment_shape(&self, end_ratio: f64) -> Answer<f64> {
        Ok(1.0 / (1.33 - 0.33 * end_ratio))
    }

    /// Tab. 4.2.IX(b). How a profile was made is not asked: the curves are those of the welded one, the lower.
    fn steel_lateral_curve(&self, i_or_h_profile: bool, height_over_width: f64) -> Answer<ChoiceId> {
        Ok(if i_or_h_profile && height_over_width <= 2.0 { "C" } else { "D" }.into())
    }

    /// [4.2.50]–[4.2.53]: λLT,0 = 0.4, β = 0.75 and f for I and H profiles; 0.2, 1 and 1 in the general case.
    fn steel_lateral_reduction(&self, curve: &ChoiceId, member: SteelLateralBuckling) -> Answer<SteelLateralReduction> {
        if curve.as_str() == "A0" {
            return Err(Refusal::invalid("curve a0 for lateral buckling"));
        }
        let SteelLateralBuckling { slenderness, i_or_h_profile, moment_shape } = member;
        let (plateau, beta) = if i_or_h_profile { (0.4, 0.75) } else { (0.2, 1.0) };
        let moment_factor = if i_or_h_profile { 1.0 - 0.5 * (1.0 - moment_shape) * (1.0 - 2.0 * (slenderness - 0.8).powi(2)) } else { 1.0 };
        let phi = 0.5 * (1.0 + imperfection(curve)? * (slenderness - plateau) + beta * slenderness.powi(2));
        let unlimited = 1.0 / (moment_factor * (phi + (phi.powi(2) - beta * slenderness.powi(2)).sqrt()));
        let reduction = if i_or_h_profile { unlimited.min(1.0).min(1.0 / (moment_factor * slenderness.powi(2))) } else { unlimited.min(1.0) };
        Ok(SteelLateralReduction { moment_factor, reduction, due: slenderness > plateau })
    }

    /// Circolare 2019 [C4.2.33]–[C4.2.34]: 1.3 times the mean, between 0.75 and 1 times the greatest.
    fn steel_equivalent_moment(&self, mean: f64, greatest: f64) -> Answer<f64> {
        Ok((1.3 * mean.abs()).clamp(0.75 * greatest, greatest))
    }

    /// Circolare 2019 [C4.2.35].
    fn steel_equivalent_end_moment(&self, greater: f64, lesser: f64) -> Answer<f64> {
        Ok((0.6 * greater.abs() + 0.4 * lesser * greater.signum()).max(0.4 * greater.abs()))
    }

    /// Circolare 2019 §C4.2.4.1.3.3.1, method A, [C4.2.32] and [C4.2.36].
    fn steel_beam_column(&self, ratios: SteelBeamColumnRatios) -> Answer<SteelBeamColumnInteraction> {
        let term = |axis: usize| {
            let amplifier = 1.0 - ratios.critical[axis];
            if ratios.bending[axis] == 0.0 {
                0.0
            } else if amplifier <= 0.0 {
                f64::INFINITY
            } else {
                ratios.bending[axis] / (ratios.bending_resistances[axis] * amplifier)
            }
        };
        let moment_terms = [term(0), term(1)];
        Ok(SteelBeamColumnInteraction { axial_term: ratios.axial, moment_terms, utilization: ratios.axial + moment_terms[0] + moment_terms[1] })
    }

    /// [4.2.27], and 31·√kτ of EN 1993-1-5 §5.1 with stiffeners.
    fn steel_web_slenderness_limit(&self, hardening: f64, stiffened: Option<f64>) -> Answer<f64> {
        Ok(stiffened.map_or(72.0, |coefficient| 31.0 * coefficient.sqrt()) / hardening)
    }

    /// Circolare 2019 §C4.2.4.1.3.4.1, EN 1993-1-5 tab. 5.1.
    fn steel_web_reduction(&self, web: SteelWebBuckling) -> Answer<SteelWebReduction> {
        let slenderness = 0.76 * web.strength_ratio.sqrt();
        let reduction = if slenderness < 0.83 / web.hardening {
            web.hardening
        } else if slenderness < 1.08 || !web.rigid_end_posts {
            0.83 / slenderness
        } else {
            1.37 / (0.7 + slenderness)
        };
        Ok(SteelWebReduction { slenderness, reduction })
    }

    /// Circolare 2019 [C4.2.48], EN 1993-1-5 §5.4: nothing once the moment takes all that the flanges can carry.
    fn steel_flange_shear(&self, stiffness: f64, moment_ratio: f64) -> Answer<SteelFlangeShear> {
        let share = if moment_ratio < 1.0 { 1.0 - moment_ratio.powi(2) } else { 0.0 };
        Ok(SteelFlangeShear { hinge_distance: 0.25 + 1.6 * stiffness, share })
    }

    /// EN 1993-1-5 §5.4(1): 15·ε·tf on each side of the web.
    fn steel_web_flange_outstand(&self) -> Answer<f64> {
        Ok(15.0)
    }

    /// [4.2.18]–[4.2.23], fillets left out; a solid section works whole, a tube within its walls.
    fn steel_shear_areas(&self, section: SteelShearSection) -> Answer<[f64; 2]> {
        let (h, b, tf, tw, area) = (section.height, section.width, section.flange, section.web, section.area);
        let web = area - 2.0 * b * tf + tw * tf;
        Ok(match section.shape {
            SteelShearShape::Solid => [area, area],
            SteelShearShape::I | SteelShearShape::Channel => [area - (h - 2.0 * tf) * tw, web],
            SteelShearShape::Tee => [b * tf, 0.9 * (area - b * tf)],
            SteelShearShape::RectangularTube => [(2.0 * b * tf).min(area * b / (b + h)), (2.0 * h * tw).min(area * h / (b + h))],
            SteelShearShape::RoundTube => [2.0 * area / std::f64::consts::PI; 2],
            SteelShearShape::Angle => [b * tf, h * tf],
        })
    }

    /// Circolare 2019 [C4.2.51], and [C4.2.54]–[C4.2.56] with longitudinal stiffeners, EN 1993-1-5 annex A.3.
    fn steel_web_shear_coefficient(&self, panel: SteelWebPanel) -> Answer<f64> {
        let ratio = (panel.height / panel.length).powi(2);
        let base = if panel.length >= panel.height { 5.34 + 4.0 * ratio } else { 4.0 + 5.34 * ratio };
        let Some(SteelLongitudinalStiffeners { count, web_thickness, inertia }) = panel.longitudinal else { return Ok(base) };
        let alpha = panel.length / panel.height;
        let dimensionless_inertia = inertia / (web_thickness.powi(3) * panel.height);
        if count <= 2 && alpha < 3.0 {
            return Ok(4.1 + (6.3 + 0.18 * dimensionless_inertia) / alpha.powi(2) + 2.2 * dimensionless_inertia.cbrt());
        }
        let first = (3.0 / alpha).powi(2) * dimensionless_inertia.powf(0.75);
        let second = 2.1 / web_thickness * (inertia / panel.height).cbrt();
        Ok(base + first.max(second))
    }

    fn steel_bolt_classes(&self) -> Vec<Choice> {
        steel_joint::bolt_classes()
    }

    fn steel_hole_clearance(&self, diameter: f64) -> Answer<f64> {
        Ok(steel_joint::hole_clearance(diameter))
    }

    fn steel_hole_distances(&self, hole: f64, thickness: f64, exposure: JointExposure) -> Answer<SteelHoleDistances> {
        Ok(steel_joint::hole_distances(hole, thickness, exposure))
    }

    fn steel_bolt_shear(&self, class: &ChoiceId, bolt: SteelBoltShear) -> Answer<SteelBoltResistance> {
        steel_joint::bolt_shear(class, bolt)
    }

    fn steel_bolt_tension(&self, class: &ChoiceId, ultimate_strength: f64, stressed_area: f64, partial_factor: f64) -> Answer<SteelBoltResistance> {
        steel_joint::bolt_tension(class, ultimate_strength, stressed_area, partial_factor)
    }

    fn steel_bolt_interaction(&self, shear: f64, tension: f64) -> Answer<SteelBoltInteraction> {
        Ok(steel_joint::bolt_interaction(shear, tension))
    }

    fn steel_bearing(&self, plate: SteelBearing) -> Answer<SteelBearingResistance> {
        Ok(steel_joint::bearing(plate))
    }

    fn steel_punching_diameter(&self, across_flats: f64) -> Answer<f64> {
        Ok(steel_joint::punching_diameter(across_flats))
    }

    fn steel_plate_punching(&self, diameter: f64, thickness: f64, ultimate_strength: f64, partial_factor: f64) -> Answer<f64> {
        Ok(steel_joint::plate_punching(diameter, thickness, ultimate_strength, partial_factor))
    }

    fn steel_net_tension(&self, net_area: f64, ultimate_strength: f64, partial_factor: f64) -> Answer<f64> {
        Ok(steel_joint::net_tension(net_area, ultimate_strength, partial_factor))
    }

    fn steel_net_shear(&self, net_area: f64, ultimate_strength: f64, partial_factor: f64) -> Answer<f64> {
        Ok(steel_joint::net_shear(net_area, ultimate_strength, partial_factor))
    }

    fn steel_plate_tension(&self, area: f64, yield_strength: f64, partial_factor: f64) -> Answer<f64> {
        Ok(steel_joint::plate_tension(area, yield_strength, partial_factor))
    }

    fn steel_plate_shear(&self, area: f64, yield_strength: f64, partial_factor: f64) -> Answer<f64> {
        Ok(steel_joint::plate_shear(area, yield_strength, partial_factor))
    }

    fn steel_base_plate_thickness(&self, cantilever: f64, pressure: f64, yield_strength: f64, partial_factor: f64) -> Answer<f64> {
        Ok(steel_joint::base_plate_thickness(cantilever, pressure, yield_strength, partial_factor))
    }

    fn steel_block_tearing(&self, block: SteelBlockTearing) -> Answer<SteelBlockTearingResistance> {
        Ok(steel_joint::block_tearing(block))
    }

    fn steel_weld_factor(&self, yield_strength: f64) -> Answer<f64> {
        steel_joint::weld_factor(yield_strength)
    }

    /// §4.2.8.2.1: as much as the weaker of the parts it joins.
    fn steel_full_penetration_factor(&self) -> Answer<f64> {
        Ok(1.0)
    }

    fn steel_fillet_weld(&self, throat_area: f64, ultimate_strength: f64, weld_factor: f64, partial_factor: f64) -> Answer<f64> {
        Ok(steel_joint::fillet_weld(throat_area, ultimate_strength, weld_factor, partial_factor))
    }

    fn steel_t_stub(&self, stub: SteelTStub) -> Answer<SteelTStubResistance> {
        Ok(steel_joint::t_stub(stub))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plates_follow_the_tables() {
        let internal = |compressed, stress_ratio| SteelPlate::Internal { compressed, stress_ratio };
        for (plate, limits) in [(internal(1.0, 1.0), [33.0, 38.0, 42.0]), (internal(0.5, -1.0), [72.0, 83.0, 124.0])] {
            let answer = Ntc2018.steel_plate_limits(plate).expect("table");
            assert!(answer.iter().zip(limits).all(|(own, printed)| (own - printed).abs() < 1.0e-9), "{answer:?}");
        }
        assert_eq!(Ntc2018.steel_plate_buckling_coefficient(internal(1.0, 1.0)), Ok(4.0));
        // ψ = −1: 7.81 + 6.29 + 9.78 = 23.88, printed 23.9.
        assert!((Ntc2018.steel_plate_buckling_coefficient(internal(0.5, -1.0)).expect("bending") - 23.88).abs() < 1.0e-12);
        assert!(matches!(Ntc2018.steel_plate_buckling_coefficient(internal(0.8, 0.5)), Err(Refusal::NotCovered { .. })));
    }

    /// λ = 1: Φ = ½·(1 + 0.34·0.8 + 1) = 1.136 and χ = 1/(1.136 + √(1.136² − 1)) = 0.5970 on curve b.
    #[test]
    fn curves_are_named_by_the_module() {
        assert!((Ntc2018.steel_column_reduction(&"B".into(), 1.0).expect("listed") - 0.5970).abs() < 1.0e-4);
        assert!(Ntc2018.steel_buckling_curves().iter().all(|curve| Ntc2018.steel_column_reduction(&curve.id, 1.0).is_ok()));
        assert_eq!(Ntc2018.steel_column_reduction(&"Z".into(), 1.0), Err(Refusal::invalid("buckling curve Z")));
        let stocky = SteelLateralBuckling { slenderness: 0.3, i_or_h_profile: true, moment_shape: 1.0 };
        assert!(!Ntc2018.steel_lateral_reduction(&"C".into(), stocky).expect("curve c").due);
        assert!(Ntc2018.steel_lateral_reduction(&"A0".into(), stocky).is_err());
    }
}
