// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Capacity design of a steel structure around its dissipative parts, here the diagonals of a concentric bracing, in SI units.

use crate::i18n::{tr, trf};
use crate::verification::{
    confidence_factor, control_stations, factored_material, missing, missing_factor, push_entry, stiffness_only, value, verify_steel_section,
};
use crate::{
    ActionKind, AnalysisError, AnalysisModel, LoadCombination, MaterialKind, Member, MemberForces, MemberKind, Results, SectionShape, SteelBracing,
    SteelJointHoles, UnverifiedReason, V3, VerificationCase, VerificationKind, VerificationLimitState, VerificationNote, VerificationReport, VerificationValue,
    member_forces_at_combined,
};
use bimopen_structure_norm_api::{CapacityChecks, NormPlugin};
use std::collections::BTreeMap;

/// Greatest tension and greatest compression of each diagonal in all the seismic combinations.
type BraceDemands = BTreeMap<usize, [f64; 2]>;

/// What the dissipative parts have to bear in all the seismic combinations.
#[derive(Default)]
pub(crate) struct SteelDemands {
    pub braces: BraceDemands,
    /// Least overstrength of each beam with a hinge, by the code.
    pub beams: BTreeMap<usize, Result<f64, UnverifiedReason>>,
    /// By how much the earthquake grows until the first hinge of each beam forms.
    pub hinges: BTreeMap<usize, Result<f64, UnverifiedReason>>,
    /// Least overstrength of each link.
    pub links: BTreeMap<usize, Result<f64, UnverifiedReason>>,
}

/// What the earthquake does in the forces of a case.
pub(crate) struct SeismicShare<'a> {
    /// Its part of the forces of a member at a station.
    pub part: &'a dyn Fn(usize, f64) -> Result<MemberForces, AnalysisError>,
    /// Whether the bending of a section is that of a hinge of the analysis, checked by its rotation.
    pub hinged: &'a dyn Fn(usize, f64) -> Result<bool, AnalysisError>,
    pub demands: &'a SteelDemands,
    pub building: crate::steel_pendulum::Building,
}

pub(crate) fn is_steel(model: &AnalysisModel, member: usize) -> bool {
    model.project.material_data.get(&model.members[member].material).is_some_and(|data| data.kind == MaterialKind::Steel)
}

/// The diagonals of steel of the concentric bracings.
pub(crate) fn diagonals(model: &AnalysisModel) -> Vec<usize> {
    (0..model.members.len())
        .filter(|index| model.members[*index].kind == MemberKind::Brace && is_steel(model, *index))
        .filter(|index| !crate::steel_eccentric::is_eccentric(model, *index))
        .collect()
}

/// The demands of the dissipative parts when the forces are `whole(state, member, station)` in each of the states, `part` of them for the earthquake.
pub(crate) fn steel_demands<S: Copy>(
    model: &AnalysisModel,
    states: impl Iterator<Item = S> + Clone,
    whole: impl Fn(S, usize, f64) -> Result<MemberForces, AnalysisError>,
    part: impl Fn(S, usize, f64) -> Result<MemberForces, AnalysisError>,
    norm: &dyn NormPlugin,
) -> Result<SteelDemands, AnalysisError> {
    if model.project.non_dissipative {
        return Ok(SteelDemands::default());
    }
    let mut braces = BraceDemands::new();
    for brace in diagonals(model) {
        let mut greatest = [0.0_f64; 2];
        for state in states.clone() {
            for station in [0.0, length_of(model, brace)] {
                let axial = whole(state, brace, station)?.axial;
                greatest = [greatest[0].max(axial), greatest[1].max(-axial)];
            }
        }
        braces.insert(brace, greatest);
    }
    let [beams, hinges] = crate::steel_moment_frame::beam_overstrengths(model, states.clone(), &whole, &part, norm)?;
    let links = crate::steel_eccentric::link_overstrengths(model, states, &whole, norm)?;
    Ok(SteelDemands { braces, beams, hinges, links })
}

/// The cases of a combination that are the earthquake, by `seismic`.
pub(crate) fn seismic_terms(combination: &LoadCombination, seismic: impl Fn(usize) -> bool) -> LoadCombination {
    LoadCombination { name: combination.name.clone(), terms: combination.terms.iter().copied().filter(|term| seismic(term.case)).collect() }
}

/// The demands in the combinations of the project at the limit state of life safety, of those that `solved` covers.
pub(crate) fn project_demands(model: &AnalysisModel, solved: &[(usize, Results)], norm: &dyn NormPlugin) -> Result<SteelDemands, AnalysisError> {
    let has = |case: usize| solved.iter().any(|(other, _)| *other == case);
    let seismic = |index: usize| model.project.combination_limit_states.get(&index) == Some(&VerificationLimitState::Seismic);
    let combinations =
        model.combinations.iter().enumerate().filter(|(index, combination)| seismic(*index) && combination.terms.iter().all(|term| has(term.case)));
    let split: Vec<_> = combinations.map(|(_, whole)| (whole, seismic_terms(whole, |case| is_seismic_case(model, case)))).collect();
    let forces = |terms: &LoadCombination, member: usize, station: f64| member_forces_at_combined(model, terms, solved, member, station);
    let states = 0..split.len();
    steel_demands(
        model,
        states,
        |state, member, station| forces(split[state].0, member, station),
        |state, member, station| forces(&split[state].1, member, station),
        norm,
    )
}

/// Whether the project says that a load case is the earthquake.
pub(crate) fn is_seismic_case(model: &AnalysisModel, case: usize) -> bool {
    let listed =
        model.project.seismic_analysis.iter().flat_map(|analysis| &analysis.actions).any(|action| action.case == case && action.kind == ActionKind::Seismic);
    listed || model.project.case_limit_states.get(&case) == Some(&VerificationLimitState::Seismic)
}

pub(crate) fn length_of(model: &AnalysisModel, member: usize) -> f64 {
    let member = &model.members[member];
    (model.nodes[member.end].position - model.nodes[member.start].position).len()
}

