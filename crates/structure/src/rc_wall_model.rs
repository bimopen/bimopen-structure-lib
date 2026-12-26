// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the checks of a reinforced-concrete wall need from the whole wall, foundation to top, read from the model.

use crate::{
    AnalysisError, AnalysisModel, EntityKind, MemberKind, RcWallDuctilityInput, RcWallMomentDiagramInput, RcWallShearDemand, RcWallShearDemandInput,
    RcWallShearDiagramInput, RcWallShearInput, RebarLayerData, rc_wall_critical_height, rc_wall_effective_flange_width, rc_wall_shear_demand,
    rc_wall_shifted_moment_at, rc_weak_wall_dynamic_axial_range, rc_weak_wall_shear_demand,
};
use bimopen_structure_norm_api::{Answer, CapacityProtected, NormPlugin};
use serde::{Deserialize, Serialize};

/// Two elevations closer than this are the same (m).
pub(crate) const TOLERANCE: f64 = 1.0e-3;

/// The members one above the other that make a wall; a model cuts it at the storeys and at every joint.
#[derive(Clone, Debug, PartialEq)]
pub struct RcWallStack {
    /// From the base up.
    pub members: Vec<usize>,
    /// Elevation of the base.
    pub base: f64,
    /// hw
    pub height: f64,
    /// Levels of the building above the base; 0 when the model has none.
    pub storey_count: u32,
    /// Height of the lowest storey, floor to floor: no less than the clear height hs the code asks for.
    pub storey_height: f64,
}

/// The wall `member` belongs to. A wall that ends on a joint goes on in the vertical wall member of the same section, or
/// in the only one there is; two equal ones on the same joint cannot be told apart and are an error.
pub fn rc_wall_stack(model: &AnalysisModel, member: usize) -> Result<RcWallStack, AnalysisError> {
    let vertical_ends = |index: usize| {
        let data = model.members.get(index)?;
        let (start, end) = (model.nodes.get(data.start)?.position, model.nodes.get(data.end)?.position);
        let vertical = (end.x - start.x).hypot(end.y - start.y) <= TOLERANCE && (end.z - start.z).abs() > TOLERANCE;
        (data.kind == MemberKind::Wall && vertical).then_some(if start.z < end.z { [data.start, data.end] } else { [data.end, data.start] })
    };
    let mut ends = vertical_ends(member).ok_or(AnalysisError::InvalidReference { entity: EntityKind::Member, index: member })?;
    let next = |from: usize, node: usize, side: usize| -> Result<Option<(usize, usize)>, AnalysisError> {
        // How the two sections stand: 1 the same way, -1 turned half round, anything between is another wall.
        let turn = |index: usize| {
            let depth = |index: usize| crate::solver::member_axes(model, &model.members[index])[2];
            depth(index).dot(depth(from))
        };
        let candidates: Vec<_> = (0..model.members.len())
            .filter_map(|index| Some((index, vertical_ends(index)?)))
            .filter(|(index, ends)| ends[side] == node && turn(*index).abs() > 1.0 - TOLERANCE)
            .collect();
        // Its moments would have the other sign.
        if candidates.iter().any(|(index, _)| turn(*index) < 0.0) {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::Member, index: from });
        }
        let same: Vec<_> = candidates.iter().filter(|(index, _)| model.members[*index].section == model.members[from].section).collect();
        match (candidates.as_slice(), same.as_slice()) {
            ([], _) => Ok(None),
            (_, [only]) => Ok(Some((only.0, only.1[1 - side]))),
            ([only], _) => Ok(Some((only.0, only.1[1 - side]))),
            _ => Err(AnalysisError::InvalidReference { entity: EntityKind::Member, index: from }),
        }
    };
    let mut members = vec![member];
    while let Some((below, node)) = next(members[0], ends[0], 1)? {
        members.insert(0, below);
        ends[0] = node;
    }
    while let Some((above, node)) = next(members[members.len() - 1], ends[1], 0)? {
        members.push(above);
        ends[1] = node;
    }
    let (base, top) = (model.nodes[ends[0]].position.z, model.nodes[ends[1]].position.z);
    let above: Vec<f64> = model.levels.iter().map(|level| level.height).filter(|height| *height > base + TOLERANCE).collect();
    let lowest = above.iter().copied().fold(f64::INFINITY, f64::min);
    let storey_height = if lowest.is_finite() { lowest - base } else { top - base };
    Ok(RcWallStack { members, base, height: top - base, storey_count: above.len() as u32, storey_height })
}

impl RcWallStack {
    /// Height above the base of a point of one of the members, `station` metres from its start.
    pub fn height_at(&self, model: &AnalysisModel, member: usize, station: f64) -> Result<f64, AnalysisError> {
        let data = self.members.contains(&member).then(|| model.members.get(member)).flatten();
        let data = data.ok_or(AnalysisError::InvalidReference { entity: EntityKind::Member, index: member })?;
        let (start, end) = (model.nodes[data.start].position.z, model.nodes[data.end].position.z);
        Ok(start - self.base + station * (end - start).signum())
    }

