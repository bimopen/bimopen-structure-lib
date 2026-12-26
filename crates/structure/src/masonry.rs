// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Masonry compression, shear and conventional-slenderness checks in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{
    MasonryBearing, MasonryBearingEnhancement, MasonryDiagonal, MasonryEccentricities, MasonryShear, MasonryStepped, MasonryTension, NormPlugin, Refusal,
};
use serde::{Deserialize, Serialize};

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasonrySection {
    pub area: f64,
    pub thickness: f64,
    pub free_height: f64,
}

impl Default for MasonrySection {
    fn default() -> Self {
        Self { area: 0.0, thickness: 0.0, free_height: 0.0 }
    }
}

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasonryMaterial {
    pub compression_strength: f64,
    pub shear_strength: f64,
    /// fb, when it is known.
    pub block_strength: Option<f64>,
    /// The strengths are mean values, as those of an existing masonry.
    pub mean: bool,
    pub safety_factor: f64,
}

impl Default for MasonryMaterial {
    fn default() -> Self {
        Self { compression_strength: 0.0, shear_strength: 0.0, block_strength: None, mean: false, safety_factor: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MasonryDemand {
    pub axial_compression: f64,
    pub shear: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryCheck {
    pub compression_capacity: f64,
    pub shear_capacity: f64,
    pub compression_utilization: f64,
    pub shear_utilization: f64,
    pub slenderness: f64,
    /// Of the strength, at the slenderness and the eccentricity of the execution; 0 where the code allows no load.
    pub reduction_factor: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

/// Strength under the vertical load, characteristic or mean as those of the material.
pub(crate) fn shear_strength(material: &MasonryMaterial, axial_compression: f64, area: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    let MasonryMaterial { compression_strength, shear_strength, block_strength, mean, .. } = *material;
    Ok(norm.masonry_shear_strength(&MasonryShear { mean, shear_strength, compression_strength, block_strength, axial_compression, area })?)
}

/// None where the code allows no load at all: a failed check.
fn reduction_factor(slenderness: f64, eccentricity_ratio: f64, norm: &dyn NormPlugin) -> Result<Option<f64>, AnalysisError> {
    match norm.masonry_axial_reduction(slenderness, eccentricity_ratio) {
        Err(Refusal::NotAdmitted { .. }) => Ok(None),
        answer => Ok(Some(answer?)),
    }
}

/// Φ·f and Φ of a pillar, confined up to a characteristic strength. A confined masonry is stronger and not stiffer: Φ is that of
/// the slenderness raised by √(confined/bare), and the bare pillar stands where it carries more.
fn axial_strength(slenderness: f64, eccentricity_ratio: f64, bare: f64, confined: f64, norm: &dyn NormPlugin) -> Result<Option<(f64, f64)>, AnalysisError> {
    let carried = |factor: Option<f64>, strength: f64| factor.map(|factor| (factor * strength, factor));
    let own = carried(reduction_factor(slenderness, eccentricity_ratio, norm)?, bare);
    if confined <= bare {
        return Ok(own);
    }
    let raised = carried(reduction_factor(slenderness * (confined / bare).sqrt(), eccentricity_ratio, norm)?, confined);
    Ok(raised.filter(|raised| own.is_none_or(|own| raised.0 > own.0)).or(own))
}

pub fn check_masonry_section(
    section: &MasonrySection,
    material: &MasonryMaterial,
    demand: MasonryDemand,
    norm: &dyn NormPlugin,
) -> Result<MasonryCheck, AnalysisError> {
    check_confined_masonry_section(section, material, material.compression_strength, demand, norm)
}

/// The same of a pillar that a wrap confines: `confined_strength` is characteristic, as that of the material.
pub fn check_confined_masonry_section(
    section: &MasonrySection,
    material: &MasonryMaterial,
    confined_strength: f64,
    demand: MasonryDemand,
    norm: &dyn NormPlugin,
) -> Result<MasonryCheck, AnalysisError> {
    let valid = section.area.is_finite()
        && section.area > 0.0
        && section.thickness.is_finite()
        && section.thickness > 0.0
        && section.free_height.is_finite()
        && section.free_height > 0.0
        && material.compression_strength.is_finite()
        && material.compression_strength > 0.0
        && material.shear_strength.is_finite()
        && material.shear_strength > 0.0
        && material.safety_factor.is_finite()
        && material.safety_factor > 0.0
        && demand.axial_compression.is_finite()
        && demand.shear.is_finite();
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let slenderness = section.free_height / section.thickness;
    // Even a centred load carries the eccentricity of the execution.
    let execution_eccentricity = norm.masonry_execution_eccentricity(section.free_height)?;
    let eccentricity_ratio = 6.0 * execution_eccentricity / section.thickness;
    let axial = axial_strength(slenderness, eccentricity_ratio, material.compression_strength, confined_strength, norm)?;
    let (strength, reduction_factor) = axial.unwrap_or_default();
    let compression_capacity = strength / material.safety_factor * section.area;
    let axial_compression = demand.axial_compression.max(0.0);
    let shear_capacity = shear_strength(material, axial_compression, section.area, norm)? / material.safety_factor * section.area;
    let compression_utilization = if compression_capacity > 0.0 {
        axial_compression / compression_capacity
    } else if axial_compression == 0.0 {
        0.0
    } else {
        f64::INFINITY
    };
    let shear_utilization = demand.shear.abs() / shear_capacity;
    let utilization = compression_utilization.max(shear_utilization);
    Ok(MasonryCheck {
        compression_capacity,
        shear_capacity,
        compression_utilization,
        shear_utilization,
        slenderness,
        reduction_factor,
        utilization,
        satisfied: utilization <= 1.0 && slenderness <= norm.masonry_wall_limits()?.slenderness,
    })
}

/// In-plane shear capacity on the compressed part of the wall, l'·t·fvd, with l' from
/// linear stresses without tension, l' = 3·(l/2 − e) ≤ l, and σn = N/(l'·t). No capacity without compression.
pub fn masonry_shear_capacity(
    length: f64,
    thickness: f64,
    material: &MasonryMaterial,
    axial_compression: f64,
    moment: f64,
    norm: &dyn NormPlugin,
) -> Result<f64, AnalysisError> {
    if ![length, thickness, material.compression_strength, material.shear_strength, material.safety_factor]
        .into_iter()
        .chain(material.block_strength)
        .all(|value| value.is_finite() && value > 0.0)
        || !axial_compression.is_finite()
        || !moment.is_finite()
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    if axial_compression <= 0.0 {
        return Ok(0.0);
    }
    let compressed = (3.0 * (length / 2.0 - moment.abs() / axial_compression)).clamp(0.0, length);
    if compressed == 0.0 {
        return Ok(0.0);
    }
    let area = compressed * thickness;
    Ok(area * shear_strength(material, axial_compression, area, norm)? / material.safety_factor)
}

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasonryFlexuralSection {
    pub area: f64,
    pub thickness: f64,
    pub free_height: f64,
    pub story_height: f64,
}

impl Default for MasonryFlexuralSection {
    fn default() -> Self {
        Self { area: 0.0, thickness: 0.0, free_height: 0.0, story_height: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MasonryFlexuralDemand {
    pub axial_compression: f64,
    pub moment: f64,
    pub load_eccentricity: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryFlexuralCheck {
    pub slenderness: f64,
    pub end_eccentricity: f64,
    pub middle_eccentricity: f64,
    pub eccentricity: f64,
    pub eccentricity_ratio: f64,
    pub reduction_factor: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub within_table: bool,
    pub satisfied: bool,
}

pub fn check_masonry_flexural(
    section: &MasonryFlexuralSection,
    material: &MasonryMaterial,
    demand: MasonryFlexuralDemand,
    norm: &dyn NormPlugin,
) -> Result<MasonryFlexuralCheck, AnalysisError> {
    check_confined_masonry_flexural(section, material, material.compression_strength, demand, norm)
}

/// The same of a pillar that a wrap confines, as [`check_confined_masonry_section`].
pub fn check_confined_masonry_flexural(
    section: &MasonryFlexuralSection,
    material: &MasonryMaterial,
    confined_strength: f64,
    demand: MasonryFlexuralDemand,
    norm: &dyn NormPlugin,
) -> Result<MasonryFlexuralCheck, AnalysisError> {
    let valid = [section.area, section.thickness, section.free_height, section.story_height, material.compression_strength, material.safety_factor]
        .into_iter()
        .all(|value| value.is_finite() && value > 0.0)
        && [demand.axial_compression, demand.moment, demand.load_eccentricity].into_iter().all(f64::is_finite)
        && demand.axial_compression > 0.0;
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let MasonryEccentricities { end: end_eccentricity, middle: middle_eccentricity, design: eccentricity } =
        norm.masonry_eccentricities(section.story_height, demand.load_eccentricity, demand.moment / demand.axial_compression)?;
    let eccentricity_ratio = 6.0 * eccentricity / section.thickness;
    let slenderness = section.free_height / section.thickness;
    let axial = axial_strength(slenderness, eccentricity_ratio, material.compression_strength, confined_strength, norm)?;
    let within_table = axial.is_some();
    let (strength, reduction_factor) = axial.unwrap_or_default();
    let capacity = strength / material.safety_factor * section.area;
    let utilization = if capacity > 0.0 { demand.axial_compression / capacity } else { f64::INFINITY };
    let satisfied = within_table && eccentricity <= norm.masonry_wall_limits()?.eccentricity * section.thickness && utilization <= 1.0;
    Ok(MasonryFlexuralCheck {
        slenderness,
        end_eccentricity,
        middle_eccentricity,
        eccentricity,
        eccentricity_ratio,
        reduction_factor,
        capacity,
        utilization,
        within_table,
        satisfied,
    })
}

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasonryInPlaneSection {
    pub length: f64,
    pub thickness: f64,
}

impl Default for MasonryInPlaneSection {
    fn default() -> Self {
        Self { length: 0.0, thickness: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MasonryInPlaneDemand {
    pub axial_compression: f64,
    pub moment: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryInPlaneCheck {
    pub design_strength: f64,
    pub axial_capacity: f64,
    pub moment_capacity: f64,
    pub compressed_length: f64,
    pub eccentricity: f64,
    pub axial_utilization: f64,
    pub moment_utilization: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

impl MasonryInPlaneCheck {
    /// The same wall with another resistance in bending.
    pub(crate) fn with_moment_capacity(self, moment: f64, moment_capacity: f64) -> Self {
        let moment_utilization = if moment_capacity > 0.0 {
            moment.abs() / moment_capacity
        } else if moment == 0.0 {
            0.0
        } else {
            f64::INFINITY
        };
        let utilization = self.axial_utilization.max(moment_utilization);
        Self { moment_capacity, moment_utilization, utilization, satisfied: utilization <= 1.0, ..self }
    }
}

pub fn check_masonry_in_plane(
    section: &MasonryInPlaneSection,
    material: &MasonryMaterial,
    demand: MasonryInPlaneDemand,
    norm: &dyn NormPlugin,
) -> Result<MasonryInPlaneCheck, AnalysisError> {
    let valid =
        [section.length, section.thickness, material.compression_strength, material.safety_factor].into_iter().all(|value| value.is_finite() && value > 0.0)
            && [demand.axial_compression, demand.moment].into_iter().all(f64::is_finite)
            && demand.axial_compression >= 0.0;
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let design_strength = material.compression_strength / material.safety_factor;
    let axial_capacity = design_strength * section.length * section.thickness;
    // Uniform stress on the compressed zone: Mu = N·(l − x)/2.
    let compressed_length = demand.axial_compression / (norm.masonry_stress_block()? * design_strength * section.thickness);
    let moment_capacity = if compressed_length <= section.length { demand.axial_compression * (section.length - compressed_length) / 2.0 } else { 0.0 };
    let eccentricity = if demand.axial_compression > 0.0 { demand.moment.abs() / demand.axial_compression } else { f64::INFINITY };
    let axial_utilization = demand.axial_compression / axial_capacity;
    let check = MasonryInPlaneCheck {
        design_strength,
        axial_capacity,
        moment_capacity,
        compressed_length,
        eccentricity,
        axial_utilization,
        moment_utilization: 0.0,
        utilization: 0.0,
        satisfied: false,
    };
    Ok(check.with_moment_capacity(demand.moment, moment_capacity))
}

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasonryBearingSection {
    pub wall_length: f64,
    pub wall_height: f64,
    pub thickness: f64,
}

impl Default for MasonryBearingSection {
    fn default() -> Self {
        Self { wall_length: 0.0, wall_height: 0.0, thickness: 0.0 }
    }
}

/// A load on a bearing of `width` along the wall and `depth` across its thickness, whose nearer
/// edge is `edge_distance` (a1) from the end of the wall.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasonryConcentratedLoad {
    pub force: f64,
    pub width: f64,
    pub depth: f64,
    pub edge_distance: f64,
}

impl Default for MasonryConcentratedLoad {
    fn default() -> Self {
        Self { force: 0.0, width: 0.0, depth: 0.0, edge_distance: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryBearingCheck {
    /// Bearing length along the wall.
    pub effective_width: f64,
    /// Bearing depth across the wall, at most its thickness.
    pub effective_depth: f64,
    /// Loaded area Ab.
    pub effective_area: f64,
    /// Area at mid-height of the wall, Aef = lefm·t, with a 60° spread.
    pub spread_area: f64,
    /// Enhancement factor β for concentrated loads.
    pub enhancement_factor: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_masonry_concentrated_load(
    section: &MasonryBearingSection,
    material: &MasonryMaterial,
    load: MasonryConcentratedLoad,
    norm: &dyn NormPlugin,
) -> Result<MasonryBearingCheck, AnalysisError> {
    let valid = [section.wall_length, section.wall_height, section.thickness, load.width, load.depth, material.compression_strength, material.safety_factor]
        .into_iter()
        .all(|value| value.is_finite() && value > 0.0)
        && load.force.is_finite()
        && load.edge_distance.is_finite()
        && load.edge_distance >= 0.0
        && load.edge_distance + load.width <= section.wall_length;
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let effective_width = load.width;
    let effective_depth = load.depth.min(section.thickness);
    let effective_area = effective_width * effective_depth;
    let MasonryBearingEnhancement { spread_area, factor: enhancement_factor } = norm.masonry_bearing_enhancement(&MasonryBearing {
        wall_length: section.wall_length,
        wall_height: section.wall_height,
        thickness: section.thickness,
        width: effective_width,
        depth: effective_depth,
        edge_distance: load.edge_distance,
    })?;
    let capacity = enhancement_factor * material.compression_strength / material.safety_factor * effective_area;
    let utilization = load.force.abs() / capacity;
    Ok(MasonryBearingCheck {
        effective_width,
        effective_depth,
        effective_area,
        spread_area,
        enhancement_factor,
        capacity,
        utilization,
        satisfied: utilization <= 1.0,
    })
}

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasonryCouplingBeamSection {
    /// Height h of the beam section (m).
    pub length: f64,
    pub thickness: f64,
    /// Clear span l of the beam (m), for Vp = 2·Mu/l.
    pub span: f64,
}

impl Default for MasonryCouplingBeamSection {
    fn default() -> Self {
        Self { length: 0.0, thickness: 0.0, span: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MasonryCouplingBeamDemand {
    pub axial_compression: f64,
    pub moment: f64,
    pub shear: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryCouplingBeamCheck {
    pub flexural: MasonryInPlaneCheck,
    /// The lesser of the two below.
    pub shear_capacity: f64,
    /// Of the masonry without vertical load.
    pub diagonal_shear_capacity: f64,
    /// Of the bending capacity at both ends.
    pub flexural_shear_capacity: f64,
    pub shear_utilization: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

impl MasonryCouplingBeamCheck {
    fn of(flexural: MasonryInPlaneCheck, diagonal: f64, mechanism: f64, shear: f64) -> Self {
        let shear_capacity = diagonal.min(mechanism);
        let shear_utilization = if shear_capacity > 0.0 {
            shear.abs() / shear_capacity
        } else if shear == 0.0 {
            0.0
        } else {
            f64::INFINITY
        };
        Self {
            flexural,
            shear_capacity,
            diagonal_shear_capacity: diagonal,
            flexural_shear_capacity: mechanism,
            shear_utilization,
            utilization: flexural.utilization.max(shear_utilization),
            satisfied: flexural.satisfied && shear_utilization <= 1.0,
        }
    }

    /// The mechanism of the hinges at the ends does not read the masonry.
    fn hinged(flexural: MasonryInPlaneCheck, diagonal: f64, shear: f64, span: f64, norm: &dyn NormPlugin) -> Result<Self, AnalysisError> {
        let [_, mechanism] = norm.masonry_coupling_beam_shear(1.0, 1.0, 1.0, flexural.moment_capacity, span)?;
        Ok(Self::of(flexural, diagonal, mechanism, shear))
    }

    /// The same beam with other capacities in bending and in diagonal shear.
    pub(crate) fn strengthened(
        &self,
        demand: &MasonryCouplingBeamDemand,
        moment_capacity: f64,
        diagonal: f64,
        span: f64,
        norm: &dyn NormPlugin,
    ) -> Result<Self, AnalysisError> {
        let flexural = self.flexural.with_moment_capacity(demand.moment, moment_capacity);
        Self::hinged(flexural, diagonal, demand.shear, span, norm)
    }
}

/// What holds a coupling beam besides the compression along it, in design values. Nothing: as a panel under its axial force.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MasonryCouplingBeamHold {
    /// Tensile capacity of the element beside it.
    pub tie: Option<f64>,
    /// Tension that its ends take from the blocks of an existing wall; it does not count with a tie.
    pub tension: Option<MasonryTension>,
    /// Of an existing masonry.
    pub cracking: Option<MasonryCracking>,
}

/// What an existing masonry opposes to the cracks along the diagonal of a panel, in design values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MasonryCracking {
    /// By its strength in shear without normal stress, τ0.
    Irregular { shear_strength: f64 },
    /// By the joints without normal stress and by the blocks, whose height over their overlap is `ratio`.
    Regular { shear_strength: f64, block_strength: f64, ratio: f64 },
}

impl MasonryCracking {
    /// Shear of a panel `length` long along it and `height` high between its end sections, under its mean normal stress.
    pub fn shear(&self, [length, thickness, height]: [f64; 3], normal_stress: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
        let panel = |shear_strength| MasonryDiagonal { shear_strength, length, thickness, height, normal_stress };
        Ok(match *self {
            Self::Irregular { shear_strength } => norm.masonry_diagonal_shear(&panel(shear_strength))?,
            Self::Regular { shear_strength, block_strength, ratio } => {
                norm.masonry_stepped_shear(&MasonryStepped { panel: panel(shear_strength), block_strength, ratio })?
            }
        })
    }
}

impl MasonryCouplingBeamHold {
    pub(crate) fn is_none(&self) -> bool {
        *self == Self::default()
    }
}

/// The section of a masonry that takes tension: plane, with the stress block of the compression, and with the tension on the rest
/// of the section or, when it is brittle, up to the first crack. Resistance in bending and compressed length.
fn bent_with_tension(section: &MasonryInPlaneSection, strength: f64, block: f64, axial: f64, tension: MasonryTension) -> [f64; 2] {
    let MasonryInPlaneSection { length, thickness } = *section;
    let plastic = |tension: f64| {
        let compressed = (axial / thickness + length * tension) / (block * strength + tension);
        let inside = (0.0..=length).contains(&compressed);
        [if inside { thickness * compressed * (length - compressed) * (block * strength + tension) / 2.0 } else { 0.0 }, compressed.max(0.0)]
    };
    if !tension.brittle {
        return plastic(tension.strength);
    }
    let mean = axial / (length * thickness);
    let edge = (tension.strength + mean).min(strength - mean).max(0.0);
    let elastic = [edge * thickness * length * length / 6.0, if edge > 0.0 { (length / 2.0 * (1.0 + mean / edge)).min(length) } else { 0.0 }];
    let cracked = plastic(0.0);
    if elastic[0] >= cracked[0] { elastic } else { cracked }
}

/// `strength` of the material in compression is that along the beam. A negative axial compression is a pull, which the hold carries first.
pub fn check_held_masonry_coupling_beam(
    section: &MasonryCouplingBeamSection,
    material: &MasonryMaterial,
    demand: MasonryCouplingBeamDemand,
    hold: &MasonryCouplingBeamHold,
    norm: &dyn NormPlugin,
) -> Result<MasonryCouplingBeamCheck, AnalysisError> {
    if hold.is_none() {
        return check_masonry_coupling_beam(section, material, demand, norm);
    }
    let positive = |value: Option<f64>| value.is_none_or(|value| value.is_finite() && value > 0.0);
    let valid = positive(hold.tie) && hold.tension.is_none_or(|tension| tension.strength.is_finite() && tension.strength >= 0.0);
    if !valid || !demand.axial_compression.is_finite() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let (pressed, pull) = (demand.axial_compression.max(0.0), (-demand.axial_compression).max(0.0));
    let strength = material.compression_strength / material.safety_factor;
    let (height, thickness) = (section.length, section.thickness);
    let tied = hold.tie.map(|capacity| norm.masonry_tied_compression(capacity - pull, strength, height, thickness)).transpose()?;
    // The stress that a greater axial force gives is there without the tie.
    let demand = MasonryCouplingBeamDemand { axial_compression: pressed.max(tied.unwrap_or(0.0)), ..demand };
    let bare = check_masonry_coupling_beam(section, material, demand, norm)?;
    let mut flexural = bare.flexural;
    if let Some(tension) = hold.tension.filter(|_| hold.tie.is_none()) {
        let section = MasonryInPlaneSection { length: height, thickness };
        let [moment, compressed_length] = bent_with_tension(&section, strength, norm.masonry_stress_block()?, pressed - pull, tension);
        flexural = MasonryInPlaneCheck { compressed_length, ..flexural.with_moment_capacity(demand.moment, moment) };
    }
    if pull > 0.0 {
        let carried = hold.tie.unwrap_or_else(|| hold.tension.map_or(0.0, |tension| tension.strength) * height * thickness);
        let axial_utilization = flexural.axial_utilization.max(if carried > 0.0 { pull / carried } else { f64::INFINITY });
        flexural = MasonryInPlaneCheck { axial_utilization, ..flexural }.with_moment_capacity(demand.moment, flexural.moment_capacity);
    }
    let diagonal = match hold.cracking {
        Some(cracking) => cracking.shear([height, thickness, section.span], pressed / (height * thickness), norm)?,
        None => bare.diagonal_shear_capacity,
    };
    MasonryCouplingBeamCheck::hinged(flexural, diagonal, demand.shear, section.span, norm)
}

pub fn check_masonry_coupling_beam(
    section: &MasonryCouplingBeamSection,
    material: &MasonryMaterial,
    demand: MasonryCouplingBeamDemand,
    norm: &dyn NormPlugin,
) -> Result<MasonryCouplingBeamCheck, AnalysisError> {
    if !material.shear_strength.is_finite() || material.shear_strength <= 0.0 || !section.span.is_finite() || section.span <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let flexural = check_masonry_in_plane(
        &MasonryInPlaneSection { length: section.length, thickness: section.thickness },
        material,
        MasonryInPlaneDemand { axial_compression: demand.axial_compression, moment: demand.moment },
        norm,
    )?;
    let [diagonal_shear_capacity, flexural_shear_capacity] = norm.masonry_coupling_beam_shear(
        material.shear_strength / material.safety_factor,
        section.length,
        section.thickness,
        flexural.moment_capacity,
        section.span,
    )?;
    Ok(MasonryCouplingBeamCheck::of(flexural, diagonal_shear_capacity, flexural_shear_capacity, demand.shear))
}
