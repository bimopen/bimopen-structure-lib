// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The reinforcement limits and the confinement of the code in the verification report.

use crate::i18n::trf;
use crate::rebar_detail::{Frame, is_column, support_faces};
use crate::verification::{confidence_factor, push_entry, rc_bars, rc_materials, value};
use crate::{
    AnalysisError, AnalysisModel, MaterialData, MaterialKind, MemberForces, MemberKind, PolygonRcSection, ProfileKind, RcConfinedCore, RcConfinement,
    RcConfinementDuctilityInput, RcElementImportance, RcMaterials, RebarLayerData, SectionShape, Support, UnverifiedReason, VerificationCase, VerificationKind,
    VerificationLimitState, VerificationReport,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_api::{
    RcBars, RcBeamDetailingInput, RcBeamJoint, RcColumnDetailingInput, RcDetailCheck, RcDetailRule, RcSeismicZone, RcStirrups, RcWallDetailingInput,
};

/// Shown for a rule whose object is absent altogether: its ratio has no bound.
const GREATEST_UTILIZATION: f64 = 1.0e3;

/// The section being checked.
pub(crate) struct Place<'a> {
    pub model: &'a AnalysisModel,
    pub member: usize,
    pub case: VerificationCase,
    pub limit_state: VerificationLimitState,
    pub station: f64,
}

impl Place<'_> {
    /// One entry for each rule that is not met, or for the nearest to its limit when all are.
    fn push(&self, report: &mut VerificationReport, checks: &[RcDetailCheck]) {
        let mut shown: Vec<_> = checks.iter().filter(|check| !check.satisfied).collect();
        if shown.is_empty() {
            shown.extend(checks.iter().max_by(|a, b| a.utilization.total_cmp(&b.utilization)));
        }
        for check in shown {
            self.push_one(report, VerificationKind::RcDetailing, check);
        }
    }

    pub(crate) fn push_one(&self, report: &mut VerificationReport, kind: VerificationKind, check: &RcDetailCheck) {
        let finite = |number: f64| if number.is_finite() { number } else { 0.0 };
        push_entry(
            report,
            self.member,
            self.case,
            self.limit_state,
            self.station,
            kind,
            check.utilization.min(GREATEST_UTILIZATION),
            check.satisfied,
            trf("Dettagli di armatura: {rule}", &[("rule", &check.clause.text)]),
            vec![value("Presente [SI]", finite(check.provided)), value("Limite [SI]", finite(check.limit))],
        );
    }

    fn unverified(&self, report: &mut VerificationReport, kind: VerificationKind, reason: UnverifiedReason) {
        report.cannot_verify(self.member, self.case, self.limit_state, kind, reason);
    }
}

/// Distances between consecutive tied bars along a side with `bars` even bars and `legs` stirrup legs across it, spread as
/// evenly as the bars allow.
fn tied_distances(side: f64, bars: u32, legs: u32) -> Vec<f64> {
    let gaps = bars.saturating_sub(1);
    let ties = legs.min(bars).saturating_sub(1);
    if ties == 0 {
        return vec![side];
    }
    (0..ties).map(|index| f64::from(gaps / ties + u32::from(index < gaps % ties)) * side / f64::from(gaps)).collect()
}

/// The rules of the bars and stirrups of one section of a beam, a column or a wall.
pub(crate) fn verify_rc_detailing(place: &Place, forces: MemberForces, report: &mut VerificationReport, norm: &dyn NormPlugin) -> Result<(), AnalysisError> {
    let (model, member) = (place.model, place.member);
    let data = &model.members[member];
    let Some(material) = model.project.material_data.get(&data.material) else { return Ok(()) };
    let Some(frame) = Frame::of(model, member) else { return Ok(()) };
    if !matches!(data.kind, MemberKind::Beam | MemberKind::Column | MemberKind::Wall) {
        return Ok(());
    }
    let Some(shape) = SectionShape::of(model, data.section) else {
        place.unverified(report, VerificationKind::RcDetailing, UnverifiedReason::UnknownShape);
        return Ok(());
    };
    if shape.kind != ProfileKind::Rectangle && (data.kind != MemberKind::Column || shape.kind != ProfileKind::Circle) {
        place.unverified(report, VerificationKind::RcDetailing, UnverifiedReason::ShapeNotCovered);
        return Ok(());
    }
    let materials = rc_materials(model, material, norm)?;
    match data.kind {
        MemberKind::Wall => verify_wall(place, &shape, &materials, forces, report, norm),
        MemberKind::Column => verify_column(place, &frame, &shape, &materials, forces, report, norm),
        _ => verify_beam(place, &frame, &shape, material, &materials, forces, report, norm),
    }
}

