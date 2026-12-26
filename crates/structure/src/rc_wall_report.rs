// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The wall checks of the verification report, with the demands of the whole wall the member is part of.

use crate::i18n::{tr, trf};
use crate::rc_wall_model::TOLERANCE;
use crate::verification::{confidence_factor, control_stations, dominant_moment, missing, push_entry, rc_bars, rc_layers, rc_materials, value};
use crate::{
    AnalysisError, AnalysisModel, MaterialKind, MemberForces, MemberKind, PolygonBar, PolygonRcSection, RcDuctilityClass, RcWallKind, RcWallSectionDemand,
    RcWallStack, SectionShape, UnverifiedReason, VerificationCase, VerificationKind, VerificationLimitState, VerificationNote, VerificationReport,
};
use bimopen_structure_norm_api::{Answer, CapacityProtected, ChoiceId, NormPlugin};

/// αs beyond this is bending alone: the branch for αs ≥ 2 holds whatever its value.
const GREATEST_SHEAR_RATIO: f64 = 1.0e6;

/// The bars as the bending check of the report places them.
pub(crate) fn section_bars(model: &AnalysisModel, member: usize, shape: &SectionShape, fraction: f64, norm: &dyn NormPlugin) -> Answer<Vec<PolygonBar>> {
    let reinforcement = model.member_reinforcement(member);
    let edge = model.member_cover(member, norm)? + reinforcement.shear_at(fraction).stirrup_diameter.max(0.0);
    Ok(rc_bars(shape, &reinforcement.layers_at(fraction), edge))
}

/// The analysis along a whole wall, foundation to top.
pub(crate) struct WallDemand {
    stack: RcWallStack,
    /// Thickness and length lw.
    size: [f64; 2],
    /// Height above the base and forces, from the base up.
    sections: Vec<(f64, MemberForces)>,
    /// Moment capacity at the base under the axial force there.
    base_capacity: f64,
    /// Greatest moment along the member itself.
    member_moment: f64,
}

/// Reads the demand of the wall `member` belongs to; the reason when the wall cannot be checked, `None` for other members.
pub(crate) fn wall_demand<F>(
    model: &AnalysisModel,
    member: usize,
    forces_at: &mut F,
    norm: &dyn NormPlugin,
) -> Result<Option<Result<WallDemand, UnverifiedReason>>, AnalysisError>
where
    F: FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
{
    let data = &model.members[member];
    let concrete = |index: usize| model.project.material_data.get(&model.members[index].material).filter(|data| data.kind == MaterialKind::ReinforcedConcrete);
    if data.kind != MemberKind::Wall || concrete(member).is_none() {
        return Ok(None);
    }
    let Some(shape) = SectionShape::of(model, data.section) else { return Ok(Some(Err(UnverifiedReason::UnknownShape))) };
    // The bars are laid along the height of the section: that is the length of the wall.
    if shape.kind != crate::ProfileKind::Rectangle || shape.width > shape.height {
        return Ok(Some(Err(UnverifiedReason::ShapeNotCovered)));
    }
    let Ok(stack) = crate::rc_wall_stack(model, member) else { return Ok(Some(Err(UnverifiedReason::WallNotFollowed))) };
    let length = |index: usize| (model.nodes[model.members[index].end].position - model.nodes[model.members[index].start].position).len();
    let mut sections = Vec::new();
    let mut member_moment: f64 = 0.0;
    for &index in &stack.members {
        let mut own = Vec::new();
        for station in control_stations(model, index, length(index)) {
            let forces = forces_at(index, station)?;
            if index == member && dominant_moment(forces).abs() > member_moment.abs() {
                member_moment = dominant_moment(forces);
            }
            own.push((stack.height_at(model, index, station)?, forces));
        }
        own.sort_by(|a, b| a.0.total_cmp(&b.0));
        sections.extend(own);
    }
    let base = stack.members[0];
    let (Some(base_shape), Some(base_material)) = (SectionShape::of(model, model.members[base].section), concrete(base)) else {
        return Ok(Some(Err(UnverifiedReason::UnknownShape)));
    };
    let foot = if stack.height_at(model, base, 0.0)?.abs() <= TOLERANCE { 0.0 } else { 1.0 };
    let bars = section_bars(model, base, &base_shape, foot, norm)?;
    let base_forces = sections[0].1;
    let base_capacity = crate::rc_moment_capacity(
        &PolygonRcSection { outline: base_shape.outline, bars },
        &rc_materials(model, base_material, norm)?,
        -base_forces.axial,
        [0.0, if base_forces.moment_y < 0.0 { -1.0 } else { 1.0 }],
    )?;
    Ok(Some(Ok(WallDemand { stack, size: [shape.width, shape.height], sections, base_capacity, member_moment })))
}

