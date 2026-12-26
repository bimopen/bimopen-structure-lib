// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The buckling of steel and timber members under all their actions, in the verification report.

use crate::i18n::tr;
use crate::verification::{confidence_factor, control_stations, push_entry, value};
use crate::{
    AnalysisError, AnalysisModel, MaterialKind, MemberForces, MemberVerificationData, ProfileKind, SectionShape, SteelBeamColumnInput, SteelBucklingCurve,
    SteelLateralTorsionalSection, SteelMaterial, SteelMomentDiagram, SteelShearPanelDemand, SteelStabilitySection, TimberCombinedDemand, TimberMaterial,
    TimberSectionShape, TimberStabilityInput, UnverifiedReason, VerificationCase, VerificationKind, VerificationLimitState, VerificationReport,
};
use bimopen_structure_norm_api::NormPlugin;

/// The material of the stability checks of a steel member: γM1.
pub(crate) fn steel_stability_material(model: &AnalysisModel, data: &crate::MaterialData) -> SteelMaterial {
    SteelMaterial { yield_strength: data.yield_strength / confidence_factor(model, data), safety_factor: data.gamma_m1 }
}

/// Buckling in compression and bending, slenderness and shear buckling of the web of one steel member, once a member.
pub(crate) fn verify_steel_member<F>(
    model: &AnalysisModel,
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    forces_at: &mut F,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError>
where
    F: FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
{
    let member = &model.members[member_index];
    let Some(data) = model.project.material_data.get(&member.material).filter(|data| data.kind == MaterialKind::Steel) else { return Ok(()) };
    if limit_state.is_service() || crate::verification::stiffness_only(model, limit_state, norm) {
        return Ok(());
    }
    if let Some(datum) = crate::verification::missing_factor(model, data) {
        return Err(crate::verification::missing(member, datum));
    }
    let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
    let along = control_stations(model, member_index, length)
        .into_iter()
        .map(|station| Ok((station, forces_at(member_index, station)?)))
        .collect::<Result<Vec<_>, AnalysisError>>()?;
    let design = model.member_verification.get(&member_index).cloned().unwrap_or_default();
    let material = steel_stability_material(model, data);
    let shape = SectionShape::of(model, member.section);
    let steel = Steel { model, member_index, case, limit_state, length, along, design, material, norm };
    steel.web(shape.as_ref(), report)?;
    steel.lateral(shape.as_ref(), report)?;
    steel.buckling(shape.as_ref(), report)
}

struct Steel<'a> {
    model: &'a AnalysisModel,
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    length: f64,
    along: Vec<(f64, MemberForces)>,
    design: MemberVerificationData,
    material: SteelMaterial,
    norm: &'a dyn NormPlugin,
}

