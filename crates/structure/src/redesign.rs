// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Redesign of the reinforcement of reinforced-concrete members from the results of the checks.
//!
//! Each step reads the governing entries of a check in the verification report and asks the
//! matching design function (`rc_*_design`) for the reinforcement that satisfies it; the result
//! replaces the member's reinforcement. [`seed_minimum_reinforcement`] gives the members that have
//! none the code minimum to start from. Lengths are metres, forces newtons.

use bimopen_structure_norm_api::{Answer, NormPlugin};
use std::collections::BTreeMap;

use crate::i18n::{tr, trf};

use crate::{
    AnalysisModel, MaterialKind, MemberKind, RcLongitudinalDesignInput, RcMaterials, RebarLayer, RectangularRcSection, VerificationEntry, VerificationKind,
    VerificationReport,
};

/// Times the sections of a wall are read again after a change of its bars.
const WALL_ROUNDS: usize = 8;

/// What a redesign did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Redesign {
    /// How many reinforcements changed.
    pub changed: usize,
    /// Members with something left as it was, and why; what else they needed was done.
    pub left: Vec<(usize, String)>,
}

/// Redesigns the reinforcement of every reinforced-concrete member from the governing checks of
/// `report`: longitudinal bars, bent bars, torsion, stirrups, diagonals, cyclic shear, joints,
/// punching and, for walls, shear, confinement and sliding. What stops one of these on one member
/// stops nothing else.
pub fn redesign(model: &mut AnalysisModel, report: &VerificationReport, norm: &dyn NormPlugin) -> Result<Redesign, String> {
    let mut outcome = Redesign::default();
    let mut reinforced_concrete = false;
    for (index, member) in model.members.clone().iter().enumerate() {
        let Some(data) = model.project.material_data.get(&member.material).filter(|data| data.kind == MaterialKind::ReinforcedConcrete).copied() else {
            continue;
        };
        reinforced_concrete = true;
        if crate::concrete_jacket::has_jacket(model, index) {
            outcome.left.push((index, trf("{element}: la camicia in cemento armato non è riprogettata", &[("element", &member.name)])));
            continue;
        }
        let (width, height) = match dimensions(model, index) {
            Ok(size) => size,
            Err(error) => {
                outcome.left.push((index, error));
                continue;
            }
        };
        let design = crate::verification::rc_materials(model, &data, norm).and_then(|materials| Ok((materials, data.concrete_design_tensile_strength(norm)?)));
        let (materials, tensile_strength) = match design {
            Ok(design) => design,
            Err(refusal) => {
                outcome.left.push((index, refusal.to_string()));
                continue;
            }
        };
        let factor = crate::verification::confidence_factor(model, &data);
        let (strength, safety) = (data.concrete_strength / factor, data.gamma_concrete);
        let tensile_strength = tensile_strength / factor;
        let mut run = |step: &dyn Fn(&mut AnalysisModel) -> Result<usize, String>| {
            let state = |model: &AnalysisModel| (model.member_reinforcement.get(&index).cloned(), model.member_verification.get(&index).cloned());
            let before = state(model);
            match step(model) {
                Ok(changed) => outcome.changed += changed,
                Err(error) => {
                    outcome.changed += usize::from(state(model) != before);
                    outcome.left.push((index, error));
                }
            }
        };
        run(&|model| redesign_flexure(model, report, index, &materials, norm));
        if member.kind == MemberKind::Wall {
            run(&|model| redesign_shear(model, report, index, width, height, &materials, norm));
            run(&|model| redesign_wall_shear(model, report, index, width, height, &materials, strength, safety, norm));
        } else {
            run(&|model| redesign_bent_bars(model, report, index, width, height, &materials, norm));
            run(&|model| redesign_torsion(model, report, index, width, height, &materials, norm));
            run(&|model| redesign_shear(model, report, index, width, height, &materials, norm));
            run(&|model| redesign_beam_diagonal(model, report, index, width, &materials, tensile_strength, norm));
        }
        run(&|model| redesign_cyclic_shear(model, report, index, &materials, norm));
        run(&|model| redesign_joint_tension(model, report, index, norm));
        run(&|model| redesign_joint_cracked(model, report, index, norm));
        run(&|model| redesign_joint_existing(model, report, index, &materials, norm));
        run(&|model| redesign_punching(model, report, index, width, height, &materials, strength, safety, norm));
        if member.kind == MemberKind::Wall {
            run(&|model| redesign_wall_confinement(model, index, norm));
            run(&|model| redesign_wall_sliding(model, report, index, &materials, strength, norm));
        }
    }
    if reinforced_concrete { Ok(outcome) } else { Err(tr("Nessun elemento in c.a. da riprogettare").to_string()) }
}

fn redesign_flexure(
    model: &mut AnalysisModel,
    report: &VerificationReport,
    member: usize,
    materials: &RcMaterials,
    norm: &dyn NormPlugin,
) -> Result<usize, String> {
    let Some(shape) = crate::SectionShape::of(model, model.members[member].section) else { return Ok(0) };
    let mut updated = 0;
    for entry in governing(report, member, VerificationKind::RcFlexure).into_iter().filter(|entry| !entry.satisfied) {
        let station = normalized_station(model, member, entry.station)?;
        let mut reinforcement = model.member_reinforcement(member);
        let mut sections = reinforcement.sections();
        let section_index = section_at(&sections, station);
        let original = sections[section_index].layers.clone();
        let clear_spacing = minimum_clear_spacing(model, member)?;
        let shear = reinforcement.shear_at(station);
        let input = RcLongitudinalDesignInput {
            cover: model.member_cover(member, norm).map_err(|refusal| member_error(model, member, refusal.to_string()))?,
            stirrup_diameter: shear.stirrup_bar_diameter(),
            minimum_clear_spacing: clear_spacing,
        };
        let moments = [value(&entry, 1)?, value(&entry, 5)?];
        let result = crate::redesign_rc_longitudinal(&shape, materials, &original, input, value(&entry, 0)?, moments)
            .map_err(|error| member_error(model, member, error.message()))?;
        if result.reinforcement != original {
            sections[section_index].layers = result.reinforcement;
            reinforcement.longitudinal_sections = sections;
            model.member_reinforcement.insert(member, reinforcement);
            updated += 1;
        }
    }
    Ok(updated)
}