impl WallDemand {
    /// Whether a section of `member` is in the zone at the base that dissipates.
    pub(crate) fn dissipates(&self, model: &AnalysisModel, member: usize, station: f64, norm: &dyn NormPlugin) -> Result<bool, AnalysisError> {
        self.stack.in_dissipative_zone(model, self.size[1], self.stack.height_at(model, member, station)?, norm)
    }

    /// The greatest αs in the storey of a section, with the shear already amplified.
    fn storey_shear_ratio(&self, model: &AnalysisModel, member: usize, height: f64, amplification: f64) -> Result<f64, AnalysisError> {
        let data = &model.members[member];
        let (start, end) = (model.nodes[data.start].position.z - self.stack.base, model.nodes[data.end].position.z - self.stack.base);
        let (mut low, mut high) = (start.min(end), start.max(end));
        if self.stack.storey_count > 0 {
            // A joint belongs to the storey of its member.
            let inside = height.clamp(low + 0.25 * (high - low), high - 0.25 * (high - low));
            let limits = || model.levels.iter().map(|level| level.height - self.stack.base).chain([0.0, self.stack.height]);
            low = limits().filter(|limit| *limit <= inside).fold(0.0, f64::max);
            high = limits().filter(|limit| *limit > inside).fold(self.stack.height, f64::min);
        }
        let storey = || self.sections.iter().filter(|(at, _)| *at >= low - TOLERANCE && *at <= high + TOLERANCE).map(|(_, forces)| forces);
        // A section whose shear is only rounding says nothing on the ratio.
        let least = 1.0e-6 * storey().map(|forces| forces.shear_z.abs()).fold(0.0, f64::max);
        Ok(storey()
            .filter(|forces| forces.shear_z.abs() > least)
            .map(|forces| forces.moment_y.abs() / (amplification * forces.shear_z.abs() * self.size[1]))
            .fold(0.0, f64::max)
            .min(GREATEST_SHEAR_RATIO))
    }
}

/// What the code makes of the analysis at one section of a wall.
struct SectionDemand {
    /// Above the base.
    height: f64,
    /// Of the analysis.
    base_moment: f64,
    shear: crate::RcWallShearDemand,
    /// Without sign, no less than that of the analysis.
    moment: f64,
    critical_region: bool,
    /// An axial force that gravity gives has to be added in both senses.
    dynamic_axial: bool,
}

impl SectionDemand {
    fn of(
        model: &AnalysisModel,
        member: usize,
        station: f64,
        forces: MemberForces,
        wall: &WallDemand,
        kind: RcWallKind,
        norm: &dyn NormPlugin,
    ) -> Result<Self, AnalysisError> {
        let wall_length = wall.size[1];
        let height = wall.stack.height_at(model, member, station)?;
        let base_moment = wall.sections[0].1.moment_y;
        let shear = crate::rc_wall_design_shear(model, &wall.stack, kind, wall_length, forces.shear_z, base_moment, wall.base_capacity, norm)?;
        let mut moment = forces.moment_y.abs();
        if kind == RcWallKind::Dissipative {
            let diagram: Vec<_> = wall.sections.iter().map(|(height, forces)| (*height, forces.moment_y)).collect();
            moment = moment.max(wall.stack.bending_demand(wall_length, &diagram, height, norm)?);
        }
        Ok(Self {
            height,
            base_moment,
            shear,
            moment,
            critical_region: wall.stack.in_dissipative_zone(model, wall_length, height, norm)?,
            dynamic_axial: crate::rc_wall_axial_demands(model, kind, 0.0, 1.0, norm)?.len() > 1,
        })
    }
}

