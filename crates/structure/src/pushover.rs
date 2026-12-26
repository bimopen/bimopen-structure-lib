// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Displacement-compatible cantilever pushover from monotone fibre-section response.

use crate::{AnalysisError, AnalysisModel, EntityKind, PDeltaSettings, SectionFibre, UniaxialMaterial, fibre_moment_curvature, solve_p_delta};
use serde::{Deserialize, Serialize};

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FramePushoverSettings {
    pub control_node: usize,
    pub control_dof: usize,
    pub maximum_factor: f64,
    pub steps: usize,
}

impl Default for FramePushoverSettings {
    fn default() -> Self {
        Self { control_node: 0, control_dof: 0, maximum_factor: 0.0, steps: 0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FramePushoverPoint {
    pub factor: f64,
    pub control_displacement: f64,
    pub max_translation: f64,
    pub iterations: usize,
}

pub fn frame_pushover(model: &AnalysisModel, settings: &FramePushoverSettings, p_delta: &PDeltaSettings) -> Result<Vec<FramePushoverPoint>, AnalysisError> {
    if settings.control_node >= model.nodes.len()
        || settings.control_dof >= 6
        || !settings.maximum_factor.is_finite()
        || settings.maximum_factor <= 0.0
        || settings.steps == 0
        || settings.steps > 10_000
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let mut curve = Vec::with_capacity(settings.steps);
    for step in 1..=settings.steps {
        let factor = settings.maximum_factor * step as f64 / settings.steps as f64;
        let mut working = model.clone();
        scale_horizontal_loads(&mut working, p_delta.solver.load_case, factor);
        let result = solve_p_delta(&working, p_delta)?;
        curve.push(FramePushoverPoint {
            factor,
            control_displacement: result.results.displacements[settings.control_node][settings.control_dof],
            max_translation: result.results.max_translation(),
            iterations: result.iterations,
        });
    }
    Ok(curve)
}

/// Pushover load pattern: the gravity loads stay constant and only the horizontal
/// forces of the case grow with the load factor. Self-weight, the vertical (z) components of global loads,
/// local-axis and surface loads, moments, thermal and imposed-strain actions and settlements are kept at
/// their nominal value; the x and y components of global forces are multiplied by `factor`.
fn scale_horizontal_loads(model: &mut AnalysisModel, case: usize, factor: f64) {
    let horizontal = |value: crate::V3| crate::V3::new(value.x * factor, value.y * factor, value.z);
    for load in model.node_loads.iter_mut().filter(|load| load.case == case) {
        load.force = horizontal(load.force);
    }
    for load in model.member_loads.iter_mut().filter(|load| load.case == case) {
        load.global_force_per_length = horizontal(load.global_force_per_length);
        load.global_force_per_length_end = load.global_force_per_length_end.map(horizontal);
        for point in &mut load.global_force_per_length_points {
            point.force = horizontal(point.force);
        }
    }
    for load in model.member_point_loads.iter_mut().filter(|load| load.case == case) {
        load.global_force = horizontal(load.global_force);
    }
    for load in model.shell_edge_loads.iter_mut().filter(|load| load.case == case) {
        load.global_start = horizontal(load.global_start);
        load.global_end = horizontal(load.global_end);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlasticHingeData {
    pub end: usize,
    pub dof: usize,
    pub material: usize,
}

/// Every hinge with its member, in the order of the links of [`plastic_hinge_model`].
pub(crate) fn plastic_hinges(model: &AnalysisModel) -> impl Iterator<Item = (usize, PlasticHingeData)> + '_ {
    let project = &model.project;
    let further = project.member_further_hinges.iter().flat_map(|(member, hinges)| hinges.iter().map(|hinge| (*member, *hinge)));
    project.member_plastic_hinges.iter().map(|(member, hinge)| (*member, *hinge)).chain(further)
}

pub fn plastic_hinge_model(model: &AnalysisModel) -> Result<AnalysisModel, AnalysisError> {
    let mut working = model.clone();
    for (member_index, hinge) in plastic_hinges(model) {
        let member = working.members.get(member_index).ok_or(AnalysisError::InvalidReference { entity: EntityKind::Member, index: member_index })?;
        if hinge.end > 1 || !(3..6).contains(&hinge.dof) {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: member_index });
        }
        let material = model
            .project
            .uniaxial_materials
            .get(hinge.material)
            .ok_or(AnalysisError::InvalidReference { entity: EntityKind::RigidLink, index: member_index })?;
        if material.kind != crate::UniaxialKind::Bilinear {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: member_index });
        }
        let original = if hinge.end == 0 { member.start } else { member.end };
        let mut node = working.nodes[original].clone();
        node.name = format!("{}-H", node.name);
        node.support = crate::Support::FREE;
        node.springs = [0.0; 6];
        node.mass = [0.0; 6];
        let duplicate = working.nodes.len();
        working.nodes.push(node);
        if let Some(level) = working.node_levels.get(&original).copied() {
            working.node_levels.insert(duplicate, level);
        }
        if hinge.end == 0 {
            working.members[member_index].start = duplicate;
        } else {
            working.members[member_index].end = duplicate;
        }
        let mut mask = [true; 6];
        mask[hinge.dof] = false;
        working.rigid_links.push(crate::RigidLink { master: original, slave: duplicate, kind: crate::RigidLinkKind::Partial(mask) });
        working.links.push(crate::LinkElement {
            name: format!("H{}", member_index),
            kind: crate::LinkElementKind::Generic,
            start: original,
            end: duplicate,
            materials: std::array::from_fn(|dof| (dof == hinge.dof).then_some(hinge.material)),
            isolator: false,
        });
    }
    Ok(working)
}

