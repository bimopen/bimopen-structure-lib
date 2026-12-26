// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 §7.4.4 and §7.5: capacity design and dissipative parts, concrete and steel.

use crate::{Ntc2018, detailing::Ductility};
use bimopen_structure_norm_api::{
    Answer, BeamDiagonals, BraceSlenderness, BraceTubes, CapacityChecks, CapacityDesignRules, CapacityProtected, ChoiceId, Clause, CyclicBeamShear,
    DissipativeSteelMember, JointStrut, JointStrutResistance, OverstrengthChoice, PendulumLimits, PendulumShape, Refusal, SteelBracing, SteelHingeModulus,
    SteelLinkLimits, SteelLinkMiddleStiffening, SteelLinkPlates, SteelLinkResistance, SteelLinkSection, SteelLinkStiffening, SteelPanelPlates, WallShearGrowth,
    WallSliding, WallSlidingResistance, WallWeb, WallWebResistance, steel_link_length_left, steel_link_limits_between, steel_link_plastic_resistance,
    steel_link_shares_left,
};

/// §7.4.4.5.1: z = 0.8·lw.
const LEVER_RATIO: f64 = 0.8;

/// Whether the class is CD"A"; "Medium" is CD"B".
pub fn is_high(ductility: &ChoiceId) -> Answer<bool> {
    match ductility.as_str() {
        "High" => Ok(true),
        "Medium" => Ok(false),
        other => Err(Refusal::invalid(format!("ductility class {other}"))),
    }
}

/// η of [7.4.9], strengths in Pa.
fn strut_efficiency(factor: f64, characteristic_strength: f64) -> f64 {
    factor * (1.0 - characteristic_strength / 250.0e6)
}

/// NEd/Npl,Rd from which the axial force counts in a link, §7.5.6.
const LINK_AXIAL: f64 = 0.15;

impl CapacityDesignRules for Ntc2018 {
    /// [7.4.4], and §7.5.4.2 for steel: γRd·ΣMb,Rd.
    fn required_column_moment(&self, beams: f64, overstrength: f64) -> Answer<f64> {
        Ok(overstrength * beams)
    }

    /// §7.4.4.2.1: the greater capacity stays alone and the lesser is summed to those of the beams.
    fn lesser_column_with_beams(&self) -> Answer<bool> {
        Ok(true)
    }

    /// Both classes: §7.4.4.2.1 [7.4.4], §7.4.4.3.1, §7.4.4.5.1 for struts and sliding, §7.4.4.5.2 and §7.4.6.2.4, §7.5.3.2, §7.5.4, §7.5.5,
    /// §7.5.6. A structure that does not dissipate owes its joints alone, by the rules of CD"B" (§7.4.1).
    fn capacity_checks(&self, ductility: Option<&ChoiceId>) -> Answer<CapacityChecks> {
        match ductility {
            Some(class) => is_high(class).map(|_| CapacityChecks::ALL),
            None => Ok(CapacityChecks { concrete_joints: true, ..CapacityChecks::NONE }),
        }
    }

    /// Tab. 7.2.I has a dash for the shear of the walls in CD"B".
    fn overstrength_choice(&self, protected: CapacityProtected, ductility: &ChoiceId) -> Answer<Option<OverstrengthChoice>> {
        let dash = protected == CapacityProtected::ConcreteWallShear && matches!(Ductility::of(ductility)?, Ductility::Medium);
        Ok(dash.then(|| OverstrengthChoice { clause: Clause::new("NTC 2018 tab. 7.2.I"), class: "CD«B»".into() }))
    }

    /// §7.4.4.2.1 leaves them out for concrete; §7.5.4 for steel, at the top of the frames and in the buildings of one storey.
    fn hierarchy_at_last_storey(&self, _: CapacityProtected, _: bool) -> Answer<Option<Clause>> {
        Ok(None)
    }

    /// §7.4.4.2.1 the columns, §7.4.4.5.1 the walls.
    fn seismic_axial_ratio(&self, wall: bool, ductility: &ChoiceId) -> Answer<f64> {
        Ok(match (is_high(ductility)?, wall) {
            (true, true) => 0.35,
            (true, false) => 0.55,
            (false, true) => 0.40,
            (false, false) => 0.65,
        })
    }

