// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Laws of the plastic hinges of beams and columns from their section; those of masonry are in [`crate::masonry_hinge`].
//!
//! The strengths are those given for the material, taken as means and divided by the confidence factor. Steel members have no
//! law here: the text the others come from gives their yield rotation and refers to another standard for the ultimate one.

use crate::rc_polygon::{RcYield, rc_yield_state};
use crate::seismic_demand::{SeismicIssue, Working, add, with_masses};
use crate::verification::{confidence_factor, rc_bars};
use crate::{
    AnalysisError, AnalysisModel, EntityKind, LoadCombination, MaterialKind, MemberForces, MemberKind, NodeLoad, PlasticHingeData, PolygonRcSection,
    ProfileKind, RcElementImportance, RcMaterials, Results, SectionShape, SeismicDirection, Settings, UniaxialKind, UniaxialMaterial, V3, member_forces_at,
    member_forces_at_combined,
};
use bimopen_structure_norm_api::{ChordRotations, ChordSection, JacketedConcrete, NormPlugin, Refusal, SteelJacketLap};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The hinges of a member whose laws come from its section.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionHinges {
    pub ends: [bool; 2],
    /// Bending about the local y and z axes.
    pub axes: [bool; 2],
    pub seismic_details: bool,
    /// Stirrups that cannot open, as with hooks at 135°: otherwise they do not confine.
    pub hooked_stirrups: bool,
    /// Smooth bars, with hooks at the ends of their laps.
    pub smooth_bars: bool,
    /// Lap of the longitudinal bars from the end section.
    pub lap: Option<f64>,
}

impl Default for SectionHinges {
    fn default() -> Self {
        Self { ends: [true; 2], axes: [true; 2], seismic_details: false, hooked_stirrups: false, smooth_bars: false, lap: None }
    }
}

/// What a member of masonry keeps once an end of it is at its limit rotation: the axial force always, and this share of its shear.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AfterLimit {
    pub share: f64,
    /// Rotation of the chord up to which the share lasts.
    pub rotation: f64,
}

/// Capacities of an end of a member in terms of the rotation of its chord.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChordRotation {
    /// Rotation of the chord for a unit moment in the elastic member, LV/3EI + 1/(G·As·LV): the hinge gives the rest.
    pub flexibility: f64,
    /// LV = M/V, of which θy and θu are.
    pub shear_span: f64,
    /// θy
    pub yielding: f64,
    /// θu at the SLC
    pub ultimate: f64,
    /// None where the curve ends with the hinge.
    pub after: Option<AfterLimit>,
}

/// Why a section gives no law.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HingeRefusal {
    /// Not a beam or a column of reinforced concrete, nor masonry: the text has no complete law.
    Material,
    /// Not a rectangle.
    Shape,
    MissingData,
    /// The hinge would turn about an axis that is not a global one.
    OffAxes,
    /// Bending without shear: LV has no value.
    ShearSpan,
    /// The bars do not yield before the concrete is crushed, or yielding leaves nothing to the ultimate rotation.
    Brittle,
    /// The code gives no limit strains to the concrete.
    Strains,
    /// The code gives no rotations to the chord, or no confinement to read them.
    Rotations,
    /// A wall of masonry has no hinges across its plane.
    OutOfPlane,
    /// The type of the masonry is not given.
    MasonryType,
    /// Nothing says how an existing masonry cracks along the diagonal.
    MasonryCracking,
    /// The data of what holds a spandrel are not complete.
    SpandrelHold,
    /// The mean strengths of a new masonry are not given.
    MasonryMeanStrength,
    /// The bars of a masonry are not all told, or the text has no law for them.
    MasonryReinforcement,
    /// The text has no law for a masonry with a composite.
    MasonryComposite,
    /// The axial force leaves no strength in bending to the masonry.
    AxialForce,
}

/// Why a steel jacket gives nothing to the rotations of the chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum JacketRefusal {
    /// Its data are not complete, are out of the limits of the code, or the code is silent.
    Data,
    /// It does not hold the lap of the bars as the code asks.
    Lap,
}

/// One law: the rotations are those of the hinge.
pub(crate) struct Law {
    pub moment: f64,
    pub chord: ChordRotation,
    /// Whether a steel jacket on the member is left out of it, and by its lap.
    pub jacket_left_out: Option<JacketRefusal>,
}