/// The checks that the data of a wall ask for, its shear and its bending always.
pub(crate) fn wall_checks(design: &crate::MemberVerificationData) -> impl Iterator<Item = VerificationKind> + use<> {
    let due = [
        (true, VerificationKind::RcWallShear),
        (design.rc_wall_redistribution.is_some(), VerificationKind::RcWallRedistribution),
        (design.rc_wall_ductility.is_some(), VerificationKind::RcWallDuctility),
        (design.rc_wall_curvature.is_some(), VerificationKind::RcWallCurvature),
        (design.rc_wall_confinement.is_some(), VerificationKind::RcWallConfinement),
        (design.rc_wall_compression.is_some(), VerificationKind::RcWallCompression),
        (design.rc_sliding.is_some(), VerificationKind::RcSliding),
        (true, VerificationKind::RcFlexure),
    ];
    due.into_iter().filter(|(due, _)| *due).map(|(_, kind)| kind)
}

/// The checks of one section of a wall of a dissipative structure at the SLV.
pub(crate) fn verify_rc_wall(
    model: &AnalysisModel,
    member: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    forces: MemberForces,
    wall: &Result<WallDemand, UnverifiedReason>,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let design = model.member_verification.get(&member).cloned().unwrap_or_default();
    let due: Vec<_> = wall_checks(&design).collect();
    // Every check reads the demand, and so does the bending with the moved-up moment: without it they stay open, but the ones done.
    let leave_open = |report: &mut VerificationReport, reason: UnverifiedReason, done: &[VerificationKind]| {
        for kind in due.iter().copied().filter(|kind| !done.contains(kind)) {
            report.cannot_verify(member, case, limit_state, kind, reason.clone());
        }
    };
    let wall = match wall {
        Ok(wall) => wall,
        Err(reason) => {
            leave_open(report, reason.clone(), &[]);
            return Ok(());
        }
    };
    let push = |report: &mut VerificationReport, kind, utilization, satisfied, formula, values| {
        push_entry(report, member, case, limit_state, station, kind, utilization, satisfied, formula, values);
    };
    let owner = &model.members[member];
    let place = (Some(member), None, owner.name.as_str());
    let length = (model.nodes[owner.end].position - model.nodes[owner.start].position).len();
    let horizontal = model.member_reinforcement(member).shear_at(station / length);
    if horizontal.area <= 0.0 || horizontal.spacing <= 0.0 {
        let reason = UnverifiedReason::refused(&owner.name, &missing(owner, "armatura orizzontale"));
        leave_open(report, reason, &[]);
        return Ok(());
    }
    if forces.shear_y != 0.0 {
        let answer = out_of_plane_shear(model, member, case, limit_state, station, forces, report, norm);
        report.answered(place, case, limit_state, VerificationKind::RcShear, answer)?;
    }
    if station == 0.0
        && let Some(input) = design.rc_wall_redistribution
    {
        let kind = VerificationKind::RcWallRedistribution;
        let check = crate::check_rc_wall_redistribution(&crate::RcWallRedistributionInput { original_action: wall.member_moment, ..input }, norm);
        if let Some(check) = report.answered(place, case, limit_state, kind, check)? {
            let formula = tr("Parete: variazione locale e azione totale ridistribuita");
            let values = vec![value("Variazione [-]", check.variation), value("Rapporto azione totale [-]", check.total_ratio)];
            push(report, kind, check.utilization, check.satisfied, formula, values);
        }
    }
    let project = &model.project;
    let seismic_data = project.fundamental_period.is_some() && project.characteristic_period.is_some();
    let kind = design.rc_wall_kind;
    let absent = if !seismic_data {
        Some(UnverifiedReason::MissingData)
    } else {
        project.spectrum.points.is_empty().then(|| UnverifiedReason::refused(&owner.name, &missing(owner, "spettro di risposta")))
    };
    let seismic_due = kind == RcWallKind::Dissipative
        || due.iter().any(|kind| ![VerificationKind::RcWallShear, VerificationKind::RcWallRedistribution, VerificationKind::RcFlexure].contains(kind));
    if let Some(reason) = absent.filter(|_| seismic_due) {
        leave_open(report, reason, &[VerificationKind::RcWallRedistribution]);
        return Ok(());
    }
    let demand = match SectionDemand::of(model, member, station, forces, wall, kind, norm) {
        Err(error) if error.is_of_a_check() => {
            leave_open(report, UnverifiedReason::refused(&owner.name, &error), &[VerificationKind::RcWallRedistribution]);
            return Ok(());
        }
        demand => demand?,
    };
    let data = crate::verification::factored_material(model, owner)?;
    let (materials, concrete) = (rc_materials(model, data, norm)?, data.concrete_strength / confidence_factor(model, data));
    let [thickness, wall_length] = wall.size;
    let SectionDemand { height, base_moment, shear: demand, moment, critical_region, dynamic_axial } = demand;

    let compression = -forces.axial;
    let axial_demands = match design.rc_wall_gravity_compression {
        None if dynamic_axial => {
            // Without the gravity part the ±50% is unknown: the section is checked as analysed and the check stays open.
            for kind in [VerificationKind::RcFlexure, VerificationKind::RcWallShear] {
                report.cannot_verify(member, case, limit_state, kind, UnverifiedReason::MissingData);
            }
            vec![compression]
        }
        gravity => crate::rc_wall_axial_demands(model, kind, compression, gravity.unwrap_or(0.0), norm)?,
    };

    let sign = if forces.moment_y < 0.0 { -1.0 } else { 1.0 };
    if axial_demands.len() > 1 || moment > forces.moment_y.abs() * (1.0 + 1.0e-9) {
        let shape = SectionShape::of(model, owner.section).ok_or_else(|| missing(owner, "sezione"))?;
        let bars = section_bars(model, member, &shape, station / length, norm)?;
        let section = PolygonRcSection { outline: shape.outline, bars };
        let bending = crate::rc_bending_report::BendingSection {
            member,
            case,
            limit_state,
            station,
            section: &section,
            materials: &materials,
            confined: None,
            share: 1.0,
        };
        for axial in &axial_demands {
            let answer = bending.check(report, *axial, [sign * moment, forces.moment_z], tr("Parete: N–M con momento traslato e N dinamica"));
            report.answered(place, case, limit_state, VerificationKind::RcFlexure, answer)?;
        }
    }

    let protected = CapacityProtected::ConcreteWallShear;
    let ductility = project.ductility.id();
    let amplified = kind == RcWallKind::Dissipative && !project.non_dissipative;
    let choice = if amplified { norm.overstrength_choice(protected, &ductility) } else { Ok(None) };
    let choice = report.answered(place, case, limit_state, VerificationKind::RcWallShear, choice.map_err(AnalysisError::from))?;
    if let Some(choice) = choice.flatten() {
        let factor = format!("{:.2}", norm.overstrength_factor(protected, &ductility)?);
        let message = trf(
            "{element}: {clause} non dà γRd per il taglio delle pareti in questa classe di duttilità: {factor} è una scelta della libreria",
            &[("element", &owner.name), ("clause", &choice.clause.text), ("factor", &factor)],
        );
        report.note(VerificationNote {
            member: Some(member),
            shell: None,
            case,
            limit_state,
            kind: VerificationKind::RcWallShear,
            utilization: None,
            message,
            not_asked: Vec::new(),
        });
    }
    let ratio = wall.storey_shear_ratio(model, member, height, demand.amplification)?;
    // αs = 0 leaves VRd,c alone, and no shear is no demand: both are limits the check takes with a value above zero.
    let shear = demand.design_shear.max(f64::EPSILON);
    let mut governing: Option<(crate::RcWallShearInput, crate::RcWallShearCheck)> = None;
    for axial_compression in axial_demands {
        let section = RcWallSectionDemand { station, moment: sign * ratio.max(f64::EPSILON) * shear * wall_length, axial_compression, shear };
        let Ok(input) = crate::rc_wall_shear_input(model, &wall.stack, member, wall.size, &section, norm) else {
            // Shorter than its two edges: it has no web.
            report.cannot_verify(member, case, limit_state, VerificationKind::RcWallShear, UnverifiedReason::ShapeNotCovered);
            break;
        };
        let check = crate::check_rc_wall_shear(&input, &materials, concrete, data.gamma_concrete, norm);
        let Some(check) = report.answered(place, case, limit_state, VerificationKind::RcWallShear, check)? else { break };
        let worst = |check: &crate::RcWallShearCheck| check.horizontal_utilization.max(check.vertical_utilization);
        if governing.as_ref().is_none_or(|(_, current)| worst(&check) > worst(current)) {
            governing = Some((input, check));
        }
    }
    if let Some((input, check)) = &governing {
        push_entry(
            report,
            member,
            case,
            limit_state,
            station,
            VerificationKind::RcWallShear,
            check.horizontal_utilization.max(check.vertical_utilization),
            check.satisfied,
            shear_formula(&ductility, norm),
            vec![
                value("V amplificato [N]", demand.design_shear),
                value("Amplificazione [-]", demand.amplification),
                value("V capacità [N]", check.horizontal_capacity),
                value("Utilizzo verticale [-]", check.vertical_utilization),
                value("N [N]", input.axial_compression),
                value("M [N·m]", input.moment),
            ],
        );
    }

    let ductility = design.rc_wall_ductility.map(|_| {
        let input = crate::rc_wall_ductility_input(model, base_moment.abs(), wall.base_capacity, norm);
        let check = input.and_then(|input| crate::check_rc_wall_ductility(&input, norm));
        report.answered(place, case, limit_state, VerificationKind::RcWallDuctility, check)
    });
    let ductility_demand = if let Some(check) = ductility.transpose()?.flatten() {
        push(
            report,
            VerificationKind::RcWallDuctility,
            check.curvature_demand,
            true,
            tr("Duttilità: fattore di curvatura richiesto"),
            vec![value("q0 [-]", check.q0), value("Domanda curvatura [-]", check.curvature_demand)],
        );
        Some(check.curvature_demand)
    } else {
        None
    };
    if let Some(input) = design.rc_wall_curvature {
        let check = crate::check_rc_wall_curvature(&crate::RcWallCurvatureInput { demand: ductility_demand.unwrap_or(input.demand), ..input });
        if let Some(check) = report.answered(place, case, limit_state, VerificationKind::RcWallCurvature, check)? {
            push(
                report,
                VerificationKind::RcWallCurvature,
                check.utilization,
                check.satisfied,
                tr("Curvatura: domanda/capacità"),
                vec![value("Capacità [-]", check.capacity), value("Domanda [-]", ductility_demand.unwrap_or(input.demand))],
            );
        }
    }
    if let Some(input) = design.rc_wall_confinement {
        let answer = crate::check_rc_wall_confinement(
            &crate::RcWallConfinementInput { curvature_demand: ductility_demand.unwrap_or(input.curvature_demand), ..input },
            norm,
        );
        if let Some(check) = report.answered(place, case, limit_state, VerificationKind::RcWallConfinement, answer)? {
            push(
                report,
                VerificationKind::RcWallConfinement,
                check.utilization,
                check.satisfied,
                tr("Confinamento: richiesta/capacità"),
                vec![value("Richiesta [-]", check.governing_required_ratio), value("Capacità [-]", check.capacity)],
            );
        }
    }
    if design.rc_wall_compression.is_some() {
        let input = crate::RcWallCompressionInput {
            wall_length,
            wall_thickness: thickness,
            axial_compression: compression,
            shear_demand: demand.design_shear,
            critical_region,
        };
        let kind = VerificationKind::RcWallCompression;
        if let Some(check) = report.answered(place, case, limit_state, kind, crate::check_rc_wall_compression(&input, &materials, norm))? {
            let values = vec![value("Capacità [N]", check.capacity), value("Coefficiente assiale [-]", check.axial_coefficient)];
            push(report, kind, check.utilization, check.satisfied, tr("Taglio-compressione: domanda/capacità"), values);
        }
    }
    // Sliding is checked in the dissipative zones, with the moment of the same section.
    if critical_region && let Some(given) = design.rc_sliding {
        let input = crate::RcSlidingInput {
            moment: forces.moment_y.abs().max(f64::EPSILON),
            axial_compression: compression,
            shear,
            ..given.on_wall(wall.stack.height, wall.size)
        };
        let kind = VerificationKind::RcSliding;
        if let Some(check) = report.answered(place, case, limit_state, kind, crate::check_rc_sliding(&input, &materials, concrete, norm))? {
            let mut values = vec![
                value("Capacità [N]", check.capacity),
                value("Inclinate sufficienti [-]", f64::from(u8::from(check.inclined_satisfied))),
                value("N [N]", input.axial_compression),
                value("M [N·m]", input.moment),
                value("V [N]", input.shear),
                value("Inclinate richieste [-]", f64::from(u8::from(check.inclined_due == Some(true)))),
            ];
            values.extend(given.replaced_sizes(wall.size));
            push(report, kind, check.utilization, check.satisfied, tr("Scorrimento: domanda/capacità"), values);
            if let Some(reason) = check.unverified() {
                report.cannot_verify(member, case, limit_state, kind, reason);
            }
        }
    }
    Ok(())
}

