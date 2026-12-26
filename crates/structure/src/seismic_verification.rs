// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The automatic checks of a model run on its seismic demand.

use crate::i18n::{tr, trf};
use crate::pushover::plastic_hinges;
use crate::shell_report::{verify_shells, verify_shells_with};
use crate::shell_walls::RowForce;
use crate::steel_bracing::{SeismicShare, SteelDemands, seismic_terms, steel_demands};
use crate::steel_pendulum::{Building, upper_mass};
use crate::verification::{link_rotation, push_entry, push_node_entry, value, verify_with};
use crate::{
    AnalysisError, AnalysisModel, LimitStateDemand, LoadCombination, MasonryRun, PushoverDistribution, PushoverRun, SeismicDemand, SeismicIssue, ShellResult,
    UnverifiedCheck, UnverifiedReason, VerificationCase, VerificationEntry, VerificationKind, VerificationLimitState, VerificationNote, VerificationReport,
    combine_results, member_forces_at_combined,
};
use bimopen_structure_norm_api::{Answer, ChordRotations, NormPlugin};
use std::collections::BTreeMap;

/// Checks every member, shell and foundation in all the seismic combinations and every storey for the drift. Of each check at each
/// section the report keeps the worst combination; what the demand could not cover is among the checks not verified.
pub fn verify_seismic(demand: &SeismicDemand, norm: &dyn NormPlugin) -> Result<VerificationReport, AnalysisError> {
    let model = &demand.model;
    let mut worst = Worst::default();
    for (index, limit) in demand.limit_states.iter().enumerate() {
        verify_pushover(demand, limit, &mut worst, norm)?;
        if limit.checks_strength && limit.pushover.is_empty() {
            let building = building_of(demand, limit, Some(limit.behaviour));
            let rotations: Vec<f64> = model
                .members
                .iter()
                .map(|member| {
                    let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
                    demand.displacement(index, |results| link_rotation(model, member, &results.displacements, length))
                })
                .collect();
            let members = (0..model.members.len()).map(|member| demand.member(index, member)).collect::<Result<Vec<_>, _>>()?;
            let whole = |state, member: usize, station: f64| members[member].forces(state, station);
            let part = |state, member: usize, station: f64| Ok(members[member].seismic(state, station));
            let demands = steel_demands(model, limit.states.iter().copied(), whole, part, norm)?;
            for (state, combination) in limit.states.iter().zip(limit.combinations.clone()) {
                let part = |member: usize, station: f64| Ok(members[member].seismic(*state, station));
                let seismic = SeismicShare { part: &part, hinged: &|_, _| Ok(false), demands: &demands, building: building.clone() };
                let case = VerificationCase::Combination(combination);
                let mut report = verify_with(
                    model,
                    case,
                    &demand.reactions(index, *state),
                    &demand.vertical_loads[0].displacements,
                    Some(&rotations),
                    Some(&seismic),
                    |member, station| members[member].forces(*state, station),
                    norm,
                )?;
                let rows = |force: RowForce, value: &dyn Fn(&[ShellResult]) -> f64| demand.shell_row(index, *state, force, value);
                verify_shells_with(model, case, &demand.shells(index, *state), &rows, &mut report, norm);
                worst.add(report);
            }
            let solvable = limit.combinations.clone().filter(|_| limit.states.is_empty());
            let demands = superposed_demands(demand, solvable.clone(), norm)?;
            let leans: Vec<_> = (0..model.members.len()).map(|member| crate::secondary::Lean::of(demand, member)).collect();
            for combination in solvable {
                let terms = &model.combinations[combination];
                let combined = combine_results(terms, &demand.solved)?;
                let shaken = shaking(demand, combination);
                let part = |member: usize, station: f64| member_forces_at_combined(model, &shaken, &demand.solved, member, station);
                let seismic = SeismicShare { part: &part, hinged: &|_, _| Ok(false), demands: &demands, building: building.clone() };
                let case = VerificationCase::Combination(combination);
                let mut report = verify_with(
                    model,
                    case,
                    &combined.reactions,
                    &combined.displacements,
                    Some(&rotations),
                    Some(&seismic),
                    |member, station| demand.combination_forces(combination, member, station, leans[member].as_ref()),
                    norm,
                )?;
                verify_shells(model, case, &combined.shells, &mut report, norm);
                worst.add(report);
            }
        }
        for storey in &limit.drifts {
            let check = &storey.check;
            let mut report = VerificationReport::default();
            push_node_entry(
                &mut report,
                storey.nodes[1],
                VerificationCase::Combination(limit.combinations.start),
                limit.limit_state.into(),
                VerificationKind::GlobalDrift,
                check.utilization,
                check.satisfied,
                tr("Interpiano: deriva/limite"),
                vec![value("Deriva X [-]", check.ratio[0]), value("Deriva Y [-]", check.ratio[1]), value("Limite [-]", check.limit)],
            );
            worst.add(report);
        }
    }
    let case = VerificationCase::Combination(demand.limit_states.first().map_or(0, |limit| limit.combinations.start));
    let mut whole = VerificationReport::default();
    crate::secondary::report(demand, case, &mut whole);
    let confined = demand.issues.contains(&SeismicIssue::ConfinedMasonry);
    for limit in demand.limit_states.iter().filter(|limit| limit.checks_strength && limit.pushover.is_empty()) {
        crate::behaviour::check_behaviour(model, confined, VerificationCase::Combination(limit.combinations.start), &mut whole, norm)?;
    }
    for issue in &demand.issues {
        let (kind, limit_state) = issue.check();
        let mut reason = UnverifiedReason::Seismic(*issue);
        if *issue == SeismicIssue::ConfinedMasonry {
            // The code says what its checks lack.
            if let Err(refusal) = norm.masonry_confined_section() {
                reason = UnverifiedReason::Refused { message: format!("{}: {refusal}", issue.message()) };
            }
        }
        whole.not_verified.push(UnverifiedCheck { member: None, node: None, case, limit_state, kind, reason, shell: None });
    }
    worst.add(whole);
    Ok(VerificationReport { entries: worst.entries.into_values().collect(), not_verified: worst.not_verified, notes: worst.notes.notes })
}