fn bars_of<'a>(layers: impl Iterator<Item = &'a RebarLayerData>) -> Vec<RcBars> {
    layers.map(|layer| RcBars { count: layer.count, diameter: layer.diameter }).collect()
}

fn stirrups_at(model: &AnalysisModel, member: usize, fraction: f64) -> RcStirrups {
    let shear = model.member_reinforcement(member).shear_at(fraction);
    RcStirrups { area: shear.area, spacing: shear.spacing, diameter: shear.stirrup_diameter }
}

/// The nodes of a member and, for each, the distance of the section from the face of what it meets there.
fn ends(place: &Place, frame: &Frame, faces: [f64; 2]) -> [(usize, f64); 2] {
    let data = &place.model.members[place.member];
    [(data.start, place.station - faces[0]), (data.end, frame.length - place.station - faces[1])]
}

fn verify_beam(
    place: &Place,
    frame: &Frame,
    shape: &SectionShape,
    material: &MaterialData,
    materials: &RcMaterials,
    forces: MemberForces,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let (model, member) = (place.model, place.member);
    let layers = model.member_reinforcement(member).layers_at(place.station / frame.length);
    let top_in_tension = forces.moment_y < 0.0;
    let depth = |layer: &RebarLayerData| if top_in_tension { shape.height - layer.depth } else { layer.depth };
    let effective_depth = layers.iter().map(depth).fold(0.0, f64::max);
    if effective_depth <= 0.0 || effective_depth >= shape.height {
        place.unverified(report, VerificationKind::RcDetailing, UnverifiedReason::MissingData);
        return Ok(());
    }
    let class = model.project.ductility.id();
    let zone = norm.dissipative_beam_length(shape.height, &class)? + 1.0e-9;
    let faces = support_faces(model, member, frame, norm)?;
    let mut ends = ends(place, frame, faces);
    ends.sort_by(|a, b| a.1.total_cmp(&b.1));
    let joints = ends.map(|(node, distance)| beam_joint(model, member, frame, node).map(|joint| (joint, distance)));
    let near = joints.iter().flatten().find(|(_, distance)| *distance <= zone).map(|(joint, _)| *joint);
    // Wider than deep: as flat beams are.
    let flat = shape.width > shape.height;
    let stations = crate::stirrup_positions(model, member, norm)?;
    let first_stirrup = near.and_then(|_| stations.first().zip(stations.last()).map(|(first, last)| (first - faces[0]).max(frame.length - faces[1] - last)));
    let factor = confidence_factor(model, material);
    let input = RcBeamDetailingInput {
        width: shape.width,
        height: shape.height,
        tension_width: shape.width,
        effective_depth,
        concrete_area: shape.area,
        concrete_tensile_strength: material.concrete_mean_tensile_strength(norm)? / factor,
        steel_yield_strength: material.yield_strength / factor,
        top: bars_of(layers.iter().filter(|layer| layer.depth < 0.5 * shape.height)),
        bottom: bars_of(layers.iter().filter(|layer| layer.depth >= 0.5 * shape.height)),
        top_in_tension,
        // The bending check counts every bar of the section.
        compression_bars_counted: true,
        stirrups: stirrups_at(model, member, place.station / frame.length),
        seismic: (!model.project.non_dissipative).then_some(RcSeismicZone { ductility_class: class.clone(), dissipative_zone: near.is_some() }),
        steel_design_strength: materials.steel_design_strength,
        flat,
        joint: near.or_else(|| joints.iter().flatten().next().filter(|_| flat).map(|(joint, _)| *joint)),
        first_stirrup,
    };
    if input.concrete_tensile_strength <= 0.0 || !norm.beam_detailing_missing(&input)?.is_empty() {
        place.unverified(report, VerificationKind::RcDetailing, UnverifiedReason::MissingData);
    }
    if input.concrete_tensile_strength > 0.0 {
        place.push(report, &crate::check_rc_beam_detailing(&input, norm)?);
    }
    Ok(())
}

