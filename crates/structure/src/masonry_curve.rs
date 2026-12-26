// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Capacity of a building of masonry on its curve: the limits of the limit states, by the piers of each storey in each wall.

use crate::masonry_state::is_existing;
use crate::storey::Storey;
use crate::{AnalysisError, AnalysisModel, CapacityPoint, EquivalentBilinear, MaterialKind, SectionShape, SeismicLimitState};
use bimopen_structure_norm_api::{DriftLimitKind, MasonryCurve, MasonryCurveLimit, MasonryCurveRule, NormPlugin, PushoverBuilding, Refusal};

/// What a run of a building of masonry was read with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryRun {
    /// Greatest q* of the limit state.
    pub reduction: Option<f64>,
    /// Greatest drift of a storey over its height, that the capacity keeps to.
    pub drift: Option<f64>,
    /// The curve did not look at the piers of each storey, as the engineer states.
    pub piers_left_out: bool,
}

/// A pier with the laws of its section.
struct Pier {
    member: usize,
    /// Its hinges, among those of the model.
    hinges: Vec<usize>,
    /// Along the wall, on the plan.
    along: [f64; 2],
    place: [f64; 2],
    thickness: f64,
}

impl Pier {
    fn of(model: &AnalysisModel, member: usize) -> Option<Self> {
        let data = &model.members[member];
        let [axis, y, z] = crate::solver::member_axes(model, data);
        let (width, height) = SectionShape::rectangle(model, data.section)?;
        let coupling = model.member_verification.get(&member).is_some_and(|design| design.masonry_coupling);
        let side = if height >= width { z } else { y };
        let start = model.nodes[data.start].position;
        let pier = Self { member, hinges: Vec::new(), along: [side.x, side.y], place: [start.x, start.y], thickness: width.min(height) };
        (!coupling && axis.z.abs() > 0.5).then_some(pier)
    }

    /// In the same plane, within half of the lesser thickness.
    fn in_the_wall_of(&self, other: &Self) -> bool {
        let cross = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
        let apart = [self.place[0] - other.place[0], self.place[1] - other.place[1]];
        cross(self.along, other.along).abs() < 1.0e-3 && cross(self.along, apart).abs() <= self.thickness.min(other.thickness) / 2.0
    }
}

/// How the curves of a building with hinges in its masonry are read.
pub(crate) struct MasonryBuilding {
    pub rule: MasonryCurveRule,
    existing: bool,
    infill: DriftLimitKind,
    reinforced: bool,
    piers: Vec<Pier>,
    /// The piers of a storey in a wall.
    groups: Vec<Vec<usize>>,
    piers_left_out: bool,
}

impl MasonryBuilding {
    /// None without hinges in masonry, or where the code has no curve for it.
    pub fn of(model: &AnalysisModel, storeys: &[Storey], infill: DriftLimitKind, norm: &dyn NormPlugin) -> Result<Option<Self>, AnalysisError> {
        let data = |member: usize| model.project.material_data.get(&model.members[member].material).filter(|data| data.kind == MaterialKind::Masonry);
        let mut piers: Vec<Pier> = Vec::new();
        let (mut any, mut existing) = (false, false);
        for (index, (member, hinge)) in crate::pushover::plastic_hinges(model).enumerate() {
            let Some(data) = data(member) else { continue };
            any = true;
            existing |= is_existing(model, data);
            if model.project.uniaxial_materials[hinge.material].chord.is_none_or(|chord| chord.after.is_none()) {
                continue;
            }
            let known = piers.iter().position(|pier| pier.member == member);
            let Some(pier) = known.or_else(|| {
                piers.push(Pier::of(model, member)?);
                Some(piers.len() - 1)
            }) else {
                continue;
            };
            piers[pier].hinges.push(index);
        }
        if !any {
            return Ok(None);
        }
        let rule = match norm.masonry_curve_rule(existing) {
            Err(Refusal::NotCovered { .. }) => return Ok(None),
            rule => rule?,
        };
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let levels: Vec<Option<&Storey>> = if storeys.is_empty() { vec![None] } else { storeys.iter().map(Some).collect() };
        for level in levels {
            let first = groups.len();
            for (index, pier) in piers.iter().enumerate() {
                if level.is_some_and(|storey| !storey.through().iter().any(|(member, _)| *member == pier.member)) {
                    continue;
                }
                match groups[first..].iter_mut().find(|group| piers[group[0]].in_the_wall_of(pier)) {
                    Some(group) => group.push(index),
                    None => groups.push(vec![index]),
                }
            }
        }
        let bars = |member: &usize| model.member_verification.get(member).is_some_and(|design| design.masonry_reinforcement.is_some());
        let shells = model.shells.iter().any(|shell| model.project.material_data.get(&shell.material).is_some_and(|data| data.kind == MaterialKind::Masonry));
        let reinforced = !shells && (0..model.members.len()).filter(|member| data(*member).is_some()).all(|member| bars(&member));
        Ok(Some(Self { rule, existing, infill, reinforced, piers, groups, piers_left_out: model.project.masonry_piers_left_out }))
    }

    pub fn kind(&self) -> PushoverBuilding {
        if self.existing { PushoverBuilding::ExistingMasonry } else { PushoverBuilding::NewMasonry }
    }

    /// The first displacement at which every pier of a storey in a wall has a hinge there.
    fn reached(&self, hinges: &[Option<f64>]) -> Option<f64> {
        let pier = |index: &usize| self.piers[*index].hinges.iter().filter_map(|hinge| hinges[*hinge]).reduce(f64::min);
        let all = |group: &Vec<usize>| group.iter().map(pier).try_fold(0.0_f64, |last, reached| Some(last.max(reached?)));
        self.groups.iter().filter_map(all).reduce(f64::min)
    }

    /// Where the piers end the curve, from the displacement at which each hinge has lost its strength.
    pub fn end(&self, failed: &[Option<f64>]) -> Option<f64> {
        if self.piers_left_out { None } else { self.reached(failed) }
    }

    /// The displacement of the control point that a limit state admits; `yielded` is where each hinge has reached its strength.
    pub fn limit(
        &self,
        curve: &[CapacityPoint],
        bilinear: &EquivalentBilinear,
        yielded: &[Option<f64>],
        limit_state: SeismicLimitState,
        norm: &dyn NormPlugin,
    ) -> Result<(f64, MasonryRun), AnalysisError> {
        let most = curve.iter().map(|point| point.shear).fold(0.0, f64::max);
        // Where the curve first has this shear.
        let at = |shear: f64| {
            let pair = curve.windows(2).find(|pair| pair[1].shear >= shear)?;
            Some(pair[0].displacement + (shear - pair[0].shear) / (pair[1].shear - pair[0].shear) * (pair[1].displacement - pair[0].displacement))
        };
        // On a level branch the greatest shear is that of its start.
        let greatest = at((1.0 - 1.0e-9) * most).unwrap_or_default();
        let piers = self.reached(yielded).map(|reached| reached.max(at(self.rule.piers_share * most).unwrap_or_default()));
        let whole = MasonryCurve {
            existing: self.existing,
            limit_state,
            infill: self.infill,
            reinforced: self.reinforced,
            ultimate: bilinear.ultimate * bilinear.participation,
            elastic: bilinear.yield_force / bilinear.stiffness * bilinear.participation,
            greatest,
            piers,
        };
        let MasonryCurveLimit { displacement, reduction, drift } = norm.masonry_curve_limit(&whole)?;
        Ok((displacement, MasonryRun { reduction, drift, piers_left_out: self.piers_left_out }))
    }
}
