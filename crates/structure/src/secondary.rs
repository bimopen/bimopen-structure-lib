// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Members and shells that carry weight alone: a linear earthquake is analysed without their stiffness, and they follow the displacements of the others.

use crate::i18n::{tr, trf};
use crate::seismic_demand::{SeismicDemand, SeismicIssue, Working};
use crate::storey::Storey;
use crate::verification::{push_node_entry, value};
use crate::{
    AnalysisError, AnalysisModel, MaterialKind, Member, MemberForces, MemberKind, NodeLoad, Section, Settings, StiffnessFactor, UnverifiedCheck,
    UnverifiedReason, V3, VerificationCase, VerificationKind, VerificationLimitState, VerificationReport,
};
use bimopen_structure_norm_api::{Refusal, SecondaryMembers};

/// What is left of the stiffness, for the nodes that nothing else holds.
const LEFT: f64 = 1.0e-6;

pub(crate) fn is_secondary(model: &AnalysisModel, member: usize) -> bool {
    model.member_verification.get(&member).is_some_and(|design| design.secondary)
}

fn members(model: &AnalysisModel) -> impl Iterator<Item = usize> + '_ {
    (0..model.members.len()).filter(|member| is_secondary(model, *member))
}

pub(crate) fn any(model: &AnalysisModel) -> bool {
    members(model).next().is_some() || !model.project.secondary_shells.is_empty()
}

/// The model in which every member resists the earthquake.
pub(crate) fn all_primary(model: &AnalysisModel) -> AnalysisModel {
    let mut model = model.clone();
    model.member_verification.values_mut().for_each(|design| design.secondary = false);
    model.project.secondary_shells.clear();
    model
}

/// As `all_primary`, at the limit state of life safety of an analysis that has their stiffness.
pub(crate) fn counted(model: &AnalysisModel, case: VerificationCase) -> Option<AnalysisModel> {
    let seismic = crate::verification::limit_state_for(model, case) == VerificationLimitState::Seismic;
    (seismic && any(model)).then(|| all_primary(model))
}

pub(crate) fn say_counted(case: VerificationCase, report: &mut VerificationReport) {
    let issue = SeismicIssue::SecondaryCounted;
    let (kind, limit_state) = issue.check();
    report.not_verified.push(UnverifiedCheck { member: None, node: None, case, limit_state, kind, reason: UnverifiedReason::Seismic(issue), shell: None });
}

/// The model without their stiffness against horizontal forces. What a secondary wall of shells holds up stands on posts, after the members of the model.
pub(crate) fn without_stiffness(model: &AnalysisModel) -> AnalysisModel {
    let mut weak = model.clone();
    for member in members(model) {
        let old = model.member_stiffness.get(&member).and_then(|index| model.project.stiffness_factors.get(*index)).cloned().unwrap_or_default();
        let leaning = !crate::behaviour::upright(model, member) || model.members[member].kind == MemberKind::Brace;
        let axial = if leaning && model.members[member].kind != MemberKind::Beam { old.axial * LEFT } else { old.axial };
        weak.member_stiffness.insert(member, weak.project.stiffness_factors.len());
        weak.project.stiffness_factors.push(StiffnessFactor { axial, bending: old.bending * LEFT, ..old });
    }
    for index in model.project.secondary_shells.iter().copied().filter(|index| *index < model.shells.len()) {
        let shell = &model.shells[index];
        let material = &model.materials[shell.material];
        let area = crate::static_seismic::shell_areas(model, shell).iter().sum::<f64>();
        weak.shells[index].material = weak.materials.len();
        weak.materials.push(crate::Material { elastic_modulus: material.elastic_modulus * LEFT, ..material.clone() });
        let post = weak.materials.len();
        weak.materials.push(crate::Material { density: 0.0, ..material.clone() });
        for (corner, start) in shell.nodes.iter().copied().enumerate() {
            let end = shell.nodes[(corner + 1) % shell.nodes.len()];
            let along = model.nodes[end].position - model.nodes[start].position;
            if along.z.abs() < 0.9 * along.len() {
                continue;
            }
            let side = area / along.len() / 2.0;
            weak.members.push(Member {
                name: shell.name.clone(),
                start,
                end,
                material: post,
                section: weak.sections.len(),
                kind: MemberKind::Truss,
                releases: [[false; 3]; 2],
                foundation: None,
                source_element: None,
                angle: 0.0,
            });
            weak.sections.push(Section::rectangular("", side, shell.thickness));
        }
    }
    weak
}