/// The concrete column or wall a beam meets at a node. Its compression is left out, which makes the limit on the bars through the joint stricter.
fn beam_joint(model: &AnalysisModel, member: usize, frame: &Frame, node: usize) -> Option<RcBeamJoint> {
    let concrete =
        |index: usize| model.project.material_data.get(&model.members[index].material).is_some_and(|data| data.kind == MaterialKind::ReinforcedConcrete);
    let others: Vec<_> = (0..model.members.len())
        .filter(|index| *index != member && [model.members[*index].start, model.members[*index].end].contains(&node) && concrete(*index))
        .filter_map(|index| Some((index, Frame::of(model, index)?)))
        .collect();
    let (column, axes) = others.iter().find(|(index, axes)| is_column(model, *index, axes))?;
    let shape = SectionShape::of(model, model.members[*column].section)?;
    let extent = |direction: crate::V3| direction.dot(axes.y).abs() * shape.width + direction.dot(axes.z).abs() * shape.height;
    let interior = others.iter().any(|(index, axes)| !is_column(model, *index, axes) && axes.x.dot(frame.x).abs() > 0.9);
    Some(RcBeamJoint { column_width: extent(frame.y), column_depth: extent(frame.x), normalized_axial: 0.0, interior })
}

/// Which end of a column is its foot at the base of the building: the lower one, on a support or a foundation and with no
/// column or wall under it. A column that starts from a beam has none.
pub(crate) fn column_foot(model: &AnalysisModel, member: usize) -> Option<usize> {
    let data = &model.members[member];
    let height = |node: usize| model.nodes[node].position.z;
    let (which, foot) = if height(data.start) <= height(data.end) { (0, data.start) } else { (1, data.end) };
    let stands_on_another = (0..model.members.len()).any(|other| {
        let below = &model.members[other];
        other != member
            && [below.start, below.end].contains(&foot)
            && Frame::of(model, other).is_some_and(|axes| is_column(model, other, &axes))
            && height(below.start).min(height(below.end)) < height(foot)
    });
    (grounded(model, foot) && !stands_on_another).then_some(which)
}

/// A node on a support or on a foundation.
pub(crate) fn grounded(model: &AnalysisModel, node: usize) -> bool {
    model.nodes[node].support != Support::FREE
        || model.node_foundations.contains_key(&node)
        || model.members.iter().any(|other| matches!(other.kind, MemberKind::Foundation | MemberKind::Pile) && [other.start, other.end].contains(&node))
}

/// The core of a section within its stirrups; `None` without stirrups.
pub(crate) fn confinement(cover: f64, shape: &SectionShape, layers: &[RebarLayerData], shear: &crate::RcShearReinforcement) -> Option<RcConfinement> {
    let inset = 2.0 * cover + shear.stirrup_diameter;
    let sides = [shape.width - inset, shape.height - inset];
    let confined = shear.stirrup_diameter > 0.0 && shear.spacing > 0.0 && sides.iter().all(|side| *side > 0.0);
    confined.then(|| {
        let core = if shape.kind == ProfileKind::Circle {
            RcConfinedCore::Circular { diameter: sides[0], spiral: false }
        } else {
            let end_bars = [layers.first(), layers.last()].into_iter().flatten().map(|layer| layer.count).min().unwrap_or(0);
            let flank_bars = layers.iter().filter(|layer| layer.count >= 2).count() as u32;
            // The legs along the height tie the bars of the two end rows, those along the width the bars of the flanks.
            let half = [tied_distances(sides[0], end_bars, shear.stirrup_legs_x), tied_distances(sides[1], flank_bars, shear.stirrup_legs_y)].concat();
            RcConfinedCore::Rectangular { sides, legs: [shear.stirrup_legs_y, shear.stirrup_legs_x], tied_distances: half.repeat(2) }
        };
        RcConfinement { core, stirrup_diameter: shear.stirrup_diameter, spacing: shear.spacing }
    })
}

