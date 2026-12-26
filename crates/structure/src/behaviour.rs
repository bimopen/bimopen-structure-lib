// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The behaviour factors declared for a building against those that the code gives to its structure: said once for the building.

use crate::i18n::{tr, trf};
use crate::masonry_state::is_existing;
use crate::secondary::is_secondary;
use crate::{
    AnalysisError, AnalysisModel, DeclaredBehaviour, DriftLimitKind, MaterialData, MaterialKind, MemberKind, SeismicLimitState, VerificationCase,
    VerificationKind, VerificationLimitState, VerificationNote, VerificationReport,
};
use bimopen_structure_norm_api::{Answer, ExistingMasonry, MasonryBehaviour, MasonryBeside, MasonrySystem, NormPlugin, SeismicStructure, StructureBehaviour};

/// A member as steep as this is upright.
const UPRIGHT: f64 = 0.5;

impl AnalysisModel {
    /// The behaviour factor along an axis. The one from the structural system takes the regularity factor of the code, which can
    /// refuse it; the one typed in is as given.
    pub fn behaviour_factor(&self, axis: usize, norm: &dyn NormPlugin) -> Answer<f64> {
        let project = &self.project;
        let from_system = |declared: &DeclaredBehaviour| {
            let existing = masonry_systems(self, false).contains(&MasonrySystem::Existing);
            Ok(declared.factor(norm.elevation_regularity_factor(project.regular_elevation, existing)?))
        };
        match axis {
            _ if project.non_dissipative => Ok(1.0),
            0 | 1 if project.q_from_code => from_system(&project.behaviour[axis]),
            0 => Ok(project.qx),
            1 => Ok(project.qy),
            _ => Ok(project.qz),
        }
    }
}

fn data_of(model: &AnalysisModel, material: usize, kind: MaterialKind) -> Option<&MaterialData> {
    model.project.material_data.get(&material).filter(|data| data.kind == kind)
}

pub(crate) fn upright(model: &AnalysisModel, member: usize) -> bool {
    let [start, end] = [model.members[member].start, model.members[member].end].map(|node| model.nodes[node].position);
    (end - start).z.abs() > UPRIGHT * (end - start).len()
}

/// Whether an end takes no bending, by its releases or by a support that turns with nothing else there.
pub(crate) fn hinged(model: &AnalysisModel, member: usize, end: usize) -> bool {
    let element = &model.members[member];
    let node = [element.start, element.end][end];
    let support = model.support_at(node);
    let alone = !model.members.iter().enumerate().any(|(other, element)| other != member && [element.start, element.end].contains(&node));
    element.releases[end][1] && element.releases[end][2] || alone && support.get(0) && support.get(1) && !support.get(3) && !support.get(4)
}

/// The upright shells that resist the earthquake.
fn walls(model: &AnalysisModel) -> impl Iterator<Item = (usize, &crate::Shell)> {
    let secondary = &model.project.secondary_shells;
    let shells = model.shells.iter().enumerate().filter(|(index, _)| !secondary.contains(index));
    shells.filter(|(_, shell)| crate::static_seismic::shell_normal(model, shell).z.abs() < UPRIGHT)
}

/// The systems of the walls of masonry, each once; none in a building without them. Drawn with shells they have no bars.
fn masonry_systems(model: &AnalysisModel, confined: bool) -> Vec<MasonrySystem> {
    let mut systems = Vec::new();
    let mut add = |data: &MaterialData, bars: bool| {
        let system = match (confined, bars) {
            _ if is_existing(model, data) => MasonrySystem::Existing,
            (true, _) => MasonrySystem::Confined,
            (false, true) => MasonrySystem::Reinforced,
            (false, false) => MasonrySystem::Ordinary,
        };
        if !systems.contains(&system) {
            systems.push(system);
        }
    };
    for (index, member) in model.members.iter().enumerate().filter(|(index, _)| upright(model, *index) && !is_secondary(model, *index)) {
        if let Some(data) = data_of(model, member.material, MaterialKind::Masonry) {
            add(data, model.member_verification.get(&index).is_some_and(|design| design.masonry_reinforcement.is_some()));
        }
    }
    for (_, shell) in walls(model) {
        if let Some(data) = data_of(model, shell.material, MaterialKind::Masonry) {
            add(data, false);
        }
    }
    systems
}

