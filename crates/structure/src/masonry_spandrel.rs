// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a masonry spandrel leans on: an element in tension beside it, a bond beam or a lintel, the blocks of an existing wall.

use crate::masonry_state::is_existing;
use crate::verification::missing;
use crate::{
    AnalysisError, AnalysisModel, MasonryCouplingBeamHold, MasonryCracking, MasonryMaterial, MasonryStateData, MaterialData, Member, MemberVerificationData,
};
use bimopen_structure_norm_api::{MasonryInterlocking, MasonryLintel, NormPlugin};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MasonryTieKind {
    /// It pulls and does not bend.
    #[default]
    Tie,
    BondBeam,
    /// One that resists in bending.
    Lintel,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum MasonryTieCapacity {
    /// Design value, N.
    Force(f64),
    /// Of a tie or of the bars of a bond beam.
    Steel { area: f64, yield_strength: f64, safety_factor: f64 },
}

impl MasonryTieCapacity {
    /// None where a datum is missing.
    pub fn force(&self) -> Option<f64> {
        let given = |value: f64| value.is_finite() && value > 0.0;
        match *self {
            Self::Force(force) => given(force).then_some(force),
            Self::Steel { area, yield_strength, safety_factor } => {
                [area, yield_strength, safety_factor].into_iter().all(given).then(|| area * yield_strength / safety_factor)
            }
        }
    }
}

/// A horizontal element in tension beside a spandrel.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasonryTie {
    pub kind: MasonryTieKind,
    pub capacity: MasonryTieCapacity,
    /// Held at both ends of the spandrel; if not, it does not count.
    pub held: bool,
}

/// What the model does not say of a spandrel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MasonrySpandrelData {
    pub tie: Option<MasonryTie>,
    /// A bond beam or a lintel that resists in bending carries it, held at its ends, besides the element in tension.
    pub carried: bool,
    /// Least mean vertical stress of the piers beside it, Pa, for the tension that an existing masonry takes at its ends.
    pub pier_stress: Option<f64>,
    /// What stands under it, with a good hold at both ends: in a pushover the spandrel keeps its shear once cracked, and that alone.
    pub lintel: Option<MasonryLintel>,
}

impl MasonrySpandrelData {
    pub(crate) fn tie(&self) -> Option<&MasonryTie> {
        self.tie.as_ref().filter(|tie| tie.held)
    }

    pub(crate) fn is_carried(&self) -> bool {
        self.carried || self.tie().is_some_and(|tie| tie.kind != MasonryTieKind::Tie)
    }
}

/// The masonry along the axis of the spandrel, and what holds it.
pub(crate) struct HeldSpandrel {
    pub material: MasonryMaterial,
    pub hold: MasonryCouplingBeamHold,
}

/// What the diagonal cracks of a panel go by: τ0 where it is given, else in a regular masonry the joints and the blocks, where their
/// interlocking is given. None in a new masonry, or where neither is told.
pub(crate) fn cracking(
    member: &Member,
    data: &MaterialData,
    state: Option<&MasonryStateData>,
    material: &MasonryMaterial,
    diagonal: f64,
    norm: &dyn NormPlugin,
) -> Result<Option<MasonryCracking>, AnalysisError> {
    if !data.existing_material {
        return Ok(None);
    }
    let design_value = |strength: f64| strength / material.safety_factor;
    if let Some(strength) = data.masonry_diagonal_strength {
        return Ok(Some(MasonryCracking::Irregular { shear_strength: design_value(diagonal * strength) }));
    }
    let Some((state, ratio)) = state.and_then(|state| Some((state, state.interlocking?))) else { return Ok(None) };
    if norm.masonry_reference(&state.masonry)?.sliding_shear.is_none() {
        return Err(missing(member, "resistenza a taglio τ0 della muratura esistente"));
    }
    let block_strength = design_value(data.masonry_block_strength.ok_or_else(|| missing(member, "resistenza a compressione dei blocchi"))?);
    Ok(Some(MasonryCracking::Regular { shear_strength: design_value(material.shear_strength), block_strength, ratio }))
}

/// None for a spandrel of which nothing is told. `material` has what its works better and the safety factor of its strengths, `diagonal`
/// what betters its τ0.
pub(crate) fn held_spandrel(
    model: &AnalysisModel,
    index: usize,
    design: &MemberVerificationData,
    material: &MasonryMaterial,
    diagonal: f64,
    glued: bool,
    norm: &dyn NormPlugin,
) -> Result<Option<HeldSpandrel>, AnalysisError> {
    let member = &model.members[index];
    let Some(data) = model.project.material_data.get(&member.material).filter(|_| design.masonry_coupling) else { return Ok(None) };
    if glued {
        return match design.masonry_spandrel {
            Some(_) => Err(missing(member, "effetto dei compositi insieme a ciò che regge la fascia")),
            None => Ok(None),
        };
    }
    let spandrel = design.masonry_spandrel.unwrap_or_default();
    let blocks = design.masonry_state.as_ref().and_then(|state| Some((state, state.interlocking?)));
    // Mean strengths of a new masonry are those of a nonlinear analysis.
    let mean = material.mean && !is_existing(model, data);
    let along = if mean { data.masonry_mean_horizontal_strength } else { data.masonry_horizontal_strength };
    let cracks = data.existing_material && data.masonry_diagonal_strength.is_some();
    if spandrel.tie().is_none() && blocks.is_none() && along.is_none() && !cracks {
        return Ok(None);
    }
    let design_value = |strength: f64| strength / material.safety_factor;
    if spandrel.tie().is_some() || blocks.is_some() {
        along.ok_or_else(|| missing(member, "resistenza a compressione della muratura lungo i giunti"))?;
    }
    let cracking = cracking(member, data, design.masonry_state.as_ref(), material, diagonal, norm)?;
    let mut hold = MasonryCouplingBeamHold { cracking, ..Default::default() };
    if let Some(tie) = spandrel.tie() {
        hold.tie = Some(tie.capacity.force().ok_or_else(|| missing(member, "capacità a trazione dell'elemento teso della fascia"))?);
        if cracking.is_none() && !spandrel.is_carried() {
            return Err(missing(member, "cordolo o architrave resistente a flessione e ammorsato alle estremità, per il taglio della fascia"));
        }
    } else if let Some((state, ratio)) = blocks {
        if !data.existing_material {
            return Err(missing(member, "materiale esistente, per lo stato della muratura"));
        }
        let block_strength = data.masonry_block_strength.ok_or_else(|| missing(member, "resistenza a compressione dei blocchi"))?;
        let pier_stress = spandrel.pier_stress.ok_or_else(|| missing(member, "tensione verticale media nei maschi accanto alla fascia"))?;
        hold.tension = Some(norm.masonry_interlocking_tension(&MasonryInterlocking {
            masonry: state.masonry.clone(),
            block_strength: design_value(block_strength),
            shear_strength: design_value(material.shear_strength),
            ratio,
            pier_stress,
        })?);
    }
    // The strength along the joints is that of the masonry as it stands, works included.
    let compression_strength = along.unwrap_or(material.compression_strength);
    Ok(Some(HeldSpandrel { material: MasonryMaterial { compression_strength, ..*material }, hold }))
}
