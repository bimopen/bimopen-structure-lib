// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Storeys of a building under seismic action: the force each one carries, its drift and its second-order effects.
//!
//! Walls modelled with shells carry their share.

use crate::{
    AnalysisError, AnalysisModel, DirectionalModes, DriftCheck, DriftInput, EntityKind, MemberResult, StoreyTheta, V3, check_drift,
    shell_nodal_forces_from_displacements,
};
use bimopen_structure_norm_api::NormPlugin;

const TOLERANCE: f64 = 1.0e-6;

/// The part of the structure between two floors.
#[derive(Clone, Debug)]
pub struct Storey {
    /// Elevations of the two floors.
    pub lower: f64,
    pub upper: f64,
    /// Members through the section between the floors, with the end below it.
    members: Vec<(usize, usize)>,
    /// The shells through the section alone, on the nodes of the whole model.
    walls: AnalysisModel,
    /// Their places in the whole model.
    wall_shells: Vec<usize>,
    /// Nodes below the section.
    below: Vec<bool>,
    /// Pairs of nodes, lower and upper floor, on the same vertical or at the ends of the same member.
    verticals: Vec<[usize; 2]>,
    /// A link crosses the section: its force is not recovered, so neither is the storey's.
    pub crossed_by_links: bool,
}

/// The storeys between the elevations that carry horizontal members or shells, from the base up.
pub fn storeys(model: &AnalysisModel) -> Vec<Storey> {
    let height = |node: usize| model.nodes[node].position.z;
    let used = model.members.iter().flat_map(|member| [member.start, member.end]).chain(model.shells.iter().flat_map(|shell| shell.nodes.iter().copied()));
    let mut heights: Vec<f64> = used.map(height).collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup_by(|a, b| (*a - *b).abs() <= TOLERANCE);
    let Some(base) = heights.first().copied() else { return Vec::new() };
    let mut floors = vec![base];
    floors.extend(crate::static_seismic::storey_elevations(model));
    floors
        .windows(2)
        .map(|pair| {
            let (lower, upper) = (pair[0], pair[1]);
            // The section passes in the widest stretch without nodes: a column cut at mid-height is still crossed.
            let levels: Vec<f64> = heights.iter().copied().filter(|z| *z >= lower - TOLERANCE && *z <= upper + TOLERANCE).collect();
            let widest = levels.windows(2).max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])));
            let section = widest.map_or((lower + upper) / 2.0, |gap| (gap[0] + gap[1]) / 2.0);
            let below: Vec<bool> = model.nodes.iter().map(|node| node.position.z < section).collect();
            let crossed = |a: usize, b: usize| below[a] != below[b];
            let members = model.members.iter().enumerate().filter(|(_, member)| crossed(member.start, member.end));
            let shells: Vec<_> = model
                .shells
                .iter()
                .enumerate()
                .filter(|(_, shell)| shell.nodes.iter().any(|node| below[*node]) && shell.nodes.iter().any(|node| !below[*node]))
                .collect();
            let walls = AnalysisModel {
                nodes: model.nodes.clone(),
                materials: model.materials.clone(),
                sections: model.sections.clone(),
                shells: shells.iter().map(|(_, shell)| (*shell).clone()).collect(),
                ..AnalysisModel::default()
            };
            let crossed_by_links =
                model.links.iter().any(|link| crossed(link.start, link.end)) || model.rigid_links.iter().any(|link| crossed(link.master, link.slave));
            Storey {
                lower,
                upper,
                members: members.map(|(index, member)| (index, if below[member.start] { 0 } else { 1 })).collect(),
                walls,
                wall_shells: shells.into_iter().map(|(index, _)| index).collect(),
                verticals: verticals(model, lower, upper),
                below,
                crossed_by_links,
            }
        })
        .collect()
}