/// The designer's: the clear distance between bars goes by the aggregate and the bond, and the codes read give no number.
fn minimum_clear_spacing(model: &AnalysisModel, member: usize) -> Result<f64, String> {
    let given = model.member_verification.get(&member).and_then(|data| data.rc_longitudinal_clear_spacing);
    given.ok_or_else(|| member_error(model, member, tr("distanza minima tra le barre non definita")))
}

fn redesign_bent_bars(
    model: &mut AnalysisModel,
    report: &VerificationReport,
    member: usize,
    width: f64,
    height: f64,
    materials: &RcMaterials,
    norm: &dyn NormPlugin,
) -> Result<usize, String> {
    let original_layout = model.member_verification.get(&member).and_then(|data| data.rc_bent_bar_layout);
    let mut layout = original_layout;
    let mut updated = 0;
    for entry in governing(report, member, VerificationKind::RcShear) {
        let station = normalized_station(model, member, entry.station)?;
        let axial = axial_for(report, &entry)?;
        let mut reinforcement = model.member_reinforcement(member);
        let original = reinforcement.shear_at(station);
        let Some(bent) = original.bent_bars else { continue };
        let current_layout = layout.unwrap_or_else(|| {
            let diameter = original_layout.map_or(original.stirrup_diameter, |layout| layout.diameter);
            let count = (bent.area / (std::f64::consts::PI * diameter.powi(2) / 4.0)).round().max(1.0) as u32;
            crate::RcBentBarLayout { diameter, count }
        });
        let result = crate::redesign_rc_bent_bars(
            &RectangularRcSection { width, height, reinforcement: layers(model, member, station) },
            materials,
            &original,
            axial,
            value(&entry, 0)?,
            current_layout,
            norm,
        );
        let result = match result {
            Ok(result) => result,
            Err(crate::RcBentBarDesignError::NoValidLayout) => continue,
            Err(error) => return Err(member_error(model, member, error.message())),
        };
        if result.reinforcement != original {
            reinforcement.shear = result.reinforcement;
            model.member_reinforcement.insert(member, reinforcement);
            model.member_verification.entry(member).or_default().rc_bent_bar_layout = Some(result.layout);
            layout = Some(result.layout);
            updated += 1;
        }
    }
    Ok(updated)
}

fn redesign_shear(
    model: &mut AnalysisModel,
    report: &VerificationReport,
    member: usize,
    width: f64,
    height: f64,
    materials: &RcMaterials,
    norm: &dyn NormPlugin,
) -> Result<usize, String> {
    let mut updated = 0;
    // Under the earthquake, in a dissipative structure, the shear of this kind crosses the thickness of a wall, where there are no stirrups.
    let wall = model.members[member].kind == MemberKind::Wall;
    let dissipative = |entry: &VerificationEntry| entry.limit_state == crate::VerificationLimitState::Seismic && !model.project.non_dissipative;
    let due = |entry: &VerificationEntry| !wall || (!entry.satisfied && !dissipative(entry));
    for entry in governing_among(report, member, VerificationKind::RcShear, due) {
        let station = normalized_station(model, member, entry.station)?;
        let axial = axial_for(report, &entry)?;
        let mut reinforcement = model.member_reinforcement(member);
        let original = reinforcement.shear_at(station);
        let demand = value(&entry, 0)?;
        let result = crate::redesign_rc_shear(
            &RectangularRcSection { width, height, reinforcement: layers(model, member, station) },
            materials,
            &original,
            axial,
            demand,
            norm,
        )
        .map_err(|error| member_error(model, member, error.message()))?;
        let mut redesigned = result.reinforcement;
        if let Some(torsion) = model.member_verification.get(&member).and_then(|data| data.rc_torsion)
            && redesigned != original
        {
            redesigned = crate::combine_shear_and_torsion_stirrups(&redesigned, &torsion, redesigned.stirrup_diameter, norm)
                .map_err(|refusal| member_error(model, member, refusal.to_string()))?;
        }
        if redesigned != original {
            reinforcement.shear = redesigned;
            set_block_spacing(&mut reinforcement, station, redesigned.spacing);
            model.member_reinforcement.insert(member, reinforcement);
            updated += 1;
        }
    }
    Ok(updated)
}