/// The shear of the secondary members of a storey over that of the others, along x and y, when all have their stiffness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SecondaryShare {
    pub lower: f64,
    pub node: usize,
    pub ratio: [f64; 2],
}

/// Of a model analysed without the stiffness of its secondary members.
#[derive(Clone, Debug, PartialEq)]
pub struct SecondaryDemand {
    pub shares: Vec<SecondaryShare>,
    pub rules: Result<SecondaryMembers, Refusal>,
}

/// Under forces that grow with the mass and with the height.
pub(crate) fn shares(
    model: &AnalysisModel,
    storeys: &[Storey],
    masses: &[f64],
    settings: Settings,
    issues: &mut Vec<SeismicIssue>,
) -> Result<Vec<SecondaryShare>, AnalysisError> {
    let Some(base) = storeys.first().map(|storey| storey.lower) else { return Ok(Vec::new()) };
    let mut whole = Working::new(model.clone(), settings);
    let mut solved = Vec::new();
    for along in [V3::new(1.0, 0.0, 0.0), V3::new(0.0, 1.0, 0.0)] {
        let force = |node: usize| along * (masses[node] * (model.nodes[node].position.z - base).max(0.0));
        let loads = (0..masses.len()).map(|node| NodeLoad { case: 0, node, force: force(node), moment: V3::ZERO }).collect();
        let case = whole.push_case(String::new(), loads);
        solved.push(whole.solve(case)?.clone());
    }
    let mut shares = Vec::new();
    for storey in storeys {
        let mut ratio = [0.0; 2];
        for (axis, results) in solved.iter().enumerate() {
            let along = |force: V3| if axis == 0 { force.x } else { force.y };
            let total = along(storey.force(model, &results.displacements, &results.members)?);
            let own = along(storey.force_of(model, &results.displacements, &results.members, &|member| is_secondary(model, member), &|shell| {
                model.project.secondary_shells.contains(&shell)
            })?);
            // A direction that nothing can move along has no shear.
            ratio[axis] = if total == 0.0 && own == 0.0 { 0.0 } else { own / (total - own) };
        }
        match storey.head() {
            Some(node) if ratio.iter().all(|ratio| ratio.is_finite() && *ratio > -1.0e-9) => {
                shares.push(SecondaryShare { lower: storey.lower, node, ratio: ratio.map(|ratio| ratio.max(0.0)) });
            }
            _ => crate::seismic_demand::add(issues, SeismicIssue::SecondaryShareUnknown { lower: storey.lower }),
        }
    }
    Ok(shares)
}

/// How a secondary member leans when the building has its greatest displacements: along its local y and z axes, on the height of its storey.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Lean {
    pub along: [f64; 2],
    /// Each end takes the moment of the weight, or is hinged.
    fixed: [f64; 2],
}

impl Lean {
    pub fn of(demand: &SeismicDemand, member: usize) -> Option<Self> {
        let model = &demand.model;
        let ratio = demand.secondary.as_ref()?.rules.as_ref().ok()?.displacement_ratio;
        if !is_secondary(model, member) || !crate::behaviour::upright(model, member) {
            return None;
        }
        let limit = demand.limit_states.iter().position(|limit| limit.limit_state == crate::SeismicLimitState::LifeSafety)?;
        let data = &model.members[member];
        let [start, end] = [data.start, data.end].map(|node| model.nodes[node].position);
        let middle = (start.z + end.z) / 2.0;
        let storey = crate::storeys(model).into_iter().find(|storey| storey.lower <= middle && middle <= storey.upper);
        let height = (end.z - start.z).abs();
        let cut = storey.map_or(1.0, |storey| (storey.height() / height).max(1.0));
        let moved: [f64; 2] = std::array::from_fn(|axis| {
            cut * ratio * demand.displacement(limit, |results| results.displacements[data.end][axis] - results.displacements[data.start][axis])
        });
        let [_, y, z] = crate::solver::member_axes(model, data);
        let along = [y, z].map(|axis| moved[0] * axis.x.abs() + moved[1] * axis.y.abs());
        Some(Self { along, fixed: [0, 1].map(|end| if crate::behaviour::hinged(model, member, end) { 0.0 } else { 1.0 }) })
    }

