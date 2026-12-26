// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Laws of the plastic hinges of the piers and of the spandrels of masonry, existing or new, in their plane.
//!
//! The strengths are the mean ones, those of an existing masonry over the confidence factor. The law is elastic up to the least of the
//! strengths of the mechanisms, and then level up to the rotation that the code gives to that one; there the member loses its shear, or
//! the part of it that its lintel does not keep.

use crate::masonry_reinforced::ReinforcedWall;
use crate::masonry_spandrel::{cracking, held_spandrel};
use crate::masonry_state::{has_composite, improvement, is_existing, mean_strengths};
use crate::rc_hinge::{AfterLimit, ChordRotation, HingeRefusal, Law, chord_flexibility};
use crate::{
    AnalysisError, AnalysisModel, MasonryCouplingBeamDemand, MasonryCouplingBeamSection, MasonryInPlaneDemand, MasonryInPlaneSection, MasonryMaterial,
    MaterialKind, SectionShape, check_held_masonry_coupling_beam, check_masonry_in_plane, masonry_shear_capacity,
};
use bimopen_structure_norm_api::{MasonryChord, MasonryMechanism, NormPlugin};

/// A hinge needs a stiffness: a thousand times that of the member, a convention of ours.
const ELASTIC_SHARE: f64 = 1.0e-3;

/// The shear at which the end section slides while its moment is that shear by the shear span.
fn sliding_shear(section: [f64; 2], material: &MasonryMaterial, compression: f64, shear_span: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    let capacity = |shear: f64| masonry_shear_capacity(section[0], section[1], material, compression, shear * shear_span, norm);
    // The capacity never grows with the moment.
    let (mut low, mut high) = (0.0, capacity(0.0)?);
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        if capacity(middle)? >= middle { low = middle } else { high = middle }
    }
    Ok(low)
}