    /// Slender or squat, as the code draws the line.
    pub fn is_slender(&self, wall_length: f64, norm: &dyn NormPlugin) -> Answer<bool> {
        norm.wall_is_slender(self.height, wall_length)
    }

    /// hcr. Without levels the limit of the storey is left out and the zone is no shorter.
    pub fn dissipative_height(&self, wall_length: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
        let input = RcWallShearDiagramInput {
            wall_length,
            wall_height: self.height,
            storey_count: self.storey_count.max(1),
            storey_height: self.storey_height,
            base_shear: 0.0,
            top_shear: 0.0,
        };
        rc_wall_critical_height(&input, norm)
    }

    /// Whether a height above the base is in the dissipative zone; a structure that does not dissipate has none.
    pub fn in_dissipative_zone(&self, model: &AnalysisModel, wall_length: f64, height: f64, norm: &dyn NormPlugin) -> Result<bool, AnalysisError> {
        Ok(!model.project.non_dissipative && height <= self.dissipative_height(wall_length, norm)? + TOLERANCE)
    }

    /// Effective width of a flange on one side of the web at a height above the base.
    pub fn effective_flange_width(&self, flange_width: f64, web_distance: f64, height: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
        rc_wall_effective_flange_width(flange_width, self.height - height, web_distance, norm)
    }

    /// Bending demand at a height above the base. `diagram` holds the analysis along the whole wall as (height, moment). Where the
    /// code shifts it, the demand is the straight line that covers it, moved up.
    pub fn bending_demand(&self, wall_length: f64, diagram: &[(f64, f64)], height: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
        let ordered = diagram.windows(2).all(|pair| pair[1].0 >= pair[0].0);
        let covers = diagram.first().zip(diagram.last()).is_some_and(|(first, last)| {
            first.0 <= height + TOLERANCE && last.0 >= height - TOLERANCE && first.0 <= TOLERANCE && last.0 >= self.height - TOLERANCE
        });
        if wall_length.is_nan() || wall_length <= 0.0 || !ordered || !covers || !diagram.iter().all(|point| point.1.is_finite()) {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: self.members[0] });
        }
        let Some(shift) = norm.wall_bending_shift(self.height, wall_length, self.storey_count.max(1), self.storey_height)? else {
            let pair = diagram.windows(2).find(|pair| pair[1].0 >= height - TOLERANCE && pair[1].0 > pair[0].0);
            return Ok(pair.map_or(0.0, |pair| {
                let part = ((height - pair[0].0) / (pair[1].0 - pair[0].0)).clamp(0.0, 1.0);
                (pair[0].1 + part * (pair[1].1 - pair[0].1)).abs()
            }));
        };
        let base_moment = diagram.iter().map(|point| point.1.abs()).fold(0.0, f64::max);
        let top_moment = diagram
            .iter()
            .filter(|point| point.0 > TOLERANCE)
            .map(|point| base_moment + (point.1.abs() - base_moment) * self.height / point.0)
            .fold(0.0, f64::max);
        let line = RcWallMomentDiagramInput { wall_height: self.height, critical_height: shift, base_moment, top_moment };
        Ok(rc_wall_shifted_moment_at(&line, height)?.moment)
    }
}

/// How the wall is designed for the earthquake.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RcWallKind {
    #[default]
    Dissipative,
    /// "Pareti estese debolmente armate".
    WeaklyReinforced,
}

/// The greater of the two directions: a member does not say which one its wall resists.
pub(crate) fn behaviour_factor(model: &AnalysisModel, norm: &dyn NormPlugin) -> Answer<f64> {
    Ok(model.behaviour_factor(0, norm)?.max(model.behaviour_factor(1, norm)?))
}

/// The compressions a wall is checked for. A weakly reinforced one with q > 2 adds ±50% of the compression that gravity gives
/// in the seismic combination; the others keep that of the analysis.
pub fn rc_wall_axial_demands(
    model: &AnalysisModel,
    kind: RcWallKind,
    axial_compression: f64,
    gravity_compression: f64,
    norm: &dyn NormPlugin,
) -> Result<Vec<f64>, AnalysisError> {
    if kind == RcWallKind::Dissipative {
        return Ok(vec![axial_compression]);
    }
    let additional = rc_weak_wall_dynamic_axial_range(gravity_compression, behaviour_factor(model, norm)?, norm)?.additional;
    Ok(if additional > 0.0 { vec![axial_compression - additional, axial_compression + additional] } else { vec![axial_compression] })
}

