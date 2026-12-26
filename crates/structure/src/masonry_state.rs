// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What an existing masonry is, and what betters its strengths.

use crate::i18n::{tr, trf};
use crate::verification::{confidence_factor, missing};
use crate::{
    AnalysisError, AnalysisModel, MasonryMaterial, MaterialData, MaterialKind, VerificationCase, VerificationKind, VerificationLimitState, VerificationNote,
    VerificationReport, WallReinforcementData,
};
use bimopen_structure_norm_api::{ChoiceId, MasonryCondition, MasonryImprovement, MasonryWork, NormPlugin};
use serde::{Deserialize, Serialize};

/// The state of an existing masonry as it was found. The strengths of its material are those of its type, without what is told here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasonryStateData {
    /// One of the types of the code.
    pub masonry: ChoiceId,
    pub good_mortar: bool,
    /// Mean compressive strength, where the code asks for it.
    pub mortar_strength: Option<f64>,
    /// Regular courses of another masonry.
    pub courses: bool,
    /// The faces are bonded across the wall all over it.
    pub connected: bool,
    /// Height of a block over its least overlap with those of the next course, for the ends of the spandrels and the cracks of a regular
    /// masonry.
    pub interlocking: Option<f64>,
    /// Of modern hollow blocks: its regular panels crack at a smaller rotation.
    pub hollow_blocks: bool,
}

/// A masonry of a building told as existing, whose strengths are mean values.
pub(crate) fn is_existing(model: &AnalysisModel, data: &MaterialData) -> bool {
    model.project.existing_building.enabled && data.existing_material
}

fn works_on(model: &AnalysisModel, member: usize) -> Option<&WallReinforcementData> {
    model.project.member_wall_reinforcements.get(&member).and_then(|kind| model.project.wall_reinforcement_types.get(*kind))
}

/// The first of each kind.
fn works_of(data: &WallReinforcementData) -> Vec<MasonryWork> {
    let mut works: Vec<MasonryWork> = Vec::new();
    for work in &data.works {
        if !works.iter().any(|held| held.kind == work.kind) {
            works.push(*work);
        }
    }
    works
}

fn state_of(model: &AnalysisModel, member: usize) -> Option<&MasonryStateData> {
    model.member_verification.get(&member).and_then(|design| design.masonry_state.as_ref())
}

/// The coefficients of a member of known type; none without its type, or where nothing betters it.
pub(crate) fn improvement(model: &AnalysisModel, member_index: usize, norm: &dyn NormPlugin) -> Result<Option<MasonryImprovement>, AnalysisError> {
    let Some(state) = state_of(model, member_index) else { return Ok(None) };
    let member = &model.members[member_index];
    if !model.project.material_data.get(&member.material).is_some_and(|data| data.existing_material) {
        return Err(missing(member, "materiale esistente, per lo stato della muratura"));
    }
    let data = works_on(model, member_index);
    if data.is_some_and(|data| data.works.is_empty() && data.composite.is_none()) {
        return Err(missing(member, "interventi del rinforzo della parete"));
    }
    let works = data.map(works_of).unwrap_or_default();
    if !works.is_empty() && has_composite(model, member_index) {
        return Err(missing(member, "effetto dei compositi insieme ad altri interventi sulla parete"));
    }
    if works.is_empty() && !(state.good_mortar || state.courses || state.connected) {
        return Ok(None);
    }
    let sides = crate::SectionShape::rectangle(model, member.section);
    let (width, height) = sides.ok_or_else(|| missing(member, "spessore della parete rettangolare"))?;
    let condition = MasonryCondition {
        masonry: state.masonry.clone(),
        thickness: width.min(height),
        good_mortar: state.good_mortar,
        mortar_strength: state.mortar_strength,
        courses: state.courses,
        connected: state.connected,
        tied: data.is_some_and(|data| data.tied),
        works,
    };
    Ok(Some(norm.masonry_improvement(&condition)?))
}

/// The strengths of a member with what betters them, over this partial factor and the confidence factor, and the coefficient of its τ0.
/// One that the code refuses is told once for the case, and betters nothing.
pub(crate) fn strengths(model: &AnalysisModel, member: usize, data: &MaterialData, partial_factor: f64, norm: &dyn NormPlugin) -> (MasonryMaterial, f64) {
    let factors = improvement(model, member, norm).ok().flatten();
    let [compression, sliding, diagonal] = factors.map_or([1.0; 3], |factors| [factors.compression, factors.sliding_shear, factors.diagonal_shear]);
    let material = MasonryMaterial {
        compression_strength: compression * data.masonry_compression_strength,
        shear_strength: sliding * data.masonry_shear_strength,
        block_strength: data.masonry_block_strength,
        mean: is_existing(model, data),
        // The one place where the strengths of a masonry meet the confidence factor.
        safety_factor: partial_factor * confidence_factor(model, data),
    };
    (material, diagonal)
}