impl Steel<'_> {
    fn elastic_modulus(&self) -> f64 {
        self.elastic_material().elastic_modulus
    }

    fn elastic_material(&self) -> &crate::Material {
        &self.model.materials[self.model.members[self.member_index].material]
    }

    fn unverified(&self, report: &mut VerificationReport, kind: VerificationKind, reason: UnverifiedReason) {
        report.cannot_verify(self.member_index, self.case, self.limit_state, kind, reason);
    }

    fn answered<T>(&self, report: &mut VerificationReport, kind: VerificationKind, answer: Result<T, AnalysisError>) -> Result<Option<T>, AnalysisError> {
        let place = (Some(self.member_index), None, self.model.members[self.member_index].name.as_str());
        report.answered(place, self.case, self.limit_state, kind, answer)
    }

    /// A slender I web, unless the member has a panel of its own.
    fn web(&self, shape: Option<&SectionShape>, report: &mut VerificationReport) -> Result<(), AnalysisError> {
        let Some(plates) = shape.and_then(SectionShape::i_plates).filter(|_| self.design.steel_panel.is_none()) else { return Ok(()) };
        let kind = VerificationKind::SteelShearPanel;
        let panel =
            crate::steel_unstiffened_web_panel(&plates, self.length, self.elastic_modulus(), self.elastic_material().poisson, &self.material, self.norm);
        let Some(panel) = self.answered(report, kind, panel)?.flatten() else { return Ok(()) };
        for (station, forces) in &self.along {
            let demand = SteelShearPanelDemand { shear: forces.shear_z, moment: forces.moment_y, axial_compression: -forces.axial };
            let check = crate::check_steel_shear_panel(&panel, &self.material, demand, self.norm);
            let Some(check) = self.answered(report, kind, check)? else { return Ok(()) };
            push_entry(
                report,
                self.member_index,
                self.case,
                self.limit_state,
                *station,
                kind,
                check.utilization,
                check.satisfied,
                tr("Pannello a taglio: domanda/capacità"),
                vec![
                    value("Capacità web [N]", check.web_capacity),
                    value("Capacità flange [N]", check.flange_capacity),
                    value("Snellezza [-]", check.slenderness),
                ],
            );
        }
        Ok(())
    }

    fn buckling(&self, shape: Option<&SectionShape>, report: &mut VerificationReport) -> Result<(), AnalysisError> {
        let compression = self.along.iter().map(|(_, forces)| -forces.axial).fold(0.0, f64::max);
        if compression <= 0.0 {
            return Ok(());
        }
        let kind = VerificationKind::SteelBeamColumn;
        let Some(shape) = shape else {
            self.unverified(report, kind, UnverifiedReason::UnknownShape);
            if self.design.steel_effective_length.is_some() {
                self.unverified(report, VerificationKind::SteelSlenderness, UnverifiedReason::UnknownShape);
            }
            return Ok(());
        };
        let modulus = self.elastic_modulus();
        // Both axes as given, the strong one on its own data when it has them.
        let weak = self.design.steel_effective_length.zip(self.design.steel_curve);
        let Some((weak_length, weak_curve)) = weak else {
            if self.design.steel_effective_length.is_some() {
                self.unverified(report, VerificationKind::SteelSlenderness, UnverifiedReason::MissingData);
            }
            // A small share of the critical load leaves buckling out. The length is not given, so it is taken as twice the
            // member, that of a cantilever, and the slenderness as whatever: when the check is due it stays open.
            let least = std::f64::consts::PI.powi(2) * modulus * shape.minimum_inertia() / (2.0 * self.length).powi(2);
            let due = self.norm.steel_column_buckling_due(f64::INFINITY, compression / least).map_err(AnalysisError::from);
            if self.answered(report, kind, due)? == Some(true) {
                self.unverified(report, VerificationKind::SteelStability, UnverifiedReason::MissingData);
                self.unverified(report, kind, UnverifiedReason::MissingData);
            }
            return Ok(());
        };
        let strong = self.design.steel_strong_axis_buckling.unwrap_or(crate::SteelAxisBuckling { effective_length: weak_length, curve: weak_curve });
        // Local axes that are not principal, as those of an angle, are outside the method.
        if shape.iyz != 0.0 {
            self.unverified(report, kind, UnverifiedReason::ShapeNotCovered);
            self.unverified(report, VerificationKind::SteelSlenderness, UnverifiedReason::ShapeNotCovered);
            return Ok(());
        }
        let y_is_strong = shape.iy >= shape.iz;
        let lengths = if y_is_strong { [strong.effective_length, weak_length] } else { [weak_length, strong.effective_length] };
        let radii = [(shape.iy / shape.area).sqrt(), (shape.iz / shape.area).sqrt()];
        let place = |report: &mut VerificationReport, kind, utilization, satisfied, formula, values| {
            push_entry(report, self.member_index, self.case, self.limit_state, 0.0, kind, utilization, satisfied, formula, values);
        };
        let slenderness = crate::check_steel_slenderness(lengths, radii, self.design.steel_role, self.norm);
        if let Some(slenderness) = self.answered(report, VerificationKind::SteelSlenderness, slenderness)? {
            place(
                report,
                VerificationKind::SteelSlenderness,
                slenderness.utilization,
                slenderness.satisfied,
                tr("Snellezza: valore/limite"),
                vec![
                    value("Snellezza Y [-]", slenderness.slenderness[0]),
                    value("Snellezza Z [-]", slenderness.slenderness[1]),
                    value("Limite [-]", slenderness.limit),
                ],
            );
        }

        // The section keeps the worst class it has along the member.
        let mut class = 1;
        for (_, forces) in &self.along {
            let own = shape.steel_class(-forces.axial, forces.moment_y, forces.moment_z, self.material.yield_strength, self.norm);
            let Some(own) = self.answered(report, kind, own)? else { return Ok(()) };
            match own {
                Some(own) => class = class.max(own),
                None => {
                    self.unverified(report, kind, UnverifiedReason::ShapeNotCovered);
                    return Ok(());
                }
            }
        }
        if class == 4 {
            self.unverified(report, kind, UnverifiedReason::SlenderSection);
            return Ok(());
        }
        let moduli = shape.moduli();
        let section_moduli = moduli.plastic.filter(|_| class <= 2).unwrap_or(moduli.elastic);
        let mut lateral_reductions = [1.0; 2];
        if let Lateral::Due(axis) = self.lateral_axis(shape) {
            let critical_moment = self.critical_moment(shape, axis);
            let Some(critical_moment) = self.answered(report, kind, critical_moment)? else { return Ok(()) };
            let Some(critical_moment) = critical_moment else {
                self.unverified(report, kind, UnverifiedReason::MissingData);
                return Ok(());
            };
            lateral_reductions[axis] = {
                let lateral = self.lateral_check(shape, section_moduli[axis], critical_moment, 0.0);
                let Some(lateral) = self.answered(report, kind, lateral)? else { return Ok(()) };
                lateral.reduction_factor
            };
        }
        let equivalent = |moment: fn(&MemberForces) -> f64| {
            crate::steel_equivalent_moment(&self.along.iter().map(|(station, forces)| (*station, moment(forces))).collect::<Vec<_>>(), self.norm)
        };
        let equivalent = equivalent(|forces| forces.moment_y).and_then(|y| Ok([y, equivalent(|forces| forces.moment_z)?]));
        let Some(equivalent_moments) = self.answered(report, kind, equivalent)? else { return Ok(()) };
        let check = crate::check_steel_beam_column(
            &SteelBeamColumnInput {
                area: shape.area,
                radii_of_gyration: radii,
                section_moduli,
                section_class: class,
                elastic_modulus: modulus,
                effective_lengths: lengths,
                curves: if y_is_strong { [strong.curve, weak_curve] } else { [weak_curve, strong.curve] },
                lateral_reductions,
                axial_compression: compression,
                equivalent_moments,
            },
            &self.material,
            self.norm,
        );
        let Some(check) = self.answered(report, kind, check)? else { return Ok(()) };
        // Beyond the critical load the amplified moments have no bound: the entry shows the ratio to it.
        let utilization = if check.utilization.is_finite() {
            check.utilization
        } else {
            check.axes.iter().map(|axis| compression / axis.critical_load).fold(check.axial_term, f64::max)
        };
        place(
            report,
            kind,
            utilization,
            check.satisfied,
            tr("Stabilità a pressoflessione, metodo A: N, My e Mz"),
            vec![
                value("Termine assiale [-]", check.axial_term),
                value("Termine My [-]", if check.moment_terms[0].is_finite() { check.moment_terms[0] } else { utilization }),
                value("Termine Mz [-]", if check.moment_terms[1].is_finite() { check.moment_terms[1] } else { utilization }),
                value("χ minimo [-]", check.minimum_reduction),
                value("χLT [-]", lateral_reductions[0].min(lateral_reductions[1])),
            ],
        );
        Ok(())
    }

    /// Which bending of the member can buckle it sideways.
    fn lateral_axis(&self, shape: &SectionShape) -> Lateral {
        let hollow = matches!(shape.kind, ProfileKind::Circle | ProfileKind::RectangularTube | ProfileKind::CircularTube);
        if self.design.laterally_restrained || hollow {
            return Lateral::None;
        }
        let least = shape.moduli().elastic.map(|modulus| 1.0e-6 * modulus * self.material.yield_strength);
        let bent = [0, 1].map(|axis| self.along.iter().any(|(_, forces)| about(forces, axis).abs() > least[axis]));
        if shape.iyz != 0.0 {
            return if bent[0] || bent[1] { Lateral::OffAxis } else { Lateral::None };
        }
        let strong = usize::from(shape.iz > shape.iy);
        let round = (shape.iy - shape.iz).abs() <= 1.0e-6 * shape.iy.max(shape.iz);
        if bent[strong] && !round { Lateral::Due(strong) } else { Lateral::None }
    }

    /// Given, or that of a double-T bent in the plane of its web between restraints as far apart as the length for the weak axis.
    fn critical_moment(&self, shape: &SectionShape, axis: usize) -> Result<Option<f64>, AnalysisError> {
        let computed = self.design.steel_effective_length.filter(|_| shape.kind == ProfileKind::I && axis == 0);
        match (self.design.steel_critical_moment, computed) {
            (Some(moment), _) => Ok(Some(moment)),
            (None, Some(distance)) => {
                let member = &self.model.members[self.member_index];
                let material = &self.model.materials[member.material];
                let shear_modulus = material.elastic_modulus / (2.0 * (1.0 + material.poisson));
                let warping = crate::steel_i_warping_constant(shape.iz, shape.height, shape.flange);
                let torsion = self.model.sections[member.section].it;
                crate::steel_critical_moment(material.elastic_modulus, shear_modulus, shape.iz, torsion, warping, distance, self.norm).map(Some)
            }
            (None, None) => Ok(None),
        }
    }

    /// With the uniform moment unless the member gives its diagram.
    fn lateral_check(
        &self,
        shape: &SectionShape,
        section_modulus: f64,
        critical_moment: f64,
        moment: f64,
    ) -> Result<crate::SteelLateralTorsionalCheck, AnalysisError> {
        let i_section = shape.kind == ProfileKind::I;
        let curve = match self.design.steel_lateral_curve {
            Some(curve) => curve.into(),
            None => self.norm.steel_lateral_curve(i_section, shape.height / shape.width)?,
        };
        let section = SteelLateralTorsionalSection { section_modulus, i_or_h_profile: i_section };
        let diagram = self.design.steel_moment_diagram.unwrap_or(SteelMomentDiagram::Uniform);
        crate::check_steel_lateral_torsional(&section, &self.material, curve, critical_moment, diagram, moment, self.norm)
    }

    /// Lateral buckling at every station; without the data for it the check stays open.
    fn lateral(&self, shape: Option<&SectionShape>, report: &mut VerificationReport) -> Result<(), AnalysisError> {
        let kind = VerificationKind::SteelLateralTorsional;
        let bent = self.along.iter().any(|(_, forces)| forces.moment_y != 0.0 || forces.moment_z != 0.0);
        let Some(shape) = shape else {
            if bent && !self.design.laterally_restrained {
                self.unverified(report, kind, UnverifiedReason::UnknownShape);
            }
            return Ok(());
        };
        let axis = match self.lateral_axis(shape) {
            Lateral::None => return Ok(()),
            Lateral::OffAxis => {
                self.unverified(report, kind, UnverifiedReason::ShapeNotCovered);
                return Ok(());
            }
            Lateral::Due(axis) => axis,
        };
        let critical_moment = self.critical_moment(shape, axis);
        let Some(critical_moment) = self.answered(report, kind, critical_moment)? else { return Ok(()) };
        let Some(critical_moment) = critical_moment else {
            self.unverified(report, kind, UnverifiedReason::MissingData);
            return Ok(());
        };
        let yield_strength = self.material.yield_strength;
        for (station, forces) in &self.along {
            let moduli = shape.moduli();
            // The plastic modulus in classes 1 and 2, the elastic one in class 3, the effective one in class 4.
            let class = shape.steel_class(-forces.axial, forces.moment_y, forces.moment_z, yield_strength, self.norm);
            let Some(class) = self.answered(report, kind, class)? else { return Ok(()) };
            let modulus = match (class, moduli.plastic) {
                (Some(1 | 2), Some(plastic)) => Some(plastic[axis]),
                (Some(4), _) => shape
                    .i_plates()
                    .filter(|_| axis == 0)
                    .and_then(|plates| crate::effective_i_section_bending(&plates, yield_strength, self.norm).ok())
                    .map(|effective| effective.effective_section_modulus),
                (Some(_), _) => Some(moduli.elastic[axis]),
                (None, _) => None,
            };
            let Some(section_modulus) = modulus else {
                self.unverified(report, kind, UnverifiedReason::ShapeNotCovered);
                continue;
            };
            let check = self.lateral_check(shape, section_modulus, critical_moment, about(forces, axis));
            let Some(check) = self.answered(report, kind, check)? else { return Ok(()) };
            push_entry(
                report,
                self.member_index,
                self.case,
                self.limit_state,
                *station,
                kind,
                check.utilization,
                check.satisfied,
                tr("Svergolamento: momento/capacità"),
                vec![value("Momento critico [N·m]", check.critical_moment), value("Capacità [N·m]", check.capacity)],
            );
        }
        Ok(())
    }
}