/// The cases of a combination without the vertical loads: at the target of a pushover the forces of the run and the hinges that they turn.
pub(crate) fn shaking(demand: &SeismicDemand, combination: usize) -> LoadCombination {
    let vertical = |case: usize| demand.gravity.iter().flat_map(|combination| &combination.terms).any(|term| term.case == case);
    seismic_terms(&demand.model.combinations[combination], |case| !vertical(case))
}

/// What the dissipative parts of steel have to bear in the combinations that are solved by superposition.
fn superposed_demands(demand: &SeismicDemand, combinations: impl Iterator<Item = usize> + Clone, norm: &dyn NormPlugin) -> Result<SteelDemands, AnalysisError> {
    let model = &demand.model;
    let forces = |terms: &LoadCombination, member, station| member_forces_at_combined(model, terms, &demand.solved, member, station);
    let whole = |combination: usize, member: usize, station: f64| forces(&model.combinations[combination], member, station);
    let part = |combination: usize, member: usize, station: f64| forces(&shaking(demand, combination), member, station);
    steel_demands(model, combinations, whole, part, norm)
}

/// `behaviour` is q along x and y where the analysis divides its forces by it.
fn building_of(demand: &SeismicDemand, limit: &LimitStateDemand, behaviour: Option<[f64; 2]>) -> Building {
    let still: Vec<_> = demand.gravity.iter().take(1).flat_map(|combination| combination.terms.iter().copied()).collect();
    let theta = limit.second_order.iter().flatten().map(|storey| storey.theta).reduce(f64::max);
    Building { top_mass: upper_mass(&demand.model, &still), theta, behaviour: Ok(behaviour) }
}

