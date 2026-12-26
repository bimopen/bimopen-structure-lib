// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Seismic input: the spectrum of a site sampled for the analyses, and the masses of the loads.
//!
//! The shape and the ordinates are those of the code of practice. Accelerations are m/s², periods seconds, masses kg.

use bimopen_structure_norm_api::{Answer, NormPlugin, Refusal, SiteHazard, SpectrumKind, SpectrumShape};

use crate::model::AnalysisModel;
use crate::{ResponseSpectrum, SpectrumPoint};

pub(crate) const GRAVITY: f64 = 9.81;
/// The step on the falling branches (s).
const STEP: f64 = 0.05;

/// The spectrum of a shape that `code` gave, sampled for the response spectrum analysis.
pub(crate) fn sampled_spectrum(
    code: &dyn NormPlugin,
    shape: &SpectrumShape,
    hazard: SiteHazard,
    kind: SpectrumKind,
    damping_ratio: f64,
) -> Answer<ResponseSpectrum> {
    let last = shape.longest_period;
    // No structure sways slower than 100 s: a longer spectrum is a wrong answer.
    if !(STEP..=100.0).contains(&last) {
        return Err(Refusal::invalid("longest period of the spectrum"));
    }
    let mut periods = vec![1.0e-3, shape.tb, shape.tc, shape.td];
    periods.retain(|period| *period <= last);
    let mut period = STEP;
    while period <= last + 1.0e-9 {
        periods.push(period);
        period += STEP;
    }
    periods.sort_by(f64::total_cmp);
    periods.dedup_by(|a, b| (*a - *b).abs() < 1.0e-9);
    let point = |period| Ok(SpectrumPoint { period, pseudo_acceleration: code.spectral_acceleration(shape, hazard, kind, period)? });
    Ok(ResponseSpectrum { points: periods.into_iter().map(point).collect::<Answer<_>>()?, damping_ratio })
}

/// The mass each node takes from the loads of the given cases, each times its factor
/// (permanent loads with 1, variable ones with ψ2). Only the downward part of a load counts;
/// the members' and shells' own mass is not included: the dynamic analyses add it themselves.
pub fn load_masses(model: &AnalysisModel, terms: &[(usize, f64)]) -> Vec<f64> {
    let mut masses = vec![0.0; model.nodes.len()];
    let mut add = |node: usize, downward: f64, factor: f64| {
        if downward > 0.0 && node < masses.len() {
            masses[node] += factor * downward / GRAVITY;
        }
    };
    for (case, factor) in terms.iter().copied() {
        for load in model.node_loads.iter().filter(|load| load.case == case) {
            add(load.node, -load.force.z, factor);
        }
        for (node, downward) in member_load_weights(model, case) {
            add(node, downward, factor);
        }
        for load in model.shell_edge_loads.iter().filter(|load| load.case == case) {
            let Some(shell) = model.shells.get(load.shell) else { continue };
            let Some(data) = crate::shell::data(model, shell) else { continue };
            let [start, end] = [load.edge, load.edge + 1].map(|corner| model.nodes[shell.nodes[corner % shell.nodes.len()]].position);
            let mut force = vec![0.0; model.nodes.len() * 6];
            crate::shell::edge_load(&data, &mut force, load, start, end);
            for node in &shell.nodes {
                add(*node, -force[node * 6 + 2], factor);
            }
        }
        for load in model.surface_loads.iter().filter(|load| load.case == case) {
            let Some(shell) = model.shells.get(load.shell) else { continue };
            if !(3..=4).contains(&shell.nodes.len()) {
                continue;
            }
            let shares = crate::static_seismic::shell_areas(model, shell);
            // A pressure along a given direction counts when it points down, a normal pressure by its vertical share.
            let vertical = match load.direction {
                Some(direction) if direction.len() > 0.0 => load.pressure * direction.z / direction.len(),
                _ => load.pressure * crate::static_seismic::shell_normal(model, shell).z,
            };
            for (node, share) in shell.nodes.iter().zip(shares) {
                add(*node, -vertical * share, factor);
            }
        }
    }
    masses
}

/// The downward force that every distributed or point load of the members gives to their two ends, by the lever rule.
fn member_load_weights(model: &AnalysisModel, case: usize) -> Vec<(usize, f64)> {
    let mut weights = Vec::new();
    for load in model.member_loads.iter().filter(|load| load.case == case) {
        let Some(member) = model.members.get(load.member) else { continue };
        let axis = model.nodes[member.end].position - model.nodes[member.start].position;
        let length = axis.len();
        let up = crate::solver::member_axes(model, member).map(|direction| direction.z);
        let downward = |fraction: f64| {
            let (global, local) = (load.global_force_at(fraction), load.local_force_at(fraction));
            -(global.z + local.x * up[0] + local.y * up[1] + local.z * up[2])
        };
        let points = load.global_force_per_length_points.iter().chain(&load.local_force_per_length_points);
        let mut fractions: Vec<f64> = points.map(|point| point.fraction).chain([0.0, 1.0]).collect();
        fractions.sort_by(f64::total_cmp);
        let (mut total, mut towards_end) = (0.0, 0.0);
        for stretch in fractions.windows(2) {
            let (from, width) = (stretch[0], stretch[1] - stretch[0]);
            let (first, last) = (downward(stretch[0]), downward(stretch[1]));
            total += (first + last) / 2.0 * width * length;
            towards_end += ((first + last) / 2.0 * from + (first + 2.0 * last) / 6.0 * width) * width * length;
        }
        weights.extend([(member.start, total - towards_end), (member.end, towards_end)]);
    }
    for load in model.member_point_loads.iter().filter(|load| load.case == case) {
        let Some(member) = model.members.get(load.member) else { continue };
        let axis = model.nodes[member.end].position - model.nodes[member.start].position;
        let up = crate::solver::member_axes(model, member).map(|direction| direction.z);
        let downward = -(load.global_force.z + load.local_force.x * up[0] + load.local_force.y * up[1] + load.local_force.z * up[2]);
        let share = load.station / axis.len();
        weights.extend([(member.start, downward * (1.0 - share)), (member.end, downward * share)]);
    }
    weights
}

/// The model with the masses of the loads added to its nodes, in the three directions.
pub fn with_load_masses(model: &AnalysisModel, terms: &[(usize, f64)]) -> AnalysisModel {
    let mut out = model.clone();
    for (node, mass) in load_masses(model, terms).into_iter().enumerate() {
        for direction in 0..3 {
            out.nodes[node].mass[direction] += mass;
        }
    }
    out
}