pub fn plastic_pushover(
    model: &AnalysisModel,
    settings: &FramePushoverSettings,
    links: &crate::NonlinearLinkSettings,
) -> Result<Vec<FramePushoverPoint>, AnalysisError> {
    if settings.control_node >= model.nodes.len()
        || settings.control_dof >= 6
        || !settings.maximum_factor.is_finite()
        || settings.maximum_factor <= 0.0
        || settings.steps == 0
        || settings.steps > 10_000
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let hinged = plastic_hinge_model(model)?;
    let mut curve = Vec::with_capacity(settings.steps);
    for step in 1..=settings.steps {
        let factor = settings.maximum_factor * step as f64 / settings.steps as f64;
        let mut working = hinged.clone();
        scale_horizontal_loads(&mut working, links.solver.load_case, factor);
        let result = crate::solve_nonlinear_links(&working, links)?;
        curve.push(FramePushoverPoint {
            factor,
            control_displacement: result.results.displacements[settings.control_node][settings.control_dof],
            max_translation: result.results.max_translation(),
            iterations: result.iterations,
        });
    }
    Ok(curve)
}

pub fn fibre_hinge_material(
    fibres: &[SectionFibre],
    source: &UniaxialMaterial,
    target_axial_tension: f64,
    hinge_length: f64,
    curvatures: &[f64],
) -> Result<UniaxialMaterial, AnalysisError> {
    if !hinge_length.is_finite() || hinge_length <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let response = fibre_moment_curvature(fibres, source, target_axial_tension, curvatures)?;
    let positive = response.into_iter().filter(|point| point.curvature > 0.0 && point.response.moment > 0.0).collect::<Vec<_>>();
    if positive.len() < 3 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let Some(initial) = positive.windows(2).find_map(|pair| {
        let curvature = pair[1].curvature - pair[0].curvature;
        let moment = pair[1].response.moment - pair[0].response.moment;
        (curvature > 0.0 && moment > 0.0).then_some(moment / curvature)
    }) else {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    };
    let pair = &positive[positive.len() - 2..];
    let final_curvature = pair[1].curvature - pair[0].curvature;
    let final_moment = pair[1].response.moment - pair[0].response.moment;
    if final_curvature <= 0.0 || final_moment < 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let post_yield = final_moment / final_curvature;
    let last = positive.last().copied().expect("positive response");
    let yield_curvature = (last.response.moment - post_yield * last.curvature) / (initial - post_yield);
    let yield_moment = initial * yield_curvature;
    let d1 = yield_curvature * hinge_length;
    let d2 = last.curvature * hinge_length;
    if !initial.is_finite()
        || !post_yield.is_finite()
        || post_yield >= initial
        || !yield_curvature.is_finite()
        || yield_curvature <= 0.0
        || yield_curvature >= last.curvature
        || !yield_moment.is_finite()
        || yield_moment <= 0.0
        || d2 <= d1
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    Ok(UniaxialMaterial {
        name: source.name.clone(),
        kind: crate::UniaxialKind::Bilinear,
        yield_deformation: d1,
        yield_force: yield_moment,
        end_deformation: d2,
        end_force: last.response.moment,
        ..Default::default()
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CantileverPushoverPoint {
    pub curvature: f64,
    pub axial_strain: f64,
    pub base_moment: f64,
    pub base_shear: f64,
    pub control_displacement: f64,
    pub elastic_curvature: f64,
    pub plastic_hinge_rotation: f64,
}

pub fn cantilever_pushover(
    fibres: &[SectionFibre],
    material: &UniaxialMaterial,
    target_axial_tension: f64,
    length: f64,
    plastic_hinge_length: f64,
    curvatures: &[f64],
) -> Result<Vec<CantileverPushoverPoint>, AnalysisError> {
    if !length.is_finite()
        || length <= 0.0
        || !plastic_hinge_length.is_finite()
        || plastic_hinge_length <= 0.0
        || plastic_hinge_length > length
        || curvatures.len() < 2
        || curvatures.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let response = fibre_moment_curvature(fibres, material, target_axial_tension, curvatures)?;
    // The chord rotation is theta_y = phi_y L_V / 3 up to yield
    // and theta = theta_y + (phi - phi_y) L_pl (1 - 0.5 L_pl / L_V) beyond it, with phi_y the curvature at which the
    // material first reaches its yield strain. In displacement terms (delta = theta L_V):
    // delta = phi L^2 / 3 for |phi| <= |phi_y|, otherwise delta = phi_y L^2 / 3 + (phi - phi_y) L_pl (L - L_pl / 2).
    let positive_limit = curvatures.last().copied().filter(|value| *value > 0.0);
    let negative_limit = curvatures.first().copied().filter(|value| *value < 0.0);
    let positive_yield = match positive_limit {
        Some(limit) => first_yield_curvature(fibres, material, target_axial_tension, limit)?,
        None => None,
    };
    let negative_yield = match negative_limit {
        Some(limit) => first_yield_curvature(fibres, material, target_axial_tension, limit)?,
        None => None,
    };
    Ok(response
        .into_iter()
        .map(|point| {
            let moment = point.response.moment;
            let yield_curvature = if point.curvature > 0.0 {
                positive_yield
            } else if point.curvature < 0.0 {
                negative_yield
            } else {
                None
            };
            let (elastic_curvature, plastic_curvature) = match yield_curvature {
                Some(yield_curvature) if point.curvature.abs() > yield_curvature.abs() => (yield_curvature, point.curvature - yield_curvature),
                _ => (point.curvature, 0.0),
            };
            let plastic_hinge_rotation = plastic_curvature * plastic_hinge_length;
            let elastic_displacement = elastic_curvature * length * length / 3.0;
            let control_displacement = elastic_displacement + plastic_hinge_rotation * (length - 0.5 * plastic_hinge_length);
            CantileverPushoverPoint {
                curvature: point.curvature,
                axial_strain: point.axial_strain,
                base_moment: moment,
                base_shear: moment / length,
                control_displacement,
                elastic_curvature,
                plastic_hinge_rotation,
            }
        })
        .collect())
}

/// Curvature between 0 and `limit` at which the most strained fibre first reaches the yield strain `d1` of a
/// bilinear material (phi_y with the steel at its yield strain). `None` when the material
/// has no yield point or the section does not yield within `limit`.
fn first_yield_curvature(fibres: &[SectionFibre], material: &UniaxialMaterial, target_axial_tension: f64, limit: f64) -> Result<Option<f64>, AnalysisError> {
    if material.kind != crate::UniaxialKind::Bilinear {
        return Ok(None);
    }
    let peak_strain = |curvature: f64| -> Result<f64, AnalysisError> {
        let point = fibre_moment_curvature(fibres, material, target_axial_tension, &[curvature])?[0];
        Ok(point.response.minimum_strain.abs().max(point.response.maximum_strain.abs()))
    };
    if peak_strain(limit)? < material.yield_deformation {
        return Ok(None);
    }
    if peak_strain(0.0)? >= material.yield_deformation {
        return Ok(Some(0.0));
    }
    let (mut elastic, mut yielded) = (0.0, limit);
    for _ in 0..200 {
        let middle = 0.5 * (elastic + yielded);
        if peak_strain(middle)? < material.yield_deformation {
            elastic = middle;
        } else {
            yielded = middle;
        }
        if (yielded - elastic).abs() <= 1.0e-14 * limit.abs() {
            break;
        }
    }
    Ok(Some(0.5 * (elastic + yielded)))
}