/// The way of a member on plan, unless it is upright.
pub(crate) fn on_plan(model: &AnalysisModel, member: usize) -> Option<V3> {
    let member = &model.members[member];
    let along = model.nodes[member.end].position - model.nodes[member.start].position;
    let level = V3::new(along.x, along.y, 0.0);
    (level.len() > 1.0e-3 * along.len()).then(|| level.normalized())
}

/// A way on plan by the axis it follows, or by its angle from X.
pub(crate) fn heading(way: V3) -> String {
    let angle = way.y.atan2(way.x).to_degrees().rem_euclid(180.0);
    match angle {
        _ if !(1.0..=179.0).contains(&angle) => "X".into(),
        _ if (angle - 90.0).abs() < 1.0 => "Y".into(),
        _ => format!("{angle:.0}°"),
    }
}

/// Beyond this share the overstrength of the other direction on plan is said.
const APART: f64 = 1.25;

/// Npl,Rd of a steel member.
fn plastic_axial(model: &AnalysisModel, member: &Member) -> Result<f64, AnalysisError> {
    let data = &model.project.material_data[&member.material];
    match missing_factor(model, data) {
        Some(datum) => Err(missing(member, datum)),
        None => Ok(model.sections[member.section].area * data.yield_strength / confidence_factor(model, data) / data.gamma_m0),
    }
}

/// About which of its axes y and z a member bends in the vertical plane, as 0 or 1.
pub(crate) fn about_vertical(model: &AnalysisModel, member: usize) -> usize {
    let [_, y, z] = crate::solver::member_axes(model, &model.members[member]);
    usize::from(y.z.abs() > z.z.abs())
}

/// The shear that goes with the bending about y or about z.
pub(crate) fn across(forces: &MemberForces, axis: usize) -> f64 {
    [forces.shear_z, forces.shear_y][axis]
}

/// Moments under this are the rounding of the solver.
pub(crate) fn moment_rounding(model: &AnalysisModel, member: usize) -> f64 {
    let member = &model.members[member];
    1.0e-6 * model.sections[member.section].area.powf(1.5) * model.project.material_data[&member.material].yield_strength
}

/// Axial forces under this are the rounding of the solver.
pub(crate) fn axial_rounding(model: &AnalysisModel, member: usize) -> f64 {
    let member = &model.members[member];
    1.0e-6 * model.sections[member.section].area * model.project.material_data[&member.material].yield_strength
}

/// By how much the earthquake grows in a member; the shears go with their bending.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Growth {
    pub axial: f64,
    /// About y and about z.
    pub bending: [f64; 2],
    pub hinges: [Option<EndHinge>; 2],
}

/// The moment that brings an end of a column to its hinge, none at the other end.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EndHinge {
    pub station: f64,
    pub length: f64,
    /// About y or about z.
    pub axis: usize,
    pub added: f64,
    /// What the shear of the earthquake gains, whatever its sign.
    pub shear: f64,
}

impl Growth {
    pub(crate) fn whole(factor: f64) -> Self {
        Self { axial: factor, bending: [factor; 2], hinges: [None; 2] }
    }

    /// The forces at a station, `total`, with their part of the earthquake grown.
    pub(crate) fn of(&self, station: f64, total: MemberForces, part: MemberForces) -> MemberForces {
        let [about_y, about_z] = self.bending;
        let mut grown = MemberForces {
            axial: total.axial + (self.axial - 1.0) * part.axial,
            torsion: total.torsion + (self.axial - 1.0) * part.torsion,
            shear_z: total.shear_z + (about_y - 1.0) * part.shear_z,
            moment_y: total.moment_y + (about_y - 1.0) * part.moment_y,
            shear_y: total.shear_y + (about_z - 1.0) * part.shear_y,
            moment_z: total.moment_z + (about_z - 1.0) * part.moment_z,
        };
        for hinge in self.hinges.into_iter().flatten() {
            let left = hinge.added * (1.0 - (station - hinge.station).abs() / hinge.length);
            if hinge.axis == 0 {
                grown.moment_y += left;
                grown.shear_z += hinge.shear * part.shear_z.signum();
            } else {
                grown.moment_z += left;
                grown.shear_y += hinge.shear * part.shear_y.signum();
            }
        }
        grown
    }
}

/// Which sections along a member have their resistance checked, besides the buckling of the whole.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Sections {
    All,
    /// All but those where a hinge is taken to be.
    But([Option<f64>; 2]),
    None,
}

/// The checks of the resistance of a member.
const RESISTANCE: [VerificationKind; 5] = [
    VerificationKind::SteelElastic,
    VerificationKind::SteelPlastic,
    VerificationKind::SteelLateralTorsional,
    VerificationKind::SteelShearPanel,
    VerificationKind::SteelBeamColumn,
];

pub(crate) fn plus(forces: MemberForces, other: MemberForces, factor: f64) -> MemberForces {
    MemberForces {
        axial: forces.axial + factor * other.axial,
        shear_y: forces.shear_y + factor * other.shear_y,
        shear_z: forces.shear_z + factor * other.shear_z,
        torsion: forces.torsion + factor * other.torsion,
        moment_y: forces.moment_y + factor * other.moment_y,
        moment_z: forces.moment_z + factor * other.moment_z,
    }
}

/// The diagonals that push a column between its ends, where the code has none in a structure that dissipates or says nothing of them, with the reason.
fn refused_diagonals(model: &AnalysisModel, braces: &[usize], norm: &dyn NormPlugin) -> BTreeMap<usize, UnverifiedReason> {
    let pushing = crate::steel_k_bracing::k_diagonals(model, braces);
    let named = |brace: &usize| model.members[*brace].name.as_str();
    let reason = |brace: usize| {
        match norm.k_bracing_refused() {
        Ok(clause) => clause.map(|clause| {
            let message = trf(
                "{element}: diagonale di un controvento a K, che incontra le altre su una colonna tra i suoi estremi: {clause} non lo ammette in una struttura dissipativa",
                &[("element", &named(&brace)), ("clause", &clause.text)],
            );
            UnverifiedReason::Refused { message }
        }),
        Err(refusal) => Some(UnverifiedReason::refused(named(&brace), &refusal.into())),
    }
    };
    pushing.into_iter().filter_map(|brace| Some((brace, reason(brace)?))).collect()
}

