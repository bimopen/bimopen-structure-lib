// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The seismic action of a limit state: design spectra of the three components, and when the vertical one is due.
//!
//! The spectra are those of the code of practice, and so are the limits beyond which the vertical component is due. Lengths are metres, accelerations m/s², periods seconds.

use crate::{AnalysisModel, ProjectData, ResponseSpectrum, V3, seismic_input::sampled_spectrum};
use bimopen_structure_norm_api::{
    Answer, ChoiceId, LimitStateSpectra, NormPlugin, NormRegistry, Refusal, SeismicLimitState, SiteHazard, SpectrumKind, VerticalComponentLimits,
};
use std::sync::Arc;

impl From<SeismicLimitState> for crate::VerificationLimitState {
    fn from(limit_state: SeismicLimitState) -> Self {
        match limit_state {
            SeismicLimitState::Operational => Self::Operational,
            SeismicLimitState::Damage => Self::Damage,
            SeismicLimitState::LifeSafety => Self::Seismic,
            SeismicLimitState::Collapse => Self::Collapse,
        }
    }
}

/// The spectra of one limit state, already divided by q.
#[derive(Clone, Debug, PartialEq)]
pub struct SeismicAction {
    pub limit_state: SeismicLimitState,
    /// Along x, y and z.
    pub spectra: [ResponseSpectrum; 3],
    /// The elastic spectra along x and y, for the nonlinear static analysis.
    pub elastic: [ResponseSpectrum; 2],
    /// Behaviour factor of each component.
    pub behaviour: [f64; 3],
    /// Peak ground acceleration on rigid ground, ag.
    pub ag: f64,
    /// TC and TD of the horizontal spectrum.
    pub corner_periods: [f64; 2],
}

impl SeismicAction {
    /// The spectra of the site of a project, by the code it gives them. A topographic factor saved as 1 is the greatest of its
    /// category; a smaller one is that of a site below the top.
    pub fn from_project(
        project: &ProjectData,
        registry: &NormRegistry,
        limit_state: SeismicLimitState,
        hazard: SiteHazard,
        behaviour: [f64; 2],
    ) -> Answer<Self> {
        let code = project.spectrum_code(registry)?;
        let structural = project.structural_behaviour.as_ref();
        if let Some(id) = structural
            && code.dissipates(id)? == project.non_dissipative
        {
            return Err(Refusal::invalid(format!("structural behaviour {id}, against that of the checks of the project")));
        }
        let greatest = code.topographic_factor(&project.topographic_category)?;
        let topographic = if project.topographic_factor == 1.0 { greatest } else { project.topographic_factor };
        if !(1.0..=greatest).contains(&topographic) {
            return Err(Refusal::invalid(format!("topographic factor {topographic} of category {}", project.topographic_category)));
        }
        if project.geometric_seismic_multiplier != 1.0 {
            return Err(Refusal::not_covered("geometric multiplier of the seismic action"));
        }
        Self::from_site(code.as_ref(), limit_state, hazard, &project.soil_category, topographic, structural, behaviour)
    }

    /// The spectra of a site by the code of practice, which refuses the subsoils and the behaviour factors it does not cover.
    /// `topographic` is the factor of the site, not its category.
    pub fn from_site(
        code: &dyn NormPlugin,
        limit_state: SeismicLimitState,
        hazard: SiteHazard,
        soil: &ChoiceId,
        topographic: f64,
        structural: Option<&ChoiceId>,
        behaviour: [f64; 2],
    ) -> Answer<Self> {
        let LimitStateSpectra { kinds, behaviour, damping_ratio } = code.limit_state_spectra(limit_state, structural, behaviour)?;
        let horizontal = code.horizontal_spectrum_shape(hazard, soil, topographic)?;
        let vertical = code.vertical_spectrum_shape(hazard, soil, topographic)?;
        let sampled = |shape, kind| sampled_spectrum(code, shape, hazard, kind, damping_ratio);
        let elastic = sampled(&horizontal, SpectrumKind::Elastic { damping_ratio })?;
        Ok(Self {
            limit_state,
            spectra: [sampled(&horizontal, kinds[0])?, sampled(&horizontal, kinds[1])?, sampled(&vertical, kinds[2])?],
            elastic: [elastic.clone(), elastic],
            behaviour,
            ag: hazard.ag,
            corner_periods: [horizontal.tc, horizontal.td],
        })
    }
}

/// The hazard of the site of a project at a limit state.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LimitStateHazard {
    pub limit_state: SeismicLimitState,
    pub hazard: SiteHazard,
    /// Behaviour factors along x and y; those of the project at the SLV and 1 at the others when not given.
    pub behaviour: Option<[f64; 2]>,
}

/// What the seismic analyses of a project read of its site.
pub struct SeismicSite {
    /// The model with the elastic spectrum of the SLV as that of the project, which the checks of the walls and of the infills
    /// read; without points when the site has no SLV, and those checks are not verified.
    pub model: AnalysisModel,
    /// In the order of the project, for `SeismicDemandInput::limit_states`.
    pub limit_states: Vec<SeismicAction>,
    /// The code of the project.
    pub norm: Arc<dyn NormPlugin>,
}