fn redesign_cyclic_shear(
    model: &mut AnalysisModel,
    report: &VerificationReport,
    member: usize,
    materials: &RcMaterials,
    norm: &dyn NormPlugin,
) -> Result<usize, String> {
    let Some((section, importance, plastic_ductility)) =
        model.member_verification.get(&member).and_then(|data| data.rc_cyclic_section.map(|section| (section, data.importance(), data.rc_cyclic_ductility)))
    else {
        return Ok(0);
    };
    let mut updated = 0;
    for entry in governing(report, member, VerificationKind::RcCyclicShear) {
        let station = normalized_station(model, member, entry.station)?;
        let effective_depth = layers(model, member, station).iter().map(|layer| layer.depth).fold(0.0_f64, f64::max);
        let mut reinforcement = model.member_reinforcement(member);
        let original = reinforcement.shear_at(station);
        let lever_arm = norm.concrete_truss().map_err(|error| member_error(model, member, error.to_string()))?.lever_arm;
        let transverse_capacity = original.area / original.spacing * lever_arm * effective_depth * materials.steel_design_strength;
        let demand = crate::RcCyclicDemand { axial_compression: value(&entry, 4)?, plastic_ductility, transverse_capacity, shear: value(&entry, 3)? };
        let result = crate::redesign_rc_cyclic_stirrups(&section, materials, importance, demand, &original, effective_depth, norm)
            .map_err(|error| member_error(model, member, error.message()))?;
        let mut redesigned = result.reinforcement;
        if let Some(torsion) = model.member_verification.get(&member).and_then(|data| data.rc_torsion)
            && redesigned != original
        {
            redesigned = crate::combine_shear_and_torsion_stirrups(&redesigned, &torsion, redesigned.stirrup_diameter, norm)
                .map_err(|refusal| member_error(model, member, refusal.to_string()))?;
        }
        if redesigned != original {
            reinforcement.shear = redesigned;
            set_block_spacing(&mut reinforcement, station, redesigned.spacing);
            model.member_reinforcement.insert(member, reinforcement);
            updated += 1;
        }
    }
    Ok(updated)
}

fn redesign_joint_tension(model: &mut AnalysisModel, report: &VerificationReport, member: usize, norm: &dyn NormPlugin) -> Result<usize, String> {
    let Some(input) = model.member_verification.get(&member).and_then(|data| data.rc_joint_tension) else { return Ok(0) };
    let entries = governing(report, member, VerificationKind::RcJointTension);
    if entries.is_empty() {
        return Ok(0);
    }
    let original_layout = model.member_verification.get(&member).and_then(|data| data.rc_joint_tension_layout);
    let diameter = original_layout.map_or_else(|| model.member_reinforcement(member).shear_at(0.0).stirrup_diameter, |layout| layout.diameter);
    let initial_count = (input.stirrup_area / (std::f64::consts::PI * diameter.powi(2) / 4.0)).round().max(1.0) as u32;
    let mut layout = original_layout.unwrap_or(crate::RcJointStirrupLayout { diameter, count: initial_count });
    let bar_area = |layout: crate::RcJointStirrupLayout| f64::from(layout.count) * std::f64::consts::PI * layout.diameter.powi(2) / 4.0;
    for _ in &entries {
        let candidate = crate::RcJointTensionInput { stirrup_area: bar_area(layout), ..input };
        let result = crate::redesign_rc_joint_tension(&candidate, layout, norm).map_err(|error| member_error(model, member, error.message()))?;
        layout = result.layout;
    }
    let final_area = bar_area(layout);
    for entry in entries {
        let check = crate::check_rc_joint_tension(&crate::RcJointTensionInput { stirrup_area: final_area, ..input }, norm)
            .map_err(|error| member_error(model, member, error.to_string()))?;
        let required = value(&entry, 0)?;
        if !check.satisfied || (check.required - required).abs() > 1.0e-6 * required.abs().max(1.0) {
            return Err(member_error(model, member, crate::RcJointTensionDesignError::NoValidLayout.message()));
        }
    }
    let final_input = crate::RcJointTensionInput { stirrup_area: final_area, ..input };
    if final_input == input && original_layout == Some(layout) {
        return Ok(0);
    }
    let design = model.member_verification.entry(member).or_default();
    design.rc_joint_tension = Some(final_input);
    design.rc_joint_tension_layout = Some(layout);
    Ok(1)
}

fn redesign_joint_cracked(model: &mut AnalysisModel, report: &VerificationReport, member: usize, norm: &dyn NormPlugin) -> Result<usize, String> {
    let Some(input) = model.member_verification.get(&member).and_then(|data| data.rc_joint_cracked) else { return Ok(0) };
    let entries = governing(report, member, VerificationKind::RcJointCracked);
    if entries.is_empty() {
        return Ok(0);
    }
    let demands = entries.iter().map(|entry| Ok(crate::RcJointCrackedInput { shear_demand: value(entry, 2)?, ..input })).collect::<Result<Vec<_>, String>>()?;
    let original_layout = model.member_verification.get(&member).and_then(|data| data.rc_joint_cracked_layout);
    let diameter = original_layout.map_or_else(|| model.member_reinforcement(member).shear_at(0.0).stirrup_diameter, |layout| layout.diameter);
    let initial_count = (input.stirrup_area / (std::f64::consts::PI * diameter.powi(2) / 4.0)).round().max(1.0) as u32;
    let mut layout = original_layout.unwrap_or(crate::RcJointStirrupLayout { diameter, count: initial_count });
    let bar_area = |layout: crate::RcJointStirrupLayout| f64::from(layout.count) * std::f64::consts::PI * layout.diameter.powi(2) / 4.0;
    for demand in &demands {
        let candidate = crate::RcJointCrackedInput { stirrup_area: bar_area(layout), ..*demand };
        let result = crate::redesign_rc_joint_cracked(&candidate, layout, norm).map_err(|error| member_error(model, member, error.message()))?;
        layout = result.layout;
    }
    let final_area = bar_area(layout);
    for demand in demands {
        let check = crate::check_rc_joint_cracked(&crate::RcJointCrackedInput { stirrup_area: final_area, ..demand }, norm)
            .map_err(|error| member_error(model, member, error.to_string()))?;
        if !check.satisfied {
            return Err(member_error(model, member, crate::RcJointCrackedDesignError::NoValidLayout.message()));
        }
    }
    let final_input = crate::RcJointCrackedInput { stirrup_area: final_area, ..input };
    if final_input == input && original_layout == Some(layout) {
        return Ok(0);
    }
    let design = model.member_verification.entry(member).or_default();
    design.rc_joint_cracked = Some(final_input);
    design.rc_joint_cracked_layout = Some(layout);
    Ok(1)
}