fn verticals(model: &AnalysisModel, lower: f64, upper: f64) -> Vec<[usize; 2]> {
    let at = |elevation: f64| {
        let nodes = model.nodes.iter().enumerate().filter(move |(_, node)| (node.position.z - elevation).abs() <= TOLERANCE);
        nodes.map(|(index, _)| index).collect::<Vec<_>>()
    };
    let (floor, ceiling) = (at(lower), at(upper));
    let mut pairs: Vec<[usize; 2]> = Vec::new();
    for low in &floor {
        for high in &ceiling {
            let (a, b) = (model.nodes[*low].position, model.nodes[*high].position);
            let joined = model.members.iter().any(|member| [member.start, member.end] == [*low, *high] || [member.end, member.start] == [*low, *high]);
            if joined || (a.x - b.x).hypot(a.y - b.y) <= 1.0e-3 {
                pairs.push([*low, *high]);
            }
        }
    }
    pairs
}

impl Storey {
    pub fn height(&self) -> f64 {
        self.upper - self.lower
    }

    /// The members through the section, each with its end below it.
    pub(crate) fn through(&self) -> &[(usize, usize)] {
        &self.members
    }

    /// The force that the part of the building above the section applies to the part below it.
    pub fn force(&self, model: &AnalysisModel, displacements: &[[f64; 6]], results: &[MemberResult]) -> Result<V3, AnalysisError> {
        self.force_of(model, displacements, results, &|_| true, &|_| true)
    }

    /// The part of it in some of the members and of the shells.
    pub(crate) fn force_of(
        &self,
        model: &AnalysisModel,
        displacements: &[[f64; 6]],
        results: &[MemberResult],
        member_is: &dyn Fn(usize) -> bool,
        shell_is: &dyn Fn(usize) -> bool,
    ) -> Result<V3, AnalysisError> {
        let mut force = V3::ZERO;
        for (index, end) in self.members.iter().filter(|(index, _)| member_is(*index)) {
            let member = &model.members[*index];
            let [x, y, z] = crate::solver::member_axes(model, member);
            let local = &results[*index].local_end_forces[end * 6..];
            force = force - (x * local[0] + y * local[1] + z * local[2]);
        }
        let own: Vec<bool> = self.wall_shells.iter().map(|shell| shell_is(*shell)).collect();
        if own.contains(&true) {
            let some;
            let walls = if own.contains(&false) {
                let shells = self.walls.shells.iter().zip(&own).filter(|(_, own)| **own).map(|(shell, _)| shell.clone()).collect();
                some = AnalysisModel { shells, ..self.walls.clone() };
                &some
            } else {
                &self.walls
            };
            let nodal = shell_nodal_forces_from_displacements(walls, displacements)?;
            for (row, _) in nodal.iter().zip(&self.below).filter(|(_, below)| **below) {
                force = force - V3::new(row[0], row[1], row[2]);
            }
        }
        Ok(force)
    }

    /// The mean displacement of the upper floor relative to the lower one, along x and y.
    pub fn mean_drift(&self, displacements: &[[f64; 6]]) -> [f64; 2] {
        let count = self.verticals.len().max(1) as f64;
        std::array::from_fn(|axis| self.verticals.iter().map(|[low, high]| displacements[*high][axis] - displacements[*low][axis]).sum::<f64>() / count)
    }

    /// A node of the upper floor.
    pub(crate) fn head(&self) -> Option<usize> {
        self.verticals.first().map(|pair| pair[1])
    }

    pub fn has_verticals(&self) -> bool {
        !self.verticals.is_empty()
    }
}

/// One direction of the seismic action on the structure: the signed modes, or the single solution of the lateral forces,
/// and the torsion of the accidental eccentricity.
#[derive(Clone, Debug)]
pub struct DirectionResponse {
    pub modes: DirectionalModes,
    /// The storey torques of +5 %; its sign is free.
    pub torsion: Option<crate::Results>,
}

impl DirectionResponse {
    /// Magnitude of an effect of this direction: the combined modes plus the accidental torsion, whose sign is independent.
    pub fn magnitude(&self, value: impl Fn(&crate::Results) -> f64 + Copy) -> f64 {
        self.modes.combined(value) + self.torsion.as_ref().map_or(0.0, |torsion| value(torsion).abs())
    }
}