impl SeismicSite {
    pub fn of(model: &AnalysisModel, registry: &NormRegistry) -> Answer<Self> {
        let project = &model.project;
        let norm = project.code(registry)?;
        if project.site_hazards.is_empty() {
            return Err(Refusal::missing("seismic hazard of the site"));
        }
        let mut limit_states: Vec<SeismicAction> = Vec::with_capacity(project.site_hazards.len());
        for site in &project.site_hazards {
            if limit_states.iter().any(|action| action.limit_state == site.limit_state) {
                return Err(Refusal::invalid(format!("seismic hazard of the {} given twice", site.limit_state.code())));
            }
            let behaviour = match site.behaviour {
                Some(behaviour) => behaviour,
                None if site.limit_state == SeismicLimitState::LifeSafety => {
                    [model.behaviour_factor(0, norm.as_ref())?, model.behaviour_factor(1, norm.as_ref())?]
                }
                None => [1.0; 2],
            };
            limit_states.push(SeismicAction::from_project(project, registry, site.limit_state, site.hazard, behaviour)?);
        }
        let mut model = model.clone();
        let life_safety = limit_states.iter().find(|action| action.limit_state == SeismicLimitState::LifeSafety);
        match life_safety {
            Some(action) => model.project.spectrum = action.elastic[0].clone(),
            None => model.project.spectrum.points.clear(),
        }
        Ok(Self { model, limit_states, norm })
    }
}

/// Why the vertical component is due.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VerticalCause {
    /// A nearly horizontal element that spans more than the limit of the code.
    LongSpan {
        member: usize,
        span: f64,
    },
    /// A cantilever longer than the limit of the code.
    Cantilever {
        member: usize,
        length: f64,
    },
    /// A column that starts from a beam.
    FloatingColumn {
        member: usize,
    },
    Prestressed {
        member: usize,
    },
}

/// The causes that the members show. Spans of shells, thrusting structures and suspended floors cannot be read
/// from the model: the caller declares them.
pub fn vertical_component_causes(model: &AnalysisModel, limits: &VerticalComponentLimits) -> Vec<VerticalCause> {
    let mut causes = Vec::new();
    let direction = |index: usize| -> V3 { (model.nodes[model.members[index].end].position - model.nodes[model.members[index].start].position).normalized() };
    let horizontal = |index: usize| direction(index).z.abs() < 0.26; // Up to 15°.
    let mut at_node: Vec<Vec<usize>> = vec![Vec::new(); model.nodes.len()];
    for (index, member) in model.members.iter().enumerate() {
        at_node[member.start].push(index);
        at_node[member.end].push(index);
    }
    let held = |node: usize| {
        model.support_at(node).uz
            || model.nodes[node].springs[2] != 0.0
            || at_node[node].iter().any(|member| !horizontal(*member))
            || model.shells.iter().any(|shell| shell.nodes.contains(&node) && !flat(model, &shell.nodes))
            || model.rigid_links.iter().any(|link| link.master == node || link.slave == node)
            || model.links.iter().any(|link| link.start == node || link.end == node)
    };
    let mut seen = vec![false; model.members.len()];
    for first in 0..model.members.len() {
        if model.prestrain_loads.iter().any(|load| load.member == first) {
            causes.push(VerticalCause::Prestressed { member: first });
        }
        if !horizontal(first) {
            let member = &model.members[first];
            let (low, axis) = if direction(first).z > 0.0 { (member.start, direction(first)) } else { (member.end, direction(first) * -1.0) };
            let below = |other: usize| {
                let far = if model.members[other].start == low { model.members[other].end } else { model.members[other].start };
                model.nodes[far].position.z < model.nodes[low].position.z - 1.0e-6
            };
            let stands = model.support_at(low).uz
                || model.nodes[low].springs[2] != 0.0
                || at_node[low].iter().any(|other| *other != first && !horizontal(*other) && below(*other))
                || model.shells.iter().any(|shell| shell.nodes.contains(&low) && !flat(model, &shell.nodes))
                || model.members[first].foundation.is_some()
                || at_node[low].iter().any(|other| model.members[*other].foundation.is_some());
            if axis.z > 0.966 && !stands {
                causes.push(VerticalCause::FloatingColumn { member: first });
            }
            continue;
        }
        if seen[first] || model.members[first].foundation.is_some() {
            continue;
        }
        // The straight run of members between two points that hold it vertically.
        seen[first] = true;
        let axis = direction(first);
        let mut length = (model.nodes[model.members[first].end].position - model.nodes[model.members[first].start].position).len();
        let mut free_end = false;
        for start in [model.members[first].start, model.members[first].end] {
            let (mut node, mut member) = (start, first);
            while !held(node) {
                let next = at_node[node].iter().copied().find(|other| *other != member && !seen[*other] && direction(*other).cross(axis).len() < 0.02);
                let Some(next) = next else {
                    // Another beam in a different direction carries this end.
                    free_end |= at_node[node].iter().all(|other| *other == member);
                    break;
                };
                seen[next] = true;
                length += (model.nodes[model.members[next].end].position - model.nodes[model.members[next].start].position).len();
                node = if model.members[next].start == node { model.members[next].end } else { model.members[next].start };
                member = next;
            }
        }
        if free_end && length > limits.cantilever {
            causes.push(VerticalCause::Cantilever { member: first, length });
        } else if length > limits.span {
            causes.push(VerticalCause::LongSpan { member: first, span: length });
        }
    }
    causes
}

fn flat(model: &AnalysisModel, nodes: &[usize]) -> bool {
    let heights = nodes.iter().map(|node| model.nodes[*node].position.z);
    heights.clone().fold(f64::NEG_INFINITY, f64::max) - heights.fold(f64::INFINITY, f64::min) < 1.0e-6
}