/// Of the shear check, with what the library chose. A γRd chosen for a class of ductility is told also in a building of the other.
fn shear_formula(ductility: &ChoiceId, norm: &dyn NormPlugin) -> String {
    let protected = CapacityProtected::ConcreteWallShear;
    let chosen = [ductility.clone(), RcDuctilityClass::High.id(), RcDuctilityClass::Medium.id()].into_iter().find_map(|class| {
        let choice = norm.overstrength_choice(protected, &class).ok().flatten()?;
        Some((choice.class, format!("{:.2}", norm.overstrength_factor(protected, &class).ok()?)))
    });
    match chosen.as_ref().and_then(|(class, factor)| Some((class, factor.split_once('.')?))) {
        Some((class, (whole, cents))) => trf(
            "Parete: taglio amplificato/capacità; scelte della libreria: γRd {whole},{cents} anche in {class}, q maggiore, piano lordo, ρl tese e ρv d'anima",
            &[("whole", &whole), ("cents", &cents), ("class", class)],
        ),
        None => tr("Parete: taglio amplificato/capacità; scelte della libreria: q maggiore, piano lordo, ρl tese e ρv d'anima").into(),
    }
}

/// Shear across the thickness: no stirrup crosses it, so the concrete and the bars of the face in
/// tension carry it.
fn out_of_plane_shear(
    model: &AnalysisModel,
    member: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    forces: MemberForces,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let owner = &model.members[member];
    let data = crate::verification::factored_material(model, owner)?;
    let length = (model.nodes[owner.end].position - model.nodes[owner.start].position).len();
    let shape = SectionShape::of(model, owner.section).filter(|shape| shape.kind == crate::ProfileKind::Rectangle);
    let Some(shape) = shape else {
        report.cannot_verify(member, case, limit_state, VerificationKind::RcShear, UnverifiedReason::ShapeNotCovered);
        return Ok(());
    };
    let materials = rc_materials(model, data, norm)?;
    let section = rc_layers(shape.height, shape.width, &section_bars(model, member, &shape, station / length, norm)?, 0);
    let characteristic = data.concrete_strength / confidence_factor(model, data);
    let check = crate::check_rc_shear_no_reinforcement(&section, &materials, characteristic, data.gamma_concrete, -forces.axial, forces.shear_y, norm)?;
    push_entry(
        report,
        member,
        case,
        limit_state,
        station,
        VerificationKind::RcShear,
        check.utilization,
        check.satisfied,
        tr("Parete: taglio fuori piano senza staffe"),
        vec![value("V [N]", forces.shear_y.abs()), value("V capacità [N]", check.capacity)],
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_structure_norm_sample::SampleCode;

    #[test]
    fn the_formula_has_the_factor_and_the_class_of_the_code() {
        for class in [RcDuctilityClass::High, RcDuctilityClass::Medium] {
            let formula = shear_formula(&class.id(), &SampleCode);
            assert!(formula.contains(": γRd 1,75 anche in K1, q maggiore"), "{formula}");
        }
    }
}
