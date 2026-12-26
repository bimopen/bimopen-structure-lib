// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 §8.6 and chapter 12 leave the composites to documents of proven validity: CNR-DT 200 R1/2013 for the polymer sheets (FRP) and
//! CNR-DT 215/2018 for the reinforced mortar (FRCM).

use crate::Ntc2018;
use bimopen_structure_norm_api::{
    Answer, Clause, CompositeFactorLimits, CompositeKind, CompositeRules, CompositeTruss, ConfinedCompression, ConfinedShape, ConfinedStrength,
    ConfiningPressure, FibreExposure, FibreSystem, FibreType, FrcmConfinement, FrcmCore, FrcmShearJacket, FrcmSystem, FrcmVaultRules, FrcmWallRules, FrpBond,
    FrpConfinement, FrpPanelShear, FrpShearStrips, FrpSheet, FrpSupport, FrpSupportKind, FrpWallRules, FrpWrap, Refusal, StrengthenedMaterial, WebWrap,
};

const ROUNDING: f64 = 1.0e-12;
/// FRP §4.8.2.2 and FRCM (4.15).
const CORNER_RADIUS: f64 = 0.020;
/// Lever arm of a web over its effective depth, FRP (4.19) and FRCM (5.3).
const LEVER_ARM: f64 = 0.9;

/// ηa·Xk/γ, FRP (3.2) and FRCM §3.1.
fn design_value(characteristic: f64, environment_factor: f64, partial_factor: f64) -> f64 {
    environment_factor * characteristic / partial_factor
}

fn rupture_strain(sheet: &FrpSheet) -> f64 {
    design_value(sheet.ultimate_strain, sheet.environment_factor, sheet.rupture_factor)
}

/// kH = 1 − (b'² + h'²)/(3·A), FRP (4.40) and FRCM (4.16), 1 for a round section; beyond b/h = 2 a wrap has no proven effect.
fn horizontal_efficiency(shape: ConfinedShape, clause: &str) -> Answer<f64> {
    match shape {
        ConfinedShape::Round { .. } => Ok(1.0),
        ConfinedShape::Rectangular { sides: [b, h], corner_radius } => {
            let (least, greatest) = (b.min(h), b.max(h));
            if !(corner_radius.is_finite() && corner_radius >= 0.0 && 2.0 * corner_radius <= least) {
                return Err(Refusal::invalid("corner radius"));
            }
            if greatest > 2.0 * least * (1.0 + ROUNDING) {
                return Err(Refusal::out_of_range("sides of the column", greatest / least, [1.0, 2.0], clause));
            }
            Ok(1.0 - ((b - 2.0 * corner_radius).powi(2) + (h - 2.0 * corner_radius).powi(2)) / (3.0 * b * h))
        }
    }
}

/// 3·t + bf.
fn near_strips(name: &'static str, [thickness, width, spacing]: [f64; 3], clause: &'static str) -> Answer<f64> {
    let greatest = 3.0 * thickness + width;
    if spacing > greatest * (1.0 + ROUNDING) { Err(Refusal::out_of_range(name, spacing, [width, greatest], clause)) } else { Ok(spacing) }
}

impl CompositeRules for Ntc2018 {
    /// FRP tab. 3-2, for an epoxy resin; FRCM tab. 3.1, for any fibre.
    fn composite_environment_factor(&self, kind: CompositeKind, fibre: FibreType, exposure: FibreExposure) -> Answer<f64> {
        let factors = match (kind, fibre) {
            (CompositeKind::Mortar, _) => [0.90, 0.80, 0.70],
            (CompositeKind::Polymer, FibreType::GlassE | FibreType::GlassS) => [0.75, 0.65, 0.50],
            (CompositeKind::Polymer, FibreType::Aramid) => [0.85, 0.75, 0.70],
            (CompositeKind::Polymer, FibreType::CarbonHighModulus | FibreType::CarbonHighStrength) => [0.95, 0.85, 0.85],
        };
        Ok(match exposure {
            FibreExposure::Internal => factors[0],
            FibreExposure::External => factors[1],
            FibreExposure::Aggressive => factors[2],
        })
    }