/// Lateral buckling of a member under its moments.
enum Lateral {
    /// Held, hollow, or bent about no strong axis.
    None,
    /// Bent about this strong axis.
    Due(usize),
    /// The local axes are not the principal ones: the formulas do not hold.
    OffAxis,
}

pub(crate) fn about(forces: &MemberForces, axis: usize) -> f64 {
    [forces.moment_y, forces.moment_z][axis]
}

/// Buckling under the axial force alone, about the axis that gives less; the member has its effective length and curve.
pub(crate) fn steel_axial_buckling(
    shape: &SectionShape,
    elastic_modulus: f64,
    material: &SteelMaterial,
    design: &MemberVerificationData,
    compression: f64,
    norm: &dyn NormPlugin,
) -> Result<crate::SteelStabilityCheck, AnalysisError> {
    let (length, curve) = (design.steel_effective_length.unwrap_or_default(), design.steel_curve.unwrap_or_default());
    let axis = |inertia: f64, length: f64, curve: SteelBucklingCurve| {
        let section = SteelStabilitySection { area: shape.area, radius_of_gyration: (inertia / shape.area).sqrt(), elastic_modulus };
        crate::check_steel_stability(&section, material, curve, length, compression, norm)
    };
    let weak = axis(shape.minimum_inertia(), length, curve)?;
    let Some(strong) = design.steel_strong_axis_buckling else { return Ok(weak) };
    let strong = axis(shape.iy.max(shape.iz), strong.effective_length, strong.curve)?;
    Ok(if strong.capacity < weak.capacity { strong } else { weak })
}