/// The capacity design that the dissipative parts of steel make due, once for each case; a reason stands for each check that cannot be run.
pub(crate) fn verify_steel_structure(
    model: &AnalysisModel,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    seismic: Option<&SeismicShare>,
    rotation_of: crate::steel_eccentric::RotationOf,
    forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let earthquake = limit_state == VerificationLimitState::Seismic;
    let steel = (0..model.members.len()).any(|member| is_steel(model, member));
    if !steel || model.project.non_dissipative || !(earthquake || limit_state == VerificationLimitState::Ultimate) {
        return Ok(());
    }
    if stiffness_only(model, limit_state, norm) {
        return Ok(());
    }
    let due = norm.capacity_checks(Some(&model.project.ductility.id())).unwrap_or(CapacityChecks::ALL);
    let mut braces = if due.steel_bracing { diagonals(model) } else { Vec::new() };
    let refused = if earthquake { refused_diagonals(model, &braces, norm) } else { BTreeMap::new() };
    braces.retain(|brace| !refused.contains_key(brace));
    let mut frame = DissipativeFrame { model, case, limit_state, norm, braces, refused, report };
    if !earthquake {
        return frame.chevron_beams(None, forces_at);
    }
    if due.steel_bracing {
        frame.unseen_diagonals(seismic, forces_at)?;
    }
    frame.bracings(seismic, forces_at)?;
    if due.steel_frames {
        frame.moment_frames(seismic, forces_at)?;
        frame.pendulum(seismic, forces_at)?;
    }
    if due.steel_links {
        frame.eccentric_bracings(seismic, rotation_of, forces_at)?;
    }
    Ok(())
}

pub(crate) struct DissipativeFrame<'a> {
    pub(crate) model: &'a AnalysisModel,
    pub(crate) case: VerificationCase,
    pub(crate) limit_state: VerificationLimitState,
    pub(crate) norm: &'a dyn NormPlugin,
    pub(crate) braces: Vec<usize>,
    /// The diagonals that cannot be taken to dissipate; with one of them the bracings have no overstrength.
    refused: BTreeMap<usize, UnverifiedReason>,
    pub(crate) report: &'a mut VerificationReport,
}