    /// The least of FRP tab. 3-2; a proven protection can bring ηa to 1, §3.5.1(7).
    fn composite_factor_limits(&self) -> Answer<CompositeFactorLimits> {
        Ok(CompositeFactorLimits { environment: [0.5, 1.0], least_partial: 1.0 })
    }

    fn composite_design_value(&self, characteristic: f64, environment_factor: f64, partial_factor: f64) -> Answer<f64> {
        Ok(design_value(characteristic, environment_factor, partial_factor))
    }

    fn composite_corner_radius(&self, _: CompositeKind) -> Answer<f64> {
        Ok(CORNER_RADIUS)
    }

    /// FRP §3.3(2) and FRCM §4, §5: at most half of the bare resistance is added, out of an earthquake; FRCM §5 makes no exception.
    fn composite_resistance_limit(&self, kind: CompositeKind, material: StrengthenedMaterial, seismic: bool) -> Answer<Option<f64>> {
        Ok((!seismic || !self.composite_under_earthquake(kind, material)?).then_some(1.5))
    }

    /// FRCM §5: on concrete for gravity loads alone.
    fn composite_under_earthquake(&self, kind: CompositeKind, material: StrengthenedMaterial) -> Answer<bool> {
        Ok((kind, material) != (CompositeKind::Mortar, StrengthenedMaterial::Concrete))
    }

    /// FRP §4.3.3.2(2): with the compressed side below, a U asks for its ends to be held and a wrap round a beam has the stress of a U.
    /// FRCM is silent: the same for the mortar is our prudent reading, and the refusal says so.
    fn composite_web_closed(&self, wrap: &WebWrap) -> Answer<bool> {
        if !wrap.closed && wrap.compressed_below && !wrap.anchored {
            let (clause, why) = match wrap.kind {
                CompositeKind::Polymer => ("CNR-DT 200 R1/2013 §4.3.3.2(2)", "a U with free ends on the compressed side"),
                CompositeKind::Mortar => ("our prudent reading", "a U with free ends on the compressed side; CNR-DT 215/2018 does not rule it"),
            };
            return Err(Refusal::NotAdmitted { clause: Clause::new(clause), why: why.into() });
        }
        Ok(wrap.closed && !(wrap.beam && wrap.compressed_below))
    }

    /// FRP (4.19) and FRCM (5.3).
    fn composite_truss(&self, kind: CompositeKind) -> Answer<CompositeTruss> {
        let model_factor = match kind {
            CompositeKind::Polymer => 1.20,
            CompositeKind::Mortar => 1.5,
        };
        Ok(CompositeTruss { lever_arm: LEVER_ARM, model_factor })
    }

    /// fccd = fcd·(1 + 2.6·(fl,eff/fcd)^⅔), FRP (4.31) and FRCM (5.10): under a sheet a pressure up to 0.05·fcd does not count, §4.5.2(7).
    /// fmcd = fmd·(1 + gm/1000·√(fl,eff/fmd)), FRP (5.35), (5.36) and FRCM (4.8), (4.9). γRd = 1.10 for the sheets, (4.30) and (5.34).
    /// They hold for a centred axial force or a small eccentricity, within the kernel of the section, FRP §13.5.
    fn confined_strength(&self, core: &ConfinedCompression) -> Answer<ConfinedStrength> {
        let ratio = core.effective_pressure / core.design_strength;
        let polymer = core.kind == CompositeKind::Polymer;
        let strength = match core.material {
            StrengthenedMaterial::Concrete if polymer && core.effective_pressure <= 0.05 * core.design_strength => core.design_strength,
            StrengthenedMaterial::Concrete => core.design_strength * (1.0 + 2.6 * ratio.powf(2.0 / 3.0)),
            StrengthenedMaterial::Masonry => core.design_strength * (1.0 + core.density / 1000.0 * ratio.sqrt()),
        };
        Ok(ConfinedStrength { strength, model_factor: if polymer { 1.10 } else { 1.0 }, kernel_share: 1.0 })
    }