fn verify_column(
    place: &Place,
    frame: &Frame,
    shape: &SectionShape,
    materials: &RcMaterials,
    forces: MemberForces,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let (model, member) = (place.model, place.member);
    let reinforcement = model.member_reinforcement(member);
    let fraction = place.station / frame.length;
    let (layers, shear) = (reinforcement.layers_at(fraction), reinforcement.shear_at(fraction));
    let cover = model.member_cover(member, norm)?;
    let bars = rc_bars(shape, &layers, cover + shear.stirrup_diameter.max(0.0));
    let Some(bar_spacing) = crate::rc_greatest_bar_spacing(&bars) else {
        place.unverified(report, VerificationKind::RcDetailing, UnverifiedReason::MissingData);
        return Ok(());
    };
    let class = model.project.ductility.id();
    let faces = support_faces(model, member, frame, norm)?;
    let ends = ends(place, frame, faces);
    let clear_height = frame.length - faces[0] - faces[1];
    let zone = norm.dissipative_column_length(shape.width.max(shape.height), clear_height)? + 1.0e-9;
    let dissipative = !model.project.non_dissipative && ends.iter().any(|(_, distance)| *distance <= zone);
    let importance = model.member_verification.get(&member).map(|design| design.importance()).unwrap_or_default();
    let primary = importance == RcElementImportance::Primary;
    let base_zone = dissipative && column_foot(model, member).is_some_and(|foot| ends[foot].1 <= zone);

    let confinement = confinement(cover, shape, &layers, &shear);
    let ratio = |confinement: &RcConfinement| confinement.mechanical_ratio(materials.steel_design_strength, materials.concrete_design_strength);
    let input = RcColumnDetailingInput {
        least_side: shape.width.min(shape.height),
        concrete_area: shape.area,
        axial_compression: -forces.axial,
        longitudinal_design_strength: materials.steel_design_strength,
        stirrup_design_strength: materials.steel_design_strength,
        bars: bars_of(layers.iter()),
        bar_spacing,
        tied_bar_spacing: confinement.as_ref().map(|confinement| match &confinement.core {
            RcConfinedCore::Rectangular { tied_distances, .. } => tied_distances.iter().copied().fold(0.0, f64::max),
            // A hoop holds every bar.
            RcConfinedCore::Circular { .. } => bar_spacing,
        }),
        confinement_ratio: confinement.as_ref().map(ratio),
        stirrups: stirrups_at(model, member, fraction),
        seismic: (!model.project.non_dissipative).then_some(RcSeismicZone { ductility_class: class.clone(), dissipative_zone: dissipative }),
        primary,
        base_zone,
    };
    if !norm.column_detailing_missing(&input)?.is_empty() {
        place.unverified(report, VerificationKind::RcDetailing, UnverifiedReason::MissingData);
    }
    place.push(report, &crate::check_rc_column_detailing(&input, norm)?);

    // The base of the primary columns, both ends of the secondary ones.
    if !(base_zone || dissipative && !primary) {
        return Ok(());
    }
    let kind = VerificationKind::RcConfinementDuctility;
    let project = &model.project;
    let (Some(confinement), Some(_), Some(_)) = (confinement, project.fundamental_period, project.characteristic_period) else {
        place.unverified(report, kind, UnverifiedReason::MissingData);
        return Ok(());
    };
    // μφ with the whole q: MEd/MRd reduces it for walls alone.
    let input_of_demand = match crate::rc_wall_ductility_input(model, 1.0, 1.0, norm) {
        Err(error @ AnalysisError::Norm { .. }) => {
            place.unverified(report, kind, UnverifiedReason::refused(&model.members[member].name, &error));
            return Ok(());
        }
        demand => demand?,
    };
    let demand = crate::check_rc_wall_ductility(&input_of_demand, norm);
    let Some(demand) = report.answered((Some(member), None, model.members[member].name.as_str()), place.case, place.limit_state, kind, demand)? else {
        return Ok(());
    };
    let answer = crate::check_rc_confinement_ductility(
        &RcConfinementDuctilityInput {
            confinement,
            gross_width: input.least_side,
            curvature_demand: demand.curvature_demand,
            normalized_axial: input.axial_compression / (shape.area * materials.concrete_design_strength),
            web_mechanical_ratio: None,
            yield_strain: materials.steel_design_strength / materials.steel_elastic_modulus,
            stirrup_strength: materials.steel_design_strength,
            concrete_strength: materials.concrete_design_strength,
        },
        norm,
    );
    let Some(check) = report.answered((Some(member), None, model.members[member].name.as_str()), place.case, place.limit_state, kind, answer)? else {
        return Ok(());
    };
    if check.satisfied {
        place.push_one(report, kind, &check);
    } else {
        place.unverified(report, kind, UnverifiedReason::DuctilityCheckDue);
    }
    Ok(())
}