/// The model with the hinges that its sections give, for the axial forces of `gravity` and the shear spans of uniform
/// horizontal accelerations.
pub(crate) fn with_section_hinges(
    model: &AnalysisModel,
    gravity: &LoadCombination,
    masses: &[(usize, f64)],
    settings: Settings,
    issues: &mut Vec<SeismicIssue>,
    norm: &dyn NormPlugin,
) -> Result<AnalysisModel, AnalysisError> {
    let mut output = model.clone();
    if model.project.member_section_hinges.is_empty() {
        return Ok(output);
    }
    let mut working = Working::new(model.clone(), settings);
    for term in &gravity.terms {
        working.solve(term.case)?;
    }
    let (heavy, weight_case) = with_masses(model, masses);
    let mut pushes = Vec::new();
    for (direction, unit) in [(SeismicDirection::X, V3::new(9.81, 0.0, 0.0)), (SeismicDirection::Y, V3::new(0.0, 9.81, 0.0))] {
        let masses = crate::static_seismic::nodal_weights(&heavy, weight_case, direction).0;
        let loads = masses.into_iter().enumerate().map(|(node, mass)| NodeLoad { case: 0, node, force: unit * mass, moment: V3::ZERO }).collect();
        let case = working.push_case(String::new(), loads);
        working.solve(case)?;
        pushes.push(case);
    }
    for (&member, hinges) in &model.project.member_section_hinges {
        let data = model.members.get(member).ok_or(AnalysisError::InvalidReference { entity: EntityKind::Member, index: member })?;
        let length = (model.nodes[data.end].position - model.nodes[data.start].position).len();
        let axes = crate::solver::member_axes(model, data);
        let pushed_at = |station: f64| {
            let pushed = pushes.iter().map(|case| member_forces_at(&working.model, working.results(*case)?, member, station));
            pushed.collect::<Result<Vec<_>, _>>()
        };
        let greatest = |pushed: &[MemberForces]| pushed.iter().map(|forces| forces.moment_y.abs().max(forces.moment_z.abs())).fold(0.0, f64::max);
        let greatest = greatest(&pushed_at(0.0)?).max(greatest(&pushed_at(length)?));
        // A member loses its shear when the moments go at both its ends.
        let first = output.project.uniaxial_materials.len();
        let mut whole = hinges.ends == [true; 2];
        for end in (0..2).filter(|end| hinges.ends[*end]) {
            let station = end as f64 * length;
            let axial = member_forces_at_combined(&working.model, gravity, &working.solved, member, station)?.axial;
            let pushed = pushed_at(station)?;
            for axis in (0..2).filter(|axis| hinges.axes[*axis]) {
                let bending = |forces: &MemberForces| {
                    if axis == 0 { (forces.moment_y.abs(), forces.shear_z.abs()) } else { (forces.moment_z.abs(), forces.shear_y.abs()) }
                };
                let (moment, shear) = pushed.iter().map(bending).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or_default();
                // Where the earthquake does not bend the section nothing yields.
                if moment <= 1.0e-6 * greatest {
                    continue;
                }
                let turned = axes[axis + 1];
                let along = [turned.x, turned.y, turned.z].map(|value| value.abs() > 0.999);
                let law = match along.iter().position(|along| *along) {
                    Some(global) => section_law(model, member, end, axis, -axial, moment / shear, norm).map(|law| (global + 3, law)),
                    None => Err(HingeRefusal::OffAxes),
                };
                let (dof, (law, two_senses)) = match law {
                    Ok(law) => law,
                    Err(reason) => {
                        whole &= reason == HingeRefusal::OutOfPlane;
                        add(issues, SeismicIssue::HingeNotDerived { member, reason });
                        continue;
                    }
                };
                if crate::pushover::plastic_hinges(model).any(|(other, hinge)| (other, hinge.end, hinge.dof) == (member, end, dof)) {
                    whole = false;
                    continue;
                }
                if two_senses {
                    add(issues, SeismicIssue::HingeWeakerSense { member });
                }
                if let Some(reason) = law.jacket_left_out {
                    add(issues, SeismicIssue::HingeJacketLeftOut { member, reason });
                }
                let elastic = law.moment * law.chord.flexibility;
                output.project.member_further_hinges.entry(member).or_default().push(PlasticHingeData {
                    end,
                    dof,
                    material: output.project.uniaxial_materials.len(),
                });
                output.project.uniaxial_materials.push(UniaxialMaterial {
                    name: format!("{} H{}{}", data.name, end + 1, ["y", "z"][axis]),
                    kind: UniaxialKind::Bilinear,
                    yield_deformation: law.chord.yielding - elastic,
                    yield_force: law.moment,
                    end_deformation: law.chord.ultimate - elastic,
                    end_force: law.moment,
                    chord: Some(law.chord),
                    ..Default::default()
                });
            }
        }
        if !whole {
            output.project.uniaxial_materials[first..].iter_mut().filter_map(|law| law.chord.as_mut()).for_each(|chord| chord.after = None);
        }
    }
    Ok(output)
}