    /// §7.4.4.2.1, the columns of the ground floor.
    fn column_foot_as_top(&self) -> Answer<bool> {
        Ok(true)
    }

    /// [7.4.1] and [7.4.2].
    fn beam_diagonals(&self, zone: &CyclicBeamShear, ductility: &ChoiceId) -> Answer<BeamDiagonals> {
        let threshold = (2.0 - zone.shear_ratio) * zone.tensile_strength * zone.web_width * zone.effective_depth;
        let due = is_high(ductility)? && zone.shear_ratio < -0.5 && zone.shear > threshold;
        Ok(BeamDiagonals { threshold, due, capacity: zone.diagonal_area * zone.bar_strength / 2.0_f64.sqrt() })
    }

    /// [7.4.8] and [7.4.9].
    fn joint_strut(&self, joint: &JointStrut) -> Answer<JointStrutResistance> {
        let eta = strut_efficiency(if joint.interior { 0.6 } else { 0.48 }, joint.characteristic_strength);
        let effective_width = joint.column_width.max(joint.beam_width).min(joint.column_width.min(joint.beam_width) + 0.5 * joint.column_depth);
        let capacity = eta * joint.design_strength * effective_width * joint.reinforcement_depth * (1.0 - joint.axial_ratio / eta).sqrt();
        Ok(JointStrutResistance { greatest_axial_ratio: eta, effective_width, capacity })
    }

    /// [7.4.10].
    fn joint_confinement_stress(&self, shear_stress: f64, tensile_strength: f64, axial_stress: f64) -> Answer<f64> {
        Ok((shear_stress * shear_stress / (tensile_strength + axial_stress) - tensile_strength).max(0.0))
    }

    /// [7.4.11] and [7.4.12].
    fn joint_tie_share(&self, axial_ratio: f64) -> Answer<f64> {
        Ok(1.0 - 0.8 * axial_ratio)
    }

    /// §7.4.4.4.1.
    fn diaphragm_amplification(&self) -> Answer<f64> {
        Ok(1.3)
    }

    /// §7.4.4.5.
    fn wall_is_slender(&self, height: f64, length: f64) -> Answer<bool> {
        Ok(height / length > 2.0)
    }

    /// hcr of [7.4.13].
    fn wall_dissipative_height(&self, height: f64, length: f64, storeys: u32, storey_height: f64) -> Answer<f64> {
        let storey_limit = if storeys <= 6 { storey_height } else { 2.0 * storey_height };
        Ok(length.max(height / 6.0).min(2.0 * length).min(storey_limit))
    }

    /// §7.4.4.5.1 a), b), c).
    fn wall_flange_width(&self, width: f64, height_above: f64, web_distance: f64) -> Answer<f64> {
        Ok(width.min(0.25 * height_above).min(0.5 * web_distance))
    }

    /// [7.4.14] slender, [7.4.15] squat.
    fn wall_shear_amplification(&self, wall: &WallShearGrowth) -> Answer<f64> {
        const LEAST: f64 = 1.5;
        let q = wall.behaviour_factor;
        if !wall.slender {
            return Ok((wall.overstrength * wall.moment_ratio).min(q));
        }
        if q < LEAST {
            return Err(Refusal::invalid(format!("q = {q} of a slender wall, below the {LEAST} of NTC 2018 [7.4.14]")));
        }
        let base = ((wall.overstrength / q * wall.moment_ratio).powi(2) + 0.1 * wall.spectrum_ratio.powi(2)).sqrt();
        Ok((q * base).clamp(LEAST, q))
    }

    /// Fig. 7.4.5: VB, at least VA/2, from a third of the height to the top; below it the amplified shear, here taken at its
    /// value at the base.
    fn wall_shear_envelope(&self, wall_height: f64, base: f64, third: f64, height: f64) -> Answer<f64> {
        Ok(if height <= wall_height / 3.0 { base } else { third.max(0.5 * base) })
    }

    /// §7.4.4.5.1.
    fn weak_wall_shear_amplification(&self, behaviour_factor: f64) -> Answer<f64> {
        Ok(0.5 * (behaviour_factor + 1.0))
    }

    /// §7.4.4.5.1: ±50 % when q is above 2.
    fn weak_wall_axial_share(&self, behaviour_factor: f64) -> Answer<f64> {
        Ok(if behaviour_factor > 2.0 { 0.5 } else { 0.0 })
    }