/// The structure at the target of every run: the displacement against the ultimate one of the curve, every hinge against the
/// end of its law, and the strength of all that is not a hinge.
fn verify_pushover(demand: &SeismicDemand, limit: &LimitStateDemand, worst: &mut Worst, norm: &dyn NormPlugin) -> Result<(), AnalysisError> {
    let model = &demand.model;
    let limit_state = limit.limit_state.into();
    let length = |member: usize| (model.nodes[model.members[member].end].position - model.nodes[model.members[member].start].position).len();
    if limit.pushover.is_empty() {
        return Ok(());
    }
    let demands = if limit.checks_strength { superposed_demands(demand, limit.combinations.clone(), norm)? } else { SteelDemands::default() };
    let building = building_of(demand, limit, None);
    for (run, combination) in limit.pushover.iter().zip(limit.combinations.clone()) {
        let case = VerificationCase::Combination(combination);
        let mut report = VerificationReport::default();
        push_node_entry(
            &mut report,
            run.control_node,
            case,
            limit_state,
            VerificationKind::SeismicAnalysis,
            run.utilization(),
            run.utilization() <= 1.0,
            tr("Pushover: spostamento richiesto/ultimo"),
            vec![
                value("Spostamento richiesto [m]", run.demand.control),
                value("Spostamento ultimo [m]", run.capacity * run.bilinear.participation),
                value("Periodo T* [s]", run.bilinear.period),
                value("q* [-]", run.demand.reduction),
                value("Punto di controllo x [m]", run.control.x),
                value("Punto di controllo y [m]", run.control.y),
            ],
        );
        if let Some(masonry) = &run.masonry {
            report_masonry(run, masonry, case, limit_state, &mut report);
        }
        for ((member, hinge), rotation) in plastic_hinges(model).zip(&run.rotations) {
            let law = &model.project.uniaxial_materials[hinge.material];
            // The curve goes on without the members of masonry at the end of their laws, and has the capacity.
            if run.masonry.is_some() && law.chord.is_some_and(|chord| chord.after.is_some()) {
                continue;
            }
            let kind = VerificationKind::SeismicAnalysis;
            let (rotation, ultimate, formula) = match &law.chord {
                // Hinge and elastic member together, against the capacity of the limit state.
                Some(chord) => {
                    let capacity = ChordRotations { yielding: chord.yielding, ultimate: chord.ultimate };
                    let answer = norm.chord_rotation_limit(capacity, limit.limit_state).map_err(AnalysisError::from);
                    let element = (Some(member), None, model.members[member].name.as_str());
                    let Some(admitted) = report.answered(element, case, limit_state, kind, answer)? else { continue };
                    let turned = rotation.abs() + chord.flexibility * law.response(*rotation).unwrap_or(law.end_force).abs();
                    (turned, admitted, tr("Rotazione rispetto alla corda: domanda/capacità"))
                }
                None => (rotation.abs(), law.end_deformation, tr("Cerniera plastica: rotazione/rotazione ultima")),
            };
            let utilization = rotation / ultimate;
            push_entry(
                &mut report,
                member,
                case,
                limit_state,
                if hinge.end == 0 { 0.0 } else { length(member) },
                kind,
                utilization,
                // A curve that ends with the hinge brings it to the end of its law and no further.
                utilization <= 1.0 && run.utilization() <= 1.0,
                formula,
                vec![value("Rotazione [rad]", rotation), value("Rotazione ultima [rad]", ultimate)],
            );
        }
        worst.add(report);
        if !limit.checks_strength {
            continue;
        }
        let terms = &model.combinations[combination];
        let target = combine_results(terms, &demand.solved)?;
        let rotations: Vec<f64> =
            model.members.iter().enumerate().map(|(index, member)| link_rotation(model, member, &target.displacements, length(index))).collect();
        let forces = |member: usize, station: f64| member_forces_at_combined(model, terms, &demand.solved, member, station);
        let shaken = shaking(demand, combination);
        let part = |member: usize, station: f64| member_forces_at_combined(model, &shaken, &demand.solved, member, station);
        let hinged = |member: usize, station: f64| in_hinge(demand, member, station, terms);
        let seismic = SeismicShare { part: &part, hinged: &hinged, demands: &demands, building: building.clone() };
        let mut strength = verify_with(model, case, &target.reactions, &target.displacements, Some(&rotations), Some(&seismic), forces, norm)?;
        verify_shells(model, case, &target.shells, &mut strength, norm);
        let mut flows = Vec::with_capacity(strength.entries.len());
        for entry in &strength.entries {
            flows.push(match entry.kind {
                VerificationKind::RcFlexure => in_hinge(demand, entry.member, entry.station, terms)?,
                // The formula takes the greater of N–M–V and of the shear, that is not ductile.
                VerificationKind::SteelPlastic => {
                    entry.values.get(1).is_some_and(|shear| shear.value <= 1.0) && in_hinge(demand, entry.member, entry.station, terms)?
                }
                _ => false,
            });
        }
        let mut flows = flows.into_iter();
        strength.entries.retain(|_| !flows.next().unwrap_or(false));
        worst.add(strength);
    }
    Ok(())
}