/// The rules bind the walls of dissipative structures; the others have none.
fn verify_wall(
    place: &Place,
    shape: &SectionShape,
    materials: &RcMaterials,
    forces: MemberForces,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let (model, member) = (place.model, place.member);
    if model.project.non_dissipative {
        return Ok(());
    }
    let Ok(stack) = crate::rc_wall_stack(model, member) else {
        place.unverified(report, VerificationKind::RcDetailing, UnverifiedReason::WallNotFollowed);
        return Ok(());
    };
    let data = &model.members[member];
    let fraction = place.station / (model.nodes[data.end].position - model.nodes[data.start].position).len();
    let reinforcement = model.member_reinforcement(member);
    let mut layers = reinforcement.layers_at(fraction);
    layers.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    let horizontal = reinforcement.shear_at(fraction);
    let edge = norm.wall_edge_length(shape.height, shape.width)?;
    let web: Vec<_> = layers.iter().filter(|layer| layer.depth > edge && layer.depth < shape.height - edge).copied().collect();
    let counted = if web.is_empty() { &layers } else { &web };
    let spacing = layers.windows(2).map(|pair| pair[1].depth - pair[0].depth).fold(0.0, f64::max);
    let least = counted.iter().map(|layer| layer.diameter).fold(f64::INFINITY, f64::min);
    let greatest = counted.iter().map(|layer| layer.diameter).fold(0.0, f64::max);
    if spacing <= 0.0 || horizontal.spacing <= 0.0 || horizontal.stirrup_diameter <= 0.0 {
        place.unverified(report, VerificationKind::RcDetailing, UnverifiedReason::MissingData);
        return Ok(());
    }
    // The strain passes 0.2% when the section held at that strain does not carry the moment.
    let section = PolygonRcSection { outline: shape.outline.clone(), bars: rc_bars(shape, &layers, 0.0) };
    let held = RcMaterials { concrete_ultimate_strain: materials.concrete_yield_strain, ..*materials };
    let towards = [0.0, if forces.moment_y < 0.0 { -1.0 } else { 1.0 }];
    let compressed_beyond_two_per_mille = forces.moment_y.abs() > crate::rc_moment_capacity(&section, &held, -forces.axial, towards)?;
    let nodes: Vec<usize> = stack.members.iter().flat_map(|index| [model.members[*index].start, model.members[*index].end]).collect();
    let inclined_coupling_bars = model.members.iter().enumerate().any(|(index, beam)| {
        beam.kind == MemberKind::Beam
            && (nodes.contains(&beam.start) || nodes.contains(&beam.end))
            && model.member_verification.get(&index).is_some_and(|design| design.rc_diagonal.is_some())
    });
    let design = model.member_verification.get(&member);
    let ties = design.and_then(|design| design.rc_wall_ties);
    let level = design.and_then(|design| design.rc_wall_thickest_level_bar).unwrap_or(horizontal.stirrup_diameter);
    let input = RcWallDetailingInput {
        thickness: shape.width,
        storey_clear_height: stack.storey_height,
        inclined_coupling_bars,
        compressed_beyond_two_per_mille,
        vertical_diameter: least,
        vertical_spacing: spacing,
        horizontal_diameter: horizontal.stirrup_diameter,
        horizontal_spacing: horizontal.spacing,
        faces: counted.iter().map(|layer| layer.count).min().unwrap_or(0).min(horizontal.stirrup_legs_x),
        ties_per_square_metre: ties.unwrap_or_else(|| f64::from(horizontal.stirrup_legs_y) / (shape.height * horizontal.spacing)),
    };
    // The least bars give the ratio, the thickest one the limit on the diameter.
    let thickest = crate::check_rc_wall_detailing(&RcWallDetailingInput { vertical_diameter: greatest, horizontal_diameter: level, ..input }, norm)?;
    let diameter = |check: &RcDetailCheck| check.rule == RcDetailRule::SeismicWallBarDiameter;
    let mut checks = crate::check_rc_wall_detailing(&input, norm)?;
    checks.retain(|check| !diameter(check));
    checks.extend(thickest.into_iter().filter(diameter));
    place.push(report, &checks);
    Ok(())
}