/// What is known of the walls of an existing building; of the new ones beside them, and of one without its state, nothing.
fn existing_masonries(model: &AnalysisModel) -> Vec<ExistingMasonry> {
    let mut masonries = Vec::new();
    let members = (0..model.members.len())
        .filter(|member| upright(model, *member))
        .map(|member| (model.members[member].material, model.member_verification.get(&member).and_then(|design| design.masonry_state.as_ref())));
    let shells = walls(model).map(|(index, shell)| (shell.material, model.project.shell_masonry_states.get(&index)));
    for (material, state) in members.chain(shells) {
        if data_of(model, material, MaterialKind::Masonry).is_none() {
            continue;
        }
        let masonry = ExistingMasonry { masonry: state.map(|state| state.masonry.clone()), hollow_blocks: state.is_some_and(|state| state.hollow_blocks) };
        if !masonries.contains(&masonry) {
            masonries.push(masonry);
        }
    }
    masonries
}

/// What resists the earthquake that is not of masonry: its material and the heights that it goes through. A column hinged at its two ends carries weight alone,
/// and the concrete that confines a masonry is of its walls.
fn other_structure(model: &AnalysisModel, confined: bool) -> Vec<(usize, [f64; 2])> {
    let another = |material: usize| match model.project.material_data.get(&material).map(|data| data.kind) {
        Some(MaterialKind::ReinforcedConcrete) => !confined,
        Some(MaterialKind::Steel | MaterialKind::Timber) => true,
        _ => false,
    };
    let resists = |member: usize| match model.members[member].kind {
        _ if is_secondary(model, member) => false,
        MemberKind::Brace => true,
        MemberKind::Column | MemberKind::Wall => upright(model, member) && !(hinged(model, member, 0) && hinged(model, member, 1)),
        _ => false,
    };
    let members = (0..model.members.len()).filter(|member| another(model.members[*member].material) && resists(*member));
    let shells = walls(model).filter(|(_, shell)| another(shell.material));
    let members = members.map(|member| (model.members[member].material, heights(model, &[model.members[member].start, model.members[member].end])));
    members.chain(shells.map(|(_, shell)| (shell.material, heights(model, &shell.nodes)))).collect()
}

fn heights(model: &AnalysisModel, nodes: &[usize]) -> [f64; 2] {
    let level = |node: &usize| model.nodes[*node].position.z;
    [nodes.iter().map(level).fold(f64::INFINITY, f64::min), nodes.iter().map(level).fold(f64::NEG_INFINITY, f64::max)]
}

/// Whether it is one storey over all the masonry.
fn stands_over(model: &AnalysisModel, beside: &[[f64; 2]]) -> bool {
    let masonry = |material: usize| data_of(model, material, MaterialKind::Masonry).is_some();
    let members = model.members.iter().enumerate().filter(|(index, member)| upright(model, *index) && masonry(member.material));
    let tops = members.map(|(_, member)| heights(model, &[member.start, member.end])[1]);
    let tops = tops.chain(model.shells.iter().filter(|shell| masonry(shell.material)).map(|shell| heights(model, &shell.nodes)[1]));
    let top = tops.fold(f64::NEG_INFINITY, f64::max);
    let lowest = beside.iter().map(|[low, _]| *low).fold(f64::INFINITY, f64::min);
    let highest_foot = beside.iter().map(|[low, _]| *low).fold(f64::NEG_INFINITY, f64::max);
    let lowest_head = beside.iter().map(|[_, high]| *high).fold(f64::INFINITY, f64::min);
    lowest > top - 1.0e-6 && highest_foot < lowest_head - 1.0e-6
}

/// Told by the drift that its analysis asks for.
pub(crate) fn told_confined(model: &AnalysisModel) -> bool {
    model.project.seismic_analysis.as_ref().is_some_and(|analysis| analysis.infill == DriftLimitKind::ConfinedMasonry)
}