fn redesign_joint_existing(
    model: &mut AnalysisModel,
    report: &VerificationReport,
    member: usize,
    materials: &RcMaterials,
    norm: &dyn NormPlugin,
) -> Result<usize, String> {
    let Some(input) = model.member_verification.get(&member).and_then(|data| data.rc_joint_existing) else { return Ok(0) };
    let entries = governing(report, member, VerificationKind::RcJointExisting);
    if entries.is_empty() {
        return Ok(0);
    }
    let demands =
        entries.iter().map(|entry| Ok(crate::RcJointExistingInput { shear_demand: value(entry, 2)?, ..input })).collect::<Result<Vec<_>, String>>()?;
    let original_layout = model.member_verification.get(&member).and_then(|data| data.rc_joint_existing_layout);
    let diameter = original_layout.map_or_else(|| model.member_reinforcement(member).shear_at(0.0).stirrup_diameter, |layout| layout.diameter);
    let initial_count =
        (input.normal_reinforcement_force / materials.steel_design_strength / (std::f64::consts::PI * diameter.powi(2) / 4.0)).round().max(1.0) as u32;
    let mut layout = original_layout.unwrap_or(crate::RcJointNormalBarLayout { diameter, count: initial_count });
    let bar_area = |layout: crate::RcJointNormalBarLayout| f64::from(layout.count) * std::f64::consts::PI * layout.diameter.powi(2) / 4.0;
    for demand in &demands {
        let candidate = crate::RcJointExistingInput { normal_reinforcement_force: bar_area(layout) * materials.steel_design_strength, ..*demand };
        let result = crate::redesign_rc_joint_existing(&candidate, materials.steel_design_strength, layout, norm)
            .map_err(|error| member_error(model, member, error.message()))?;
        layout = result.layout;
    }
    let final_force = bar_area(layout) * materials.steel_design_strength;
    for demand in demands {
        let check = crate::check_rc_joint_existing(&crate::RcJointExistingInput { normal_reinforcement_force: final_force, ..demand }, norm)
            .map_err(|error| member_error(model, member, error.to_string()))?;
        if !check.satisfied {
            return Err(member_error(model, member, crate::RcJointExistingDesignError::NoValidLayout.message()));
        }
    }
    let final_input = crate::RcJointExistingInput { normal_reinforcement_force: final_force, ..input };
    if final_input == input && original_layout == Some(layout) {
        return Ok(0);
    }
    let design = model.member_verification.entry(member).or_default();
    design.rc_joint_existing = Some(final_input);
    design.rc_joint_existing_layout = Some(layout);
    Ok(1)
}

fn redesign_punching(
    model: &mut AnalysisModel,
    report: &VerificationReport,
    member: usize,
    width: f64,
    height: f64,
    materials: &RcMaterials,
    concrete_characteristic_strength: f64,
    concrete_safety_factor: f64,
    norm: &dyn NormPlugin,
) -> Result<usize, String> {
    let Some((input, original_reinforcement)) = model.member_verification.get(&member).and_then(|data| data.rc_punching.zip(data.rc_punching_reinforcement))
    else {
        return Ok(0);
    };
    let mut demands = Vec::new();
    for entry in governing(report, member, VerificationKind::RcPunchingReinforced) {
        let axial = axial_for(report, &entry)?.abs();
        demands.push(crate::RcPunchingInput { shear_force: axial, average_compression: (axial / (width * height)).max(0.0), ..input });
    }
    if demands.is_empty() {
        return Ok(0);
    }
    let original_layout = model.member_verification.get(&member).and_then(|data| data.rc_punching_layout);
    let diameter = original_layout.map_or_else(|| model.member_reinforcement(member).shear_at(0.0).stirrup_diameter, |layout| layout.diameter);
    let initial_count = (original_reinforcement.area / (std::f64::consts::PI * diameter.powi(2) / 4.0)).round().max(1.0) as u32;
    let mut layout = original_layout.unwrap_or(crate::RcPunchingStirrupLayout { diameter, count: initial_count });
    let mut reinforcement = original_reinforcement;
    for demand in &demands {
        reinforcement.area = f64::from(layout.count) * std::f64::consts::PI * layout.diameter.powi(2) / 4.0;
        let result =
            crate::redesign_rc_punching_stirrups(demand, &reinforcement, materials, concrete_characteristic_strength, concrete_safety_factor, layout, norm)
                .map_err(|error| member_error(model, member, error.message()))?;
        layout = result.layout;
        reinforcement = result.reinforcement;
    }
    for demand in demands {
        let check = crate::check_rc_punching_reinforced(&demand, &reinforcement, materials, concrete_characteristic_strength, concrete_safety_factor, norm)
            .map_err(|error| member_error(model, member, error.to_string()))?;
        if !check.satisfied {
            return Err(member_error(model, member, crate::RcPunchingDesignError::NoValidLayout.message()));
        }
    }
    if reinforcement == original_reinforcement && original_layout == Some(layout) {
        return Ok(0);
    }
    let design = model.member_verification.entry(member).or_default();
    design.rc_punching_reinforcement = Some(reinforcement);
    design.rc_punching_layout = Some(layout);
    Ok(1)
}