impl<'a> DissipativeFrame<'a> {
    pub(crate) fn member(&self, index: usize) -> &'a Member {
        &self.model.members[index]
    }

    pub(crate) fn refused(&self, member: usize, error: &AnalysisError) -> UnverifiedReason {
        UnverifiedReason::refused(&self.member(member).name, error)
    }

    pub(crate) fn open(&mut self, member: usize, kind: VerificationKind, reason: UnverifiedReason) {
        self.report.cannot_verify(member, self.case, self.limit_state, kind, reason);
    }

    pub(crate) fn push(
        &mut self,
        member: usize,
        station: f64,
        kind: VerificationKind,
        utilization: f64,
        satisfied: bool,
        formula: &str,
        values: Vec<VerificationValue>,
    ) {
        push_entry(self.report, member, self.case, self.limit_state, station, kind, utilization, satisfied, formula, values);
    }

    pub(crate) fn layout(&self, brace: usize) -> Option<SteelBracing> {
        self.model.member_verification.get(&brace)?.steel_ductility?.bracing
    }

    /// Whether the code lets a diagonal work in tension alone.
    fn tension_alone(&self, brace: usize) -> Result<bool, AnalysisError> {
        let layout = self.layout(brace).ok_or_else(|| missing(self.member(brace), "schema dei controventi"))?;
        Ok(self.norm.bracing_in_tension_alone(layout)?)
    }

    /// The checks of the concentric bracings.
    fn bracings(
        &mut self,
        seismic: Option<&SeismicShare>,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<(), AnalysisError> {
        for (brace, reason) in self.refused.clone() {
            self.open(brace, VerificationKind::SteelBraceAnalysis, reason.clone());
            self.open(brace, VerificationKind::SteelBraceHomogeneity, reason);
        }
        let Some(first) = self.braces.first().or(self.refused.keys().next()).copied() else { return Ok(()) };
        self.joints();
        if self.refused.is_empty() {
            self.balance(first);
        }
        let Some(seismic) = seismic else {
            let chevron = self.braces.iter().any(|brace| self.layout(*brace) == Some(SteelBracing::Chevron));
            self.not_told(first, &[VerificationKind::SteelBracedFrame, VerificationKind::SteelBraceHomogeneity, VerificationKind::SteelBraceAnalysis]);
            if chevron {
                self.not_told(first, &[VerificationKind::SteelChevronBeam]);
            }
            return Ok(());
        };
        self.analysis(seismic)?;
        let overstrength = match self.refused.values().next() {
            Some(reason) => Err(reason.clone()),
            None => self.overstrength(&seismic.demands.braces),
        };
        self.beams_and_columns(overstrength, seismic, forces_at)?;
        self.chevron_beams(Some(seismic), forces_at)
    }

    /// Names the leaning members that work in the earthquake and that no check of the bracings sees, their kind being another.
    fn unseen_diagonals(
        &mut self,
        seismic: Option<&SeismicShare>,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<(), AnalysisError> {
        let heights = |member: &Member| {
            let [start, end] = [member.start, member.end].map(|node| self.model.nodes[node].position.z);
            [start.min(end), start.max(end)]
        };
        let columns: Vec<_> = self.model.members.iter().filter(|member| member.kind == MemberKind::Column).map(heights).collect();
        for index in 0..self.model.members.len() {
            let member = self.member(index);
            let [low, high] = heights(member);
            let slope = (high - low) / length_of(self.model, index);
            // Neither a floor nor a post, by a degree; a rafter covers a small part of the columns that stand beside it.
            let leans = slope > 0.0175 && slope < 0.99985;
            let between = columns.iter().any(|[foot, top]| high.min(*top) - low.max(*foot) >= 0.5 * (top - foot));
            if member.kind == MemberKind::Brace || !is_steel(self.model, index) || !leans || !between {
                continue;
            }
            let axial = match seismic {
                Some(seismic) => (seismic.part)(index, 0.0)?.axial,
                None => forces_at(index, 0.0)?.axial,
            };
            if axial.abs() > axial_rounding(self.model, index) {
                let message = trf(
                    "{element}: è inclinata tra due piani e non è di tipo controvento: le verifiche dei controventi non la vedono",
                    &[("element", &member.name)],
                );
                self.report.note(VerificationNote {
                    member: Some(index),
                    shell: None,
                    case: self.case,
                    limit_state: self.limit_state,
                    kind: VerificationKind::SteelBracedFrame,
                    utilization: None,
                    message,
                    not_asked: Vec::new(),
                });
            }
        }
        Ok(())
    }

    /// Npl,Rd.
    pub(crate) fn plastic_axial(&self, member: usize) -> Result<f64, AnalysisError> {
        plastic_axial(self.model, self.member(member))
    }

    /// Vpl,Rd of the shears that go with the bending about y and about z.
    pub(crate) fn plastic_shear(&self, index: usize) -> Result<[f64; 2], UnverifiedReason> {
        let member = self.member(index);
        let shape = SectionShape::of(self.model, member.section).ok_or(UnverifiedReason::UnknownShape)?;
        let areas = shape.shear_areas(self.norm).map_err(|error| self.refused(index, &error))?.ok_or(UnverifiedReason::ShapeNotCovered)?;
        let data = factored_material(self.model, member).map_err(|error| self.refused(index, &error))?;
        let strength = data.yield_strength / confidence_factor(self.model, data);
        let unit = self.norm.steel_plate_shear(1.0, strength, data.gamma_m0).map_err(|refusal| self.refused(index, &refusal.into()))?;
        Ok([areas[1] * unit, areas[0] * unit])
    }

    /// The analysis does not tell the earthquake from the vertical loads.
    pub(crate) fn not_told(&mut self, member: usize, kinds: &[VerificationKind]) {
        let message = tr("Gerarchia delle resistenze: azione sismica non distinta dai carichi verticali in questa analisi");
        for kind in kinds {
            self.open(member, *kind, UnverifiedReason::Refused { message: message.into() });
        }
    }

    /// Where the code leaves the compressed diagonals out, two that oppose one another cannot both take the earthquake.
    fn analysis(&mut self, seismic: &SeismicShare) -> Result<(), AnalysisError> {
        let kind = VerificationKind::SteelBraceAnalysis;
        let mut working = Vec::new();
        for brace in self.braces.clone() {
            match self.tension_alone(brace) {
                Err(error) => self.open(brace, kind, self.refused(brace, &error)),
                Ok(false) => {}
                Ok(true) => {
                    let rounding = axial_rounding(self.model, brace);
                    if (seismic.part)(brace, 0.0)?.axial.abs() > rounding {
                        working.push(brace);
                    }
                }
            }
        }
        for (place, first) in working.iter().enumerate() {
            let against: Vec<usize> = working[place + 1..].iter().copied().filter(|second| self.oppose(*first, *second)).collect();
            for second in against {
                let (element, other) = (&self.member(second).name, &self.member(*first).name);
                let message = trf(
                    "{element} e {other}: lavorano insieme nel modello, la norma considera le sole diagonali tese",
                    &[("element", element), ("other", other)],
                );
                self.open(second, kind, UnverifiedReason::Refused { message });
            }
        }
        Ok(())
    }

    /// Whether two diagonals of one layout are never pulled together: those that cross, or those of a storey that lean opposite ways in one plane.
    pub(crate) fn oppose(&self, first: usize, second: usize) -> bool {
        let ends = |index: usize| {
            let member = self.member(index);
            [member.start, member.end].map(|node| self.model.nodes[node].position)
        };
        let ([a, b], [c, d]) = (ends(first), ends(second));
        let (u, v) = ((b - a).normalized(), (d - c).normalized());
        let normal = u.cross(v);
        let size = (b - a).len().min((d - c).len());
        if self.layout(first) != self.layout(second) || normal.len() < 1.0e-3 || normal.normalized().dot(c - a).abs() > 1.0e-3 * size {
            return false;
        }
        if self.layout(first) == Some(SteelBracing::Crossed) {
            // Where the two lines meet, from the start of each; the pieces that meet in the middle of a cross have only braces there.
            let along = |from: V3, to: V3, other: V3| (to - from).cross(other).dot(normal) / normal.dot(normal);
            let (s, t) = (along(a, c, v), along(a, c, u));
            let inside = |value: f64, length: f64| value > 1.0e-3 * size && value < length - 1.0e-3 * size;
            let shared =
                [self.member(first).start, self.member(first).end].into_iter().find(|node| [self.member(second).start, self.member(second).end].contains(node));
            let braces_alone = |node: usize| {
                self.model.members.iter().filter(|member| [member.start, member.end].contains(&node)).all(|member| member.kind == MemberKind::Brace)
            };
            return shared.map_or(inside(s, (b - a).len()) && inside(t, (d - c).len()), braces_alone);
        }
        let upright = normal.normalized().z.abs() < 1.0e-3;
        let lean = |direction: V3| direction.z * (direction.x + direction.y);
        let same_storey = a.z.max(b.z).min(c.z.max(d.z)) - a.z.min(b.z).max(c.z.min(d.z)) > 1.0e-3 * size;
        upright && same_storey && lean(u) * lean(v) < 0.0
    }

    /// Npl,Rd over the demand of each diagonal, their homogeneity, and the least of them with the factor of the steel; or why there is none.
    fn overstrength(&mut self, demands: &BraceDemands) -> Result<[f64; 2], UnverifiedReason> {
        let kind = VerificationKind::SteelBraceHomogeneity;
        let mut factors = Vec::with_capacity(self.braces.len());
        let mut material = 0.0_f64;
        let mut stopped = None;
        for brace in self.braces.clone() {
            let member = self.member(brace);
            let answer = self.tension_alone(brace).and_then(|tension| Ok((tension, plastic_axial(self.model, member)?)));
            let reason = match answer {
                Err(error) => self.refused(brace, &error),
                Ok((tension, capacity)) => {
                    let [pulled, pushed] = demands.get(&brace).copied().unwrap_or_default();
                    let demand = if tension { pulled } else { pulled.max(pushed) };
                    if demand > 1.0e-6 * capacity {
                        factors.push((brace, capacity / demand));
                        continue;
                    }
                    UnverifiedReason::Refused { message: trf("{element}: nessuna trazione sismica nella diagonale", &[("element", &member.name)]) }
                }
            };
            self.open(brace, kind, reason.clone());
            stopped.get_or_insert(reason);
        }
        if let Some(reason) = stopped {
            return Err(reason);
        }
        for brace in &self.braces {
            let strength = self.model.project.material_data[&self.member(*brace).material].yield_strength;
            let growth = self.norm.dissipative_steel_overstrength(strength).map_err(|refusal| self.refused(*brace, &refusal.into()));
            match growth {
                Ok(growth) => material = material.max(growth),
                Err(reason) => stopped = stopped.or(Some(reason)),
            }
        }
        let formula = tr("Diagonali dissipative: Ω massimo/minimo su limite");
        self.homogeneity(&factors, kind, formula, crate::check_steel_brace_homogeneity);
        self.ways_apart(&factors, VerificationKind::SteelBracedFrame);
        let least = factors.iter().map(|(_, factor)| *factor).fold(f64::INFINITY, f64::min);
        stopped.map_or(Ok([least, material]), Err)
    }

    /// The greatest over the least overstrength of the dissipative parts, with the two that have them.
    pub(crate) fn homogeneity(
        &mut self,
        factors: &[(usize, f64)],
        kind: VerificationKind,
        formula: &str,
        check: fn(&[f64], &dyn NormPlugin) -> Result<crate::SteelLinkHomogeneityCheck, AnalysisError>,
    ) {
        let by_size = |a: &&(usize, f64), b: &&(usize, f64)| a.1.total_cmp(&b.1);
        let (Some(&(weakest, _)), Some(&(strongest, _))) = (factors.iter().min_by(by_size), factors.iter().max_by(by_size)) else { return };
        match check(&factors.iter().map(|(_, factor)| *factor).collect::<Vec<_>>(), self.norm) {
            Err(error) => self.open(weakest, kind, self.refused(weakest, &error)),
            Ok(check) => {
                let of = |label: String, value: f64| VerificationValue { label, value };
                let values = vec![
                    of(trf("Ω minimo, {element} [-]", &[("element", &self.member(weakest).name)]), check.minimum),
                    of(trf("Ω massimo, {element} [-]", &[("element", &self.member(strongest).name)]), check.maximum),
                    value("Ω massimo/minimo [-]", check.ratio),
                ];
                self.push(weakest, 0.0, kind, check.utilization, check.satisfied, formula, values);
            }
        }
    }

    /// Says when the dissipative parts of the other direction on plan ask their columns for more than the whole structure gives them.
    pub(crate) fn ways_apart(&mut self, factors: &[(usize, f64)], kind: VerificationKind) {
        let by_size = |a: &&(usize, f64), b: &&(usize, f64)| a.1.total_cmp(&b.1);
        let Some(&(weakest, least)) = factors.iter().min_by(by_size) else { return };
        let Some(way) = on_plan(self.model, weakest) else { return };
        let across = |member: usize| on_plan(self.model, member).filter(|other| other.dot(way).abs() < std::f64::consts::FRAC_1_SQRT_2 - 1.0e-9);
        let Some(&(member, own)) = factors.iter().filter(|(member, _)| across(*member).is_some()).min_by(by_size) else { return };
        let Some(other) = across(member).filter(|_| own > APART * least) else { return };
        let number = |value: f64| format!("{value:.2}");
        let message = trf(
            "Ω minimo {least} in direzione {way} e {own} in direzione {other}: tutta la struttura cresce con {least}, e le colonne che servono la direzione {other} crescono meno di quanto chiedono i suoi elementi dissipativi",
            &[("least", &number(least)), ("way", &heading(way)), ("own", &number(own)), ("other", &heading(other))],
        );
        let (case, limit_state) = (self.case, self.limit_state);
        self.report.note(VerificationNote { member: Some(member), shell: None, case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
    }

    /// The worst line of the checks run aside becomes that of the member, and what they left open stays open.
    fn fold(
        &mut self,
        member: usize,
        kind: VerificationKind,
        formula: &str,
        aside: VerificationReport,
        keep: &[VerificationKind],
        said: Vec<VerificationValue>,
    ) {
        let kept = |other: &VerificationKind| keep.contains(other);
        let worse = |a: &&crate::VerificationEntry, b: &&crate::VerificationEntry| b.satisfied.cmp(&a.satisfied).then(a.utilization.total_cmp(&b.utilization));
        if let Some(entry) = aside.entries.iter().filter(|entry| kept(&entry.kind)).max_by(worse) {
            self.push(member, entry.station, kind, entry.utilization, entry.satisfied, formula, [said, entry.values.clone()].concat());
        }
        let design = self.model.member_verification.get(&member);
        let absent = match design {
            Some(design) if design.steel_effective_length.is_some() => design.steel_curve.is_none().then_some("curva di instabilità"),
            _ => Some("lunghezza libera di inflessione"),
        };
        for check in aside.not_verified.into_iter().filter(|check| kept(&check.kind)) {
            let reason = match (check.reason, absent) {
                (UnverifiedReason::MissingData, Some(datum)) => self.refused(member, &missing(self.member(member), datum)),
                (reason, _) => reason,
            };
            self.open(member, kind, reason);
        }
    }

    /// The buckling of the beams and of the columns that the bracing loads, with the earthquake grown until the first diagonal yields.
    fn beams_and_columns(
        &mut self,
        overstrength: Result<[f64; 2], UnverifiedReason>,
        seismic: &SeismicShare,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<(), AnalysisError> {
        let kind = VerificationKind::SteelBracedFrame;
        for index in 0..self.model.members.len() {
            let member = self.member(index);
            if !matches!(member.kind, MemberKind::Beam | MemberKind::Column) || !is_steel(self.model, index) {
                continue;
            }
            let length = length_of(self.model, index);
            let rounding = axial_rounding(self.model, index);
            let axial = (seismic.part)(index, 0.0)?.axial.abs().max((seismic.part)(index, length)?.axial.abs());
            if axial <= rounding {
                continue;
            }
            let [least, material] = match &overstrength {
                Ok(factors) => *factors,
                Err(reason) => {
                    self.open(index, kind, reason.clone());
                    continue;
                }
            };
            let growth = (least * material).max(1.0);
            let growing = Growth::whole(growth);
            let mut grown = |member: usize, station: f64| Ok(growing.of(station, forces_at(member, station)?, (seismic.part)(member, station)?));
            let mut aside = VerificationReport::default();
            let outcome =
                crate::member_stability_report::verify_steel_member(self.model, index, self.case, self.limit_state, &mut grown, &mut aside, self.norm);
            if let Err(error) = outcome {
                self.open(index, kind, self.refused(index, &error));
            }
            let said = vec![value("Ω minimo [-]", least), value("Amplificazione del sisma [-]", growth)];
            let formula = tr("Telai controventati: stabilità quando le diagonali si plasticizzano");
            self.fold(index, kind, formula, aside, &[VerificationKind::SteelBeamColumn], said);
        }
        Ok(())
    }

    /// The joints against the yielding of their diagonal.
    fn joints(&mut self) {
        let kind = VerificationKind::SteelBraceJoint;
        for (brace, end) in self.braces.clone().into_iter().flat_map(|brace| [(brace, 0), (brace, 1)]) {
            let member = self.member(brace);
            let data = &self.model.project.material_data[&member.material];
            let area = self.model.sections[member.section].area;
            let joint = self.model.member_verification.get(&brace).and_then(|design| design.steel_joints[end]).unwrap_or_default();
            let answer = plastic_axial(self.model, member).and_then(|capacity| {
                self.norm.dissipative_steel_overstrength(data.yield_strength)?;
                let resistance = joint.axial.ok_or_else(|| missing(member, "capacità dei collegamenti della diagonale"))?;
                if data.ultimate_strength <= 0.0 && joint.holes != SteelJointHoles::None {
                    return Err(missing(member, "tensione di rottura"));
                }
                let (strengths, factors) = ([data.yield_strength, data.ultimate_strength], [data.gamma_m0, data.gamma_m2]);
                Ok((resistance, crate::check_steel_brace_joint(resistance, joint.holes, capacity, area, strengths, factors, self.norm)?))
            });
            let station = if end == 0 { 0.0 } else { length_of(self.model, brace) };
            match answer {
                Err(error) => self.open(brace, kind, self.refused(brace, &error)),
                Ok((resistance, check)) => {
                    let values = vec![value("Capacità richiesta [N]", check.required_resistance), value("Capacità [N]", resistance)];
                    let formula = tr("Collegamenti: plasticizzazione della diagonale/capacità");
                    self.push(brace, station, kind, check.utilization, check.utilization <= 1.0, formula, values);
                    if let Some([net, least]) = check.net_area {
                        let values = vec![value("Area resistente/lorda [-]", net), value("Rapporto minimo [-]", least)];
                        let formula = tr("Collegamenti bullonati: area resistente della diagonale");
                        self.push(brace, station, kind, least / net, net >= least, formula, values);
                    }
                }
            }
        }
    }

    /// Resistance and buckling of a member with the earthquake grown; `sections` are those whose resistance is checked.
    pub(crate) fn when_grown(
        &mut self,
        index: usize,
        growth: Growth,
        sections: Sections,
        (kind, formula, said): (VerificationKind, &str, Vec<VerificationValue>),
        seismic: &SeismicShare,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<(), AnalysisError> {
        let mut aside = VerificationReport::default();
        let mut grown = |member: usize, station: f64| Ok(growth.of(station, forces_at(member, station)?, (seismic.part)(member, station)?));
        self.resistance(index, sections, &mut grown, &mut aside)?;
        self.fold(index, kind, formula, aside, &RESISTANCE, said);
        Ok(())
    }

    /// The beams on which the diagonals of a V meet: without them out of an earthquake, with what is left of them in one.
    fn chevron_beams(
        &mut self,
        seismic: Option<&SeismicShare>,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<(), AnalysisError> {
        let kind = VerificationKind::SteelChevronBeam;
        for found in self.spans() {
            let span = match found {
                Ok(span) => span,
                Err((member, reason)) => {
                    self.open(member, kind, reason);
                    continue;
                }
            };
            let share = match self.norm.buckled_brace_share() {
                Ok(share) => share,
                Err(refusal) => {
                    for (beam, ..) in &span.beams {
                        self.open(*beam, kind, self.refused(*beam, &refusal.clone().into()));
                    }
                    continue;
                }
            };
            let axis = span.axis;
            // Where each diagonal pulls the beam, its direction from there, its force without the earthquake, that of the earthquake and Npl,Rd.
            let mut pulls = Vec::new();
            let mut stopped = None;
            for (apex, at) in &span.apexes {
                for brace in self.chevrons_at(*apex) {
                    let member = self.member(brace);
                    let (station, other) = if member.start == *apex { (0.0, member.end) } else { (length_of(self.model, brace), member.start) };
                    let direction = (self.model.nodes[other].position - self.model.nodes[*apex].position).normalized();
                    let whole = forces_at(brace, station)?.axial;
                    let shaken = seismic.map_or(Ok(0.0), |seismic| (seismic.part)(brace, station).map(|forces| forces.axial))?;
                    match plastic_axial(self.model, member) {
                        Ok(capacity) => pulls.push((*at, direction, whole - shaken, shaken, capacity)),
                        Err(error) => stopped = Some(self.refused(brace, &error)),
                    }
                }
            }
            if let Some(reason) = stopped {
                self.open(span.beams[0].0, kind, reason);
                continue;
            }
            // The storey shear that enters the diagonals grows from that of the analysis to that of their mechanism, and the axial force of the beam with it.
            let shaken: f64 = pulls.iter().map(|(_, direction, _, shaken, _)| (shaken * direction.dot(axis)).abs()).sum();
            let rounding = 1.0e-6 * pulls.iter().map(|pull| pull.4).sum::<f64>();
            if seismic.is_some() && shaken <= rounding {
                continue;
            }
            let sways: &[f64] = if seismic.is_some() { &[1.0, -1.0] } else { &[0.0] };
            for (beam, start, along) in &span.beams {
                let mut aside = VerificationReport::default();
                let mut unbalanced = 0.0_f64;
                let held = self.held_ends(&span, (*beam, *start, *along), seismic, forces_at)?;
                for sway in sways {
                    // What a diagonal has in the mechanism: a storey that moves along the axis pulls those that lean that way.
                    let left = |direction: V3, capacity: f64| match sway * direction.dot(axis) * direction.z {
                        _ if *sway == 0.0 => 0.0,
                        leans if leans > 0.0 => capacity,
                        _ => -share * capacity,
                    };
                    let growth = pulls.iter().map(|(_, direction, _, _, capacity)| (left(*direction, *capacity) * direction.dot(axis)).abs()).sum::<f64>();
                    let growth = if seismic.is_some() { growth / shaken } else { 0.0 };
                    let changes: Vec<(f64, V3)> =
                        pulls.iter().map(|(at, direction, still, _, capacity)| (*at, *direction * (left(*direction, *capacity) - still))).collect();
                    let vertical: f64 = pulls.iter().map(|(_, direction, _, _, capacity)| left(*direction, *capacity) * direction.z).sum();
                    unbalanced = if vertical.abs() > unbalanced.abs() { vertical } else { unbalanced };
                    let mut forces = |member: usize, station: f64| {
                        let mut forces = forces_at(member, station)?;
                        if let Some(seismic) = seismic {
                            let shaken = (seismic.part)(member, station)?;
                            forces = plus(forces, shaken, -1.0);
                            forces.axial += growth * shaken.axial;
                        }
                        Ok(span.loaded(self.model, member, *start, *along, station, forces, &changes))
                    };
                    self.resistance(*beam, Sections::All, &mut forces, &mut aside)?;
                }
                let (formula, said) = if seismic.is_some() {
                    let said = vec![value("Forza verticale delle diagonali [N]", unbalanced)];
                    let formula = if held {
                        tr("Trave dei controventi a V: dopo la plasticizzazione delle diagonali, momenti d'estremità dell'analisi")
                    } else {
                        tr("Trave dei controventi a V: dopo la plasticizzazione delle diagonali")
                    };
                    (formula, said)
                } else {
                    let formula = if held {
                        tr("Trave dei controventi a V: senza il sostegno delle diagonali, momenti d'estremità dell'analisi")
                    } else {
                        tr("Trave dei controventi a V: senza il sostegno delle diagonali")
                    };
                    (formula, Vec::new())
                };
                self.fold(*beam, kind, formula, aside, &RESISTANCE, said);
            }
        }
        Ok(())
    }

    /// Whether the beam that a piece belongs to has moments at the supports that the piece reaches, the earthquake aside.
    fn held_ends(
        &self,
        span: &Span,
        (beam, start, along): (usize, f64, f64),
        seismic: Option<&SeismicShare>,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<bool, AnalysisError> {
        for station in [0.0, length_of(self.model, beam)] {
            let place = start + along * station;
            if place.min(span.length - place).abs() > 1.0e-6 * span.length {
                continue;
            }
            let mut forces = forces_at(beam, station)?;
            if let Some(seismic) = seismic {
                forces = plus(forces, (seismic.part)(beam, station)?, -1.0);
            }
            if forces.moment_y.abs().max(forces.moment_z.abs()) > moment_rounding(self.model, beam) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The section all along a member and its buckling, under the forces given.
    fn resistance(
        &self,
        index: usize,
        sections: Sections,
        forces: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
        aside: &mut VerificationReport,
    ) -> Result<(), AnalysisError> {
        let (model, member) = (self.model, self.member(index));
        let mut forces = |member: usize, station: f64| forces(member, station);
        let mut run = || -> Result<(), AnalysisError> {
            let free = |station: &f64| match sections {
                Sections::All => true,
                Sections::But(hinges) => hinges.iter().flatten().all(|hinge| (hinge - station).abs() > 1.0e-9),
                Sections::None => false,
            };
            for station in control_stations(model, index, length_of(model, index)).into_iter().filter(free) {
                let forces = forces(index, station)?;
                verify_steel_section(model, index, self.case, self.limit_state, station, forces, aside, self.norm)?;
            }
            crate::member_stability_report::verify_steel_member(model, index, self.case, self.limit_state, &mut forces, aside, self.norm)
        };
        if let Err(error) = run() {
            let reason = UnverifiedReason::refused(&member.name, &error);
            aside.cannot_verify(index, self.case, self.limit_state, VerificationKind::SteelElastic, reason);
        }
        Ok(())
    }

    fn chevrons_at(&self, node: usize) -> Vec<usize> {
        let here = |brace: &usize| [self.member(*brace).start, self.member(*brace).end].contains(&node);
        self.braces.iter().copied().filter(here).filter(|brace| self.layout(*brace) == Some(SteelBracing::Chevron)).collect()
    }

    /// The beams of the V bracings from column to column, or the diagonals that meet on none.
    fn spans(&self) -> Vec<Result<Span, (usize, UnverifiedReason)>> {
        let mut spans: Vec<Result<Span, _>> = Vec::new();
        for brace in self.braces.iter().copied().filter(|brace| self.layout(*brace) == Some(SteelBracing::Chevron)) {
            let ends = [self.member(brace).start, self.member(brace).end];
            let Some(apex) = ends.into_iter().find(|node| self.chevrons_at(*node).len() > 1 && !self.meets_column(*node)) else {
                let message = trf("{element}: nessun'altra diagonale con cui formare una V", &[("element", &self.member(brace).name)]);
                spans.push(Err((brace, UnverifiedReason::Refused { message })));
                continue;
            };
            let known = |span: &Result<Span, _>| span.as_ref().is_ok_and(|span: &Span| span.apexes.iter().any(|(node, _)| *node == apex));
            // On the ground there is no beam to bend.
            if spans.iter().any(known) || self.model.nodes[apex].support.uz {
                continue;
            }
            spans.push(self.span(brace, apex).map_err(|message| (brace, UnverifiedReason::Refused { message })));
        }
        spans
    }

    pub(crate) fn meets_column(&self, node: usize) -> bool {
        self.model.members.iter().any(|member| member.kind == MemberKind::Column && [member.start, member.end].contains(&node))
    }

    /// The beam that goes on from a node along a direction.
    pub(crate) fn beam_along(&self, node: usize, direction: V3) -> Option<(usize, usize)> {
        self.model.members.iter().enumerate().filter(|(index, member)| member.kind == MemberKind::Beam && is_steel(self.model, *index)).find_map(
            |(index, member)| {
                let other = if member.start == node { member.end } else { (member.end == node).then_some(member.start)? };
                let along = (self.model.nodes[other].position - self.model.nodes[node].position).normalized();
                (along.dot(direction) > 1.0 - 1.0e-6).then_some((index, other))
            },
        )
    }

    fn span(&self, brace: usize, apex: usize) -> Result<Span, String> {
        let position = |node: usize| self.model.nodes[node].position;
        let level = |vector: V3| V3::new(vector.x, vector.y, 0.0).normalized();
        let leaning = level(position(self.member(brace).end) - position(self.member(brace).start));
        let axis =
            self.model.members.iter().filter(|member| member.kind == MemberKind::Beam && [member.start, member.end].contains(&apex)).find_map(|member| {
                let along = (position(member.end) - position(member.start)).normalized();
                (level(along).dot(leaning).abs() > 1.0 - 1.0e-3).then_some(along)
            });
        let element = &self.member(brace).name;
        let axis = axis.ok_or_else(|| trf("{element}: nessuna trave in acciaio al vertice della V", &[("element", element)]))?;
        let mut sides = [Vec::new(), Vec::new()];
        let mut ends = [apex; 2];
        for (side, direction) in [axis * -1.0, axis].into_iter().enumerate() {
            while !self.meets_column(ends[side]) && !self.model.nodes[ends[side]].support.uz {
                let Some((beam, next)) = self.beam_along(ends[side], direction) else { break };
                sides[side].push((beam, ends[side], next));
                ends[side] = next;
            }
            // Something else has to hold the beam where it stops.
            let last = sides[side].last().map(|(beam, ..)| *beam);
            let held =
                |(index, member): (usize, &Member)| Some(index) != last && member.kind != MemberKind::Brace && [member.start, member.end].contains(&ends[side]);
            if ends[side] == apex || !(self.model.nodes[ends[side]].support.uz || self.model.members.iter().enumerate().any(held)) {
                return Err(trf("{element}: trave al vertice della V senza un appoggio per lato", &[("element", element)]));
            }
        }
        let start = position(ends[0]);
        let at = |node: usize| (position(node) - start).dot(axis);
        let [before, after] = sides;
        let beams: Vec<_> = before.into_iter().rev().map(|(beam, near, far)| (beam, far, near)).chain(after).collect();
        let nodes = beams.iter().skip(1).map(|(_, node, _)| *node);
        let apexes = nodes.filter(|node| self.chevrons_at(*node).len() > 1).map(|node| (node, at(node))).collect();
        let beams = beams
            .into_iter()
            .map(|(beam, ..)| (beam, at(self.member(beam).start), if at(self.member(beam).end) > at(self.member(beam).start) { 1.0 } else { -1.0 }))
            .collect();
        Ok(Span { axis, length: at(ends[1]), beams, apexes })
    }
}

/// A beam of a V bracing, all its pieces between two supports.
struct Span {
    axis: V3,
    length: f64,
    /// Each piece with the place of its start along the axis and the way it goes.
    beams: Vec<(usize, f64, f64)>,
    /// Nodes where the diagonals meet, with their place.
    apexes: Vec<(usize, f64)>,
}

impl Span {
    /// The forces of a piece with other point loads on the beam between its supports; its end moments stay, in equilibrium with the loads.
    fn loaded(&self, model: &AnalysisModel, member: usize, start: f64, along: f64, station: f64, forces: MemberForces, loads: &[(f64, V3)]) -> MemberForces {
        let [_, y, z] = crate::solver::member_axes(model, &model.members[member]);
        let (place, middle) = (start + along * station, start + along * length_of(model, member) / 2.0);
        let mut output = forces;
        for (at, load) in loads {
            let (moment, slope) = if middle < *at {
                ((self.length - at) * place / self.length, (self.length - at) / self.length)
            } else {
                (at * (self.length - place) / self.length, -at / self.length)
            };
            let (across_y, across_z) = (load.dot(y), load.dot(z));
            output.moment_y -= across_z * moment;
            output.moment_z -= across_y * moment;
            output.shear_y += across_y * slope * along;
            output.shear_z += across_z * slope * along;
        }
        output
    }
}