/// Design shear of a wall: that of the analysis amplified with the moments at the base of the wall, by (q + 1)/2 for a
/// weakly reinforced one, the analysis for a structure that does not dissipate.
pub fn rc_wall_design_shear(
    model: &AnalysisModel,
    stack: &RcWallStack,
    kind: RcWallKind,
    wall_length: f64,
    analysis_shear: f64,
    base_moment: f64,
    base_moment_capacity: f64,
    norm: &dyn NormPlugin,
) -> Result<RcWallShearDemand, AnalysisError> {
    let project = &model.project;
    let analysis_shear = analysis_shear.abs();
    if project.non_dissipative {
        return Ok(RcWallShearDemand { amplification: 1.0, design_shear: analysis_shear });
    }
    let q = behaviour_factor(model, norm)?;
    if kind == RcWallKind::WeaklyReinforced {
        return rc_weak_wall_shear_demand(analysis_shear, q, norm);
    }
    let (period, characteristic) = periods(model)?;
    let input = RcWallShearDemandInput {
        analysis_shear,
        behaviour_factor: q,
        overstrength_factor: norm.overstrength_factor(CapacityProtected::ConcreteWallShear, &project.ductility.id())?,
        moment_capacity: base_moment_capacity.abs(),
        // Without moment at the base the ratio has no bound and the amplification stops at q.
        moment_demand: base_moment.abs().max(f64::MIN_POSITIVE),
        spectrum_at_t1: project.spectrum.evaluate(period)?,
        spectrum_at_tc: project.spectrum.evaluate(characteristic)?,
        slender: stack.is_slender(wall_length, norm)?,
    };
    rc_wall_shear_demand(&input, norm)
}

/// Curvature demand at the base of a wall, for `check_rc_wall_ductility`.
pub fn rc_wall_ductility_input(
    model: &AnalysisModel,
    base_moment: f64,
    base_moment_capacity: f64,
    norm: &dyn NormPlugin,
) -> Result<RcWallDuctilityInput, AnalysisError> {
    let (period, characteristic_period) = periods(model)?;
    Ok(RcWallDuctilityInput { period, characteristic_period, behaviour_factor: behaviour_factor(model, norm)?, base_moment, base_moment_capacity })
}

fn periods(model: &AnalysisModel) -> Result<(f64, f64), AnalysisError> {
    model.project.fundamental_period.zip(model.project.characteristic_period).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 })
}

/// The vertical bars the web shear check counts.
pub(crate) struct RcWallBars {
    /// In the half pulled by the moment; just above zero without any, where the least VRd,c is left.
    pub tension_area: f64,
    /// ρv of the bars between the two edges.
    pub web_ratio: f64,
}

/// None for a wall no longer than its two edges.
pub(crate) fn rc_wall_bars([wall_thickness, wall_length]: [f64; 2], edge: f64, moment: f64, layers: &[RebarLayerData]) -> Option<RcWallBars> {
    let area = |wanted: &dyn Fn(f64) -> bool| {
        layers.iter().filter(|layer| wanted(layer.depth)).map(|layer| f64::from(layer.count) * std::f64::consts::PI * layer.diameter.powi(2) / 4.0).sum::<f64>()
    };
    let web = wall_length - 2.0 * edge;
    (web > 0.0).then(|| RcWallBars {
        tension_area: area(&|depth| if moment < 0.0 { depth < wall_length / 2.0 } else { depth > wall_length / 2.0 }).max(f64::MIN_POSITIVE),
        web_ratio: area(&|depth| depth > edge && depth < wall_length - edge) / (wall_thickness * web),
    })
}

/// Where on a member, and with what forces, the web of a wall is checked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcWallSectionDemand {
    /// From the start of the member.
    pub station: f64,
    pub moment: f64,
    pub axial_compression: f64,
    /// Already amplified, see [`rc_wall_design_shear`].
    pub shear: f64,
}

/// The web shear check of one section. ρl of VRd,c counts the bars of the half in tension
/// and ρv those between the two edges: "armatura verticale d'anima". Positive moments pull the bars far from the
/// edge the depths start at.
pub fn rc_wall_shear_input(
    model: &AnalysisModel,
    stack: &RcWallStack,
    member: usize,
    [wall_thickness, wall_length]: [f64; 2],
    demand: &RcWallSectionDemand,
    norm: &dyn NormPlugin,
) -> Result<RcWallShearInput, AnalysisError> {
    let height = stack.height_at(model, member, demand.station)?;
    let data = &model.members[member];
    let length = (model.nodes[data.end].position - model.nodes[data.start].position).len();
    let reinforcement = model.member_reinforcement(member);
    let edge = norm.wall_edge_length(wall_length, wall_thickness)?;
    let bars = rc_wall_bars([wall_thickness, wall_length], edge, demand.moment, &reinforcement.layers_at(demand.station / length));
    let horizontal = reinforcement.shear_at(demand.station / length);
    let invalid = AnalysisError::InvalidProperties { entity: EntityKind::Member, index: member };
    let bars = bars.filter(|_| horizontal.spacing > 0.0).ok_or(invalid)?;
    Ok(RcWallShearInput {
        wall_length,
        wall_thickness,
        vertical_area: bars.tension_area,
        horizontal_ratio: horizontal.area / (wall_thickness * horizontal.spacing),
        vertical_ratio: bars.web_ratio,
        moment: demand.moment,
        axial_compression: demand.axial_compression,
        shear: demand.shear,
        critical_region: stack.in_dissipative_zone(model, wall_length, height, norm)?,
    })
}
