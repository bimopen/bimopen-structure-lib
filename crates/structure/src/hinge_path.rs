// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The path of an elastic structure with bilinear plastic hinges under growing forces, from one event to the next.
//!
//! Between two events everything is linear: the plastic rotations are imposed deformations of the elastic structure, whose
//! effects are superposed. The displacement of the control point drives the path, so that it follows a descending branch.
//!
//! A hinge at the end of its law ends the path, unless it says what its member keeps: then the moments of the hinges of that member
//! fall to this while the control point stands still, the others take what they can, and the path goes on.

use crate::{AnalysisError, EntityKind, UniaxialMaterial};

const TOLERANCE: f64 = 1.0e-9;

/// The law of a hinge in the terms of its plastic rotation r: M = f1 + hardening·r up to `ultimate`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HingeLaw {
    pub stiffness: f64,
    yield_moment: f64,
    hardening: f64,
    ultimate: f64,
    /// 1 − kt/k0, the plastic share of a rotation on the second branch.
    share: f64,
    /// The member that loses its strength with this hinge, if the path goes on without it.
    failing: Option<usize>,
    /// Moment that the hinge keeps then, and the plastic rotation up to which it does.
    kept: Option<[f64; 2]>,
}

impl HingeLaw {
    /// The law of a hinge of `member`.
    pub fn new(material: &UniaxialMaterial, member: usize) -> Option<Self> {
        material.response(material.yield_deformation)?;
        let stiffness = material.yield_force / material.yield_deformation;
        let share = 1.0 - material.tangent(material.end_deformation)? / stiffness;
        let chord = material.chord.as_ref();
        let after = chord.and_then(|chord| Some((chord, chord.after?)));
        let kept = after.filter(|(_, after)| after.share > 0.0).map(|(chord, after)| {
            let moment = after.share * material.yield_force;
            [moment, after.rotation - moment * chord.flexibility - moment / stiffness]
        });
        (share > TOLERANCE).then(|| Self {
            stiffness,
            yield_moment: material.yield_force,
            hardening: stiffness * (1.0 - share) / share,
            ultimate: material.end_deformation - material.end_force / stiffness,
            share,
            failing: after.map(|_| member),
            kept,
        })
    }

    fn limit(&self, plastic: f64) -> f64 {
        self.yield_moment + self.hardening * plastic
    }
}

/// Effects on the elastic structure: rotation of every hinge and displacement of the control point.
#[derive(Clone, Debug)]
pub(crate) struct Influence {
    pub rotations: Vec<f64>,
    pub control: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CurveEnd {
    /// A hinge has reached the end of its law.
    HingeUltimate { hinge: usize },
    /// The base shear has lost, of its greatest value, more than the code allows.
    StrengthLost,
    /// All the piers of a storey in a wall of masonry are at the end of their laws.
    PiersUltimate,
    /// No equilibrium for a greater displacement.
    Unstable,
    /// The greatest displacement asked for, without a collapse.
    LimitReached,
}

/// A state of the path; between two of them everything is linear.
#[derive(Clone, Debug, PartialEq)]
pub struct PathPoint {
    pub displacement: f64,
    /// Factor of the pushing forces.
    pub factor: f64,
    /// Plastic rotation of every hinge.
    pub plastic: Vec<f64>,
}

/// The states of a path up to its end.
pub(crate) struct Followed {
    pub points: Vec<PathPoint>,
    pub end: CurveEnd,
    /// Displacement at which the member of each hinge has lost its strength.
    pub failed: Vec<Option<f64>>,
}

/// A hinge whose moment is imposed: it goes to this one, and stays there for good if nothing is kept.
#[derive(Clone, Copy)]
struct Fallen {
    moment: f64,
    lost: bool,
}

#[derive(Clone)]
struct State {
    laws: Vec<HingeLaw>,
    fallen: Vec<Option<Fallen>>,
    plastic: Vec<f64>,
    moments: Vec<f64>,
    /// Plastic rotation spent with each sign.
    spent: Vec<[f64; 2]>,
    active: Vec<Option<f64>>,
}

struct Rate {
    plastic: Vec<f64>,
    moments: Vec<f64>,
    factor: f64,
}

pub(crate) struct Path<'a> {
    pub laws: &'a [HingeLaw],
    /// Unit plastic rotation of each hinge.
    pub unit: &'a [Influence],
    /// Share of the greatest force at which a falling curve ends.
    pub residual_strength: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Drive {
    /// A unit of the load.
    Load,
    /// A unit of the control displacement.
    Displacement,
    /// The fall of the moments that have to, at the same control displacement.
    Fall,
}

impl State {
    fn new(laws: &[HingeLaw]) -> Self {
        let count = laws.len();
        Self {
            laws: laws.to_vec(),
            fallen: vec![None; count],
            plastic: vec![0.0; count],
            moments: vec![0.0; count],
            spent: vec![[0.0; 2]; count],
            active: vec![None; count],
        }
    }

    /// What is left to fall.
    fn excess(&self, hinge: usize) -> f64 {
        self.fallen[hinge].map_or(0.0, |fallen| fallen.moment - self.moments[hinge])
    }