    /// FRP tab. 3-3.
    fn polymer_long_term_factor(&self, fibre: FibreType, cyclic: bool) -> Answer<f64> {
        Ok(match fibre {
            _ if cyclic => 0.50,
            FibreType::GlassE | FibreType::GlassS => 0.30,
            FibreType::Aramid => 0.50,
            FibreType::CarbonHighModulus | FibreType::CarbonHighStrength => 0.80,
        })
    }

    /// FRP (4.1)–(4.6) and (5.2)–(5.9). `load_factor` is kq on concrete, 1.25 under loads mostly spread and 1 otherwise, and α on masonry, 1 to 2.
    /// On concrete led has no lower bound of 200 mm, which the worked example of the document leaves out; on masonry it is at
    /// least 150 mm, and joints nearer than it leave 85 % of the stress, §5.3.2(3): so do joints whose spacing is not given.
    fn polymer_bond(&self, sheet: &FrpSheet, support: &FrpSupport, system: FibreSystem, load_factor: f64) -> Answer<FrpBond> {
        let concrete = support.kind == FrpSupportKind::Concrete;
        let (limits, clause) = if concrete { ([1.0, 1.25], "CNR-DT 200 R1/2013 (4.6)") } else { ([1.0, 2.0], "CNR-DT 200 R1/2013 (5.9)") };
        if !(limits[0]..=limits[1]).contains(&load_factor) {
            return Err(Refusal::out_of_range("factor of the debonding from a crack", load_factor, limits, clause));
        }
        let ratio = sheet.width / support.width;
        let preformed = system == FibreSystem::Preformed;
        let masonry = |energy: f64| if preformed { 0.6 * energy } else { energy };
        // kG, su and γRd, in metres.
        let (energy, slip, correction) = match support.kind {
            FrpSupportKind::Concrete => (if preformed { 0.023e-3 } else { 0.037e-3 }, 0.25e-3, 1.25),
            FrpSupportKind::Brick => (masonry(0.031e-3), 0.4e-3, 1.5),
            FrpSupportKind::Tuff => (masonry(0.048e-3), 0.4e-3, 1.5),
            FrpSupportKind::Calcarenite => (masonry(0.012e-3), 0.3e-3, 1.25),
        };
        let shape_factor = if concrete { ((2.0 - ratio.max(0.25)) / (1.0 + ratio.max(0.25))).sqrt().max(1.0) } else { ((3.0 - ratio) / (1.0 + ratio)).sqrt() };
        let strength = shape_factor * (support.compression_strength * support.tension_strength).sqrt() / support.confidence_factor;
        let fracture_energy = energy * strength;
        let bond_strength = 2.0 * fracture_energy / slip;
        let stiffness = sheet.elastic_modulus * sheet.thickness;
        let length = std::f64::consts::PI * (stiffness * fracture_energy / 2.0).sqrt() / (correction * bond_strength);
        let stress = |energy: f64| (2.0 * sheet.elastic_modulus * energy / sheet.thickness).sqrt() / sheet.debonding_factor;
        let optimal_length = if concrete { length } else { length.max(0.15) };
        let near_joints = !concrete && support.joint_spacing.is_none_or(|spacing| spacing < optimal_length);
        let joint_factor = if near_joints { 0.85 } else { 1.0 };
        let end_stress = joint_factor * stress(fracture_energy);
        Ok(FrpBond {
            shape_factor,
            fracture_energy,
            bond_strength,
            optimal_length,
            end_stress,
            intermediate_stress: load_factor * if concrete { stress(0.10e-3 * strength) } else { end_stress },
            joint_factor,
            joints_assumed: !concrete && support.joint_spacing.is_none(),
        })
    }

    /// FRP (4.5) and (5.7).
    fn polymer_end_stress(&self, bond: &FrpBond, anchorage: f64) -> Answer<f64> {
        let ratio = (anchorage / bond.optimal_length).clamp(0.0, 1.0);
        Ok(bond.end_stress * ratio * (2.0 - ratio))
    }