fn redesign_beam_diagonal(
    model: &mut AnalysisModel,
    report: &VerificationReport,
    member: usize,
    width: f64,
    materials: &RcMaterials,
    concrete_tensile_strength: f64,
    norm: &dyn NormPlugin,
) -> Result<usize, String> {
    let Some(input) = model.member_verification.get(&member).and_then(|data| data.rc_diagonal) else { return Ok(0) };
    let original_layout = model.member_verification.get(&member).and_then(|data| data.rc_diagonal_layout);
    let mut demands = Vec::new();
    for entry in governing(report, member, VerificationKind::RcBeamDiagonal) {
        if value(&entry, 2)? < 1.0 {
            continue;
        }
        let station = normalized_station(model, member, entry.station)?;
        let effective_depth = layers(model, member, station).iter().map(|layer| layer.depth).fold(0.0_f64, f64::max);
        demands.push(crate::RcBeamDiagonalInput {
            minimum_shear: value(&entry, 3)?,
            maximum_shear: value(&entry, 4)?,
            concrete_tensile_strength,
            web_width: width,
            effective_depth,
            longitudinal_strength: materials.steel_design_strength,
            ductility_class: model.project.ductility,
            ..input
        });
    }
    if demands.is_empty() {
        return Ok(0);
    }
    let diameter = original_layout.map_or_else(|| model.member_reinforcement(member).shear_at(0.0).stirrup_diameter, |layout| layout.diameter);
    let initial_count = (input.diagonal_area / (std::f64::consts::PI * diameter.powi(2) / 4.0)).round().max(1.0) as u32;
    let mut layout = original_layout.unwrap_or(crate::RcBeamDiagonalBarLayout { diameter, count: initial_count });
    let bar_area = |layout: crate::RcBeamDiagonalBarLayout| f64::from(layout.count) * std::f64::consts::PI * layout.diameter.powi(2) / 4.0;
    for demand in &demands {
        let candidate = crate::RcBeamDiagonalInput { diagonal_area: bar_area(layout), ..*demand };
        let result = crate::redesign_rc_beam_diagonal(&candidate, layout, norm).map_err(|error| member_error(model, member, error.message()))?;
        layout = result.layout;
    }
    let final_area = bar_area(layout);
    for demand in demands {
        let check = crate::check_rc_beam_diagonal(&crate::RcBeamDiagonalInput { diagonal_area: final_area, ..demand }, norm)
            .map_err(|error| member_error(model, member, error.to_string()))?;
        if !check.satisfied {
            return Err(member_error(model, member, crate::RcBeamDiagonalDesignError::NoValidLayout.message()));
        }
    }
    let final_input = crate::RcBeamDiagonalInput { diagonal_area: final_area, ..input };
    if final_input == input && original_layout == Some(layout) {
        return Ok(0);
    }
    let design = model.member_verification.entry(member).or_default();
    design.rc_diagonal = Some(final_input);
    design.rc_diagonal_layout = Some(layout);
    Ok(1)
}

fn redesign_wall_shear(
    model: &mut AnalysisModel,
    report: &VerificationReport,
    member: usize,
    thickness: f64,
    wall_length: f64,
    materials: &RcMaterials,
    concrete_characteristic_strength: f64,
    concrete_safety_factor: f64,
    norm: &dyn NormPlugin,
) -> Result<usize, String> {
    let size = [thickness, wall_length];
    let entries = governing(report, member, VerificationKind::RcWallShear);
    if entries.is_empty() {
        return Ok(0);
    }
    let failed = |model: &AnalysisModel, error: String| member_error(model, member, error);
    let stack = crate::rc_wall_stack(model, member).map_err(|error| failed(model, error.message()))?;
    let mut updated = 0;
    // The horizontal bars of one section raise the vertical ones the others need: the sections are read again until none changes.
    for _ in 0..WALL_ROUNDS {
        let before = updated;
        for entry in &entries {
            let station = normalized_station(model, member, entry.station)?;
            let demand = crate::RcWallSectionDemand {
                station: entry.station,
                moment: value(entry, 5)?,
                axial_compression: value(entry, 4)?,
                shear: value(entry, 0)?.max(f64::EPSILON),
            };
            let read = |model: &AnalysisModel| {
                let input = crate::rc_wall_shear_input(model, &stack, member, size, &demand, norm)?;
                crate::check_rc_wall_shear(&input, materials, concrete_characteristic_strength, concrete_safety_factor, norm).map(|check| (input, check))
            };
            let (input, check) = read(model).map_err(|error| failed(model, error.message()))?;
            if check.horizontal_utilization > 1.0 {
                let mut reinforcement = model.member_reinforcement(member);
                // The horizontal bars alone: the vertical ones follow from them.
                let input = crate::RcWallShearInput { vertical_ratio: 1.0, ..input };
                let original = reinforcement.shear_at(station);
                let result = crate::redesign_rc_wall_stirrups(&input, materials, concrete_characteristic_strength, concrete_safety_factor, &original, norm)
                    .map_err(|error| failed(model, error.message()))?;
                reinforcement.shear = result.reinforcement;
                set_block_spacing(&mut reinforcement, station, result.reinforcement.spacing);
                model.member_reinforcement.insert(member, reinforcement);
                updated += 1;
            }
            let (input, check) = read(model).map_err(|error| failed(model, error.message()))?;
            if check.horizontal_utilization <= 1.0 && check.vertical_utilization > 1.0 {
                let mut reinforcement = model.member_reinforcement(member);
                let mut sections = reinforcement.sections();
                let section_index = section_at(&sections, station);
                let geometry = crate::RcLongitudinalDesignInput {
                    cover: model.member_cover(member, norm).map_err(|refusal| member_error(model, member, refusal.to_string()))?,
                    stirrup_diameter: reinforcement.shear_at(station).stirrup_bar_diameter(),
                    minimum_clear_spacing: minimum_clear_spacing(model, member)?,
                };
                let layers = &sections[section_index].layers;
                let vertical =
                    crate::redesign_rc_wall_vertical(&input, materials, concrete_characteristic_strength, concrete_safety_factor, layers, geometry, norm)
                        .map_err(|error| failed(model, error.message()))?;
                sections[section_index].layers = vertical.reinforcement;
                reinforcement.longitudinal_sections = sections;
                model.member_reinforcement.insert(member, reinforcement);
                updated += 1;
            }
        }
        if updated == before {
            break;
        }
    }
    Ok(updated)
}

