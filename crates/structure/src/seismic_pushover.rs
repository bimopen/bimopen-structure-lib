// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Nonlinear static analysis of a building with plastic hinges: runs, targets and the state of the structure at each target.
//!
//! First-order theory: θ tells where that is not enough.

use crate::accidental_eccentricity::accidental_torques;
use crate::hinge_path::{Followed, HingeLaw, Influence, Path};
use crate::masonry_curve::{MasonryBuilding, MasonryRun};
use crate::seismic_demand::{Working, add, limit_state_name};
use crate::static_seismic::main_mode;
use crate::storey::worst_drift;
use crate::{
    AnalysisError, AnalysisModel, CapacityPoint, CombinationTerm, CurveEnd, DisplacementDemand, EntityKind, EquivalentBilinear, LoadCombination, ModalMode,
    ModalResult, NodeLoad, PathPoint, SeismicAction, SeismicIssue, Storey, V3, modal_response,
};
use bimopen_structure_norm_api::{Answer, DriftLimitKind, NormPlugin, PrincipalForces, PushoverBuilding, PushoverMode, Refusal};

/// A curve that shows no collapse stops at this share of the height: displacements are no longer small.
const GREATEST_DRIFT: f64 = 0.1;
/// The text names the turrets without defining them. Here they are the topmost levels with less than half the plan of the
/// level they stand on and, together, less than a tenth of the mass; what is left out is reported.
const TURRET_PLAN: f64 = 0.5;
const TURRET_MASS: f64 = 0.1;

/// The horizontal forces of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushoverDistribution {
    /// Group 1: accelerations in the shape of the fundamental mode.
    FundamentalMode,
    /// Group 1: storey forces of the linear dynamic analysis.
    StoreyForces,
    /// Group 2 a): uniform accelerations.
    UniformAcceleration,
    /// Group 1: accelerations that grow with the height.
    StaticForces,
}

/// One curve and its target at the limit state.
#[derive(Clone, Debug, PartialEq)]
pub struct PushoverRun {
    pub axis: usize,
    pub distribution: PushoverDistribution,
    /// Sense of the forces and side of the accidental eccentricity.
    pub positive: bool,
    pub eccentricity_positive: bool,
    /// Vertical loads, among [`crate::SeismicDemand::gravity`].
    pub gravity: usize,
    /// The control point: the centre of mass of the last level, or an extremity of its plan.
    pub control: V3,
    pub at_extremity: bool,
    /// A node of the last level.
    pub control_node: usize,
    /// Displacement of the control point, and base shear.
    pub curve: Vec<CapacityPoint>,
    pub end: CurveEnd,
    pub bilinear: EquivalentBilinear,
    pub demand: DisplacementDemand,
    /// Displacement of the equivalent system that the limit state admits: its ultimate one but in a building of masonry.
    pub capacity: f64,
    /// Share of the mass of the fundamental mode along the forces.
    pub mode_mass: f64,
    pub masonry: Option<MasonryRun>,
    /// Rotation of every hinge at the target, or at the end of the curve when this comes first.
    pub rotations: Vec<f64>,
}

impl PushoverRun {
    /// Displacement asked for over the one admitted.
    pub fn utilization(&self) -> f64 {
        self.demand.equivalent / self.capacity
    }
}

/// The plastic hinges of the analysed model.
pub(crate) struct Hinges {
    /// The two nodes of each hinge and its rotation.
    nodes: Vec<(usize, usize, usize)>,
    laws: Vec<HingeLaw>,
    /// The case of a unit plastic rotation of each hinge.
    units: Vec<usize>,
}