/// The mean strengths of a nonlinear analysis, without a partial factor: those of an existing masonry as they are given; of a new one the mean
/// ones, of which the code takes the shear from the characteristic one where it is not given. None where they are missing.
pub(crate) fn mean_strengths(model: &AnalysisModel, member: usize, data: &MaterialData, norm: &dyn NormPlugin) -> Option<(MasonryMaterial, f64)> {
    if is_existing(model, data) {
        return Some(strengths(model, member, data, 1.0, norm));
    }
    let shear_strength = data.masonry_mean_shear_strength.or_else(|| norm.masonry_mean_shear_strength(data.masonry_shear_strength).ok())?;
    let compression_strength = data.masonry_mean_compression_strength?;
    Some((MasonryMaterial { compression_strength, shear_strength, block_strength: data.masonry_block_strength, mean: true, safety_factor: 1.0 }, 1.0))
}

/// Whether a composite is on the member.
pub(crate) fn has_composite(model: &AnalysisModel, member: usize) -> bool {
    works_on(model, member).is_some_and(|data| data.composite.is_some())
}

/// Tells how the strengths of each existing masonry are taken and, for one of known type, what betters it, or why nothing does.
pub(crate) fn report_states(
    model: &AnalysisModel,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) {
    let kind = VerificationKind::MasonryResistance;
    for (index, member) in model.members.iter().enumerate() {
        let Some(material) = model.project.material_data.get(&member.material).filter(|data| data.kind == MaterialKind::Masonry) else { continue };
        if is_existing(model, material) {
            let factor = confidence_factor(model, material);
            let message = trf(
                "{element}: muratura esistente, le resistenze date sono prese come valori medi e divise per il fattore di confidenza {factor}",
                &[("element", &member.name), ("factor", &format!("{factor:.2}"))],
            );
            report.note(VerificationNote { member: Some(index), shell: None, case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
        }
        let Some(state) = state_of(model, index) else {
            if let Some(data) = works_on(model, index).filter(|data| data.composite.is_none()) {
                let message = trf(
                    "{element}: rinforzo «{name}» assegnato, nessuna verifica ne tiene conto senza la tipologia della muratura",
                    &[("element", &member.name), ("name", &data.name)],
                );
                report.cannot_verify(index, case, limit_state, kind, crate::UnverifiedReason::Refused { message });
            }
            continue;
        };
        let factors = match improvement(model, index, norm) {
            Ok(Some(factors)) => factors,
            Ok(None) => continue,
            Err(error) => {
                report.cannot_verify(index, case, limit_state, kind, crate::UnverifiedReason::refused(&member.name, &error));
                continue;
            }
        };
        let mut note = |message| {
            report.note(VerificationNote { member: Some(index), shell: None, case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
        };
        let name = norm.masonry_types().into_iter().find(|choice| choice.id == state.masonry).map_or_else(|| state.masonry.to_string(), |choice| choice.name);
        let [compression, shear, moduli] = [factors.compression, factors.sliding_shear, factors.moduli].map(|factor| format!("{factor:.2}"));
        note(trf(
            "{element}: muratura «{name}», resistenza a compressione per {compression} e a taglio per {shear}; l'analisi tiene i moduli elastici dati, che il codice moltiplica per {moduli}",
            &[("element", &member.name), ("name", &name), ("compression", &compression), ("shear", &shear), ("moduli", &moduli)],
        ));
        if factors.to_confirm {
            note(trf("{element}: i coefficienti degli interventi vanno confermati con prove sulla parete", &[("element", &member.name)]));
        }
        // A strength over those of its type may already have in it what is told here.
        let beyond = norm.masonry_reference(&state.masonry).is_ok_and(|values| material.masonry_compression_strength > values.compression[1]);
        if beyond && factors.compression > 1.0 {
            let what = tr("resistenza a compressione data oltre la massima della tipologia: controllare che non contenga già i miglioramenti");
            note(format!("{}: {what}", member.name));
        }
    }
}