    fn falls(&self) -> bool {
        (0..self.laws.len()).any(|hinge| self.excess(hinge).abs() > TOLERANCE * self.laws[hinge].yield_moment)
    }

    /// The member of a hinge at the end of its law loses its strength, or a part of it; false if the hinge does not say so.
    fn fail(&mut self, hinge: usize) -> bool {
        let Some(member) = self.laws[hinge].failing else { return false };
        for other in (0..self.laws.len()).filter(|other| self.laws[*other].failing == Some(member)).collect::<Vec<_>>() {
            let (law, moment) = (&mut self.laws[other], self.moments[other]);
            self.active[other] = None;
            self.fallen[other] = Some(match law.kept.take() {
                Some([kept, ultimate]) => {
                    (law.yield_moment, law.hardening, law.share, law.ultimate) = (kept, 0.0, 1.0, ultimate);
                    Fallen { moment: moment.clamp(-kept, kept), lost: false }
                }
                None => Fallen { moment: 0.0, lost: true },
            });
        }
        true
    }

    /// The moments are where they had to fall: the hinges that keep something follow their law again.
    fn settle_fallen(&mut self) {
        for (moment, fallen) in self.moments.iter_mut().zip(&mut self.fallen) {
            if let Some(there) = *fallen {
                *moment = there.moment;
                *fallen = Some(there).filter(|fallen| fallen.lost);
            }
        }
    }
}

fn side(sign: f64) -> usize {
    usize::from(sign < 0.0)
}

impl Path<'_> {
    /// The rate of the state for a unit of what drives it.
    fn rate(&self, state: &State, load: &Influence, drive: Drive) -> Result<Rate, AnalysisError> {
        let laws = &state.laws;
        let active: Vec<usize> = (0..laws.len()).filter(|hinge| state.active[*hinge].is_some() || state.fallen[*hinge].is_some()).collect();
        // dρi/ci − ΣDij·dρj = Pi·dλ, or dρi − ΣDij·dρj = Pi·dλ − dMi/k where the moment is imposed; the control displacement closes the system.
        let mut matrix: Vec<Vec<f64>> = active
            .iter()
            .map(|&row| {
                let plastic = if state.fallen[row].is_some() { 1.0 } else { 1.0 / laws[row].share };
                let own = |column: usize| if row == column { plastic } else { 0.0 };
                active.iter().map(|&column| own(column) - self.unit[column].rotations[row]).chain([-load.rotations[row]]).collect()
            })
            .collect();
        let mut known: Vec<f64> = active.iter().map(|&hinge| if drive == Drive::Fall { -state.excess(hinge) / laws[hinge].stiffness } else { 0.0 }).collect();
        let last = if drive != Drive::Load {
            active.iter().map(|&hinge| self.unit[hinge].control).chain([load.control]).collect()
        } else {
            [vec![0.0; active.len()], vec![1.0]].concat()
        };
        matrix.push(last);
        known.push(if drive == Drive::Fall { 0.0 } else { 1.0 });
        // Rows of rotations and displacements have different sizes.
        for (row, value) in matrix.iter_mut().zip(&mut known) {
            let size = row.iter().fold(0.0_f64, |size, value| size.max(value.abs()));
            if size > 0.0 {
                row.iter_mut().for_each(|entry| *entry /= size);
                *value /= size;
            }
        }
        let solution = crate::nonlinear_time_history::dense_solve(matrix, known)?;
        let factor = solution[active.len()];
        let mut plastic = vec![0.0; laws.len()];
        active.iter().zip(&solution).for_each(|(hinge, value)| plastic[*hinge] = *value);
        let moments = (0..laws.len())
            .map(|hinge| {
                let rotation = load.rotations[hinge] * factor + active.iter().map(|&other| self.unit[other].rotations[hinge] * plastic[other]).sum::<f64>();
                laws[hinge].stiffness * (rotation - plastic[hinge])
            })
            .collect();
        Ok(Rate { plastic, moments, factor })
    }

    /// The hinges that flow from here on, and the rate with them: a flowing hinge does not turn back, a still one stays
    /// within its limit.
    fn settle(&self, state: &mut State, load: &Influence, drive: Drive) -> Option<Rate> {
        for _ in 0..4 * self.laws.len() + 8 {
            let rate = self.rate(state, load, drive).ok()?;
            let size =
                rate.moments.iter().zip(&state.laws).map(|(moment, law)| moment.abs() / law.stiffness).chain(rate.plastic.iter().map(|value| value.abs()));
            let small = TOLERANCE * size.fold(0.0, f64::max);
            let back = (0..self.laws.len())
                .filter_map(|hinge| state.active[hinge].map(|sign| (hinge, sign * rate.plastic[hinge])))
                .filter(|(_, flow)| *flow < -small)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((hinge, _)) = back {
                state.active[hinge] = None;
                continue;
            }
            let beyond = (0..self.laws.len()).filter(|hinge| state.active[*hinge].is_none() && state.fallen[*hinge].is_none()).find_map(|hinge| {
                let law = &state.laws[hinge];
                [1.0, -1.0]
                    .into_iter()
                    .find(|sign| {
                        let room = law.limit(state.spent[hinge][side(*sign)]) - sign * state.moments[hinge];
                        room <= TOLERANCE * law.yield_moment && sign * rate.moments[hinge] > small * law.stiffness
                    })
                    .map(|sign| (hinge, sign))
            });
            match beyond {
                Some((hinge, sign)) => state.active[hinge] = Some(sign),
                None => return Some(rate),
            }
        }
        None
    }