    /// The weight out of its axis adds N·δ to the bending, with the signs given; whole at an end that is held.
    pub fn add(&self, forces: MemberForces, t: f64, signs: [bool; 2]) -> MemberForces {
        let compression = (-forces.axial).max(0.0);
        let held = self.fixed[0].max(self.fixed[1]) * if self.fixed == [1.0; 2] { 1.0 } else { self.fixed[0] * (1.0 - t) + self.fixed[1] * t };
        let part = |along: f64, positive: bool| compression * along * held * if positive { 1.0 } else { -1.0 };
        MemberForces { moment_y: forces.moment_y + part(self.along[1], signs[0]), moment_z: forces.moment_z + part(self.along[0], signs[1]), ..forces }
    }
}

/// The share of the secondary members, and what is asked of them that no check does.
pub(crate) fn report(demand: &SeismicDemand, case: VerificationCase, report: &mut VerificationReport) {
    let Some(secondary) = &demand.secondary else { return };
    let model = &demand.model;
    let (limit_state, kind) = (VerificationLimitState::Seismic, VerificationKind::SeismicAnalysis);
    let mut open = |member: Option<usize>, shell: Option<usize>, message: String| {
        let reason = UnverifiedReason::Refused { message };
        report.not_verified.push(UnverifiedCheck { member, node: None, case, limit_state, kind, reason, shell });
    };
    let rules = match &secondary.rules {
        Ok(rules) => Some(rules),
        Err(refusal) => {
            open(None, None, format!("{}: {refusal}", tr("Elementi secondari")));
            None
        }
    };
    open(None, None, tr("Elementi secondari: la loro quota di resistenza alle azioni orizzontali non è calcolata").into());
    open(None, None, tr("Elementi secondari: i collegamenti con gli altri elementi non sono verificati").into());
    let existing = model.project.material_data.iter().any(|(_, data)| crate::masonry_state::is_existing(model, data));
    if existing {
        open(None, None, tr("Elementi secondari: in una costruzione esistente si trascurano solo se il loro contributo è favorevole, non verificato").into());
    }
    if model.project.regular_plan || model.project.regular_elevation {
        open(None, None, tr("Elementi secondari: la regolarità dichiarata va giudicata contando anche loro, non verificato").into());
    }
    for index in members(model) {
        let member = &model.members[index];
        let hinged = [0, 1].iter().all(|end| crate::behaviour::hinged(model, index, *end));
        let concrete = model.project.material_data.get(&member.material).is_some_and(|data| data.kind == MaterialKind::ReinforcedConcrete);
        // The details of concrete stand for its ductility.
        let detailed = concrete && !model.project.non_dissipative && member.kind == MemberKind::Column;
        if !hinged && !detailed {
            open(Some(index), None, trf("{element}: secondario, la duttilità per seguire gli spostamenti non è verificata", &[("element", &member.name)]));
        }
    }
    for index in model.project.secondary_shells.iter().copied().filter(|index| *index < model.shells.len()) {
        let name = &model.shells[index].name;
        open(
            None,
            Some(index),
            trf("{element}: guscio secondario, i carichi verticali nella configurazione spostata non sono verificati", &[("element", name)]),
        );
    }
    for share in rules.iter().flat_map(|_| &secondary.shares) {
        let greatest = rules.map_or(1.0, |rules| rules.greatest_share);
        let ratio = share.ratio[0].max(share.ratio[1]);
        let values = vec![value("Quota X [-]", share.ratio[0]), value("Quota Y [-]", share.ratio[1]), value("Limite [-]", greatest)];
        let formula = tr("Elementi secondari: rigidezza/limite");
        push_node_entry(report, share.node, case, limit_state, kind, ratio / greatest, ratio <= greatest, formula, values);
    }
}
