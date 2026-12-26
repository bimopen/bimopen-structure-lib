// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! EN 1998-1:2004 §4.4.2.3 and §6.5–6.8: capacity design of steel, with the recommended values. What it takes from EN 1993, that this module
//! does not have, is refused by name.

use crate::Eurocode;
use bimopen_structure_norm_api::{
    Answer, BraceSlenderness, BraceTubes, CapacityDesignRules, CapacityProtected, ChoiceId, Clause, DissipativeSteelMember, PendulumLimits, PendulumShape,
    Refusal, SteelBracing, SteelHingeModulus, SteelLinkLimits, SteelLinkMiddleStiffening, SteelLinkResistance, SteelLinkSection, SteelLinkStiffening,
    SteelPanelPlates, steel_link_length_left, steel_link_limits_between, steel_link_plastic_resistance, steel_link_shares_left,
};

/// γov recommended by §6.2(3).
const OVERSTRENGTH: f64 = 1.25;
/// NEd/Npl,Rd from which the axial force counts in a link, §6.8.2(5) and (6).
const LINK_AXIAL: f64 = 0.15;
/// e over Mp/Vp beyond which a link has no stiffeners between its ends, §6.8.2(12) d).
const LINK_WITHOUT_STIFFENERS: f64 = 5.0;

impl CapacityDesignRules for Eurocode {
    /// (4.29).
    fn required_column_moment(&self, beams: f64, overstrength: f64) -> Answer<f64> {
        Ok(overstrength * beams)
    }

    /// (4.29) sums all the columns of the node.
    fn lesser_column_with_beams(&self) -> Answer<bool> {
        Ok(false)
    }

    /// §4.4.2.3(4) is of the frames of two storeys or more, (6) waives it at their top; §6.6.1(1) says the same of steel.
    fn hierarchy_at_last_storey(&self, protected: CapacityProtected, _: bool) -> Answer<Option<Clause>> {
        match protected {
            CapacityProtected::SteelColumnBending => Ok(None),
            _ => Err(Refusal::not_covered("columns and beams of concrete at the last storey")),
        }
    }

    /// (6.3). §6.3.1(2) bounds only the columns that yield in a building of one storey; §6.7 has no bound for the diagonals.
    fn dissipative_steel_axial_ratio(&self, member: DissipativeSteelMember) -> Answer<Option<f64>> {
        match member {
            DissipativeSteelMember::Beam => Ok(Some(0.15)),
            DissipativeSteelMember::Column => {
                Err(Refusal::not_covered("axial force of dissipative steel columns, bounded by EN 1998-1 §6.3.1(2) in buildings of one storey alone"))
            }
            DissipativeSteelMember::Brace => Ok(None),
        }
    }

    /// §6.7.3(1)–(4).
    fn dissipative_brace_slenderness(&self, bracing: SteelBracing, storeys: u32) -> Answer<BraceSlenderness> {
        let least = (bracing == SteelBracing::Crossed).then_some(1.3);
        Ok(if storeys > 2 { BraceSlenderness { least, greatest: Some(2.0) } } else { BraceSlenderness::default() })
    }

    /// §6.7 bounds the walls of the tubes only by the class of the section.
    fn dissipative_brace_tubes(&self) -> Answer<BraceTubes> {
        Ok(BraceTubes { round: None, rectangular: None })
    }

    /// Table 6.3; "High" is DCH and "Medium" DCM.
    fn dissipative_steel_class(&self, ductility: &ChoiceId, behaviour_factor: f64) -> Answer<u8> {
        let q = behaviour_factor;
        match ductility.as_str() {
            "High" if q > 4.0 => Ok(1),
            "Medium" if q > 2.0 && q <= 4.0 => Ok(2),
            "Medium" if q > 1.5 && q <= 2.0 => Ok(3),
            "High" => Err(Refusal::out_of_range("q", q, [4.0, f64::INFINITY], "EN 1998-1 table 6.3")),
            "Medium" => Err(Refusal::out_of_range("q", q, [1.5, 4.0], "EN 1998-1 table 6.3")),
            other => Err(Refusal::invalid(format!("ductility class {other}"))),
        }
    }

    /// 1.1·γov of (6.1), (6.6), (6.12), (6.30) and (6.31), the same for every steel.
    fn dissipative_steel_overstrength(&self, _: f64) -> Answer<f64> {
        Ok(1.1 * OVERSTRENGTH)
    }

    /// §6.7.2(2).
    fn bracing_in_tension_alone(&self, bracing: SteelBracing) -> Answer<bool> {
        Ok(bracing != SteelBracing::Chevron)
    }

    /// §6.3.1(3).
    fn k_bracing_refused(&self) -> Answer<Option<Clause>> {
        Ok(Some(Clause::new("EN 1998-1 §6.3.1(3)")))
    }

    /// (6.11).
    fn brace_area_difference(&self) -> Answer<Option<f64>> {
        Ok(Some(0.05))
    }

    /// §6.7.3(8).
    fn dissipative_brace_spread(&self) -> Answer<f64> {
        Ok(1.25)
    }

    /// γpb recommended by §6.7.4(2).
    fn buckled_brace_share(&self) -> Answer<f64> {
        Ok(0.3)
    }

    /// §6.5.4 sends to it.
    fn bolted_brace_net_area(&self, _: f64, _: f64, _: [f64; 2]) -> Answer<f64> {
        Err(Refusal::not_covered("net area of dissipative steel members, EN 1993-1-1 §6.2.3(3)"))
    }