/// Only the engineer knows what keeps a beam from turning about its axis.
fn lateral_asked_for(model: &AnalysisModel, member_index: usize) -> UnverifiedReason {
    let member = &model.members[member_index];
    UnverifiedReason::refused(&member.name, &crate::verification::missing(member, "lunghezza efficace di svergolamento tra i ritegni torsionali"))
}

/// Buckling of a timber member in compression and biaxial bending at one station.
pub(crate) fn verify_timber_stability(
    model: &AnalysisModel,
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    forces: MemberForces,
    shape: Option<(&SectionShape, TimberSectionShape)>,
    lengths: Option<[f64; 2]>,
    material: &TimberMaterial,
    design: &MemberVerificationData,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let kind = VerificationKind::TimberStability;
    let Some(effective_lengths) = lengths else {
        // Compressed beyond the rounding of the solver: its buckling is due.
        if -forces.axial > 1.0e-6 * material.compression_strength * model.sections[model.members[member_index].section].area {
            for kind in [VerificationKind::TimberColumnStability, kind] {
                report.cannot_verify(member_index, case, limit_state, kind, crate::timber_effective_length::lengths_asked_for(model, member_index));
            }
        }
        return Ok(());
    };
    let Some((shape, timber_shape)) = shape else {
        report.cannot_verify(member_index, case, limit_state, kind, UnverifiedReason::ShapeNotCovered);
        return Ok(());
    };
    // A round section does not buckle laterally: its length there has no effect.
    let held = design.laterally_restrained || timber_shape == TimberSectionShape::Circular;
    let lateral_effective_length = design.timber_beam_effective_length.filter(|_| !held);
    if lateral_effective_length.is_none() && !held {
        report.cannot_verify(member_index, case, limit_state, kind, lateral_asked_for(model, member_index));
        return Ok(());
    }
    let check = crate::check_timber_stability(
        &TimberStabilityInput {
            shape: timber_shape,
            width: shape.width,
            height: shape.height,
            // Not said: solid timber, whose straightness factor is the greater of the two.
            timber_type: design.timber_column_type.unwrap_or(crate::TimberColumnType::Solid),
            service: model.project.timber_service_class,
            duration: model.project.timber_load_duration,
            effective_lengths,
            lateral_effective_length,
            size_factor: design.timber_size_factor,
            demand: TimberCombinedDemand { axial: forces.axial, moment_y: forces.moment_y, moment_z: forces.moment_z },
        },
        material,
        norm,
    );
    let place = (Some(member_index), None, model.members[member_index].name.as_str());
    let Some(check) = report.answered(place, case, limit_state, kind, check)?.filter(|check| check.required) else {
        return Ok(());
    };
    push_entry(
        report,
        member_index,
        case,
        limit_state,
        station,
        kind,
        check.utilization,
        check.satisfied,
        tr("Legno: sbandamento e svergolamento insieme, somma lineare dei rapporti (scelta della libreria)"),
        vec![value("Termine assiale [-]", check.axial_term), value("Termine My [-]", check.moment_terms[0]), value("Termine Mz [-]", check.moment_terms[1])],
    );
    Ok(())
}