/// The law of a hinge is for one axial force. From this change of My or θu on, at the axial force of a run, it is reported:
/// the text gives no measure, a tenth is a convention of ours.
const AXIAL_CHANGE: f64 = 0.1;

/// The least and the greatest compression, at the targets of the runs, on the hinges that have the law of their section.
/// My and θu go one way with the axial force as long as the bars yield: the runs between the two change them less.
pub(crate) struct AxialForces {
    hinges: Vec<(usize, PlasticHingeData, [f64; 2])>,
}

impl AxialForces {
    pub fn new(model: &AnalysisModel) -> Self {
        let derived = |(member, hinge): &(usize, PlasticHingeData)| {
            model.project.member_section_hinges.contains_key(member) && model.project.uniaxial_materials[hinge.material].chord.is_some()
        };
        let hinges = crate::pushover::plastic_hinges(model).filter(derived);
        Self { hinges: hinges.map(|(member, hinge)| (member, hinge, [f64::INFINITY, f64::NEG_INFINITY])).collect() }
    }

    pub fn read(&mut self, target: &Results) {
        for (member, hinge, [least, greatest]) in &mut self.hinges {
            let forces = &target.members[*member].local_end_forces;
            let compression = if hinge.end == 0 { forces[0] } else { -forces[6] };
            *least = least.min(compression);
            *greatest = greatest.max(compression);
        }
    }

    /// The worst change of each member; a force at which the section gives no law comes first.
    pub fn report(&self, model: &AnalysisModel, issues: &mut Vec<SeismicIssue>, norm: &dyn NormPlugin) {
        let mut worst: BTreeMap<usize, (f64, Option<f64>)> = BTreeMap::new();
        let size = |change: Option<f64>| change.map_or(f64::INFINITY, f64::abs);
        for (member, hinge, range) in &self.hinges {
            let used = &model.project.uniaxial_materials[hinge.material];
            let Some(chord) = used.chord else { continue };
            let axes = crate::solver::member_axes(model, &model.members[*member]);
            let along = |axis: &usize| [axes[axis + 1].x, axes[axis + 1].y, axes[axis + 1].z][hinge.dof - 3].abs() > 0.999;
            let Some(axis) = (0..2).find(along) else { continue };
            for compression in range.iter().copied().filter(|force| force.is_finite()) {
                let change = section_law(model, *member, hinge.end, axis, compression, chord.shear_span, norm).ok().map(|(law, _)| {
                    let changes = [law.moment / used.yield_force - 1.0, law.chord.ultimate / chord.ultimate - 1.0];
                    if changes[0].abs() >= changes[1].abs() { changes[0] } else { changes[1] }
                });
                if size(change) >= AXIAL_CHANGE && worst.get(member).is_none_or(|kept| size(change) > size(kept.1)) {
                    worst.insert(*member, (compression, change));
                }
            }
        }
        issues.extend(worst.into_iter().map(|(member, (compression, change))| SeismicIssue::HingeAxialForce { member, compression, change }));
    }
}