impl Hinges {
    /// The model with its hinges as elastic links.
    pub fn insert(model: &AnalysisModel) -> Result<(AnalysisModel, Self), AnalysisError> {
        let mut hinged = crate::plastic_hinge_model(model)?;
        let mut hinges = Self { nodes: Vec::new(), laws: Vec::new(), units: Vec::new() };
        for (index, (member, _)) in (model.links.len()..hinged.links.len()).zip(crate::pushover::plastic_hinges(model)) {
            let link = &mut hinged.links[index];
            let invalid = AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index };
            let (dof, material) =
                link.materials.iter().enumerate().find_map(|(dof, material)| material.map(|material| (dof, material))).ok_or(invalid.clone())?;
            let law = HingeLaw::new(&hinged.project.uniaxial_materials[material], member).ok_or(invalid)?;
            link.materials[dof] = Some(hinged.project.uniaxial_materials.len());
            hinges.nodes.push((link.start, link.end, dof));
            hinged.project.uniaxial_materials.push(crate::UniaxialMaterial {
                kind: crate::UniaxialKind::Elastic,
                stiffness: law.stiffness,
                ..Default::default()
            });
            hinges.laws.push(law);
        }
        Ok((hinged, hinges))
    }

    /// One case for the unit plastic rotation of each hinge.
    pub fn solve_units(&mut self, working: &mut Working) -> Result<(), AnalysisError> {
        for (index, ((start, end, dof), law)) in self.nodes.iter().zip(&self.laws).enumerate() {
            let mut axis = [0.0; 3];
            axis[dof - 3] = law.stiffness;
            let moment = V3::new(axis[0], axis[1], axis[2]);
            let at = |node: usize, moment: V3| NodeLoad { case: 0, node, force: V3::ZERO, moment };
            let case = working.push_case(format!("H{}", index + 1), vec![at(*start, moment * -1.0), at(*end, moment)]);
            working.solve(case)?;
            self.units.push(case);
        }
        Ok(())
    }

    fn turned(&self, displacements: &[[f64; 6]]) -> Vec<f64> {
        self.nodes.iter().map(|(start, end, dof)| displacements[*end][*dof] - displacements[*start][*dof]).collect()
    }
}

/// A point of the last level, as nodes with their share.
struct ControlPoint {
    nodes: Vec<(usize, f64)>,
    at_extremity: bool,
}

impl ControlPoint {
    fn of(&self, value: impl Fn(usize) -> f64) -> f64 {
        self.nodes.iter().map(|(node, share)| share * value(*node)).sum()
    }
}

/// What the runs of every limit state share.
pub(crate) struct Pushover<'a> {
    /// The model without hinges.
    pub model: &'a AnalysisModel,
    /// The modes of the model with its hinges.
    pub modal: &'a ModalResult,
    /// Mass of every node along x and y, that at the supports included.
    pub masses: [Vec<f64>; 2],
    pub storeys: &'a [Storey],
    pub gravity: &'a [LoadCombination],
    pub eccentricity: f64,
    pub infill: DriftLimitKind,
    pub hinges: Hinges,
}

/// The answer of the code; what it leaves open stops the analysis, and the checks name it.
fn given<T>(answer: Answer<T>, issues: &mut Vec<SeismicIssue>) -> Result<Option<T>, AnalysisError> {
    match answer {
        Err(Refusal::NotCovered { .. }) => {
            add(issues, SeismicIssue::PushoverRulesNotGiven);
            Ok(None)
        }
        answer => Ok(Some(answer?)),
    }
}