/// How the capacity of a building of masonry was read, and q* against its limit.
fn report_masonry(run: &PushoverRun, masonry: &MasonryRun, case: VerificationCase, limit_state: VerificationLimitState, report: &mut VerificationReport) {
    let kind = VerificationKind::SeismicAnalysis;
    let mut note = |message: &str| {
        let message = message.to_string();
        report.note(VerificationNote { member: None, shell: None, case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
    };
    note(tr(
        "Pushover della muratura: la capacità è dello spostamento dell'edificio; un pannello alla rotazione limite perde il taglio e conserva lo sforzo normale",
    ));
    let forces = match run.distribution {
        PushoverDistribution::FundamentalMode => Some(tr("nella forma del modo fondamentale")),
        PushoverDistribution::StoreyForces => Some(tr("di piano dell'analisi dinamica lineare")),
        PushoverDistribution::StaticForces => Some(tr("dell'analisi statica lineare")),
        PushoverDistribution::UniformAcceleration => None,
    };
    if let Some(forces) = forces {
        note(&trf(
            "Pushover della muratura in direzione {axis}: forze principali {forces}, massa partecipante del modo fondamentale {mass}%",
            &[("axis", &["X", "Y"][run.axis]), ("forces", &forces), ("mass", &format!("{:.1}", 100.0 * run.mode_mass))],
        ));
    }
    if masonry.piers_left_out {
        note(tr(
            "Pushover della muratura: condizione su tutti i maschi di un piano omessa, solai infinitamente rigidi o parete singola dichiarati dal progettista",
        ));
    }
    if let Some(drift) = masonry.drift {
        let text = "Pushover della muratura: la capacità è entro uno spostamento di interpiano di {drift} volte l'altezza del piano";
        note(&trf(text, &[("drift", &format!("{drift:.5}"))]));
    }
    if let Some(limit) = masonry.reduction {
        let ratio = run.demand.reduction / limit;
        let values = vec![value("q* [-]", run.demand.reduction), value("q* limite [-]", limit)];
        push_node_entry(report, run.control_node, case, limit_state, kind, ratio, ratio <= 1.0, tr("Pushover della muratura: q*/q* limite"), values);
    }
}

/// The bending of a section is that of the hinges at that end: about the other axis there is none.
fn in_hinge(demand: &SeismicDemand, member: usize, station: f64, terms: &LoadCombination) -> Result<bool, AnalysisError> {
    let model = &demand.model;
    let Some(data) = model.members.get(member) else { return Ok(false) };
    let length = (model.nodes[data.end].position - model.nodes[data.start].position).len();
    let end = usize::from(station > length / 2.0);
    if (station - end as f64 * length).abs() > 1.0e-6 * length {
        return Ok(false);
    }
    let [_, y, z] = crate::solver::member_axes(model, data);
    let hinged = |axis: crate::V3| {
        let along = [axis.x, axis.y, axis.z];
        plastic_hinges(model).any(|(other, hinge)| other == member && hinge.end == end && along[hinge.dof - 3].abs() > 0.999)
    };
    let forces = member_forces_at_combined(model, terms, &demand.solved, member, station)?;
    let whole = forces.moment_y.hypot(forces.moment_z);
    let still = |moment: f64, axis: crate::V3| hinged(axis) || moment.abs() <= 1.0e-3 * whole;
    Ok((hinged(y) || hinged(z)) && still(forces.moment_y, y) && still(forces.moment_z, z))
}

/// Least and greatest μd that the project admits at a limit state; `None` when it has no q. T1 and TC, that would give the
/// exact value, are not in the model: q ≤ μd ≤ 5q − 4.
pub(crate) fn link_ductility(model: &AnalysisModel, limit_state: VerificationLimitState, norm: &dyn NormPlugin) -> Answer<Option<[f64; 2]>> {
    Ok(match limit_state {
        _ if model.project.non_dissipative => Some([1.0; 2]),
        VerificationLimitState::Seismic => {
            let q = [model.behaviour_factor(0, norm)?, model.behaviour_factor(1, norm)?];
            // A link is dissipative: a q of 1 has not been given.
            (q[0].min(q[1]) > 1.0).then(|| norm.displacement_ductility_range(crate::SeismicLimitState::LifeSafety, q)).transpose()?
        }
        VerificationLimitState::Damage => {
            let q = [model.behaviour_factor(0, norm)?, model.behaviour_factor(1, norm)?];
            Some(norm.displacement_ductility_range(crate::SeismicLimitState::Damage, q)?)
        }
        _ => Some([1.0; 2]),
    })
}

/// The worst entry of each check: element, section, kind and formula.
#[derive(Default)]
struct Worst {
    entries: BTreeMap<(usize, Option<usize>, Option<usize>, u64, String), VerificationEntry>,
    not_verified: Vec<UnverifiedCheck>,
    /// Its notes alone.
    notes: VerificationReport,
}

impl Worst {
    fn add(&mut self, report: VerificationReport) {
        report.notes.into_iter().for_each(|note| self.notes.note(note));
        for entry in report.entries {
            let key = (entry.member, entry.node, entry.shell, entry.station.to_bits(), format!("{:?}{:?}{}", entry.kind, entry.limit_state, entry.formula));
            let worse =
                self.entries.get(&key).is_none_or(|kept| kept.satisfied.cmp(&entry.satisfied).then(entry.utilization.total_cmp(&kept.utilization)).is_gt());
            if worse {
                self.entries.insert(key, entry);
            }
        }
        for check in report.not_verified {
            let same = |other: &UnverifiedCheck| {
                (other.member, other.node, other.shell, other.kind, other.limit_state, &other.reason)
                    == (check.member, check.node, check.shell, check.kind, check.limit_state, &check.reason)
            };
            if !self.not_verified.iter().any(same) {
                self.not_verified.push(check);
            }
        }
    }
}