    /// FRP (4.14) and (5.1): rupture, or debonding from a crack, not under εsy − ε0 by (4.7).
    fn polymer_design_strain(&self, sheet: &FrpSheet, bond: &FrpBond, yield_strain: f64, initial_strain: f64) -> Answer<f64> {
        let debonding = (bond.intermediate_stress / sheet.elastic_modulus).max(yield_strain - initial_strain);
        Ok(rupture_strain(sheet).min(debonding))
    }

    /// FRP (4.21) and (4.22). Strips are 5 to 25 cm wide and within min(0.5·d, 3·bf, bf + 20 cm), §4.3.3.1(3).
    fn polymer_web_stress(&self, strips: &FrpShearStrips, sheet: &FrpSheet, bond: &FrpBond) -> Answer<f64> {
        const STRIPS: &str = "CNR-DT 200 R1/2013 §4.3.3.1(3)";
        if strips.spacing > sheet.width * (1.0 + ROUNDING) {
            if !(0.05..=0.25).contains(&sheet.width) {
                return Err(Refusal::out_of_range("width of the strips", sheet.width, [0.05, 0.25], STRIPS));
            }
            let greatest = (0.5 * strips.effective_depth).min(3.0 * sheet.width).min(sheet.width + 0.2);
            if strips.spacing > greatest * (1.0 + ROUNDING) {
                return Err(Refusal::out_of_range("spacing of the strips", strips.spacing, [sheet.width, greatest], STRIPS));
            }
        }
        let share = bond.optimal_length * strips.fibre_angle.sin() / (LEVER_ARM * strips.effective_depth).min(strips.web_height);
        let stress = match strips.wrap {
            FrpWrap::U => bond.end_stress * (1.0 - share / 3.0),
            FrpWrap::Closed { corner_radius } => {
                let corner = 0.2 + 1.6 * (corner_radius / strips.web_width).min(0.5);
                let rupture = corner * sheet.elastic_modulus * rupture_strain(sheet);
                bond.end_stress * (1.0 - share / 6.0) + (0.5 * (rupture - bond.end_stress) * (1.0 - share)).max(0.0)
            }
        };
        if stress > 0.0 {
            Ok(stress)
        } else {
            Err(Refusal::out_of_range("optimal length over the depth of the web", share, [0.0, 3.0], "CNR-DT 200 R1/2013 (4.21)"))
        }
    }

    /// FRP (4.24).
    fn polymer_round_strain(&self, _: &FrpSheet) -> Answer<f64> {
        Ok(0.005)
    }

    /// FRP (4.27).
    fn polymer_torsion_struts(&self) -> Answer<[f64; 2]> {
        Ok([22.0_f64.to_radians(), 45.0_f64.to_radians()])
    }

    /// FRP §5.2.3(6), (9), §5.3.2(2), §5.4.1.1.2(1), (2) and §5.4.1.1.3(1).
    fn polymer_wall(&self) -> Answer<FrpWallRules> {
        Ok(FrpWallRules { masonry_strain: 0.0035, block_share: 0.8, model_factor: 1.0, strength_along_joints: 0.5, block_tension: 0.10, top_strip: 0.5 })
    }

    /// FRP (5.18).
    /// FRP §5.3.2(6), (5.8).
    fn polymer_levelled(&self, sheet: &FrpSheet, thickness: f64, elastic_modulus: f64) -> Answer<FrpSheet> {
        let whole = sheet.thickness + thickness;
        let elastic_modulus = (sheet.elastic_modulus * sheet.thickness + elastic_modulus * thickness) / whole;
        Ok(FrpSheet { elastic_modulus, thickness: whole, width: sheet.width + 2.0 * thickness, ..*sheet })
    }

    fn polymer_upright_spacing(&self, thickness: f64, width: f64, spacing: f64) -> Answer<f64> {
        near_strips("spacing of the upright strips", [thickness, width, spacing], "CNR-DT 200 R1/2013 (5.18)")
    }