fn redesign_wall_sliding(
    model: &mut AnalysisModel,
    report: &VerificationReport,
    member: usize,
    materials: &RcMaterials,
    concrete_characteristic_strength: f64,
    norm: &dyn NormPlugin,
) -> Result<usize, String> {
    let Some(input) = model.member_verification.get(&member).and_then(|data| data.rc_sliding) else { return Ok(0) };
    let original_layout = model.member_verification.get(&member).and_then(|data| data.rc_sliding_layout);
    let diameter = original_layout.map_or_else(|| model.member_reinforcement(member).shear_at(0.0).stirrup_diameter, |layout| layout.diameter);
    let initial_count = (input.inclined_area / (std::f64::consts::PI * diameter.powi(2) / 4.0)).round().max(1.0) as u32;
    let mut layout = original_layout.unwrap_or(crate::RcSlidingBarLayout { diameter, count: initial_count });
    let bar_area = |layout: crate::RcSlidingBarLayout| f64::from(layout.count) * std::f64::consts::PI * layout.diameter.powi(2) / 4.0;
    let entries = governing(report, member, VerificationKind::RcSliding);
    if entries.is_empty() {
        return Ok(0);
    }
    let stack = crate::rc_wall_stack(model, member).map_err(|error| member_error(model, member, error.message()))?;
    let size = dimensions(model, member)?.into();
    let mut demands = Vec::new();
    for entry in entries {
        demands.push(crate::RcSlidingInput {
            axial_compression: value(&entry, 2)?,
            moment: value(&entry, 3)?,
            shear: value(&entry, 4)?,
            ..input.on_wall(stack.height, size)
        });
    }
    let mut holds = true;
    for demand in &demands {
        holds &= crate::check_rc_sliding(demand, materials, concrete_characteristic_strength, norm)
            .map_err(|error| member_error(model, member, error.to_string()))?
            .satisfied;
    }
    if holds {
        return Ok(0);
    }
    for demand in &demands {
        let candidate = crate::RcSlidingInput { inclined_area: bar_area(layout), ..*demand };
        let result = crate::redesign_rc_sliding_inclined(&candidate, materials, concrete_characteristic_strength, layout, norm)
            .map_err(|error| member_error(model, member, error.message()))?;
        layout = result.layout;
    }
    let final_area = bar_area(layout);
    for demand in demands {
        let check = crate::check_rc_sliding(&crate::RcSlidingInput { inclined_area: final_area, ..demand }, materials, concrete_characteristic_strength, norm)
            .map_err(|error| member_error(model, member, error.to_string()))?;
        if !check.satisfied {
            return Err(member_error(model, member, crate::RcSlidingDesignError::NoValidLayout.message()));
        }
    }
    let final_input = crate::RcSlidingInput { inclined_area: final_area, ..input };
    if final_input == input && original_layout == Some(layout) {
        return Ok(0);
    }
    let design = model.member_verification.entry(member).or_default();
    design.rc_sliding = Some(final_input);
    design.rc_sliding_layout = Some(layout);
    Ok(1)
}

fn redesign_wall_confinement(model: &mut AnalysisModel, member: usize, norm: &dyn NormPlugin) -> Result<usize, String> {
    let Some(input) = model.member_verification.get(&member).and_then(|data| data.rc_wall_confinement) else { return Ok(0) };
    let initial = crate::check_rc_wall_confinement(&input, norm).map_err(|error| member_error(model, member, error.message()))?;
    if initial.satisfied {
        return Ok(0);
    }
    let Some(geometry) = model.member_verification.get(&member).and_then(|data| data.rc_confinement_geometry) else {
        return Err(member_error(model, member, tr("geometria del nucleo di confinamento non definita")));
    };
    let result = crate::redesign_rc_wall_confinement(&input, &geometry, norm).map_err(|error| member_error(model, member, error.message()))?;
    let volumetric_ratio = result.geometry.stirrup_area * result.geometry.core_perimeter / (result.geometry.core_area * result.geometry.spacing);
    let mechanical_ratio = volumetric_ratio * input.transverse_strength / input.concrete_design_strength;
    let design = model.member_verification.entry(member).or_default();
    design.rc_confinement_geometry = Some(result.geometry);
    design.rc_wall_confinement = Some(crate::RcWallConfinementInput { mechanical_ratio, ..input });
    Ok(1)
}