    fn wall_lever_ratio(&self) -> Answer<f64> {
        Ok(LEVER_RATIO)
    }

    /// §7.4.4.5.1.
    fn wall_strut_factor(&self) -> Answer<f64> {
        Ok(0.4)
    }

    /// §7.4.4.5.1. For αs ≥ 2 the truss of [4.1.27] alone, with z = 0.8·lw and θ = 45°; below it [7.4.16] and [7.4.17], where
    /// VRd,c is zero in a dissipative zone in tension.
    fn wall_web(&self, web: &WallWeb) -> Answer<WallWebResistance> {
        let truss = web.shear_ratio >= 2.0;
        let horizontal_bars = if truss {
            web.horizontal_ratio * web.bar_strength * web.thickness * LEVER_RATIO * web.length
        } else {
            0.75 * web.horizontal_ratio * web.bar_strength * web.thickness * web.shear_ratio * web.length
        };
        Ok(WallWebResistance {
            truss,
            concrete_counts: !truss && !(web.dissipative && web.axial_compression < 0.0),
            horizontal_bars,
            vertical_demand: web.horizontal_ratio * web.bar_strength * web.thickness * LEVER_RATIO * web.length,
            vertical_capacity: web.vertical_ratio * web.bar_strength * web.thickness * LEVER_RATIO * web.length + web.axial_compression,
        })
    }

    /// [7.4.20]–[7.4.22], and Vid > VEd/2 for the squat walls.
    fn wall_sliding(&self, plane: &WallSliding) -> Answer<WallSlidingResistance> {
        let (concrete, bars) = (plane.design_strength, plane.bar_strength);
        let dowels = (1.3 * plane.vertical_area * (concrete * bars).sqrt()).min(0.25 * bars * plane.vertical_area);
        let inclined = bars * plane.inclined_area * plane.inclined_angle.cos();
        let lever_arm = LEVER_RATIO * plane.length;
        let friction = 0.6 * ((plane.vertical_area * bars + plane.axial_compression) * plane.neutral_axis_ratio + plane.moment / lever_arm);
        let eta = strut_efficiency(0.6, plane.characteristic_strength);
        let limit = 0.5 * eta * concrete * plane.neutral_axis_ratio * plane.length * plane.thickness;
        let slender = plane.height.map(|height| self.wall_is_slender(height, plane.length)).transpose()?;
        Ok(WallSlidingResistance { dowels, inclined, friction: friction.min(limit), inclined_share: 0.5, inclined_due: slender.map(|slender| !slender) })
    }

    /// μφ of [7.4.3].
    fn curvature_ductility(&self, behaviour_factor: f64, period: f64, corner_period: f64) -> Answer<f64> {
        let q0 = behaviour_factor;
        Ok(if period >= corner_period { 1.2 * (2.0 * q0 - 1.0) } else { 1.2 * (1.0 + 2.0 * (q0 - 1.0) * (corner_period / period)) })
    }

    /// [7.5.5] the beams, [7.5.3] the columns; §7.5.5 has none for the diagonals.
    fn dissipative_steel_axial_ratio(&self, member: DissipativeSteelMember) -> Answer<Option<f64>> {
        Ok(match member {
            DissipativeSteelMember::Beam => Some(0.15),
            DissipativeSteelMember::Column => Some(0.3),
            DissipativeSteelMember::Brace => None,
        })
    }

    /// §7.5.5: X and V bracings of buildings of more than two storeys.
    fn dissipative_brace_slenderness(&self, bracing: SteelBracing, storeys: u32) -> Answer<BraceSlenderness> {
        Ok(match bracing {
            SteelBracing::Crossed if storeys > 2 => BraceSlenderness { least: Some(1.3), greatest: Some(2.0) },
            SteelBracing::Chevron if storeys > 2 => BraceSlenderness { least: None, greatest: Some(2.0) },
            _ => BraceSlenderness::default(),
        })
    }

    /// §7.5.5, in place of the specific checks of ductility.
    fn dissipative_brace_tubes(&self) -> Answer<BraceTubes> {
        Ok(BraceTubes { round: Some(36.0), rectangular: Some(18.0) })
    }