    /// FRP §5.4.2.1, (5.30) and (5.31).
    fn polymer_lintel(&self, weight: f64, load: f64, span: f64, arm: f64) -> Answer<[f64; 2]> {
        Ok([weight * span.powi(3) / 24.0, load * span.powi(2) / (8.0 * arm)])
    }

    /// FRP §5.4.1.2.2(2): cot(90° − φ) under 45°.
    fn polymer_joint_friction(&self, angle: f64) -> Answer<f64> {
        Ok(angle.tan().min(1.0))
    }

    /// FRP (5.22), (5.23), (5.25) and (5.29); the moment is shifted by half the lever arm, as in a truss at 45°, §5.4.1.2.2(3).
    fn polymer_panel_shear(&self) -> Answer<FrpPanelShear> {
        Ok(FrpPanelShear { lever_arm: 0.6, model_factor: 1.20, crushing_share: 0.3, greatest_drift: 0.005, moment_shift: 0.3 })
    }

    /// keff = kH·kV·kα and the size of the section, FRP (4.32)–(4.40) and (5.38)–(5.50). No proven effect beyond 900 mm; strips at most
    /// half the least size apart.
    fn polymer_confinement(&self, wrap: &FrpConfinement, sheet: &FrpSheet, material: StrengthenedMaterial) -> Answer<ConfiningPressure> {
        let [sizes, strips] = match material {
            StrengthenedMaterial::Concrete => ["CNR-DT 200 R1/2013 §4.5.2.1.2(5)", "CNR-DT 200 R1/2013 §4.5.2.1(7)"],
            StrengthenedMaterial::Masonry => ["CNR-DT 200 R1/2013 §5.6.3(2)", "CNR-DT 200 R1/2013 §5.6.2(6)"],
        };
        let across = horizontal_efficiency(wrap.shape, sizes)?;
        let (least, greatest) = match wrap.shape {
            ConfinedShape::Round { diameter } => (diameter, 0.0),
            ConfinedShape::Rectangular { sides: [b, h], .. } => (b.min(h), b.max(h)),
        };
        if greatest > 0.9 * (1.0 + ROUNDING) {
            return Err(Refusal::out_of_range("side of the column", greatest, [0.0, 0.9], sizes));
        }
        let gap = wrap.spacing - sheet.width;
        if gap > ROUNDING * sheet.width && wrap.spacing > least / 2.0 * (1.0 + ROUNDING) {
            return Err(Refusal::out_of_range("spacing of the strips", wrap.spacing, [sheet.width, least / 2.0], strips));
        }
        let radius = match (material, wrap.shape) {
            (_, ConfinedShape::Round { diameter }) => diameter / 2.0,
            (StrengthenedMaterial::Concrete, ConfinedShape::Rectangular { sides: [b, h], .. }) => b * h / (b + h),
            (StrengthenedMaterial::Masonry, ConfinedShape::Rectangular { .. }) => greatest / 2.0,
        };
        let efficiency = across * (1.0 - gap.max(0.0) / (2.0 * least)).powi(2) / (1.0 + wrap.fibre_angle.tan().powi(2));
        Ok(ConfiningPressure { efficiency, radius })
    }

    /// FRP (4.37) and (5.42).
    fn polymer_confinement_strain(&self, sheet: &FrpSheet) -> Answer<f64> {
        Ok(rupture_strain(sheet).min(0.004))
    }

    /// FRP (4.42).
    fn polymer_ductility_strain(&self, sheet: &FrpSheet) -> Answer<f64> {
        Ok(rupture_strain(sheet).min(0.6 * sheet.ultimate_strain))
    }

    /// FRP (4.41).
    fn confined_ultimate_strain(&self, design_strength: f64, effective_pressure: f64) -> Answer<f64> {
        Ok(0.0035 + 0.015 * (effective_pressure / design_strength).sqrt())
    }