fn redesign_torsion(
    model: &mut AnalysisModel,
    report: &VerificationReport,
    member: usize,
    width: f64,
    height: f64,
    materials: &RcMaterials,
    norm: &dyn NormPlugin,
) -> Result<usize, String> {
    let Some(torsion) = model.member_verification.get(&member).and_then(|data| data.rc_torsion) else { return Ok(0) };
    let Some(entry) = governing(report, member, VerificationKind::RcTorsion).into_iter().max_by(|a, b| a.utilization.total_cmp(&b.utilization)) else {
        return Ok(0);
    };
    let demand = value(&entry, 0)?;
    let station = normalized_station(model, member, entry.station)?;
    let mut reinforcement = model.member_reinforcement(member);
    let shear = reinforcement.shear_at(station);
    let result = crate::redesign_rc_torsion_combined(
        &RectangularRcSection { width, height, reinforcement: layers(model, member, station) },
        materials,
        &torsion,
        shear.stirrup_diameter,
        // As is the area of one leg of the perimeter stirrup.
        1,
        demand,
        norm,
    )
    .map_err(|error| member_error(model, member, error.message()))?;
    if result.reinforcement == torsion {
        return Ok(0);
    }
    let combined = crate::combine_shear_and_torsion_stirrups(&shear, &result.reinforcement, result.stirrup_diameter, norm)
        .map_err(|refusal| member_error(model, member, refusal.to_string()))?;
    reinforcement.shear.stirrup_diameter = combined.stirrup_diameter;
    reinforcement.shear.area = combined.area;
    reinforcement.shear.spacing = combined.spacing;
    set_block_spacing(&mut reinforcement, station, combined.spacing);
    model.member_reinforcement.insert(member, reinforcement);
    model.member_verification.entry(member).or_default().rc_torsion = Some(result.reinforcement);
    Ok(1)
}

fn governing(report: &VerificationReport, member: usize, kind: VerificationKind) -> Vec<VerificationEntry> {
    governing_among(report, member, kind, |_| true)
}

fn governing_among(report: &VerificationReport, member: usize, kind: VerificationKind, due: impl Fn(&VerificationEntry) -> bool) -> Vec<VerificationEntry> {
    let mut entries = BTreeMap::new();
    for entry in report.entries.iter().filter(|entry| entry.member == member && entry.kind == kind && due(entry)) {
        let key = entry.station.to_bits();
        if entries.get(&key).is_none_or(|current: &VerificationEntry| entry.utilization > current.utilization) {
            entries.insert(key, entry.clone());
        }
    }
    entries.into_values().collect()
}

fn axial_for(report: &VerificationReport, shear: &VerificationEntry) -> Result<f64, String> {
    report
        .entries
        .iter()
        .find(|entry| {
            entry.member == shear.member
                && entry.kind == VerificationKind::RcFlexure
                && entry.case == shear.case
                && entry.station.to_bits() == shear.station.to_bits()
        })
        .ok_or_else(|| tr("Momento assiale associato al taglio non disponibile").to_string())
        .and_then(|entry| value(entry, 0))
}

fn value(entry: &VerificationEntry, index: usize) -> Result<f64, String> {
    entry.values.get(index).map(|value| value.value).ok_or_else(|| tr("Dato di domanda non disponibile nel report").to_string())
}

fn dimensions(model: &AnalysisModel, member: usize) -> Result<(f64, f64), String> {
    let member_data = &model.members[member];
    crate::SectionShape::rectangle(model, member_data.section).ok_or_else(|| member_error(model, member, tr("sezione rettangolare non valida")))
}

fn layers(model: &AnalysisModel, member: usize, station: f64) -> Vec<RebarLayer> {
    model
        .member_reinforcement(member)
        .layers_at(station)
        .iter()
        .map(|layer| RebarLayer { area: f64::from(layer.count) * std::f64::consts::PI * layer.diameter.powi(2) / 4.0, depth: layer.depth })
        .collect()
}

fn normalized_station(model: &AnalysisModel, member: usize, station: f64) -> Result<f64, String> {
    let data = &model.members[member];
    let length = (model.nodes[data.end].position - model.nodes[data.start].position).len();
    if length.is_finite() && length > 0.0 { Ok(station / length) } else { Err(member_error(model, member, tr("lunghezza nulla"))) }
}

fn section_at(sections: &[crate::RebarSectionData], station: f64) -> usize {
    sections.iter().rposition(|section| section.start <= station).unwrap_or(0)
}

fn set_block_spacing(reinforcement: &mut crate::MemberReinforcementData, station: f64, spacing: f64) {
    if reinforcement.stirrup_blocks.is_empty() {
        return;
    }
    // A block already closer (a critical zone) stays so.
    let index = reinforcement.stirrup_blocks.iter().rposition(|block| block.start <= station).unwrap_or(0);
    let block = &mut reinforcement.stirrup_blocks[index];
    block.spacing = block.spacing.min(spacing);
}

/// The message of a redesign error of a member.
pub fn member_error(model: &AnalysisModel, member: usize, error: impl Into<String>) -> String {
    trf("Asta {member}: {error}", &[("member", &model.members[member].name), ("error", &error.into())]).to_string()
}

/// The checks of every solved load case and of every combination of the model, in one report.
pub fn verify_all(model: &AnalysisModel, solved: &[(usize, crate::Results)], norm: &dyn NormPlugin) -> Result<VerificationReport, crate::AnalysisError> {
    let mut report = VerificationReport::default();
    let mut add = |part: VerificationReport| report.extend_with(part);
    for (case, results) in solved {
        add(crate::verify(model, results, &crate::Settings { load_case: *case, ..crate::Settings::default() }, norm)?);
    }
    for (index, combination) in model.combinations.iter().enumerate() {
        add(crate::verify_combination(model, combination, index, solved, norm)?);
    }
    Ok(report)
}