/// The law of an end section bent about a local axis, and whether its two senses differ: the weaker one serves both.
fn section_law(
    model: &AnalysisModel,
    member: usize,
    end: usize,
    axis: usize,
    axial_compression: f64,
    shear_span: f64,
    norm: &dyn NormPlugin,
) -> Result<(Law, bool), HingeRefusal> {
    let data = &model.members[member];
    let material = model.project.material_data.get(&data.material).ok_or(HingeRefusal::MissingData)?;
    if material.kind == MaterialKind::Masonry {
        return crate::masonry_hinge::masonry_law(model, member, axis, axial_compression, shear_span, norm).map(|law| (law, false));
    }
    if material.kind != MaterialKind::ReinforcedConcrete || !matches!(data.kind, MemberKind::Beam | MemberKind::Column) {
        return Err(HingeRefusal::Material);
    }
    let shape = SectionShape::of(model, data.section).filter(|shape| shape.kind == ProfileKind::Rectangle).ok_or(HingeRefusal::Shape)?;
    if !shear_span.is_finite() {
        return Err(HingeRefusal::ShearSpan);
    }
    let reinforcement = model.member_reinforcement(member);
    let (layers, stirrups) = (reinforcement.layers_at(end as f64), reinforcement.shear_at(end as f64));
    let jacketed = crate::concrete_jacket::JacketedColumn::of(model, member, norm).map_err(|_| HingeRefusal::MissingData)?;
    let old_layers = jacketed.as_ref().map(|jacketed| jacketed.old_layers()).unwrap_or_default();
    let every = || layers.iter().chain(old_layers);
    let count: u32 = every().map(|layer| layer.count).sum();
    if count == 0 {
        return Err(HingeRefusal::MissingData);
    }
    let bar_diameter = every().map(|layer| f64::from(layer.count) * layer.diameter).sum::<f64>() / f64::from(count);
    if crate::verification::missing_factor(model, material).is_some() {
        return Err(HingeRefusal::MissingData);
    }
    let design = norm.concrete_design(material.concrete_strength).map_err(|_| HingeRefusal::Strains)?;
    let factor = confidence_factor(model, material);
    let own = RcMaterials {
        concrete_design_strength: material.concrete_strength / factor,
        steel_design_strength: material.yield_strength / factor,
        steel_elastic_modulus: material.rebar_elastic_modulus,
        concrete_yield_strain: design.yield_strain,
        concrete_ultimate_strain: design.ultimate_strain,
        steel_ultimate_strain: design.rebar_ultimate_strain,
    };
    let cover = model.member_cover(member, norm).map_err(|_| HingeRefusal::MissingData)?;
    let materials = jacketed.as_ref().map_or(Ok(own), |jacketed| jacketed.chord_materials(norm)).map_err(|_| HingeRefusal::MissingData)?;
    let mut bars = rc_bars(&shape, &layers, cover + stirrups.stirrup_diameter);
    bars.extend(jacketed.iter().flat_map(|jacketed| jacketed.old_bars()));
    let section = PolygonRcSection { outline: shape.outline.clone(), bars };
    let hinges = model.project.member_section_hinges.get(&member).copied().unwrap_or_default();
    let confinement = crate::rc_detailing_report::confinement(cover, &shape, &layers, &stirrups);
    // Legs in the plane of bending over the width across it.
    let (height, width, legs) =
        if axis == 0 { (shape.height, shape.width, stirrups.stirrup_legs_x) } else { (shape.width, shape.height, stirrups.stirrup_legs_y) };
    let leg_area = std::f64::consts::PI * stirrups.stirrup_diameter.powi(2) / 4.0;
    let transverse_ratio = if confinement.is_some() { f64::from(legs) * leg_area / (width * stirrups.spacing) } else { 0.0 };
    let importance = model.member_verification.get(&member).map(|design| design.importance()).unwrap_or_default();
    let confined = confinement.as_ref().filter(|_| hinges.hooked_stirrups).map(|confinement| confinement.effectiveness(norm));
    let confined = confined.transpose().map_err(|_| HingeRefusal::Rotations)?.unwrap_or(0.0);
    let mut jacket_left_out = None;
    let core = match steel_core(model, member, end, &shape, hinges.lap, norm) {
        // No rule reads a steel jacket over one of concrete.
        Ok(Some(_)) if jacketed.is_some() => {
            jacket_left_out = Some(JacketRefusal::Data);
            None
        }
        Ok(core) => core,
        Err(reason) => {
            jacket_left_out = Some(reason);
            None
        }
    };
    let unread = std::cell::Cell::new(false);
    let sense = |sign: f64, axial_compression: f64| -> Result<(f64, ChordRotations), HingeRefusal> {
        let towards = if axis == 0 { [0.0, sign] } else { [sign, 0.0] };
        let state = rc_yield_state(&section, &materials, axial_compression, towards).map_err(|_| HingeRefusal::MissingData)?;
        let RcYield { curvature, moment, tension_area, compression_area } = state.ok_or(HingeRefusal::Brittle)?;
        let chord = ChordSection {
            shear_span,
            height,
            concrete_area: shape.area,
            axial_compression,
            concrete_strength: materials.concrete_design_strength,
            steel_strength: materials.steel_design_strength,
            stirrup_strength: materials.steel_design_strength,
            tension_area,
            compression_area,
            transverse_ratio,
            confined_share: confined,
            bar_diameter,
            yield_curvature: curvature,
            primary: importance == RcElementImportance::Primary,
            seismic_details: hinges.seismic_details,
            smooth_bars: hinges.smooth_bars,
            lap: hinges.lap,
        };
        let rotations = norm
            .chord_rotations(&chord)
            .map_err(|refusal| if matches!(refusal, Refusal::NotCovered { .. }) { HingeRefusal::Rotations } else { HingeRefusal::MissingData });
        let mut rotations = rotations?;
        if let Some(core) = &core {
            let materials = RcMaterials {
                concrete_design_strength: core.strength,
                concrete_yield_strain: core.yield_strain,
                concrete_ultimate_strain: core.ultimate_strain,
                steel_ultimate_strain: Some(core.rebar_ultimate_strain),
                ..materials
            };
            let ultimate = crate::rc_polygon::rc_ultimate_curvature(&section, &materials, axial_compression, towards);
            let ultimate = ultimate.ok().flatten().and_then(|curvature| norm.chord_rotation_by_curvature(&chord, rotations.yielding, curvature).ok());
            match ultimate {
                // The jacket never takes from the member it is put on.
                Some(ultimate) => rotations.ultimate = rotations.ultimate.max(ultimate),
                None => unread.set(true),
            }
        }
        Ok((moment, rotations))
    };
    let [mut moment, mut yielding, mut ultimate] = [f64::INFINITY; 3];
    let mut differ = false;
    for compression in jacketed.as_ref().map_or_else(|| vec![axial_compression], |jacketed| jacketed.compressions(axial_compression)) {
        let senses = [sense(1.0, compression)?, sense(-1.0, compression)?];
        for (own, rotations) in senses {
            (moment, yielding, ultimate) = (moment.min(own), yielding.min(rotations.yielding), ultimate.min(rotations.ultimate));
        }
        differ |= (senses[0].0 - senses[1].0).abs() > 1.0e-6 * senses[0].0.min(senses[1].0);
    }
    if let Some(rule) = jacketed.map(|jacketed| jacketed.rule) {
        (moment, yielding, ultimate) = (rule.bending * moment, rule.yield_rotation * yielding, rule.ultimate_rotation * ultimate);
    }
    let flexibility = chord_flexibility(model, member, axis, shear_span);
    let elastic = moment * flexibility;
    if !(moment > 0.0 && yielding > elastic && ultimate > yielding) {
        return Err(HingeRefusal::Brittle);
    }
    let jacket_left_out = jacket_left_out.or(unread.get().then_some(JacketRefusal::Data));
    Ok((Law { moment, chord: ChordRotation { flexibility, shear_span, yielding, ultimate, after: None }, jacket_left_out }, differ))
}