    /// FRCM (3.1), with α·σlim,conv within σu: α is 1.5 along the member, or 1 when the conventional limit falls before the mortar
    /// cracks.
    fn mortar_debonding_strain(&self, system: &FrcmSystem, amplification: f64) -> Answer<f64> {
        if !(1.0..=1.5).contains(&amplification) {
            return Err(Refusal::out_of_range("amplification of the conventional limit", amplification, [1.0, 1.5], "CNR-DT 215/2018 §3.1"));
        }
        let stress = (amplification * system.conventional_stress).min(system.ultimate_stress);
        Ok(system.environment_factor * stress / (system.partial_factor * system.elastic_modulus))
    }

    /// FRCM (4.1a), (4.1b) and (4.3); the block of §11.1.2; the anchorage of §6.
    fn mortar_wall(&self) -> Answer<FrcmWallRules> {
        Ok(FrcmWallRules {
            shear_factor: 2.0,
            fibre_share: 0.80,
            one_face_share: 0.7,
            crushing_share: 0.25,
            out_of_plane_factor: 2.0,
            masonry_strain: 0.0035,
            block_share: 0.8,
            anchorage: 0.30,
        })
    }

    /// FRCM (4.18), whose least βo asks the most of the bond, and (4.19).
    fn mortar_vault(&self) -> Answer<FrcmVaultRules> {
        Ok(FrcmVaultRules { transition_divisor: 1.8, support_factor: 1.5 })
    }

    fn mortar_vault_spacing(&self, thickness: f64, width: f64, spacing: f64) -> Answer<f64> {
        near_strips("spacing of the strips of a vault", [thickness, width, spacing], "CNR-DT 215/2018 (4.21)")
    }

    /// FRCM §4.3.
    fn mortar_beam_overlap(&self, thickness: f64) -> Answer<f64> {
        Ok(thickness.max(0.30))
    }

    /// FRCM §5.
    fn mortar_least_concrete(&self) -> Answer<f64> {
        Ok(15.0e6)
    }

    /// FRCM (5.4), with an anchorage of 300 mm.
    fn mortar_web_share(&self, jacket: &FrcmShearJacket) -> Answer<f64> {
        let length = (LEVER_ARM * jacket.effective_depth).min(jacket.web_height) / jacket.fibre_angle.sin();
        let anchorage = 0.300;
        Ok(if length <= anchorage { length / anchorage * (1.0 - length / anchorage / 3.0) } else { 1.0 - anchorage / length / 3.0 })
    }

    /// FRCM (4.10), (4.15) and (4.16), on the diagonal of a rectangle (4.17).
    fn mortar_confinement(&self, jacket: &FrcmConfinement) -> Answer<ConfiningPressure> {
        const CLAUSE: &str = "CNR-DT 215/2018 (4.15)";
        let diameter = match jacket.shape {
            ConfinedShape::Round { diameter } => diameter,
            ConfinedShape::Rectangular { corner_radius, sides } if corner_radius < CORNER_RADIUS * (1.0 - ROUNDING) => {
                return Err(Refusal::out_of_range("corner radius", corner_radius, [CORNER_RADIUS, sides[0].min(sides[1]) / 2.0], CLAUSE));
            }
            ConfinedShape::Rectangular { sides: [b, h], .. } => b.hypot(h),
        };
        Ok(ConfiningPressure { efficiency: horizontal_efficiency(jacket.shape, "CNR-DT 215/2018 §4.4.2")?, radius: diameter / 2.0 })
    }

    /// FRCM (4.12), with kmat of (4.13) or (5.11).
    fn mortar_confinement_strain(&self, jacket: &FrcmConfinement, system: &FrcmSystem, core: FrcmCore) -> Answer<f64> {
        let diameter = 2.0 * self.mortar_confinement(jacket)?.radius;
        let (FrcmCore::Masonry(strength) | FrcmCore::Concrete(strength)) = core;
        let ratio = 4.0 * jacket.mortar_thickness / diameter * jacket.mortar_strength / strength;
        let mortar = match core {
            FrcmCore::Masonry(_) => 1.81 * ratio.powi(2),
            FrcmCore::Concrete(_) => 0.217 * ratio.powf(1.5),
        };
        let fabric = design_value(system.fabric_strain, system.environment_factor, system.partial_factor);
        Ok((mortar.min(1.0) * fabric).min(0.004))
    }
}