impl Pushover<'_> {
    fn mass(&self, node: usize, axis: usize) -> f64 {
        if self.model.support_at(node).get(axis) { 0.0 } else { self.masses[axis][node] }
    }

    fn at_level(&self, node: usize, level: f64) -> bool {
        (self.model.nodes[node].position.z - level).abs() <= 1.0e-6
    }

    fn base(&self) -> f64 {
        self.model.nodes.iter().map(|node| node.position.z).fold(f64::INFINITY, f64::min)
    }

    /// Nodes of members and shells at a level.
    fn plan(&self, level: f64) -> Vec<usize> {
        let members = self.model.members.iter().flat_map(|member| [member.start, member.end]);
        let used: std::collections::BTreeSet<usize> = members.chain(self.model.shells.iter().flat_map(|shell| shell.nodes.iter().copied())).collect();
        used.into_iter().filter(|node| self.at_level(*node, level)).collect()
    }

    /// The level whose displacement is followed, and the turrets above it.
    fn last_level(&self, axis: usize) -> (f64, Vec<f64>) {
        let levels: Vec<f64> = self.storeys.iter().map(|storey| storey.upper).collect();
        let height = |node: usize| self.model.nodes[node].position.z;
        let nodes = 0..self.model.nodes.len();
        let Some(top) = levels.last().copied() else {
            return (nodes.filter(|node| self.mass(*node, axis) > 0.0).map(height).fold(f64::NEG_INFINITY, f64::max), Vec::new());
        };
        let sides: Vec<[f64; 2]> = levels
            .iter()
            .map(|level| {
                let positions = self.plan(*level).into_iter().map(|node| self.model.nodes[node].position);
                let plan: Vec<[f64; 2]> = positions.map(|point| [point.x, point.y]).collect();
                [0, 1].map(|side| crate::section_shape::extent(&plan, side)).map(|[low, high]| high - low)
            })
            .collect();
        // A plane frame has one side alone.
        let share =
            |level: usize, below: usize| (0..2).filter(|side| sides[below][*side] > 0.0).map(|side| sides[level][side] / sides[below][side]).product::<f64>();
        let total: f64 = nodes.clone().map(|node| self.mass(node, axis)).sum();
        let small = |full: usize| {
            let above: f64 = nodes.clone().filter(|node| height(*node) > levels[full] + 1.0e-6).map(|node| self.mass(node, axis)).sum();
            above < TURRET_MASS * total && (full + 1..levels.len()).all(|level| share(level, full) < TURRET_PLAN)
        };
        let full = (0..levels.len()).find(|full| small(*full)).unwrap_or(levels.len() - 1);
        (levels.get(full).copied().unwrap_or(top), levels[full + 1..].to_vec())
    }

    /// The centre of mass of the last level and, across the forces, the extremities of its plan.
    fn controls(&self, axis: usize, issues: &mut Vec<SeismicIssue>) -> Vec<ControlPoint> {
        let (top, turrets) = self.last_level(axis);
        turrets.into_iter().for_each(|level| add(issues, SeismicIssue::TurretLeftOut { level }));
        let nodes: Vec<usize> = (0..self.model.nodes.len()).filter(|node| self.mass(*node, axis) > 0.0 && self.at_level(*node, top)).collect();
        let total: f64 = nodes.iter().map(|node| self.mass(*node, axis)).sum();
        if nodes.is_empty() {
            return Vec::new();
        }
        let mut controls = vec![ControlPoint { nodes: nodes.into_iter().map(|node| (node, self.mass(node, axis) / total)).collect(), at_extremity: false }];
        let across = |node: &usize| {
            let point = self.model.nodes[*node].position;
            if axis == 0 { point.y } else { point.x }
        };
        let plan: Vec<usize> = self.plan(top).into_iter().filter(|node| !self.model.support_at(*node).get(axis)).collect();
        let first = plan.iter().copied().min_by(|a, b| across(a).total_cmp(&across(b)));
        let last = plan.iter().copied().max_by(|a, b| across(a).total_cmp(&across(b)));
        if let (Some(first), Some(last)) = (first, last)
            && across(&last) - across(&first) > 1.0e-6
        {
            controls.extend([first, last].map(|node| ControlPoint { nodes: vec![(node, 1.0)], at_extremity: true }));
        }
        controls
    }

    /// The forces along `axis` with the resultant `total`, from one value for each node.
    fn loads(&self, axis: usize, total: f64, value: impl Fn(usize) -> f64) -> Option<Vec<NodeLoad>> {
        let values: Vec<f64> = (0..self.model.nodes.len()).map(value).collect();
        let sum: f64 = values.iter().sum();
        let unit = if axis == 0 { V3::new(1.0, 0.0, 0.0) } else { V3::new(0.0, 1.0, 0.0) };
        let load = |(node, value): (usize, f64)| NodeLoad { case: 0, node, force: unit * (value / sum * total), moment: V3::ZERO };
        (sum != 0.0 && sum.is_finite()).then(|| values.into_iter().enumerate().filter(|(_, value)| *value != 0.0).map(load).collect())
    }

    /// The storey forces of the linear dynamic analysis, shared on each floor by the masses.
    fn storey_forces(&self, working: &Working, action: &SeismicAction, axis: usize) -> Result<Option<Vec<f64>>, AnalysisError> {
        if self.storeys.is_empty() || self.storeys.iter().any(|storey| storey.crossed_by_links) {
            return Ok(None);
        }
        let mut modes = modal_response(&working.model, self.modal, &action.spectra[axis], axis, 0)?;
        modes.modes.iter_mut().for_each(|mode| mode.displacements.truncate(self.model.nodes.len()));
        let mut shears = Vec::with_capacity(self.storeys.len() + 1);
        for storey in self.storeys {
            let signed = modes.modes.iter().map(|mode| {
                let force = storey.force(self.model, &mode.displacements, &mode.members)?;
                Ok(if axis == 0 { force.x } else { force.y })
            });
            shears.push(modes.magnitude(&signed.collect::<Result<Vec<_>, AnalysisError>>()?));
        }
        shears.push(0.0);
        let mut forces = vec![0.0; self.model.nodes.len()];
        for (storey, shears) in self.storeys.iter().zip(shears.windows(2)) {
            let on_floor = |node: &usize| self.at_level(*node, storey.upper);
            let floor: Vec<usize> = (0..self.model.nodes.len()).filter(on_floor).collect();
            let mass: f64 = floor.iter().map(|node| self.mass(*node, axis)).sum();
            if mass <= 0.0 {
                return Ok(None);
            }
            floor.iter().for_each(|node| forces[*node] = (shears[0] - shears[1]) * self.mass(*node, axis) / mass);
        }
        Ok(Some(forces))
    }

    /// The two distributions, one of each group.
    fn distributions(
        &self,
        working: &Working,
        action: &SeismicAction,
        axis: usize,
        main: &ModalMode,
        building: PushoverBuilding,
        norm: &dyn NormPlugin,
        issues: &mut Vec<SeismicIssue>,
    ) -> Result<Vec<(PushoverDistribution, Vec<NodeLoad>)>, AnalysisError> {
        let total = 9.81 * (0..self.model.nodes.len()).map(|node| self.mass(node, axis)).sum::<f64>();
        let mode = PushoverMode { building, mass: main.participation[axis], period: main.period, corner_period: action.corner_periods[0] };
        let Some(principal) = given(norm.pushover_forces(&mode), issues)? else { return Ok(Vec::new()) };
        let by_storeys = principal == PrincipalForces::StoreyForces;
        let storey_forces = if by_storeys { self.storey_forces(working, action, axis)? } else { None };
        if by_storeys {
            let carried: f64 = self.modal.modes.iter().map(|mode| mode.participation[axis]).sum();
            match norm.modal_mass() {
                Ok(due) if carried < due.total => add(issues, SeismicIssue::ParticipatingMass { axis, total: carried }),
                Ok(_) => {}
                Err(_) => add(issues, SeismicIssue::ModalMassNotAssessed),
            }
            if storey_forces.is_none() {
                add(issues, SeismicIssue::PushoverPrincipalForces { axis });
            }
        }
        let principal = match storey_forces {
            Some(forces) => (PushoverDistribution::StoreyForces, self.loads(axis, total, |node| forces[node])),
            None if principal == PrincipalForces::StaticForces => {
                let above = |node: usize| self.model.nodes[node].position.z - self.base();
                (PushoverDistribution::StaticForces, self.loads(axis, total, |node| self.mass(node, axis) * above(node)))
            }
            None => (PushoverDistribution::FundamentalMode, self.loads(axis, total, |node| self.mass(node, axis) * main.shape[node][axis])),
        };
        let secondary = (PushoverDistribution::UniformAcceleration, self.loads(axis, total, |node| self.mass(node, axis)));
        Ok([principal, secondary].into_iter().filter_map(|(distribution, loads)| Some((distribution, loads?))).collect())
    }

    /// Every run along `axis` at a limit state with the combination that gives the state of the structure at its target.
    pub fn runs(
        &self,
        working: &mut Working,
        action: &SeismicAction,
        axis: usize,
        norm: &dyn NormPlugin,
        issues: &mut Vec<SeismicIssue>,
    ) -> Result<Vec<(PushoverRun, LoadCombination)>, AnalysisError> {
        let refused = SeismicIssue::PushoverNotRun { axis };
        let Some(rule) = given(norm.bilinear_rule(), issues)? else { return Ok(Vec::new()) };
        let masonry = MasonryBuilding::of(self.model, self.storeys, self.infill, norm)?;
        let rule = masonry.as_ref().map_or(rule, |masonry| masonry.rule.bilinear);
        let building = masonry.as_ref().map_or(PushoverBuilding::Other, MasonryBuilding::kind);
        let Some(main) = main_mode(&self.modal.modes, axis) else {
            add(issues, refused);
            return Ok(Vec::new());
        };
        let controls = self.controls(axis, issues);
        let base = self.base();
        let influence = |working: &Working, control: &ControlPoint, terms: &[(usize, f64)]| {
            let mut sum = Influence { rotations: vec![0.0; self.hinges.laws.len()], control: 0.0 };
            for (case, factor) in terms {
                let results = working.results(*case)?;
                sum.control += factor * control.of(|node| results.displacements[node][axis]);
                let turned = self.hinges.turned(&results.displacements);
                sum.rotations.iter_mut().zip(turned).for_each(|(sum, rotation)| *sum += factor * rotation);
            }
            Ok::<_, AnalysisError>(sum)
        };

        let state = limit_state_name(self.model, self.gravity, action.limit_state);
        let mut output = Vec::new();
        for (distribution, loads) in self.distributions(working, action, axis, main, building, norm, issues)? {
            let total: f64 = loads.iter().map(|load| if axis == 0 { load.force.x } else { load.force.y }).sum();
            let short = |kind: char| format!("{kind}{}{}", ["x", "y"][axis], distribution as u8 + 1);
            let name = |kind: char| format!("{} {}", action.limit_state.code(), short(kind));
            let torques = accidental_torques(self.model, &loads, axis, self.eccentricity, 0);
            let eccentric = torques.iter().any(|load| load.force.len() > 0.0 || load.moment.len() > 0.0);
            let push = working.push_case(name('P'), loads);
            working.solve(push)?;
            let torsion = working.push_case(name('T'), torques);
            working.solve(torsion)?;
            for positive in [true, false] {
                let sense = if positive { 1.0 } else { -1.0 };
                // The displacement of the control point is measured in the sense of the forces.
                let towards = |mut influence: Influence| {
                    influence.control *= sense;
                    influence
                };
                for eccentricity_positive in [true, false].into_iter().filter(|side| *side || eccentric) {
                    let side = if eccentricity_positive { sense } else { -sense };
                    for (gravity, combination) in self.gravity.iter().enumerate() {
                        let vertical: Vec<(usize, f64)> = combination.terms.iter().map(|term| (term.case, term.factor)).collect();
                        // How the run of the centre of mass ends.
                        let mut centre: Option<CurveEnd> = None;
                        for control in &controls {
                            // Γ and m* with φ = 1 at the control point: the modes have φᵀMφ = 1.
                            let at_control = control.of(|node| main.shape[node][axis]);
                            let (participation, mass) = (main.participation_factor[axis] * at_control, main.participation_factor[axis] / at_control);
                            let height = control.of(|node| self.model.nodes[node].position.z) - base;
                            let unit = self.hinges.units.iter().map(|case| influence(working, control, &[(*case, 1.0)]).map(towards));
                            let unit = unit.collect::<Result<Vec<_>, _>>()?;
                            let path = Path { laws: &self.hinges.laws, unit: &unit, residual_strength: rule.residual_strength };
                            let pushing = towards(influence(working, control, &[(push, sense), (torsion, side)])?);
                            let Ok(followed) = path.follow(&influence(working, control, &vertical)?, &pushing, GREATEST_DRIFT * height) else {
                                add(issues, refused);
                                continue;
                            };
                            let Followed { mut points, mut end, failed } = followed;
                            if let Some(last) = masonry.as_ref().and_then(|masonry| masonry.end(&failed)) {
                                let kept = points.iter().take_while(|point| point.displacement < last).count() + 1;
                                points.truncate(kept);
                                end = CurveEnd::PiersUltimate;
                            }
                            // The building goes on while this point stops or goes back: its curve ends without a collapse.
                            if control.at_extremity && end == CurveEnd::Unstable && centre != Some(CurveEnd::Unstable) {
                                add(issues, SeismicIssue::PushoverControlPoint { axis });
                                continue;
                            }
                            if !control.at_extremity {
                                centre = Some(end);
                            }
                            let curve: Vec<CapacityPoint> =
                                points.iter().map(|point| CapacityPoint { displacement: point.displacement, shear: point.factor * total }).collect();
                            let Ok(bilinear) = EquivalentBilinear::new(&curve, participation, mass, rule) else {
                                add(issues, if control.at_extremity { SeismicIssue::PushoverControlPoint { axis } } else { refused });
                                continue;
                            };
                            let demand = match bilinear.demand(&action.elastic[axis], action.corner_periods[0], norm) {
                                Err(AnalysisError::Norm { .. }) => {
                                    add(issues, SeismicIssue::PushoverRulesNotGiven);
                                    return Ok(Vec::new());
                                }
                                demand => demand?,
                            };
                            let terms_at = |point: &PathPoint| {
                                let mut terms = vertical.clone();
                                terms.extend([(push, sense * point.factor), (torsion, side * point.factor)]);
                                terms.extend(self.hinges.units.iter().copied().zip(point.plastic.iter().copied()));
                                terms
                            };
                            let (capacity, masonry) = match &masonry {
                                Some(masonry) => {
                                    let yielded: Vec<Option<f64>> = (0..self.hinges.laws.len()).map(|hinge| yielding(&points, hinge)).collect();
                                    let (mut displacement, mut run) = masonry.limit(&curve, &bilinear, &yielded, action.limit_state, norm)?;
                                    if let Some(limit) = run.drift {
                                        match self.within_drift(working, &points, &terms_at, limit)? {
                                            Some(reached) => displacement = displacement.min(reached),
                                            None => {
                                                run.drift = None;
                                                add(issues, SeismicIssue::MasonryDrift(action.limit_state));
                                            }
                                        }
                                    }
                                    (displacement / participation, Some(run))
                                }
                                None => (bilinear.ultimate, None),
                            };
                            let yielded = points.iter().any(|point| point.plastic.iter().any(|value| *value != 0.0));
                            if end == CurveEnd::LimitReached && (demand.reduction > 1.0 || yielded) {
                                add(issues, SeismicIssue::PushoverNoCollapse { axis });
                            }
                            let target = at(&points, demand.control);
                            let terms = terms_at(&target);
                            let rotations = influence(working, control, &terms)?.rotations;
                            let sign = |positive: bool| if positive { '+' } else { '-' };
                            let position = |coordinate: fn(V3) -> f64| control.of(|node| coordinate(self.model.nodes[node].position));
                            let point = V3::new(position(|point| point.x), position(|point| point.y), position(|point| point.z));
                            let combination = LoadCombination {
                                name: format!("{state} {}{} e{} G{}", short('P'), sign(positive), sign(eccentricity_positive), gravity + 1),
                                terms: terms.into_iter().filter(|(_, factor)| *factor != 0.0).map(|(case, factor)| CombinationTerm { case, factor }).collect(),
                            };
                            let run = PushoverRun {
                                axis,
                                distribution,
                                positive,
                                eccentricity_positive,
                                gravity,
                                control: point,
                                at_extremity: control.at_extremity,
                                control_node: control.nodes[0].0,
                                curve,
                                end,
                                bilinear,
                                demand,
                                capacity,
                                mode_mass: main.participation[axis],
                                masonry,
                                rotations,
                            };
                            output.push((run, combination));
                        }
                    }
                }
            }
        }
        if output.is_empty() && !issues.contains(&SeismicIssue::PushoverRulesNotGiven) {
            add(issues, refused);
        }
        Ok(output)
    }

    /// Where a storey first goes beyond this drift over its height; none where the drift of a storey cannot be told.
    fn within_drift(
        &self,
        working: &Working,
        points: &[PathPoint],
        terms_at: &dyn Fn(&PathPoint) -> Vec<(usize, f64)>,
        limit: f64,
    ) -> Result<Option<f64>, AnalysisError> {
        if self.storeys.is_empty() || self.storeys.iter().any(|storey| storey.crossed_by_links || !storey.has_verticals()) {
            return Ok(None);
        }
        let beyond = |point: &PathPoint| {
            let terms = terms_at(point).into_iter().map(|(case, factor)| Ok((&working.results(case)?.displacements, factor)));
            let terms = terms.collect::<Result<Vec<_>, AnalysisError>>()?;
            let moved = |[lower, upper]: [usize; 2], axis: usize| -> f64 {
                terms.iter().map(|(nodes, factor)| factor * (nodes[upper][axis] - nodes[lower][axis])).sum()
            };
            for storey in self.storeys {
                if worst_drift(storey, moved, limit)?.is_some_and(|drift| drift.check.utilization > 1.0) {
                    return Ok::<_, AnalysisError>(true);
                }
            }
            Ok(false)
        };
        if beyond(&points[0])? {
            return Ok(Some(points[0].displacement));
        }
        for pair in points.windows(2) {
            if !beyond(&pair[1])? {
                continue;
            }
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..50 {
                let middle = (low + high) / 2.0;
                if beyond(&between(pair, middle))? { high = middle } else { low = middle }
            }
            return Ok(Some(between(pair, low).displacement));
        }
        Ok(Some(f64::INFINITY))
    }

    /// The longest period of the torsional modes, with those of the main ones along x and y.
    pub fn torsional_period(&self) -> Option<(f64, [f64; 2])> {
        let nodes = 0..self.model.nodes.len();
        let moving = |node: usize| self.mass(node, 0).max(self.mass(node, 1));
        let total: f64 = nodes.clone().map(moving).sum();
        let position = |node: usize| self.model.nodes[node].position;
        let centre = |coordinate: fn(V3) -> f64| nodes.clone().map(|node| moving(node) * coordinate(position(node))).sum::<f64>() / total;
        let (x, y) = (centre(|point| point.x), centre(|point| point.y));
        // What a turn of the plan about the centre of mass moves at each node, times its mass.
        let turn: Vec<[f64; 2]> = nodes.map(|node| [self.mass(node, 0) * (y - position(node).y), self.mass(node, 1) * (position(node).x - x)]).collect();
        let polar: f64 = turn.iter().enumerate().map(|(node, [along_x, along_y])| along_x * (y - position(node).y) + along_y * (position(node).x - x)).sum();
        if polar.is_nan() || polar <= 1.0e-9 * total {
            return None;
        }
        let main =
            [0, 1].map(|axis| main_mode(&self.modal.modes, axis).filter(|mode| mode.participation[axis] > 1.0e-9).map_or(f64::INFINITY, |mode| mode.period));
        let torsional = self.modal.modes.iter().filter(|mode| {
            let factor: f64 = turn.iter().zip(&mode.shape).map(|(turn, shape)| turn[0] * shape[0] + turn[1] * shape[1]).sum();
            factor * factor / polar > mode.participation[0].max(mode.participation[1])
        });
        Some((torsional.map(|mode| mode.period).reduce(f64::max)?, main))
    }
}