/// For a linear analysis alone: a pushover does not divide the earthquake by q.
pub(crate) fn check_behaviour(
    model: &AnalysisModel,
    confined: bool,
    case: VerificationCase,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let limit_state = crate::verification::limit_state_for(model, case);
    let by_hinges = || (0..model.members.len()).any(|member| crate::masonry_hinge::follows_its_law(model, member));
    if limit_state != VerificationLimitState::Seismic || model.project.non_dissipative || by_hinges() {
        return Ok(());
    }
    let kind = VerificationKind::SeismicAnalysis;
    let tell = |report: &mut VerificationReport, messages: Vec<String>| {
        for message in messages {
            report.note(VerificationNote { member: None, shell: None, case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
        }
    };
    let systems = masonry_systems(model, confined);
    if systems.is_empty() {
        let name = tr("Edificio");
        let existing = existing_structures(model);
        if !existing.is_empty() {
            let messages = report.answered((None, None, name), case, limit_state, kind, existing_said(model, &existing, name, norm))?;
            tell(report, messages.unwrap_or_default());
            return Ok(());
        }
        if let Some(messages) = composed(model, name) {
            tell(report, messages);
            return Ok(());
        }
        for (axis, declared) in model.project.behaviour.iter().enumerate() {
            let said = structure_said(model, axis, declared, name, norm);
            let messages = report.answered((None, None, name), case, limit_state, kind, said)?;
            tell(report, messages.unwrap_or_default());
        }
        return Ok(());
    }
    let name = tr("Edificio in muratura");
    let beside: Vec<_> = other_structure(model, confined).into_iter().map(|(_, heights)| heights).collect();
    let admitted = if beside.is_empty() {
        Ok(None)
    } else {
        let existing = systems.contains(&MasonrySystem::Existing);
        behaviour_of(model, norm)
            .and_then(|behaviour| norm.masonry_beside(&MasonryBeside { existing, above: stands_over(model, &beside), behaviour }))
            .map(Some)
    };
    let Some(_) = report.answered((None, None, name), case, limit_state, kind, admitted.map_err(AnalysisError::from))? else { return Ok(()) };
    let said = masonry_said(model, systems, name, norm);
    let messages = report.answered((None, None, name), case, limit_state, kind, said)?;
    tell(report, messages.unwrap_or_default());
    Ok(())
}

/// The materials of what resists the earthquake in an existing building, new parts beside them left out.
fn existing_structures(model: &AnalysisModel) -> Vec<SeismicStructure> {
    let mut structures = Vec::new();
    if !model.project.existing_building.enabled {
        return structures;
    }
    for data in other_structure(model, false).into_iter().filter_map(|(material, _)| model.project.material_data.get(&material)) {
        let structure = match data.kind {
            MaterialKind::Steel => SeismicStructure::Steel,
            MaterialKind::Timber => SeismicStructure::Timber,
            _ => SeismicStructure::Concrete,
        };
        if data.existing_material && !structures.contains(&structure) {
            structures.push(structure);
        }
    }
    structures
}

/// q with all that it has in it, wherever it comes from: the code speaks of that one.
fn existing_said(model: &AnalysisModel, structures: &[SeismicStructure], name: &str, norm: &dyn NormPlugin) -> Result<Vec<String>, AnalysisError> {
    let mut greatest = f64::INFINITY;
    for structure in structures {
        greatest = greatest.min(norm.existing_behaviour(*structure)?);
    }
    let text = "{element}: q = {q} in direzione {axis} di una costruzione esistente supera {greatest}: va giustificato con la duttilità disponibile";
    let over = behaviour_of(model, norm)?.into_iter().zip(["X", "Y"]).filter(|(q, _)| *q > greatest * (1.0 + 1.0e-9));
    let say = |(q, axis): (f64, &str)| trf(text, &[("element", &name), ("q", &format!("{q:.2}")), ("axis", &axis), ("greatest", &format!("{greatest:.2}"))]);
    Ok(over.map(say).collect())
}

/// Of a structure without walls of masonry.
fn structure_said(model: &AnalysisModel, axis: usize, declared: &DeclaredBehaviour, name: &str, norm: &dyn NormPlugin) -> Result<Vec<String>, AnalysisError> {
    let project = &model.project;
    let mut bracings = Vec::new();
    for bracing in model.member_verification.values().filter_map(|design| design.steel_ductility?.bracing) {
        if !bracings.contains(&bracing) {
            bracings.push(bracing);
        }
    }
    let material = match declared.structure {
        SeismicStructure::Concrete => MaterialKind::ReinforcedConcrete,
        SeismicStructure::Steel | SeismicStructure::Composite => MaterialKind::Steel,
        SeismicStructure::Timber => MaterialKind::Timber,
    };
    let reading = norm.structure_behaviour(&StructureBehaviour {
        structure: declared.structure,
        system: declared.system,
        layout: declared.layout,
        ductility: project.ductility.id(),
        bracings,
        eccentric: !crate::steel_eccentric::links(model).is_empty(),
        regular_plan: project.regular_plan,
        q0: declared.q0,
        overstrength_ratio: declared.overstrength_ratio,
        wall_factor: declared.walls.map_or(1.0, |walls| walls.factor),
        walls: declared.walls.is_some(),
        wall_slenderness: declared.walls.map_or(1.0, |walls| walls.slenderness),
    })?;
    let mut said = Vec::from_iter(beyond(name, declared.overstrength_ratio, reading.overstrength_ratio));
    if reading.open {
        let text = "{element}: i dati non dicono la tipologia della struttura, q0 è confrontato con il massimo di tutte";
        said.push(trf(text, &[("element", &name)]));
    }
    let materials = model.members.iter().map(|member| member.material).chain(model.shells.iter().map(|shell| shell.material));
    if !materials.into_iter().any(|other| data_of(model, other, material).is_some()) {
        let text = "{element}: il fattore q in direzione {axis} è di un materiale che il modello non ha";
        said.push(trf(text, &[("element", &name), ("axis", &["X", "Y"][axis])]));
    }
    Ok(said)
}

/// q of the earthquake at the SLV along x and y.
fn behaviour_of(model: &AnalysisModel, norm: &dyn NormPlugin) -> Answer<[f64; 2]> {
    let of_the_site = model.project.site_hazards.iter().find(|site| site.limit_state == SeismicLimitState::LifeSafety).and_then(|site| site.behaviour);
    of_the_site.map_or_else(|| Ok([model.behaviour_factor(0, norm)?, model.behaviour_factor(1, norm)?]), Ok)
}

/// Whether q is that of the systems declared, and not one typed in or given with the hazard of the site.
pub(crate) fn from_systems(model: &AnalysisModel) -> bool {
    let of_the_site = model.project.site_hazards.iter().any(|site| site.limit_state == SeismicLimitState::LifeSafety && site.behaviour.is_some());
    model.project.q_from_code && !of_the_site
}

/// The greatest q0 of the systems of steel declared along x and y.
pub(crate) fn steel_q0(model: &AnalysisModel) -> Option<f64> {
    let steel = |declared: &&DeclaredBehaviour| matches!(declared.structure, SeismicStructure::Steel | SeismicStructure::Composite);
    let systems = model.project.behaviour.iter().filter(|_| from_systems(model)).filter(steel);
    systems.map(|declared| declared.q0).reduce(f64::max)
}

/// What is said of a q already composed, that does not say its q0; `None` for one from the systems declared.
fn composed(model: &AnalysisModel, name: &str) -> Option<Vec<String>> {
    if from_systems(model) {
        return None;
    }
    let project = &model.project;
    let of_the_site = project.site_hazards.iter().find(|site| site.limit_state == SeismicLimitState::LifeSafety).and_then(|site| site.behaviour);
    let text = "{element}: q è dato già composto, senza q0 e αu/α1: non è confrontato con quelli della norma";
    let q = of_the_site.unwrap_or([project.qx, project.qy]);
    Some((q[0].max(q[1]) > 1.0).then(|| trf(text, &[("element", &name)])).into_iter().collect())
}

/// What the code does not give is refused, and what cannot be told is said.
fn masonry_said(model: &AnalysisModel, systems: Vec<MasonrySystem>, name: &str, norm: &dyn NormPlugin) -> Result<Vec<String>, AnalysisError> {
    let project = &model.project;
    if let Some(messages) = composed(model, name) {
        return Ok(messages);
    }
    let existing = if systems.contains(&MasonrySystem::Existing) { existing_masonries(model) } else { Vec::new() };
    let mut said = Vec::new();
    for declared in &project.behaviour {
        let greatest = norm.masonry_behaviour(&MasonryBehaviour {
            systems: systems.clone(),
            existing: existing.clone(),
            capacity_design: project.masonry_capacity_design,
            regular_plan: project.regular_plan,
            q0: declared.q0,
            overstrength_ratio: declared.overstrength_ratio,
        })?;
        said.extend(beyond(name, declared.overstrength_ratio, greatest));
    }
    Ok(said)
}

fn beyond(name: &str, ratio: f64, greatest: f64) -> Option<String> {
    let text = "{element}: αu/α1 = {ratio}, oltre {limit} deve venire da un'analisi statica non lineare";
    (ratio > greatest).then(|| trf(text, &[("element", &name), ("ratio", &ratio), ("limit", &greatest)]))
}
