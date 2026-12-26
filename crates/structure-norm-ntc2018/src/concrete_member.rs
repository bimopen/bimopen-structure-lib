// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 and Circolare 7/2019: how the section of a concrete member is read.

use crate::Ntc2018;
use bimopen_structure_norm_api::{Answer, CapacityDesignRules, ChordRotations, ChordSection, ConcreteMemberRules, Refusal, SeismicLimitState, WallWebRows};

impl ConcreteMemberRules for Ntc2018 {
    /// Circolare §C4.1.2.2.5.
    fn concrete_modular_ratio(&self) -> Answer<f64> {
        Ok(15.0)
    }

    /// Circolare [C4.1.6]: αe = Es/Ecm.
    fn crack_modular_ratio(&self, steel_modulus: f64, concrete_modulus: f64) -> Answer<f64> {
        if [steel_modulus, concrete_modulus].into_iter().all(|modulus| modulus.is_finite() && modulus > 0.0) {
            Ok(steel_modulus / concrete_modulus)
        } else {
            Err(Refusal::invalid("moduli of steel and concrete"))
        }
    }

    /// Circolare §C8.7.2.3: [C8.7.2.1] and [C8.7.2.7a].
    fn chord_rotations(&self, section: &ChordSection) -> Answer<ChordRotations> {
        let positive = [
            section.shear_span,
            section.height,
            section.concrete_area,
            section.concrete_strength,
            section.steel_strength,
            section.stirrup_strength,
            section.bar_diameter,
            section.yield_curvature,
        ];
        let not_negative = [section.tension_area, section.compression_area, section.transverse_ratio, section.confined_share, section.lap.unwrap_or(0.0)];
        let valid = positive.into_iter().all(|value| value.is_finite() && value > 0.0)
            && not_negative.into_iter().all(|value| value.is_finite() && value >= 0.0)
            && section.axial_compression.is_finite();
        if !valid {
            return Err(Refusal::invalid("section of a plastic hinge"));
        }
        // The formulas are in MPa.
        let (concrete, steel) = (section.concrete_strength / 1.0e6, section.steel_strength / 1.0e6);
        let slenderness = section.shear_span / section.height;
        let yielding = section.yield_curvature * section.shear_span / 3.0
            + 0.0013 * (1.0 + 1.5 / slenderness)
            + 0.13 * section.yield_curvature * section.bar_diameter * steel / concrete.sqrt();
        // ν counts the compression alone.
        let axial = section.axial_compression.max(0.0) / (section.concrete_area * section.concrete_strength);
        let mechanical = |area: f64| (area * section.steel_strength / (section.concrete_area * section.concrete_strength)).max(0.01);
        let partial = if section.primary { 1.5 } else { 1.0 };
        let confined = section.confined_share * section.transverse_ratio * section.stirrup_strength / section.concrete_strength;
        let details = if section.seismic_details { 1.0 } else { 0.85 };
        let lapped = section.lap.map_or(1.0, |lap| {
            let diameters = (lap / section.bar_diameter).min(40.0);
            if section.smooth_bars { 0.02 * (10.0 + diameters) } else { 0.025 * diameters }
        });
        let ultimate = 0.016 / partial
            * 0.3_f64.powf(axial)
            * (mechanical(section.compression_area) / mechanical(section.tension_area) * concrete).powf(0.225)
            * slenderness.powf(0.35)
            * 25.0_f64.powf(confined)
            * details
            * lapped;
        Ok(ChordRotations { yielding, ultimate })
    }

    /// Circolare [C8.7.2.5], with the length of the hinge [C8.7.2.6].
    fn chord_rotation_by_curvature(&self, section: &ChordSection, yielding: f64, ultimate_curvature: f64) -> Answer<f64> {
        let ChordSection { shear_span, height, bar_diameter, yield_curvature, concrete_strength, steel_strength, .. } = *section;
        let given = [shear_span, height, bar_diameter, yield_curvature, concrete_strength, steel_strength, yielding, ultimate_curvature];
        if !given.into_iter().all(|value| value.is_finite() && value > 0.0) {
            return Err(Refusal::invalid("section of a plastic hinge"));
        }
        let hinge = 0.1 * shear_span + 0.17 * height + 0.24 * bar_diameter * (steel_strength / 1.0e6) / (concrete_strength / 1.0e6).sqrt();
        let partial = if section.primary { 1.5 } else { 1.0 };
        Ok((yielding + (ultimate_curvature - yield_curvature) * hinge * (1.0 - 0.5 * hinge / shear_span)) / partial)
    }

    /// Circolare §C8.7.2.3: θu at the SLC, three quarters of it at the SLV, θy at the SLD; it says nothing of the SLO.
    fn chord_rotation_limit(&self, rotations: ChordRotations, limit_state: SeismicLimitState) -> Answer<f64> {
        Ok(match limit_state {
            SeismicLimitState::Collapse => rotations.ultimate,
            SeismicLimitState::LifeSafety => 0.75 * rotations.ultimate,
            SeismicLimitState::Damage => rotations.yielding,
            SeismicLimitState::Operational => return Err(Refusal::not_covered("chord rotations at the operational limit state")),
        })
    }

    /// α = αn·αs of [7.4.31].
    fn confined_share(&self, core: [f64; 2], tied_distances: &[f64], spacing: f64) -> Answer<f64> {
        let plan = 1.0 - tied_distances.iter().map(|distance| distance.powi(2)).sum::<f64>() / (6.0 * core[0] * core[1]);
        Ok(plan.max(0.0) * (1.0 - spacing / (2.0 * core[0])).max(0.0) * (1.0 - spacing / (2.0 * core[1])).max(0.0))
    }

    /// The same, αn = 1.
    fn round_confined_share(&self, diameter: f64, spacing: f64, spiral: bool) -> Answer<f64> {
        Ok((1.0 - spacing / (2.0 * diameter)).max(0.0).powi(if spiral { 1 } else { 2 }))
    }

    /// §7.4.4.5.2.
    fn wall_edge_length(&self, length: f64, thickness: f64) -> Answer<f64> {
        Ok((0.20 * length).max(1.5 * thickness))
    }

    /// §7.4.6.2.4.
    fn wall_web_rows(&self, thickness: f64) -> Answer<WallWebRows> {
        Ok(WallWebRows { greatest_spacing: 0.30, greatest_diameter: thickness / 10.0 })
    }

    /// §7.4.4.5.1 and fig. 7.4.4: hcr for a slender wall.
    fn wall_bending_shift(&self, height: f64, length: f64, storeys: u32, storey_height: f64) -> Answer<Option<f64>> {
        self.wall_is_slender(height, length)?.then(|| self.wall_dissipative_height(height, length, storeys, storey_height)).transpose()
    }
}