/// Displacement from which a hinge turns beyond its strength.
fn yielding(points: &[PathPoint], hinge: usize) -> Option<f64> {
    if points[0].plastic[hinge] != 0.0 {
        return Some(0.0);
    }
    points.windows(2).find(|pair| pair[1].plastic[hinge] != 0.0).map(|pair| pair[0].displacement)
}

/// The state of the path at a displacement, or at its end when this comes first.
fn at(points: &[PathPoint], displacement: f64) -> PathPoint {
    let Some(pair) = points.windows(2).find(|pair| pair[1].displacement >= displacement && pair[1].displacement > pair[0].displacement) else {
        return points[points.len() - 1].clone();
    };
    let share = (displacement - pair[0].displacement) / (pair[1].displacement - pair[0].displacement);
    PathPoint { displacement, ..between(pair, share) }
}

/// The state at this share of a segment of the path.
fn between(pair: &[PathPoint], share: f64) -> PathPoint {
    let between = |first: f64, second: f64| first + share * (second - first);
    PathPoint {
        displacement: between(pair[0].displacement, pair[1].displacement),
        factor: between(pair[0].factor, pair[1].factor),
        plastic: pair[0].plastic.iter().zip(&pair[1].plastic).map(|(first, second)| between(*first, *second)).collect(),
    }
}