    /// Tab. 7.5.I.
    fn dissipative_steel_class(&self, ductility: &ChoiceId, behaviour_factor: f64) -> Answer<u8> {
        match is_high(ductility)? {
            true if behaviour_factor > 4.0 => Ok(1),
            false if behaviour_factor > 2.0 && behaviour_factor <= 4.0 => Ok(2),
            high => {
                let limits = if high { [4.0, f64::INFINITY] } else { [2.0, 4.0] };
                Err(Refusal::out_of_range("q0", behaviour_factor, limits, "NTC 2018 tab. 7.5.I"))
            }
        }
    }

    /// Lengths of [7.5.16]; 0.08 rad for a short link, 0.02 rad for a long one, between them on a straight line, §7.5.6.
    fn steel_link_limits(&self, length: f64, capacity_ratio: f64, end_moment_ratio: f64) -> Answer<SteelLinkLimits> {
        Ok(steel_link_limits_between(length, capacity_ratio, end_moment_ratio, [0.8, 1.5], [0.08, 0.02]))
    }

    /// [7.3.8]: the displacements of the analysis by μd.
    fn steel_link_rotation_demand(&self, analysed: f64, ductility: f64) -> Answer<f64> {
        Ok(ductility * analysed)
    }

    /// 1.1·γov of [7.5.1] and [7.5.7]–[7.5.9]; γov of §7.5.1 by the type of steel, whose yield strength is that of Tab. 4.2.I up to 40 mm or above.
    fn dissipative_steel_overstrength(&self, yield_strength: f64) -> Answer<f64> {
        let strength = yield_strength / 1.0e6;
        let of = |types: &[f64]| types.iter().any(|value| (value - strength).abs() < 0.5);
        if of(&[235.0, 215.0, 275.0, 255.0, 355.0, 335.0]) {
            Ok(1.1 * 1.25)
        } else if of(&[420.0, 390.0, 460.0, 430.0]) {
            Ok(1.1 * 1.15)
        } else {
            Err(Refusal::not_covered(format!("overstrength of a steel of {strength} N/mm², NTC 2018 §7.5.1")))
        }
    }

    /// §7.5.5: in all but the V bracings.
    fn bracing_in_tension_alone(&self, bracing: SteelBracing) -> Answer<bool> {
        Ok(bracing != SteelBracing::Chevron)
    }

    /// §7.5.2.1 b3): the column takes part in their collapse.
    fn k_bracing_refused(&self) -> Answer<Option<Clause>> {
        Ok(Some(Clause::new("NTC 2018 §7.5.2.1 b3")))
    }

    /// §7.5.5: they differ by no more than 25 %.
    fn dissipative_brace_spread(&self) -> Answer<f64> {
        Ok(1.25)
    }

    /// γpb of §7.5.5.
    fn buckled_brace_share(&self) -> Answer<f64> {
        Ok(0.30)
    }

    /// §7.5.5 wants a response that does not depend on the sense and gives no number.
    fn brace_area_difference(&self) -> Answer<Option<f64>> {
        Ok(None)
    }

    /// [7.5.2].
    fn bolted_brace_net_area(&self, yield_strength: f64, ultimate_strength: f64, [gamma_m0, gamma_m2]: [f64; 2]) -> Answer<f64> {
        Ok(1.1 * gamma_m2 / gamma_m0 * yield_strength / ultimate_strength)
    }

    /// §7.5.4.1 and §7.5.4.2 write Mpl,Rd of the beams whatever their class; of the columns, Wel in class 3 by §4.2.4.1.2.
    fn steel_hinge_modulus(&self, beam: bool, class: Option<u8>) -> Answer<Option<SteelHingeModulus>> {
        match class {
            _ if beam => Ok(Some(SteelHingeModulus::Plastic)),
            Some(1 | 2) => Ok(Some(SteelHingeModulus::Plastic)),
            Some(3) => Ok(Some(SteelHingeModulus::Elastic)),
            Some(_) => Ok(None),
            None => Err(Refusal::missing("class of the section")),
        }
    }

    /// Ω of §7.5.4.2: (Mpl,Rd − MEd,G)/MEd,E.
    fn steel_beam_overstrength(&self, capacity: f64, still: f64, shaken: f64) -> Answer<f64> {
        Ok((capacity - still.abs()) / shaken.abs())
    }