/// The largest combined effect of the three directions, one whole and the `share` of the others.
pub fn directional_sum(magnitudes: [f64; 3], share: f64) -> f64 {
    let sum: f64 = magnitudes.iter().sum();
    share * sum + (1.0 - share) * magnitudes.into_iter().fold(0.0, f64::max)
}

/// The drift of one storey at the limit state of damage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StoreyDrift {
    pub lower: f64,
    pub upper: f64,
    /// The pair of nodes with the largest drift.
    pub nodes: [usize; 2],
    pub check: DriftCheck,
}

/// The drift of a storey: q·dr of the seismic action plus the displacements of the vertical loads, at the
/// vertical where it is largest. `gravity` gives the least and the greatest relative displacement of two nodes along an axis
/// under the vertical loads.
pub fn storey_drift(
    storey: &Storey,
    responses: &[Option<DirectionResponse>; 3],
    behaviour: [f64; 3],
    share: f64,
    gravity: impl Fn([usize; 2], usize) -> [f64; 2],
    limit: f64,
) -> Result<Option<StoreyDrift>, AnalysisError> {
    let moved = |pair: [usize; 2], axis: usize| {
        let relative = |results: &crate::Results| results.displacements[pair[1]][axis] - results.displacements[pair[0]][axis];
        let seismic =
            std::array::from_fn(|direction| responses[direction].as_ref().map_or(0.0, |response| behaviour[direction] * response.magnitude(relative)));
        let [least, greatest] = gravity(pair, axis);
        least.abs().max(greatest.abs()) + directional_sum(seismic, share)
    };
    worst_drift(storey, moved, limit)
}

/// The vertical of a storey with the largest drift, from the relative displacement of two nodes along x and y.
pub(crate) fn worst_drift(storey: &Storey, moved: impl Fn([usize; 2], usize) -> f64, limit: f64) -> Result<Option<StoreyDrift>, AnalysisError> {
    let mut worst: Option<StoreyDrift> = None;
    for pair in &storey.verticals {
        let moved: [f64; 2] = std::array::from_fn(|axis| moved(*pair, axis));
        let input = DriftInput { lower: [0.0; 3], upper: [moved[0], moved[1], 0.0], story_height: storey.height(), limit };
        let check = check_drift(&input)?;
        if worst.is_none_or(|worst| check.utilization > worst.check.utilization) {
            worst = Some(StoreyDrift { lower: storey.lower, upper: storey.upper, nodes: *pair, check });
        }
    }
    Ok(worst)
}

/// θ = P·dEr/(V·h) of a storey for one horizontal direction: V and the mean drift are the combined effects
/// of the modes, P comes from the vertical loads of the seismic combination and `ductility` is μd.
pub fn storey_second_order(
    model: &AnalysisModel,
    storey: &Storey,
    response: &DirectionResponse,
    axis: usize,
    vertical_load: f64,
    ductility: f64,
    norm: &dyn NormPlugin,
) -> Result<StoreyTheta, AnalysisError> {
    let mut shears = Vec::with_capacity(response.modes.modes.len());
    for mode in &response.modes.modes {
        let force = storey.force(model, &mode.displacements, &mode.members)?;
        shears.push(if axis == 0 { force.x } else { force.y });
    }
    let shear = response.modes.magnitude(&shears);
    let drift = ductility * response.modes.combined(|mode| storey.mean_drift(&mode.displacements)[axis]);
    storey_theta(storey, vertical_load, shear, drift, norm)
}

pub(crate) fn storey_theta(storey: &Storey, vertical_load: f64, shear: f64, drift: f64, norm: &dyn NormPlugin) -> Result<StoreyTheta, AnalysisError> {
    let vertical_load = vertical_load.max(0.0);
    let theta = crate::geometric_nonlinear::theta_ratio(vertical_load, drift, shear, storey.height());
    if !theta.is_finite() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let (level, amplification) = crate::geometric_nonlinear::theta_level(theta, norm)?;
    Ok(StoreyTheta { lower: storey.lower, upper: storey.upper, vertical_load, shear, drift, theta, level, amplification })
}