/// Lateral buckling of a timber beam at one station: bending about the strong axis of a rectangle, whichever of the two that is.
pub(crate) fn verify_timber_beam(
    model: &AnalysisModel,
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    forces: MemberForces,
    shape: Option<&SectionShape>,
    material: &TimberMaterial,
    design: &MemberVerificationData,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let kind = VerificationKind::TimberBeamStability;
    if design.laterally_restrained {
        return Ok(());
    }
    let Some(shape) = shape.filter(|shape| shape.kind == ProfileKind::Rectangle) else {
        if design.timber_beam_effective_length.is_some() {
            report.cannot_verify(member_index, case, limit_state, kind, UnverifiedReason::ShapeNotCovered);
        }
        return Ok(());
    };
    let upright = shape.height >= shape.width;
    let (width, depth) = if upright { (shape.width, shape.height) } else { (shape.height, shape.width) };
    let (moment, bending_strength) = if upright { (forces.moment_y, material.bending_strength) } else { (forces.moment_z, material.bending_strength_z) };
    let section = crate::TimberBeamSection { width, depth, section_modulus: width * depth.powi(2) / 6.0 };
    let Some(effective_length) = design.timber_beam_effective_length else {
        // A square has no weak axis; a moment within the rounding of the solver does not count.
        if depth > width * (1.0 + 1.0e-6) && moment.abs() > 1.0e-6 * bending_strength * section.section_modulus {
            report.cannot_verify(member_index, case, limit_state, kind, lateral_asked_for(model, member_index));
        }
        return Ok(());
    };
    let material = TimberMaterial { bending_strength, ..*material };
    let (service, duration) = (model.project.timber_service_class, model.project.timber_load_duration);
    let checked = if design.timber_size_factor {
        let timber_type = design.timber_column_type.unwrap_or_default();
        crate::check_timber_beam_stability_with_size_factor(&section, &material, service, duration, effective_length, moment, timber_type, norm)
            .map(|check| (check.utilization, check.satisfied, check.capacity, check.size_factor))
    } else {
        crate::check_timber_beam_stability(&section, &material, service, duration, effective_length, moment, norm)
            .map(|check| (check.utilization, check.satisfied, check.capacity, 1.0))
    };
    let place = (Some(member_index), None, model.members[member_index].name.as_str());
    let Some((utilization, satisfied, capacity, size_factor)) = report.answered(place, case, limit_state, kind, checked)? else {
        return Ok(());
    };
    push_entry(
        report,
        member_index,
        case,
        limit_state,
        station,
        kind,
        utilization,
        satisfied,
        tr("Legno: momento con instabilità flesso-torsionale"),
        vec![value("Capacità [N·m]", capacity), value("Fattore dimensionale [-]", size_factor)],
    );
    Ok(())
}