/// Of a cantilever of length LV under a unit moment at its foot: it bends about one axis and slides along the other.
pub(crate) fn chord_flexibility(model: &AnalysisModel, member: usize, axis: usize, shear_span: f64) -> f64 {
    let sliding = crate::solver::shear_stiffness(model, member)[1 - axis] * shear_span;
    shear_span / (3.0 * crate::solver::bending_stiffness(model, member)[axis]) + 1.0 / sliding
}

/// The concrete within the steel jacket of a member, if it has one that holds the lap of the bars where there is one.
fn steel_core(
    model: &AnalysisModel,
    member: usize,
    end: usize,
    shape: &SectionShape,
    lap: Option<f64>,
    norm: &dyn NormPlugin,
) -> Result<Option<JacketedConcrete>, JacketRefusal> {
    if !crate::wrapping::has_steel_jacket(model, member) {
        return Ok(None);
    }
    let wrap = crate::wrapping::Wrapping::of(model, member, crate::VerificationLimitState::Collapse, norm).map_err(|_| JacketRefusal::Data)?;
    let Some(wrap) = wrap else { return Ok(None) };
    let Some((concrete, hold)) = wrap.steel_core([shape.width, shape.height]).map_err(|_| JacketRefusal::Data)? else { return Ok(None) };
    if let Some(lap) = lap {
        let hold = hold.ok_or(JacketRefusal::Lap)?;
        let column_base = model.members[member].kind == MemberKind::Column && crate::rc_detailing_report::column_foot(model, member) == Some(end);
        let held = SteelJacketLap { lap, jacket_length: hold.length, bolt_rows: hold.bolt_rows.clone(), column_base };
        if !matches!(norm.steel_jacket_holds_lap(&held), Ok(true)) {
            return Err(JacketRefusal::Lap);
        }
    }
    Ok(Some(concrete))
}