    /// The advance to the first event, and the hinge that ends its law there.
    fn next_event(&self, state: &State, rate: &Rate, most: f64) -> (f64, Option<usize>) {
        let mut step = most;
        let mut ended = None;
        for (hinge, law) in state.laws.iter().enumerate().filter(|(hinge, _)| state.fallen[*hinge].is_none()) {
            match state.active[hinge] {
                Some(sign) => {
                    let flow = sign * rate.plastic[hinge];
                    if flow > 0.0 {
                        let left = ((law.ultimate - state.spent[hinge][side(sign)]) / flow).max(0.0);
                        if left <= step {
                            (step, ended) = (left, Some(hinge));
                        }
                    }
                }
                None => {
                    for sign in [1.0, -1.0] {
                        let speed = sign * rate.moments[hinge];
                        let room = law.limit(state.spent[hinge][side(sign)]) - sign * state.moments[hinge];
                        if speed > 0.0 && room > TOLERANCE * law.yield_moment && room / speed < step {
                            (step, ended) = (room / speed, None);
                        }
                    }
                }
            }
        }
        (step, ended)
    }

    fn advance(&self, state: &mut State, rate: &Rate, step: f64) {
        for hinge in 0..self.laws.len() {
            state.plastic[hinge] += rate.plastic[hinge] * step;
            state.moments[hinge] += rate.moments[hinge] * step;
            if let Some(sign) = state.active[hinge] {
                state.spent[hinge][side(sign)] += (sign * rate.plastic[hinge] * step).max(0.0);
            }
        }
    }

    fn events(&self) -> usize {
        100 * self.laws.len() + 100
    }

    /// The path under `push` after the whole of `gravity`, up to `limit` of the control displacement. The first point is the
    /// state under the vertical loads. An error if these alone cannot be carried.
    pub fn follow(&self, gravity: &Influence, push: &Influence, limit: f64) -> Result<Followed, AnalysisError> {
        let refused = AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 };
        let mut state = State::new(self.laws);
        let mut applied = 0.0;
        for event in 0.. {
            let rate = self.settle(&mut state, gravity, Drive::Load).filter(|_| event < self.events()).ok_or(refused.clone())?;
            let (step, ended) = self.next_event(&state, &rate, 1.0 - applied);
            self.advance(&mut state, &rate, step);
            applied += step;
            if ended.is_some() {
                return Err(refused);
            }
            if applied >= 1.0 - TOLERANCE {
                break;
            }
        }
        let mut points = vec![PathPoint { displacement: 0.0, factor: 0.0, plastic: state.plastic.clone() }];
        let mut failed = vec![None; self.laws.len()];
        let mut greatest = 0.0_f64;
        for _ in 0..self.events() {
            let PathPoint { displacement, factor, .. } = points[points.len() - 1];
            let falling = state.falls();
            if !falling {
                state.settle_fallen();
            }
            let drive = if falling { Drive::Fall } else { Drive::Displacement };
            let Some(rate) = self.settle(&mut state, push, drive) else { return Ok(Followed { points, end: CurveEnd::Unstable, failed }) };
            let (mut step, ended) = self.next_event(&state, &rate, if falling { 1.0 } else { limit - displacement });
            let mut end = ended.filter(|hinge| state.laws[*hinge].failing.is_none()).map(|hinge| CurveEnd::HingeUltimate { hinge });
            let moved = |step: f64| if falling { 0.0 } else { step };
            if ended.is_none() && displacement + moved(step) >= limit * (1.0 - TOLERANCE) {
                end = Some(CurveEnd::LimitReached);
            }
            let residual = self.residual_strength * greatest;
            if rate.factor < 0.0 && factor + rate.factor * step < residual {
                (step, end) = ((factor - residual) / -rate.factor, Some(CurveEnd::StrengthLost));
            }
            self.advance(&mut state, &rate, step);
            if step > TOLERANCE * if falling { 1.0 } else { limit } {
                points.push(PathPoint { displacement: displacement + moved(step), factor: factor + rate.factor * step, plastic: state.plastic.clone() });
            }
            greatest = greatest.max(factor + rate.factor * step);
            if let Some(end) = end {
                return Ok(Followed { points, end, failed });
            }
            if let Some(hinge) = ended.filter(|hinge| state.fail(*hinge)) {
                let member = self.laws[hinge].failing;
                let displacement = points[points.len() - 1].displacement;
                for (failed, _) in failed.iter_mut().zip(self.laws).filter(|(_, law)| law.failing == member) {
                    failed.get_or_insert(displacement);
                }
            }
        }
        Ok(Followed { points, end: CurveEnd::Unstable, failed })
    }
}