    /// [7.5.6] and [7.5.10].
    fn dissipative_steel_shear_ratio(&self) -> Answer<f64> {
        Ok(0.50)
    }

    /// [7.5.17], [7.5.18].
    fn steel_link_resistance(&self, section: &SteelLinkSection) -> Answer<SteelLinkResistance> {
        Ok(steel_link_plastic_resistance(section))
    }

    /// [7.5.21], [7.5.22], above 15 % of Npl,Rd.
    fn steel_link_left_by_axial(&self, axial_ratio: f64) -> Answer<[f64; 2]> {
        Ok(steel_link_shares_left(axial_ratio, LINK_AXIAL))
    }

    /// [7.5.23], [7.5.24].
    fn steel_link_greatest_length(&self, axial_ratio: f64, axial_over_shear: f64, web_share: f64, capacity_ratio: f64) -> Answer<Option<f64>> {
        Ok(steel_link_length_left(axial_ratio, axial_over_shear, web_share, capacity_ratio, LINK_AXIAL))
    }

    /// Ω of [7.5.25].
    fn steel_link_hardening(&self) -> Answer<f64> {
        Ok(1.5)
    }

    /// §7.5.6: one side and three quarters of the web are enough for a short link in a beam under 600 mm; 1.5·b from the end of a long one.
    fn steel_link_stiffening(&self, section: &SteelLinkSection, short: bool, long: bool, _: f64) -> Answer<SteelLinkStiffening> {
        let light = short && section.height < 0.6;
        Ok(SteelLinkStiffening {
            thickness: section.web.max(0.010),
            width: section.width / 2.0 - section.web,
            height_share: if light { 0.75 } else { 1.0 },
            both_sides: !light,
            greatest_distance: long.then_some(1.5 * section.width),
            weld_shares: [1.0, 0.25],
        })
    }

    /// §7.5.6 names those at the ends alone.
    fn steel_link_middle_stiffening(&self, _: &SteelLinkSection, _: bool, _: bool, _: f64, _: Option<f64>) -> Answer<Option<SteelLinkMiddleStiffening>> {
        Ok(None)
    }

    /// §7.5.6: short and intermediate links do not buckle before their section is plastic, which is what the first two classes of §4.2.3.1 do;
    /// the intermediate and the long ones are of the class of Tab. 7.5.I.
    fn steel_link_plates(&self, short: bool, long: bool) -> Answer<SteelLinkPlates> {
        Ok(SteelLinkPlates { class: (!long).then_some(2), dissipative_class: !short })
    }

    /// §7.5.4.4 takes the panel by §4.2.4.1.2 and §4.2.4.1.3, that have the web of the profile alone.
    fn steel_panel_plates(&self, _: &SteelPanelPlates) -> Answer<f64> {
        Err(Refusal::not_covered("plates on the web panel of a joint, of which NTC 2018 §7.5.4.4 says nothing"))
    }

    /// §7.5.2.1 d), with the buildings of one storey that count as frames.
    fn steel_pendulum(&self, shape: &PendulumShape) -> Answer<bool> {
        let frame = shape.storeys == 1 && shape.columns > 1 && shape.tied && shape.axial_ratio <= 0.3;
        Ok((shape.feet_alone || shape.top_mass.is_some_and(|share| share >= 0.5)) && !frame)
    }

    /// Tab. 7.3.II, with αu/α1 = 1 of §7.5.2.2.
    fn steel_pendulum_behaviour(&self, ductility: &ChoiceId) -> Answer<f64> {
        match ductility.as_str() {
            "High" | "Medium" => Ok(2.0),
            other => Err(Refusal::invalid(format!("ductility class {other}"))),
        }
    }

    /// §7.5.3 has none of its own for these columns.
    fn steel_pendulum_limits(&self) -> Answer<PendulumLimits> {
        Ok(PendulumLimits::default())
    }

    /// §7.5.4–7.5.6 are of the frames and of the bracings.
    fn steel_pendulum_growth(&self) -> Answer<f64> {
        Err(Refusal::not_covered("forces of the columns of an inverted pendulum of steel, for which NTC 2018 §7.5 has no rule"))
    }

    /// §7.5.6.
    fn steel_link_spread(&self) -> Answer<f64> {
        Ok(1.25)
    }
}