    /// §6.6.2(3): the elastic values in class 3.
    fn steel_hinge_modulus(&self, _: bool, class: Option<u8>) -> Answer<Option<SteelHingeModulus>> {
        match class {
            Some(1 | 2) => Ok(Some(SteelHingeModulus::Plastic)),
            Some(3) => Ok(Some(SteelHingeModulus::Elastic)),
            Some(_) => Ok(None),
            None => Err(Refusal::not_covered("class of steel sections, EN 1993-1-1 §5.5")),
        }
    }

    /// Ω of §6.6.3(1): the moment of the whole combination, the vertical loads not set apart.
    fn steel_beam_overstrength(&self, capacity: f64, still: f64, shaken: f64) -> Answer<f64> {
        Ok(capacity / (still + shaken).abs())
    }

    /// (6.4) and (6.7).
    fn dissipative_steel_shear_ratio(&self) -> Answer<f64> {
        Ok(0.5)
    }

    /// (6.21)–(6.29).
    fn steel_link_limits(&self, length: f64, capacity_ratio: f64, end_moment_ratio: f64) -> Answer<SteelLinkLimits> {
        Ok(steel_link_limits_between(length, capacity_ratio, end_moment_ratio, [0.8, 1.5], [0.08, 0.02]))
    }

    /// (4.23).
    fn steel_link_rotation_demand(&self, analysed: f64, ductility: f64) -> Answer<f64> {
        Ok(ductility * analysed)
    }

    /// (6.13), (6.14).
    fn steel_link_resistance(&self, section: &SteelLinkSection) -> Answer<SteelLinkResistance> {
        Ok(steel_link_plastic_resistance(section))
    }

    /// (6.17), (6.18).
    fn steel_link_left_by_axial(&self, axial_ratio: f64) -> Answer<[f64; 2]> {
        Ok(steel_link_shares_left(axial_ratio, LINK_AXIAL))
    }

    /// (6.19), (6.20).
    fn steel_link_greatest_length(&self, axial_ratio: f64, axial_over_shear: f64, web_share: f64, capacity_ratio: f64) -> Answer<Option<f64>> {
        Ok(steel_link_length_left(axial_ratio, axial_over_shear, web_share, capacity_ratio, LINK_AXIAL))
    }

    /// Ω of §6.8.3(1).
    fn steel_link_hardening(&self) -> Answer<f64> {
        Ok(1.5)
    }

    /// §6.8.2(11) at the ends, (12) b) and c) at 1.5·b from them, (13) for the welds.
    fn steel_link_stiffening(&self, section: &SteelLinkSection, short: bool, _: bool, length_ratio: f64) -> Answer<SteelLinkStiffening> {
        Ok(SteelLinkStiffening {
            thickness: (0.75 * section.web).max(0.010),
            width: section.width / 2.0 - section.web,
            height_share: 1.0,
            both_sides: true,
            greatest_distance: (!short && length_ratio <= LINK_WITHOUT_STIFFENERS).then_some(1.5 * section.width),
            weld_shares: [OVERSTRENGTH, OVERSTRENGTH / 4.0],
        })
    }

    /// §6.8.2(12): the interval of a) for the links that are not long, linear in the rotation from 0.02 to 0.08 rad and that of 0.08 beyond; none by d); the plates of e).
    fn steel_link_middle_stiffening(
        &self,
        section: &SteelLinkSection,
        _: bool,
        long: bool,
        length_ratio: f64,
        rotation: Option<f64>,
    ) -> Answer<Option<SteelLinkMiddleStiffening>> {
        if length_ratio > LINK_WITHOUT_STIFFENERS {
            return Ok(None);
        }
        let greatest_spacing = if long {
            None
        } else {
            let rotation = rotation.ok_or_else(|| Refusal::missing("rotation of the link"))?;
            let webs = 30.0 + 22.0 * ((0.08 - rotation) / 0.06).clamp(0.0, 1.0);
            Some(webs * section.web - section.height / 5.0)
        };
        Ok(Some(SteelLinkMiddleStiffening {
            thickness: section.web.max(0.010),
            width: section.width / 2.0 - section.web,
            height_share: 1.0,
            both_sides: section.height >= 0.6,
            greatest_spacing,
        }))
    }

    /// §6.6.3(6) sends to it.
    fn steel_panel_plates(&self, _: &SteelPanelPlates) -> Answer<f64> {
        Err(Refusal::not_covered("plates on the web panel of a joint, EN 1993-1-8 §6.2.4.1"))
    }

    /// §5.1.2 and §6.3.1(1) d), with the frames of (5).
    fn steel_pendulum(&self, shape: &PendulumShape) -> Answer<bool> {
        let frame = shape.columns_in_plane > 1 && shape.axial_ratio < 0.3;
        Ok((shape.feet_alone || shape.top_mass.is_some_and(|share| share >= 0.5)) && !frame)
    }

    /// Table 6.2; the default αu/α1 of the higher class is in figure 6.5 alone, and is taken as 1.
    fn steel_pendulum_behaviour(&self, ductility: &ChoiceId) -> Answer<f64> {
        match ductility.as_str() {
            "High" | "Medium" => Ok(2.0),
            other => Err(Refusal::invalid(format!("ductility class {other}"))),
        }
    }

    /// §6.9(3) and (4).
    fn steel_pendulum_limits(&self) -> Answer<PendulumLimits> {
        Ok(PendulumLimits { slenderness: Some(1.5), second_order: Some(0.20) })
    }

    /// §6.9(2) sends to §6.6.3, whose Ω is of the beams.
    fn steel_pendulum_growth(&self) -> Answer<f64> {
        Err(Refusal::not_covered("forces of the columns of an inverted pendulum, that EN 1998-1 §6.9(2) takes from the overstrength of beams"))
    }

    /// §6.8.2(7).
    fn steel_link_spread(&self) -> Answer<f64> {
        Ok(1.25)
    }
}