pub(crate) fn masonry_law(
    model: &AnalysisModel,
    member: usize,
    axis: usize,
    axial_compression: f64,
    shear_span: f64,
    norm: &dyn NormPlugin,
) -> Result<Law, HingeRefusal> {
    let element = &model.members[member];
    let data = model.project.material_data.get(&element.material).ok_or(HingeRefusal::MissingData)?;
    let (width, height) = SectionShape::rectangle(model, element.section).ok_or(HingeRefusal::Shape)?;
    if axis != usize::from(height < width) {
        return Err(HingeRefusal::OutOfPlane);
    }
    if !shear_span.is_finite() {
        return Err(HingeRefusal::ShearSpan);
    }
    let missing = |_: AnalysisError| HingeRefusal::MissingData;
    let design = model.member_verification.get(&member).cloned().unwrap_or_default();
    let existing = is_existing(model, data);
    let state = design.masonry_state.as_ref().filter(|_| existing);
    if existing && state.is_none() {
        return Err(HingeRefusal::MasonryType);
    }
    if has_composite(model, member) {
        return Err(HingeRefusal::MasonryComposite);
    }
    if crate::verification::missing_factor(model, data).is_some() {
        return Err(HingeRefusal::MissingData);
    }
    if existing {
        improvement(model, member, norm).map_err(missing)?;
    }
    let bars = design.masonry_reinforcement;
    // No text for the bars of an existing masonry, nor for those of a spandrel.
    if bars.is_some() && (existing || design.masonry_coupling) {
        return Err(HingeRefusal::MasonryReinforcement);
    }
    let (material, diagonal) = mean_strengths(model, member, data, norm).ok_or(HingeRefusal::MasonryMeanStrength)?;
    let (length, thickness) = (width.max(height), width.min(height));
    let span = (model.nodes[element.end].position - model.nodes[element.start].position).len();
    let spandrel = design.masonry_spandrel.unwrap_or_default();
    // The works better the wall and not its blocks, whose strength holds the shear.
    let sheared = if existing { MasonryMaterial { compression_strength: data.masonry_compression_strength, ..material } } else { material };
    let mechanisms = if design.masonry_coupling {
        let held = held_spandrel(model, member, &design, &material, diagonal, false, norm).map_err(|_| HingeRefusal::SpandrelHold)?;
        let mut held = held.ok_or(if existing { HingeRefusal::MasonryCracking } else { HingeRefusal::SpandrelHold })?;
        let shear = if existing {
            held.hold.cracking.ok_or(HingeRefusal::MasonryCracking)?;
            MasonryMechanism::DiagonalCracking
        } else {
            // Without something in tension and something that carries it the text gives no strength.
            if held.hold.tie.is_none() || !spandrel.is_carried() {
                return Err(HingeRefusal::SpandrelHold);
            }
            held.hold.cracking = None;
            MasonryMechanism::Sliding
        };
        let beam = MasonryCouplingBeamSection { length, thickness, span };
        let demand = MasonryCouplingBeamDemand { axial_compression, moment: 0.0, shear: 0.0 };
        let check = check_held_masonry_coupling_beam(&beam, &held.material, demand, &held.hold, norm).map_err(missing)?;
        vec![(MasonryMechanism::Bending, check.flexural.moment_capacity), (shear, check.diagonal_shear_capacity * shear_span)]
    } else if let Some(bars) = bars {
        let wall = ReinforcedWall { length, thickness, masonry: material, steel_strength: bars.yield_strength, bars };
        if !wall.is_valid() {
            return Err(HingeRefusal::MasonryReinforcement);
        }
        let bent = wall.moment(axial_compression, norm).map_err(missing)?.ok_or(HingeRefusal::AxialForce)?;
        vec![(MasonryMechanism::Bending, bent), (MasonryMechanism::Sliding, wall.shear(axial_compression, norm).map_err(missing)? * shear_span)]
    } else {
        let cracks = match state {
            Some(_) => Some(cracking(element, data, state, &material, diagonal, norm).ok().flatten().ok_or(HingeRefusal::MasonryCracking)?),
            None => None,
        };
        if axial_compression <= 0.0 {
            return Err(HingeRefusal::AxialForce);
        }
        let demand = MasonryInPlaneDemand { axial_compression, moment: 0.0 };
        let bent = check_masonry_in_plane(&MasonryInPlaneSection { length, thickness }, &material, demand, norm).map_err(missing)?;
        let sliding = sliding_shear([length, thickness], &sheared, axial_compression, shear_span, norm).map_err(missing)?;
        let mut mechanisms = vec![(MasonryMechanism::Bending, bent.moment_capacity), (MasonryMechanism::Sliding, sliding * shear_span)];
        if let Some(cracks) = cracks {
            let cracked = cracks.shear([length, thickness, span], axial_compression / (length * thickness), norm).map_err(missing)?;
            mechanisms.push((MasonryMechanism::DiagonalCracking, cracked * shear_span));
        }
        mechanisms
    };
    let least = mechanisms.into_iter().min_by(|a, b| a.1.total_cmp(&b.1));
    let (mechanism, moment) = least.filter(|(_, moment)| *moment > 0.0).ok_or(HingeRefusal::AxialForce)?;
    let chord = MasonryChord {
        masonry: state.map(|state| state.masonry.clone()),
        hollow_blocks: state.is_some_and(|state| state.hollow_blocks),
        reinforced: bars.is_some(),
        stress_ratio: axial_compression * material.safety_factor / (length * thickness * material.compression_strength),
        mechanism,
        spandrel: design.masonry_coupling,
        tied: spandrel.tie().is_some(),
    };
    let ultimate = norm.masonry_chord_rotation(&chord).map_err(|_| HingeRefusal::Rotations)?;
    let kept = spandrel.lintel.filter(|_| design.masonry_coupling && mechanism == MasonryMechanism::DiagonalCracking);
    let after = match kept {
        Some(lintel) => {
            let residual = norm.masonry_residual_shear(lintel).map_err(|_| HingeRefusal::Rotations)?;
            AfterLimit { share: residual.share, rotation: residual.rotation }
        }
        None => AfterLimit { share: 0.0, rotation: ultimate },
    };
    let flexibility = chord_flexibility(model, member, axis, shear_span);
    let yielding = moment * flexibility * (1.0 + ELASTIC_SHARE);
    if ultimate <= yielding {
        return Err(HingeRefusal::Brittle);
    }
    Ok(Law { moment, chord: ChordRotation { flexibility, shear_span, yielding, ultimate, after: Some(after) }, jacket_left_out: None })
}

/// Whether the hinges of a masonry member, with the laws of its section, stand for its checks in its plane.
pub(crate) fn follows_its_law(model: &AnalysisModel, member: usize) -> bool {
    let masonry = || model.project.material_data.get(&model.members[member].material).is_some_and(|data| data.kind == MaterialKind::Masonry);
    let derived = |(other, hinge): (usize, crate::PlasticHingeData)| other == member && model.project.uniaxial_materials[hinge.material].chord.is_some();
    model.project.member_section_hinges.get(&member).is_some_and(|hinges| hinges.ends == [true; 2])
        && masonry()
        && crate::pushover::plastic_hinges(model).any(derived)
}