/// Gives the reinforced-concrete members without reinforcement the code minimum to start from.
///
/// Beams have the least area in tension at the bottom and at the top, columns theirs spread over the two faces across local z, in bars
/// of the diameters that the code starts from; stirrups at the greatest spacing, rounded down. The bars sit at the cover plus the
/// stirrup plus half their diameter from the faces. From the faces of the supports the ends are dissipative zones with closer
/// stirrups, as the ductility class of the project asks.
/// Returns how many members got it; where the code gives no minimum, none does.
pub fn seed_minimum_reinforcement(model: &mut AnalysisModel, norm: &dyn NormPlugin) -> Answer<usize> {
    let mut seeded = Vec::new();
    for member in 0..model.members.len() {
        if model.member_reinforcement.contains_key(&member) {
            continue;
        }
        let data = &model.members[member];
        let Some(material) = model.project.material_data.get(&data.material).filter(|data| data.kind == MaterialKind::ReinforcedConcrete).copied() else {
            continue;
        };
        let Some((width, height)) = crate::SectionShape::rectangle(model, data.section) else { continue };
        let (a, b) = (model.nodes[data.start].position, model.nodes[data.end].position);
        let axis = b - a;
        let column = data.kind == MemberKind::Column || (axis.len() > 0.0 && (axis.z / axis.len()).abs() > 0.95);
        let cover = model.member_cover(member, norm)?;
        let start = norm.starting_bars()?;
        let stirrup = start.stirrup;
        let diameter = if column { start.column_bar } else { start.beam_bar };
        let edge = cover + stirrup + diameter / 2.0;
        let effective = height - edge;
        let bar = std::f64::consts::PI * diameter * diameter / 4.0;
        let fctm = material.concrete_mean_tensile_strength(norm)?;
        let per_face = if column {
            ((norm.least_column_bars(0.0, material.yield_strength, width * height)? / 2.0 / bar).ceil() as u32).max(start.least_bars)
        } else {
            ((norm.least_beam_bars(fctm, material.yield_strength, width, effective)? / bar).ceil() as u32).max(start.least_bars)
        };
        // Only the legs parallel to V count.
        let stirrup_area = f64::from(start.stirrup_legs) * std::f64::consts::PI * stirrup * stirrup / 4.0;
        let spacing = if column { norm.column_stirrup_spacing(diameter)? } else { norm.beam_stirrup_spacing(width, effective, stirrup_area)? };
        let rounded = |spacing: f64, step: f64| ((spacing / step + 1.0e-9).floor() * step).max(step);
        let spacing = rounded(spacing, start.spacing_steps[0]);
        let layer = |depth: f64| crate::RebarLayerData { position: 0.0, depth, diameter, count: per_face };
        let length = axis.len();
        let class = model.project.ductility.id();
        // The zones start at the faces of what the member meets at its ends.
        let faces = match crate::rebar_detail::Frame::of(model, member) {
            Some(frame) => crate::rebar_detail::support_faces(model, member, &frame, norm)?,
            None => [0.0; 2],
        };
        let (zone, close) = if column {
            let clear = length - faces[0] - faces[1];
            (norm.dissipative_column_length(width.max(height), clear)?, norm.dissipative_column_stirrup_spacing(width.min(height), diameter, &class)?)
        } else {
            (norm.dissipative_beam_length(height, &class)?, norm.dissipative_beam_stirrup_spacing(effective, diameter, stirrup, &class)?)
        };
        let close = rounded(close, start.spacing_steps[1]).min(spacing);
        let ends = [(faces[0] + zone) / length, 1.0 - (faces[1] + zone) / length];
        let stirrup_blocks = if length > 0.0 && ends[0] < ends[1] {
            vec![
                crate::StirrupBlock { start: 0.0, spacing: close },
                crate::StirrupBlock { start: ends[0], spacing },
                crate::StirrupBlock { start: ends[1], spacing: close },
            ]
        } else {
            vec![crate::StirrupBlock { start: 0.0, spacing: close }]
        };
        seeded.push((
            member,
            crate::MemberReinforcementData {
                longitudinal: vec![layer(edge), layer(height - edge)],
                shear: crate::RcShearReinforcement {
                    stirrup_diameter: stirrup,
                    area: stirrup_area,
                    spacing,
                    stirrup_legs_x: start.stirrup_legs,
                    stirrup_legs_y: start.stirrup_legs,
                    ..crate::RcShearReinforcement::default()
                },
                stirrup_blocks,
                longitudinal_sections: Vec::new(),
            },
        ));
    }
    let count = seeded.len();
    model.member_reinforcement.extend(seeded);
    // Beam-column joints: closed stirrups through the beams' depth, as close as the column's
    // critical zone.
    for node in 0..model.nodes.len() {
        if model.node_reinforcement.contains_key(&node) {
            continue;
        }
        let meeting: Vec<usize> =
            (0..model.members.len()).filter(|member| model.members[*member].start == node || model.members[*member].end == node).collect();
        let rc = |member: &usize| {
            model.project.material_data.get(&model.members[*member].material).is_some_and(|data| data.kind == MaterialKind::ReinforcedConcrete)
        };
        let vertical = |member: &usize| {
            let data = &model.members[*member];
            let axis = model.nodes[data.end].position - model.nodes[data.start].position;
            data.kind == MemberKind::Column || (axis.len() > 0.0 && (axis.z / axis.len()).abs() > 0.95)
        };
        let Some(column) = meeting.iter().find(|member| rc(member) && vertical(member)).copied() else { continue };
        if !meeting.iter().any(|member| rc(member) && !vertical(member)) {
            continue;
        }
        let Some(reinforcement) = model.member_reinforcement.get(&column) else { continue };
        let spacing = reinforcement.blocks().iter().map(|block| block.spacing).fold(f64::INFINITY, f64::min);
        if !(spacing.is_finite() && spacing > 0.0) {
            continue;
        }
        let start = norm.starting_bars()?;
        let diameter = reinforcement.shear.stirrup_diameter.max(start.stirrup);
        let material = model.members[column].material;
        let [legs_x, legs_y] = [start.stirrup_legs; 2];
        model.node_reinforcement.insert(node, crate::NodeReinforcementData { material, diameter, spacing, legs_x, legs_y });
    }
    Ok(count)
}
