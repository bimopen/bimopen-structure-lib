// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Norm-independent wind pressure assignment to shells in SI units.

use crate::i18n::{tr, trf};
use crate::wind_curved::{dome_sides, roof_shape, round_sides, vault_sides};
use crate::{AnalysisError, AnalysisModel, EntityKind, LoadCase, SurfaceLoad, V3};
use bimopen_structure_norm_api::{NormPlugin, Refusal};
use std::collections::{BTreeMap, BTreeSet};

pub use crate::wind_curved::UncoveredRoof;
pub use bimopen_structure_norm_api::{
    WindCanopy, WindCanopyPitches, WindCanopyZone, WindDirection, WindDome, WindFace, WindInput, WindOpenings, WindPitch, WindPitchRow, WindPitchZone,
    WindRoofPressure, WindRoofRule, WindRound, WindSide, WindVault, WindVaultZone,
};

fn direction_vector(direction: WindDirection) -> V3 {
    match direction {
        WindDirection::PositiveX => V3::new(1.0, 0.0, 0.0),
        WindDirection::NegativeX => V3::new(-1.0, 0.0, 0.0),
        WindDirection::PositiveY => V3::new(0.0, 1.0, 0.0),
        WindDirection::NegativeY => V3::new(0.0, -1.0, 0.0),
    }
}

/// Exclusive group of the load cases of the wind.
pub const WIND_GROUP: &str = "wind";

#[derive(Clone, Debug, PartialEq)]
pub enum WindLoadError {
    Model(AnalysisError),
    Norm(Refusal),
}

impl From<AnalysisError> for WindLoadError {
    fn from(error: AnalysisError) -> Self {
        Self::Model(error)
    }
}

impl From<Refusal> for WindLoadError {
    fn from(error: Refusal) -> Self {
        Self::Norm(error)
    }
}

fn shell_normal(model: &AnalysisModel, index: usize) -> Option<V3> {
    let shell = model.shells.get(index)?;
    let a = model.nodes.get(*shell.nodes.first()?)?.position;
    let b = model.nodes.get(*shell.nodes.get(1)?)?.position;
    let c = model.nodes.get(*shell.nodes.get(2)?)?.position;
    let normal = (b - a).cross(c - a).normalized();
    (normal.len() > 0.5 && [normal.x, normal.y, normal.z].into_iter().all(f64::is_finite)).then_some(normal)
}

/// Sine of 5°: a wall, or the line of a pitch, that close to the wind is along it.
pub(crate) const FIVE_DEGREES: f64 = 0.087_156;
pub(crate) const COS_FIVE_DEGREES: f64 = 0.996_195;
pub(crate) const TOLERANCE: f64 = 1.0e-6;

pub(crate) fn centre(model: &AnalysisModel, index: usize) -> V3 {
    let nodes = &model.shells[index].nodes;
    nodes.iter().fold(V3::ZERO, |sum, node| sum + model.nodes[*node].position) * (1.0 / nodes.len() as f64)
}

/// True when no other shell is met going from the centre of a shell along `direction`.
fn open(model: &AnalysisModel, normals: &[Option<V3>], index: usize, direction: V3) -> bool {
    let from = centre(model, index);
    !normals.iter().enumerate().any(|(other, normal)| {
        let Some(normal) = normal.filter(|normal| other != index && normal.dot(direction).abs() > TOLERANCE) else { return false };
        let nodes = &model.shells[other].nodes;
        let corner = |at: usize| model.nodes[nodes[at % nodes.len()]].position;
        let distance = (corner(0) - from).dot(normal) / direction.dot(normal);
        let point = from + direction * distance;
        distance > TOLERANCE && (0..nodes.len()).all(|at| (corner(at + 1) - corner(at)).cross(point - corner(at)).dot(normal) >= -TOLERANCE)
    })
}

/// Normal towards the outside: upwards for a roof, towards the free side for a wall, the shell's own when both sides are free.
/// `None` for a wall with other shells on both sides, or a floor under another.
pub(crate) fn outward_normal(model: &AnalysisModel, normals: &[Option<V3>], index: usize) -> Option<V3> {
    let normal = normals[index]?;
    if normal.z.abs() > TOLERANCE {
        let up = if normal.z < 0.0 { -normal } else { normal };
        return open(model, normals, index, V3::new(0.0, 0.0, 1.0)).then_some(up);
    }
    if open(model, normals, index, normal) { Some(normal) } else { open(model, normals, index, -normal).then_some(-normal) }
}

/// Shells reached by the wind, and those for which the user has to choose.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindAssignments {
    pub sides: BTreeMap<usize, WindSide>,
    /// Inner walls and floors, lower roofs, roof shells across the edge of the windward strip, roofs with a strip while the
    /// height and width of the building are not given, the steps of a sawtooth roof, shells without a normal, and every roof that
    /// is a cone, partly flat, broken, oblique to the wind or steeper than the tables. Of a canopy also the walls, the shells across the
    /// middle of a single pitch, and the couples of pitches with different slopes. Of a vault the shells across the edge of a quarter;
    /// the walls of a circular plan while the height of the building is not given.
    pub unassigned: Vec<usize>,
    /// Why the code does not divide the roofs: then only the walls of a rectangular plan have their side.
    pub refusal: Option<Refusal>,
}

/// The rule of the code with the slope of its flat roofs as a sine; what is a hair beyond it is still flat.
pub(crate) struct RoofRule {
    pub given: WindRoofRule,
    pub flat: f64,
}

impl RoofRule {
    fn new(given: WindRoofRule) -> Self {
        Self { given, flat: given.flat_slope.to_radians().sin() + TOLERANCE }
    }
}

/// Lowest and highest coordinate of a shell along `direction`.
pub(crate) fn extent(model: &AnalysisModel, index: usize, direction: V3) -> (f64, f64) {
    let along = model.shells[index].nodes.iter().map(|node| model.nodes[*node].position.dot(direction));
    along.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| (low.min(value), high.max(value)))
}

/// The windward strip of a roof, as deep as the code says, and the rest; a shell across the edge has no side.
pub(crate) fn strips(model: &AnalysisModel, roofs: &[usize], wind: V3, strip: f64, [windward, rest]: [WindSide; 2]) -> BTreeMap<usize, WindSide> {
    if !strip.is_finite() || strip <= 0.0 {
        return BTreeMap::new();
    }
    let edge = roofs.iter().map(|index| extent(model, *index, wind).0).fold(f64::INFINITY, f64::min) + strip;
    let side = |index: &usize| {
        let (low, high) = extent(model, *index, wind);
        if high <= edge + TOLERANCE { Some((*index, windward)) } else { (low >= edge - TOLERANCE).then_some((*index, rest)) }
    };
    roofs.iter().filter_map(side).collect()
}

/// The strip and the rest of a flat roof.
pub(crate) const FLAT: [WindSide; 2] = [WindSide::RoofWindward, WindSide::Roof];

/// Flat roofs at the top of the building.
fn flat_sides(model: &AnalysisModel, normals: &[Option<V3>], wind: V3, rule: &RoofRule) -> BTreeMap<usize, WindSide> {
    let flat: Vec<usize> =
        (0..normals.len()).filter(|index| normals[*index].is_some_and(|normal| V3::new(normal.x, normal.y, 0.0).len() <= rule.flat)).collect();
    let nodes = || flat.iter().flat_map(|index| &model.shells[*index].nodes).map(|node| model.nodes[*node].position);
    let Some(top) = nodes().max_by(|a, b| a.z.total_cmp(&b.z)) else { return BTreeMap::new() };
    let slope = rule.flat.asin().tan();
    let highest = |index: usize| {
        let corners = model.shells[index].nodes.iter().map(|node| model.nodes[*node].position);
        corners.max_by(|a, b| a.z.total_cmp(&b.z)).expect("shell with a normal")
    };
    let roofs: Vec<usize> = flat
        .iter()
        .copied()
        .filter(|index| {
            let point = highest(*index);
            point.z >= top.z - slope * (point.xy() - top.xy()).len() - TOLERANCE && outward_normal(model, normals, *index).is_some()
        })
        .collect();
    strips(model, &roofs, wind, rule.given.windward_strip, FLAT)
}

/// Roof shells in one sloping plane. `fall` is the horizontal direction in which it goes down.
struct Pitch {
    normal: V3,
    fall: V3,
    centre: V3,
    degrees: f64,
    shells: Vec<usize>,
}

/// The planes open to the sky at more than `flattest`, the sine of the slope; shells within a degree and a centimetre are one
/// plane.
fn pitches(model: &AnalysisModel, normals: &[Option<V3>], flattest: f64) -> Vec<Pitch> {
    let mut found: Vec<Pitch> = Vec::new();
    for (index, normal) in normals.iter().enumerate() {
        let sloping = |normal: &V3| normal.z.abs() > TOLERANCE && V3::new(normal.x, normal.y, 0.0).len() > flattest;
        let Some(normal) = normal.filter(sloping).and_then(|_| outward_normal(model, normals, index)) else { continue };
        let at = centre(model, index);
        match found.iter_mut().find(|pitch| pitch.normal.dot(normal) > 0.999_848 && (at - pitch.centre).dot(pitch.normal).abs() < 0.01) {
            Some(pitch) => {
                let count = pitch.shells.len() as f64;
                pitch.centre = (pitch.centre * count + at) * (1.0 / (count + 1.0));
                pitch.shells.push(index);
            }
            None => {
                let across = V3::new(normal.x, normal.y, 0.0);
                let degrees = across.len().atan2(normal.z).to_degrees();
                found.push(Pitch {
                    normal,
                    fall: if across.len() > TOLERANCE { across.normalized() } else { V3::ZERO },
                    centre: at,
                    degrees,
                    shells: vec![index],
                });
            }
        }
    }
    found
}

/// Lowest and highest coordinate of a pitch along `direction`.
fn pitch_extent(model: &AnalysisModel, pitch: &Pitch, direction: V3) -> (f64, f64) {
    let shells = pitch.shells.iter().map(|shell| extent(model, *shell, direction));
    shells.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), (a, b)| (low.min(a), high.max(b)))
}

/// Pitches one after the other, in order along `axis`: true for the ones that rise that way.
struct PitchRow<'a> {
    pitches: Vec<(&'a Pitch, bool)>,
}

impl<'a> PitchRow<'a> {
    /// `None` unless the pitches touch each other in plan and all slope along the axis.
    fn new(model: &AnalysisModel, pitches: &'a [Pitch], axis: V3) -> Option<Self> {
        let mut ordered: Vec<_> = pitches.iter().map(|pitch| (pitch_extent(model, pitch, axis), pitch)).collect();
        ordered.sort_by(|(a, _), (b, _)| a.0.total_cmp(&b.0));
        let sloping = pitches.iter().all(|pitch| pitch.fall.dot(axis).abs() >= COS_FIVE_DEGREES);
        let touching = ordered.windows(2).all(|pair| (pair[0].0.1 - pair[1].0.0).abs() < 0.01);
        (sloping && touching).then(|| Self { pitches: ordered.into_iter().map(|(_, pitch)| (pitch, pitch.fall.dot(axis) < 0.0)).collect() })
    }

    /// All the same way, with a step between one and the next: without it they are one broken roof, which has no table.
    fn sawtooth(&self, model: &AnalysisModel) -> bool {
        let up = V3::new(0.0, 0.0, 1.0);
        self.pitches.windows(2).all(|pair| {
            let [(low, high), (next_low, next_high)] = [pair[0].0, pair[1].0].map(|pitch| pitch_extent(model, pitch, up));
            pair[0].1 == pair[1].1 && if pair[0].1 { high > next_low + 0.01 } else { next_high > low + 0.01 }
        })
    }

    fn alternate(&self) -> bool {
        self.pitches.windows(2).all(|pair| pair[0].1 != pair[1].1)
    }
}

fn whole(pitch: &Pitch, side: WindSide) -> impl Iterator<Item = (usize, WindSide)> + '_ {
    pitch.shells.iter().map(move |shell| (*shell, side))
}

/// Rows of roofs: the coefficients of the single and double ones, reduced downwind,
/// with the wind across them. Along the ridges a row of two-pitch roofs has their slope, positive, and one that begins or ends in
/// a valley a negative one, which has the greater suction.
fn row_sides(model: &AnalysisModel, pitches: &[Pitch], wind: V3, rule: &WindRoofRule) -> BTreeMap<usize, WindSide> {
    let side = |zone, degrees, row| WindSide::Pitch(WindPitch { zone, degrees, row });
    let mut sides = BTreeMap::new();
    if let Some(row) = PitchRow::new(model, pitches, wind) {
        let signed = |(pitch, rises): (&Pitch, bool)| if rises { pitch.degrees } else { -pitch.degrees };
        if row.sawtooth(model) {
            for (stretch, pitch) in row.pitches.iter().enumerate() {
                sides.extend(whole(pitch.0, side(WindPitchZone::Windward, signed(*pitch), WindPitchRow::Sawtooth(stretch as u32))));
            }
        } else if row.alternate() {
            let gables = row.pitches[0].1;
            for (index, pitch) in row.pitches.iter().enumerate() {
                let place = if gables { WindPitchRow::Gables(index.div_ceil(2) as u32) } else { WindPitchRow::Valleys(index as u32 / 2) };
                // In a valley the pitch that rises is the leeward one, at the slope of the one before.
                let leeward = pitch.1 && index > 0;
                let slope = match leeward {
                    true if rule.by_windward_slope => signed(row.pitches[index - 1]),
                    true => -pitch.0.degrees,
                    false => signed(*pitch),
                };
                sides.extend(whole(pitch.0, side(if leeward { WindPitchZone::Leeward } else { WindPitchZone::Windward }, slope, place)));
            }
        }
    } else if let Some(row) = PitchRow::new(model, pitches, pitches[0].fall).filter(|row| row.sawtooth(model) || row.alternate())
        && pitches.iter().all(|pitch| pitch.fall.dot(wind).abs() <= FIVE_DEGREES)
    {
        let shells: Vec<usize> = pitches.iter().flat_map(|pitch| pitch.shells.iter().copied()).collect();
        let edges = strips(model, &shells, wind, rule.windward_strip, FLAT);
        let gables = row.pitches[0].1 && !row.pitches[row.pitches.len() - 1].1;
        for (pitch, _) in &row.pitches {
            for shell in &pitch.shells {
                let Some(edge) = edges.get(shell) else { continue };
                let (zone, degrees) = match (row.sawtooth(model), *edge == WindSide::RoofWindward) {
                    (true, true) => (WindPitchZone::SingleStrip, pitch.degrees),
                    (true, false) => (WindPitchZone::SingleRest, pitch.degrees),
                    (false, true) => (WindPitchZone::DoubleStrip, if gables { pitch.degrees } else { -pitch.degrees }),
                    (false, false) => (WindPitchZone::DoubleRest, if gables { pitch.degrees } else { -pitch.degrees }),
                };
                sides.insert(*shell, side(zone, degrees, WindPitchRow::Alone));
            }
        }
    }
    sides
}

/// Roofs without walls below: one pitch, or couples of the same slope about a ridge or a valley. With the wind along the ridge
/// each pitch is a flat canopy of its own, where the code says so.
fn canopy_sides(model: &AnalysisModel, pitches: &[Pitch], wind: V3, rule: &WindRoofRule) -> BTreeMap<usize, WindSide> {
    let side = |zone, degrees, place| WindSide::Canopy(WindCanopy { zone, degrees, place });
    let single = |pitch: &Pitch, degrees: f64| -> Vec<(usize, WindSide)> {
        let (low, high) = pitch_extent(model, pitch, wind);
        let middle = 0.5 * (low + high);
        let half = |shell: &usize| {
            let (low, high) = extent(model, *shell, wind);
            let zone = match () {
                _ if high <= middle + TOLERANCE => WindCanopyZone::SingleWindwardHalf,
                _ if low >= middle - TOLERANCE => WindCanopyZone::SingleLeewardHalf,
                _ => return None,
            };
            Some((*shell, side(zone, degrees, None)))
        };
        pitch.shells.iter().filter_map(half).collect()
    };
    let [steepest_single, steepest_ridge, steepest_valley] = rule.steepest_canopy;
    let flat = |pitch: &Pitch| if rule.canopy_along_as_flat { single(pitch, 0.0) } else { Vec::new() };
    let along = |pitch: &Pitch| pitch.fall.dot(wind).abs() <= FIVE_DEGREES;
    if let [pitch] = pitches {
        // Of a flat one the slope counts whatever the direction of the wind.
        let across = pitch.fall.dot(wind).abs() >= COS_FIVE_DEGREES || (pitch.degrees <= rule.flat_slope && !along(pitch));
        return match () {
            _ if along(pitch) => flat(pitch).into_iter().collect(),
            _ if across && pitch.degrees <= steepest_single => single(pitch, pitch.degrees).into_iter().collect(),
            _ => BTreeMap::new(),
        };
    }
    let mut sides = BTreeMap::new();
    let Some(axis) = pitches.first().map(|pitch| if along(pitch) { pitch.fall } else { wind }) else { return sides };
    let row = PitchRow::new(model, pitches, axis).filter(|row| row.alternate() && row.pitches.len() % 2 == 0);
    let Some(row) = row else { return sides };
    let valleys = !row.pitches[0].1;
    let steepest = if valleys { steepest_valley } else { steepest_ridge };
    let couples = row.pitches.len() / 2;
    if row.pitches.chunks(2).any(|pair| (pair[0].0.degrees - pair[1].0.degrees).abs() > 1.0 || pair[0].0.degrees.max(pair[1].0.degrees) > steepest) {
        return sides;
    }
    for (index, pair) in row.pitches.chunks(2).enumerate() {
        if along(pair[0].0) {
            pair.iter().for_each(|(pitch, _)| sides.extend(flat(pitch)));
            continue;
        }
        let place = (valleys && couples > 1).then(|| (index.min(couples - 1 - index) + 1) as u32);
        for ((pitch, _), zone) in pair.iter().zip([WindCanopyZone::DoubleWindward, WindCanopyZone::DoubleLeeward]) {
            sides.extend(whole(pitch, side(zone, if valleys { -pitch.degrees } else { pitch.degrees }, place)));
        }
    }
    sides
}

/// Pitched roofs with the wind across or along the ridge.
fn pitched_sides(model: &AnalysisModel, pitches: &[Pitch], wind: V3, rule: &WindRoofRule) -> BTreeMap<usize, WindSide> {
    let nothing = BTreeMap::new();
    let along = |pitch: &Pitch| pitch.fall.dot(wind).abs() <= FIVE_DEGREES;
    if pitches.iter().any(|pitch| pitch.degrees > rule.steepest_pitch || !(along(pitch) || pitch.fall.dot(wind).abs() >= COS_FIVE_DEGREES)) {
        return nothing;
    }
    let opposite = |pitch: &Pitch| {
        let mut others = pitches.iter().filter(|other| other.fall.dot(pitch.fall) <= -COS_FIVE_DEGREES);
        others.next().filter(|_| others.next().is_none())
    };
    let ridge = |pitch: &Pitch| opposite(pitch).map(|other| (pitch.centre - other.centre).dot(pitch.fall) > 0.0);
    let zone = |zone, degrees| WindSide::Pitch(WindPitch { zone, degrees, row: WindPitchRow::Alone });
    let all = |pitch: &Pitch, side: WindSide| whole(pitch, side).collect::<Vec<_>>();
    // Windward and leeward pitches across the wind.
    let pair = |first: &Pitch| {
        let Some(second) = opposite(first) else { return Vec::new() };
        let (windward, leeward) = if first.centre.dot(wind) < second.centre.dot(wind) { (first, second) } else { (second, first) };
        let sign = if ridge(first) == Some(true) { 1.0 } else { -1.0 };
        let behind = if rule.by_windward_slope { windward.degrees } else { leeward.degrees };
        [all(windward, zone(WindPitchZone::Windward, sign * windward.degrees)), all(leeward, zone(WindPitchZone::Leeward, sign * behind))].concat()
    };
    match pitches {
        [single] if along(single) => strips(
            model,
            &single.shells,
            wind,
            rule.windward_strip,
            [WindPitchZone::SingleStrip, WindPitchZone::SingleRest].map(|part| zone(part, single.degrees)),
        ),
        [single] => {
            let degrees = if single.fall.dot(wind) < 0.0 { single.degrees } else { -single.degrees };
            all(single, zone(WindPitchZone::Windward, degrees)).into_iter().collect()
        }
        [first, second] if opposite(first).is_some() && along(first) => {
            let sign = if ridge(first) == Some(true) { 1.0 } else { -1.0 };
            // One strip for both pitches, from the same windward edge.
            let shells = [first.shells.as_slice(), &second.shells].concat();
            let edges = strips(model, &shells, wind, rule.windward_strip, FLAT);
            edges
                .into_iter()
                .map(|(shell, side)| {
                    let degrees = sign * if first.shells.contains(&shell) { first.degrees } else { second.degrees };
                    (shell, zone(if side == WindSide::RoofWindward { WindPitchZone::DoubleStrip } else { WindPitchZone::DoubleRest }, degrees))
                })
                .collect()
        }
        [first, _] if opposite(first).is_some() => pair(first).into_iter().collect(),
        [_, _, _, _] if pitches.iter().all(|pitch| ridge(pitch) == Some(true)) => {
            let Some(across) = pitches.iter().find(|pitch| pitch.fall.dot(wind) < -FIVE_DEGREES) else { return nothing };
            let slope = |pitch: &Pitch| if rule.by_windward_slope { across.degrees } else { pitch.degrees };
            let sides = pitches.iter().filter(|pitch| along(pitch)).flat_map(|pitch| all(pitch, zone(WindPitchZone::HipSide, slope(pitch))));
            pair(across).into_iter().chain(sides).collect()
        }
        _ => row_sides(model, pitches, wind, rule),
    }
}

/// Side of every outer vertical wall by the sign of its projection on the wind, and of the roofs. The coefficients
/// are of the faces of a rectangular plan, so an oblique wall takes the whole coefficient of its side; the walls of a
/// circular one go by their angle. A code that is silent on the roofs leaves them, and the circular walls, to the user.
pub fn automatic_wind_assignments(model: &AnalysisModel, direction: WindDirection, norm: &dyn NormPlugin) -> WindAssignments {
    let wind = direction_vector(direction);
    let normals: Vec<_> = (0..model.shells.len()).map(|index| shell_normal(model, index)).collect();
    let left_out = |sides: &BTreeMap<usize, WindSide>| (0..model.shells.len()).filter(|index| !sides.contains_key(index)).collect();
    let (rule, refusal) = match norm.wind_roof_rule(&model.project.wind) {
        Ok(rule) => (Some(RoofRule::new(rule)), None),
        Err(refusal) => (None, Some(refusal)),
    };
    if model.project.wind.canopy_blockage.is_some() {
        let sides = rule.map_or_else(BTreeMap::new, |rule| canopy_sides(model, &pitches(model, &normals, -1.0), wind, &rule.given));
        return WindAssignments { unassigned: left_out(&sides), sides, refusal };
    }
    let pitches = rule.as_ref().map_or_else(Vec::new, |rule| pitches(model, &normals, rule.flat));
    let roofs = |rule: &RoofRule| {
        let curved = vault_sides(model, &normals, wind, rule).or_else(|| dome_sides(model, &normals, wind, rule.flat));
        match pitches.is_empty() {
            _ if curved.is_some() => curved.unwrap_or_default(),
            true => flat_sides(model, &normals, wind, rule),
            // The tables have no roof partly flat and partly pitched.
            false if !flat_sides(model, &normals, wind, rule).is_empty() => BTreeMap::new(),
            false => pitched_sides(model, &pitches, wind, &rule.given),
        }
    };
    let mut sides = rule.as_ref().map(roofs).unwrap_or_default();
    // The coefficients of a sawtooth roof are for its pitches: the steps between them have none.
    let teeth = pitches.first().filter(|_| pitches.len() > 1).and_then(|first| {
        let row = PitchRow::new(model, &pitches, first.fall).filter(|row| row.sawtooth(model))?;
        let ends = [row.pitches[0].0, row.pitches[row.pitches.len() - 1].0].map(|pitch| pitch_extent(model, pitch, first.fall));
        Some((first.fall, ends[0].0, ends[1].1))
    });
    let round = round_sides(model, &normals, wind, rule.as_ref().map(|rule| rule.given.round_lower_zone)).unwrap_or_default();
    for (index, normal) in normals.iter().enumerate() {
        if normal.is_none_or(|normal| normal.z.abs() > TOLERANCE) {
            continue;
        }
        if let Some(side) = round.get(&index) {
            sides.extend(side.map(|side| (index, side)));
            continue;
        }
        let Some(outward) = outward_normal(model, &normals, index) else { continue };
        let step = teeth.is_some_and(|(axis, first, last)| {
            let (low, high) = extent(model, index, axis);
            outward.dot(axis).abs() >= COS_FIVE_DEGREES && low > first + TOLERANCE && high < last - TOLERANCE
        });
        if step {
            continue;
        }
        let projection = outward.dot(wind);
        let side = match projection {
            _ if projection.abs() <= FIVE_DEGREES => WindSide::Parallel,
            _ if projection < 0.0 => WindSide::Windward,
            _ => WindSide::Leeward,
        };
        sides.insert(index, side);
    }
    WindAssignments { unassigned: left_out(&sides), sides, refusal }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindLoads {
    /// Shells left without any load.
    pub unloaded: Vec<usize>,
    /// False when the openings, or a coefficient, are not given: only the external pressure is there. The coefficients of a canopy
    /// have both faces.
    pub internal_pressure: bool,
    /// Roofs without coefficients.
    pub issues: Vec<WindIssue>,
}

/// A part of the building that the wind does not load, with its reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindIssue {
    pub shape: UncoveredRoof,
    pub shells: Vec<usize>,
}

impl WindIssue {
    pub fn message(&self) -> String {
        let shells = numbers(&self.shells);
        match self.shape {
            UncoveredRoof::Cone => trf("Vento: cono o piramide senza coefficienti, gusci senza carico: {shells}", &[("shells", &shells)]),
            UncoveredRoof::PolygonalDome => trf("Vento: cupola su pianta poligonale senza coefficienti, gusci senza carico: {shells}", &[("shells", &shells)]),
            UncoveredRoof::LevelTop => {
                trf("Vento: cupola o cono con la sommità piana senza coefficienti, gusci senza carico: {shells}", &[("shells", &shells)])
            }
        }
    }
}

/// Numbers of the shells as the user reads them.
fn numbers(shells: &[usize]) -> String {
    shells.iter().map(|shell| (shell + 1).to_string()).collect::<Vec<_>>().join(", ")
}

impl WindLoads {
    /// What the loads do not cover, to be written next to them.
    pub fn notes(&self) -> Vec<String> {
        let mut notes = vec![cladding_note()];
        if !self.internal_pressure {
            notes.push(tr("Vento: senza pressione interna, mancano le aperture o un coefficiente").into());
        }
        notes.extend(self.issues.iter().map(WindIssue::message));
        let others: Vec<usize> = self.unloaded.iter().copied().filter(|shell| !self.issues.iter().any(|issue| issue.shells.contains(shell))).collect();
        if !others.is_empty() {
            notes.push(trf("Vento: gusci senza carico: {shells}", &[("shells", &numbers(&others))]));
        }
        notes
    }
}

/// The coefficients applied are the global ones, for the structure.
pub(crate) fn cladding_note() -> String {
    tr("Vento: coefficienti globali, per la struttura; rivestimenti e fissaggi richiedono i coefficienti locali cpe,10 e cpe,1, non applicati").into()
}

fn surface_loads(
    model: &AnalysisModel,
    case: usize,
    assignments: &BTreeMap<usize, WindSide>,
    input: &WindInput,
    norm: &dyn NormPlugin,
) -> Result<Vec<SurfaceLoad>, WindLoadError> {
    let tangential = norm.wind_tangential_pressure(input)?;
    let wind = direction_vector(input.direction);
    let normals: Vec<_> = (0..model.shells.len()).map(|index| shell_normal(model, index)).collect();
    let mut loads = Vec::new();
    for (index, side) in assignments.iter().filter(|(_, side)| **side != WindSide::None) {
        let Some(own) = normals.get(*index).copied().flatten() else {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::Shell, index: *index }.into());
        };
        let pressure = norm.wind_normal_pressure(input, *side)?;
        let normal = outward_normal(model, &normals, *index).unwrap_or(own);
        if pressure != 0.0 {
            loads.push(SurfaceLoad { case, shell: *index, pressure, direction: Some(-normal) });
        }
        // Friction on the surfaces parallel to the wind.
        if tangential != 0.0 && normal.dot(wind).abs() <= FIVE_DEGREES {
            loads.push(SurfaceLoad { case, shell: *index, pressure: tangential, direction: Some(wind) });
        }
    }
    Ok(loads)
}

/// The roof left without a side because of its shape.
fn roof_issues(model: &AnalysisModel, assignments: &BTreeMap<usize, WindSide>, unloaded: &[usize]) -> Vec<WindIssue> {
    let normals: Vec<_> = (0..model.shells.len()).map(|index| shell_normal(model, index)).collect();
    let roof = |shell: &usize| {
        !assignments.contains_key(shell)
            && normals[*shell].is_some_and(|normal| normal.z.abs() > TOLERANCE)
            && outward_normal(model, &normals, *shell).is_some()
    };
    let shells: Vec<usize> = unloaded.iter().copied().filter(roof).collect();
    if shells.is_empty() || model.project.wind.canopy_blockage.is_some() {
        return Vec::new();
    }
    roof_shape(model, &normals).map(|shape| WindIssue { shape, shells }).into_iter().collect()
}

fn outcome(model: &AnalysisModel, assignments: &BTreeMap<usize, WindSide>, loads: &[SurfaceLoad], input: &WindInput, norm: &dyn NormPlugin) -> WindLoads {
    let half = norm.wind_roof_rule(input).is_ok_and(|rule| rule.canopy_leeward_half_bare);
    let bare = |side: &WindSide| half && matches!(side, WindSide::Canopy(canopy) if canopy.zone == WindCanopyZone::SingleLeewardHalf);
    let covered = assignments.iter().filter(|(_, side)| bare(side)).map(|(shell, _)| *shell);
    let loaded: BTreeSet<usize> = loads.iter().map(|load| load.shell).chain(covered).collect();
    let unloaded: Vec<usize> = (0..model.shells.len()).filter(|index| !loaded.contains(index)).collect();
    let internal_pressure = input.internal_pressure_coefficient.is_some() || input.canopy_blockage.is_some();
    WindLoads { issues: roof_issues(model, assignments, &unloaded), unloaded, internal_pressure }
}

/// Replaces the surface loads of the case with those of the wind of the project, as it is given: one sign of the roof and one
/// internal pressure. `add_wind_cases` takes them all.
pub fn apply_wind_loads(
    model: &mut AnalysisModel,
    case: usize,
    assignments: &BTreeMap<usize, WindSide>,
    norm: &dyn NormPlugin,
) -> Result<WindLoads, WindLoadError> {
    if case >= model.load_cases.len() {
        return Err(AnalysisError::InvalidLoadCase { case }.into());
    }
    let input = model.project.wind.clone();
    let loads = surface_loads(model, case, assignments, &input, norm)?;
    let outcome = outcome(model, assignments, &loads, &input, norm);
    model.surface_loads.retain(|load| load.case != case);
    model.surface_loads.extend(loads);
    Ok(outcome)
}

/// Adds a load case for every different state of the wind of the project, roof sign by internal pressure or by pitches of a canopy, so that the envelope
/// of the checks finds the worst for each element. The states and the directions of the wind are one exclusive group.
pub fn add_wind_cases(
    model: &mut AnalysisModel,
    assignments: &BTreeMap<usize, WindSide>,
    norm: &dyn NormPlugin,
) -> Result<(Vec<usize>, WindLoads), WindLoadError> {
    let input = model.project.wind.clone();
    let diameter = assignments.values().find_map(|side| if let WindSide::Round(round) = side { Some(round.diameter) } else { None });
    let roof: Vec<WindSide> = assignments.values().copied().filter(|side| side.is_roof()).collect();
    let given = match (norm.wind_roof_states(&input, &roof)?, diameter) {
        (Some(states), _) => states,
        (None, Some(diameter)) => norm.wind_round_states(&input, diameter)?,
        (None, None) => norm.wind_states(&input)?,
    };
    let mut states: Vec<Vec<SurfaceLoad>> = Vec::new();
    let mut result = WindLoads::default();
    for state in given {
        let loads = surface_loads(model, 0, assignments, &state, norm)?;
        let found = outcome(model, assignments, &loads, &state, norm);
        // A shell is without load only when no state loads it.
        result.unloaded = if states.is_empty() { found.unloaded } else { result.unloaded.into_iter().filter(|shell| found.unloaded.contains(shell)).collect() };
        result.internal_pressure = found.internal_pressure;
        result.issues = found.issues;
        if !states.contains(&loads) {
            states.push(loads);
        }
    }
    let direction = match input.direction {
        WindDirection::PositiveX => "+X",
        WindDirection::NegativeX => "-X",
        WindDirection::PositiveY => "+Y",
        WindDirection::NegativeY => "-Y",
    };
    let mut cases = Vec::new();
    for (index, loads) in states.into_iter().enumerate() {
        let case = model.load_cases.len();
        model.load_cases.push(LoadCase { name: format!("{} {direction} {}", tr("Vento"), index + 1), self_weight_factor: 0.0 });
        model.exclusive_cases.insert(case, WIND_GROUP.into());
        model.surface_loads.extend(loads.into_iter().map(|load| SurfaceLoad { case, ..load }));
        cases.push(case);
    }
    Ok((cases, result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ActionKind, CombinationAction, Node, PsiFactors, Shell};
    use bimopen_structure_norm_api::{
        ActionRules, Answer, CapacityDesignRules, CombinationRules, CompositeRules, ConcreteMemberRules, ConcreteRules, DeformationRules, DetailingRules,
        DurabilityRules, ExistingBuildingRules, FoundationRules, LateralForceRules, MasonryRules, MaterialRules, NonlinearRules, NormDescriptor, SeismicRules,
        SlabRules, SteelDesignRules, SteelRules, TimberRules, WindRoofRules,
    };
    use bimopen_structure_norm_eurocode::Eurocode;
    use bimopen_structure_norm_ntc2018::Ntc2018;
    use bimopen_structure_norm_sample::SampleCode;

    fn automatic_wind_assignments(model: &AnalysisModel, direction: WindDirection) -> WindAssignments {
        super::automatic_wind_assignments(model, direction, &Ntc2018)
    }

    /// Pressures chosen by the test, whatever the code of practice.
    #[derive(Clone, Copy, Default)]
    struct WindPressures {
        windward: f64,
        leeward: f64,
        side: f64,
        roof_windward: f64,
        roof: f64,
        tangential: f64,
    }

    impl NormPlugin for WindPressures {
        fn descriptor(&self) -> NormDescriptor {
            Ntc2018.descriptor()
        }
    }

    impl CombinationRules for WindPressures {
        fn combination_action(&self, case: usize, kind: ActionKind, psi: PsiFactors) -> Answer<CombinationAction> {
            Ntc2018.combination_action(case, kind, psi)
        }
    }

    impl ActionRules for WindPressures {
        fn wind_normal_pressure(&self, _: &WindInput, side: WindSide) -> Answer<f64> {
            Ok(match side {
                WindSide::None | WindSide::Pitch(_) | WindSide::Canopy(_) | WindSide::Vault(_) | WindSide::Dome(_) | WindSide::Round(_) => 0.0,
                WindSide::Windward => self.windward,
                WindSide::Leeward => self.leeward,
                WindSide::Parallel => self.side,
                WindSide::RoofWindward => self.roof_windward,
                WindSide::Roof => self.roof,
            })
        }

        fn wind_tangential_pressure(&self, _: &WindInput) -> Answer<f64> {
            Ok(self.tangential)
        }
    }

    impl ExistingBuildingRules for WindPressures {}
    impl SeismicRules for WindPressures {}
    impl FoundationRules for WindPressures {}
    impl CapacityDesignRules for WindPressures {}
    impl CompositeRules for WindPressures {}
    impl SlabRules for WindPressures {}
    impl MasonryRules for WindPressures {}
    impl SteelRules for WindPressures {}
    impl SteelDesignRules for WindPressures {}
    impl DeformationRules for WindPressures {}
    impl MaterialRules for WindPressures {}
    impl ConcreteRules for WindPressures {}
    impl ConcreteMemberRules for WindPressures {}
    impl DetailingRules for WindPressures {}
    impl DurabilityRules for WindPressures {}
    impl NonlinearRules for WindPressures {}
    impl LateralForceRules for WindPressures {}
    impl WindRoofRules for WindPressures {
        fn wind_roof_rule(&self, input: &WindInput) -> Answer<WindRoofRule> {
            Ntc2018.wind_roof_rule(input)
        }
    }

    impl TimberRules for WindPressures {}

    fn wall_model() -> AnalysisModel {
        let mut model = AnalysisModel { nodes: Vec::new(), shells: Vec::new(), ..Default::default() };
        model.load_cases = vec![LoadCase { name: "Permanenti".into(), self_weight_factor: 0.0 }, LoadCase { name: "Vento".into(), self_weight_factor: 0.0 }];
        for (x, reverse) in [(0.0, true), (5.0, false)] {
            let base = model.nodes.len();
            let mut positions = [[x, 0.0, 0.0], [x, 0.0, 3.0], [x, 1.0, 3.0], [x, 1.0, 0.0]];
            if !reverse {
                positions = [[x, 0.0, 0.0], [x, 1.0, 0.0], [x, 1.0, 3.0], [x, 0.0, 3.0]];
            }
            model.nodes.extend(positions.into_iter().map(|position| Node {
                name: String::new(),
                position: V3::new(position[0], position[1], position[2]),
                support: crate::Support::FREE,
                springs: [0.0; 6],
                mass: [0.0; 6],
            }));
            model.shells.push(Shell { name: format!("Parete {base}"), nodes: (base..base + 4).collect(), material: 0, thickness: 0.2, foundation: None });
        }
        model
    }

    #[test]
    fn automatic_assignment_preserves_other_cases_and_wind_resultant() {
        let mut model = wall_model();
        model.surface_loads.push(SurfaceLoad { case: 0, shell: 0, pressure: -100.0, direction: None });
        let assignments = automatic_wind_assignments(&model, WindDirection::PositiveX);
        assert_eq!(assignments.sides, BTreeMap::from([(0, WindSide::Windward), (1, WindSide::Leeward)]));
        assert!(assignments.unassigned.is_empty());
        let pressures = WindPressures { windward: 100.0, leeward: -50.0, tangential: 0.0, ..Default::default() };
        apply_wind_loads(&mut model, 1, &assignments.sides, &pressures).expect("wind loads");
        assert_eq!(model.surface_loads.len(), 3);
        assert!(model.surface_loads.iter().any(|load| load.case == 0));
        for load in model.surface_loads.iter().filter(|load| load.case == 1) {
            let direction = load.direction.expect("global direction");
            assert!(load.pressure * direction.x > 0.0);
            assert_eq!(direction.y, 0.0);
            assert_eq!(direction.z, 0.0);
        }
        apply_wind_loads(&mut model, 1, &BTreeMap::from([(0, WindSide::None)]), &pressures).expect("remove assignments");
        assert_eq!(model.surface_loads.len(), 1);
    }

    #[test]
    fn tangential_action_is_a_separate_global_load_only_on_parallel_surfaces() {
        let mut model = wall_model();
        let assignments = automatic_wind_assignments(&model, WindDirection::PositiveX);
        let normal = WindPressures { windward: 100.0, leeward: -50.0, tangential: 0.0, ..Default::default() };
        apply_wind_loads(&mut model, 1, &assignments.sides, &normal).expect("normal wind without friction");
        assert_eq!(model.surface_loads.len(), 2);
        for (node, position) in model.shells[0].nodes.iter().zip([[0.0, 0.0, 0.0], [0.0, 0.0, 3.0], [1.0, 0.0, 3.0], [1.0, 0.0, 0.0]]) {
            model.nodes[*node].position = V3::new(position[0], position[1], position[2]);
        }
        let with_friction = WindPressures { tangential: 10.0, ..normal };
        apply_wind_loads(&mut model, 1, &BTreeMap::from([(0, WindSide::Windward)]), &with_friction).expect("parallel wind and friction");
        assert_eq!(model.surface_loads.len(), 2);
        assert!(model.surface_loads.iter().any(|load| load.direction == Some(V3::new(1.0, 0.0, 0.0)) && load.pressure > 0.0));
    }

    #[test]
    fn side_walls_carry_suction_and_friction() {
        let mut model = wall_model();
        for (node, position) in model.shells[0].nodes.iter().zip([[0.0, 0.0, 0.0], [0.0, 0.0, 3.0], [1.0, 0.0, 3.0], [1.0, 0.0, 0.0]]) {
            model.nodes[*node].position = V3::new(position[0], position[1], position[2]);
        }
        let assignments = automatic_wind_assignments(&model, WindDirection::PositiveX);
        assert_eq!(assignments.sides.get(&0), Some(&WindSide::Parallel));
        let pressures = WindPressures { windward: 100.0, leeward: -50.0, side: -90.0, tangential: 10.0, ..Default::default() };
        apply_wind_loads(&mut model, 1, &assignments.sides, &pressures).expect("wind loads");
        // The wall lies in y = 0 with its own normal along +y: the suction pulls it that way.
        let loads: Vec<_> = model.surface_loads.iter().filter(|load| load.shell == 0).map(|load| load.direction.expect("direction") * load.pressure).collect();
        assert_eq!(loads, vec![V3::new(0.0, 90.0, 0.0), V3::new(10.0, 0.0, 0.0)]);
    }

    /// Turns the first wall about its first edge until its normal makes `degrees` with the wind +X.
    fn turned(degrees: f64) -> AnalysisModel {
        let mut model = wall_model();
        model.shells.truncate(1);
        let (sin, cos) = degrees.to_radians().sin_cos();
        let along = [-sin, cos];
        for (node, (run, z)) in model.shells[0].nodes.iter().zip([(0.0, 0.0), (1.0, 0.0), (1.0, 3.0), (0.0, 3.0)]) {
            model.nodes[*node].position = V3::new(along[0] * run, along[1] * run, z);
        }
        model
    }

    #[test]
    fn every_vertical_wall_has_a_side() {
        for (degrees, side) in [
            (0.0, WindSide::Leeward),
            (61.0, WindSide::Leeward),
            (84.0, WindSide::Leeward),
            (86.0, WindSide::Parallel),
            (94.0, WindSide::Parallel),
            (96.0, WindSide::Windward),
            (119.0, WindSide::Windward),
            (180.0, WindSide::Windward),
        ] {
            let found = automatic_wind_assignments(&turned(degrees), WindDirection::PositiveX);
            assert_eq!(found.sides.get(&0), Some(&side), "{degrees} degrees");
            assert!(found.unassigned.is_empty());
        }
    }

    /// A box 20 m along X, 12 m along Y and 6 m high: a floor at 3 m, an inner wall, the roof cut at `cut` from the windward edge.
    /// Shells: 0 and 1 across X at 0 and 20, 2 and 3 along X at 0 and 12, 4 inner wall, 5 floor, 6 and 7 roof.
    fn box_model(cut: f64) -> AnalysisModel {
        let mut model = AnalysisModel { nodes: Vec::new(), shells: Vec::new(), ..wall_model() };
        let wall = |a: [f64; 2], b: [f64; 2]| [[a[0], a[1], 0.0], [b[0], b[1], 0.0], [b[0], b[1], 6.0], [a[0], a[1], 6.0]];
        let slab = |from: f64, to: f64, z: f64| [[from, 0.0, z], [to, 0.0, z], [to, 12.0, z], [from, 12.0, z]];
        for corners in [
            wall([0.0, 0.0], [0.0, 12.0]),
            wall([20.0, 0.0], [20.0, 12.0]),
            wall([0.0, 0.0], [20.0, 0.0]),
            wall([0.0, 12.0], [20.0, 12.0]),
            wall([0.0, 5.0], [20.0, 5.0]),
            slab(0.0, 20.0, 3.0),
            slab(0.0, cut, 6.0),
            slab(cut, 20.0, 6.0),
        ] {
            let base = model.nodes.len();
            model.nodes.extend(corners.map(|[x, y, z]| Node {
                name: String::new(),
                position: V3::new(x, y, z),
                support: crate::Support::FREE,
                springs: [0.0; 6],
                mass: [0.0; 6],
            }));
            model.shells.push(Shell { name: String::new(), nodes: (base..base + 4).collect(), material: 0, thickness: 0.2, foundation: None });
        }
        model.project.wind.height = 6.0;
        model.project.wind.width = 12.0;
        model.project.wind.depth = 20.0;
        model
    }

    #[test]
    fn a_box_takes_the_faces_and_the_roof_strips_of_the_tables() {
        // Strip min(12 / 2, 6) = 6 m.
        let mut model = box_model(6.0);
        let found = automatic_wind_assignments(&model, WindDirection::PositiveX);
        let sides = [
            (0, WindSide::Windward),
            (1, WindSide::Leeward),
            (2, WindSide::Parallel),
            (3, WindSide::Parallel),
            (6, WindSide::RoofWindward),
            (7, WindSide::Roof),
        ];
        assert_eq!((found.sides.clone(), found.unassigned), (BTreeMap::from(sides), vec![4, 5]));
        let pressures = WindPressures { windward: 73.0, leeward: -36.0, side: -74.0, roof_windward: -80.0, roof: 20.0, tangential: 0.0 };
        assert_eq!(apply_wind_loads(&mut model, 1, &found.sides, &pressures).expect("wind loads").unloaded, vec![4, 5]);
        let force = |shell: usize| {
            let load = model.surface_loads.iter().find(|load| load.shell == shell).expect("load");
            load.direction.expect("direction") * load.pressure
        };
        // Pressure pushes inwards, suction pulls outwards, whatever the order of the nodes of each shell.
        for (shell, expected) in
            [(0, [73.0, 0.0, 0.0]), (1, [36.0, 0.0, 0.0]), (2, [0.0, -74.0, 0.0]), (3, [0.0, 74.0, 0.0]), (6, [0.0, 0.0, 80.0]), (7, [0.0, 0.0, -20.0])]
        {
            assert!((force(shell) - V3::new(expected[0], expected[1], expected[2])).len() < 1.0e-9, "shell {shell}: {:?}", force(shell));
        }
        // From the other side the strip is at x = 14 to 20, inside the second roof shell.
        let back = automatic_wind_assignments(&model, WindDirection::NegativeX);
        assert_eq!((back.sides[&0], back.sides[&1], back.unassigned), (WindSide::Leeward, WindSide::Windward, vec![4, 5, 7]));
    }

    #[test]
    fn roofs_wait_for_the_building_dimensions_and_for_a_mesh_on_the_strip() {
        let across = automatic_wind_assignments(&box_model(7.0), WindDirection::PositiveX);
        assert_eq!((across.unassigned, across.sides[&7]), (vec![4, 5, 6], WindSide::Roof));
        let mut model = box_model(6.0);
        model.project.wind.width = 0.0;
        assert_eq!(automatic_wind_assignments(&model, WindDirection::PositiveX).unassigned, vec![4, 5, 6, 7]);
    }

    #[test]
    fn surfaces_without_a_side_or_a_load_are_listed() {
        let mut model = wall_model();
        // The second wall becomes a pitch of slope 4:1, beyond the 75° of the tables.
        for (node, position) in model.shells[1].nodes.iter().zip([[0.0, 0.0, 3.0], [1.0, 0.0, 7.0], [1.0, 1.0, 7.0], [0.0, 1.0, 3.0]]) {
            model.nodes[*node].position = V3::new(position[0], position[1], position[2]);
        }
        let found = automatic_wind_assignments(&model, WindDirection::PositiveX);
        assert_eq!((found.sides.len(), found.unassigned), (1, vec![1]));
        let pressures = WindPressures { windward: 100.0, leeward: -50.0, tangential: 0.0, ..Default::default() };
        let left = apply_wind_loads(&mut model, 1, &found.sides, &pressures).expect("wind loads");
        assert_eq!(left.unloaded, vec![1]);
        // Without a friction coefficient a wall along the wind has no load either.
        let left = apply_wind_loads(&mut model, 1, &BTreeMap::from([(0, WindSide::Parallel)]), &pressures).expect("no friction");
        assert_eq!(left.unloaded, vec![0, 1]);
    }

    /// Roof shells given by their corners, on the walls of nothing: the building is 12 m across X, 20 m along Y, eaves at 6 m.
    fn roof_model(shells: &[Vec<[f64; 3]>]) -> AnalysisModel {
        let mut model = AnalysisModel { nodes: Vec::new(), shells: Vec::new(), ..wall_model() };
        for corners in shells {
            let base = model.nodes.len();
            model.nodes.extend(corners.iter().map(|[x, y, z]| Node {
                name: String::new(),
                position: V3::new(*x, *y, *z),
                support: crate::Support::FREE,
                springs: [0.0; 6],
                mass: [0.0; 6],
            }));
            model.shells.push(Shell { name: String::new(), nodes: (base..base + corners.len()).collect(), material: 0, thickness: 0.2, foundation: None });
        }
        model.project.wind.height = 8.0;
        model.project.wind.width = 12.0;
        model.project.wind.depth = 20.0;
        model
    }

    /// A strip of roof from x = `a` to `b`, heights `za` and `zb`, from y = `from` to `to`.
    fn slope(a: f64, za: f64, b: f64, zb: f64, from: f64, to: f64) -> Vec<[f64; 3]> {
        vec![[a, from, za], [b, from, zb], [b, to, zb], [a, to, za]]
    }

    fn pitch(model: &AnalysisModel, direction: WindDirection, shell: usize) -> Option<(WindPitchZone, f64)> {
        match automatic_wind_assignments(model, direction).sides.get(&shell) {
            Some(WindSide::Pitch(pitch)) => Some((pitch.zone, (pitch.degrees * 1000.0).round() / 1000.0)),
            _ => None,
        }
    }

    #[test]
    fn the_pitches_of_every_covered_roof_are_recognised() {
        use WindPitchZone::*;
        // Slope 2 on 6: 18.435°; 3 on 12: 14.036°. Wind along Y: strip min(12 / 2, 8) = 6 m.
        let gable = roof_model(&[slope(0.0, 6.0, 6.0, 8.0, 0.0, 6.0), slope(0.0, 6.0, 6.0, 8.0, 6.0, 20.0), slope(6.0, 8.0, 12.0, 6.0, 0.0, 20.0)]);
        assert_eq!(
            [0, 1, 2].map(|shell| pitch(&gable, WindDirection::PositiveX, shell)),
            [Some((Windward, 18.435)), Some((Windward, 18.435)), Some((Leeward, 18.435))]
        );
        assert_eq!([0, 2].map(|shell| pitch(&gable, WindDirection::NegativeX, shell)), [Some((Leeward, 18.435)), Some((Windward, 18.435))]);
        // The second pitch crosses the edge of the strip and stays without a side.
        assert_eq!([0, 1, 2].map(|shell| pitch(&gable, WindDirection::PositiveY, shell)), [Some((DoubleStrip, 18.435)), Some((DoubleRest, 18.435)), None]);
        assert_eq!(automatic_wind_assignments(&gable, WindDirection::PositiveY).unassigned, vec![2]);
        let valley = roof_model(&[slope(0.0, 8.0, 6.0, 6.0, 0.0, 6.0), slope(6.0, 6.0, 12.0, 8.0, 0.0, 6.0)]);
        assert_eq!([0, 1].map(|shell| pitch(&valley, WindDirection::PositiveX, shell)), [Some((Windward, -18.435)), Some((Leeward, -18.435))]);
        assert_eq!([0, 1].map(|shell| pitch(&valley, WindDirection::NegativeY, shell)), [Some((DoubleStrip, -18.435)); 2]);
        let single = roof_model(&[slope(0.0, 6.0, 12.0, 9.0, 0.0, 6.0), slope(0.0, 6.0, 12.0, 9.0, 6.0, 20.0)]);
        assert_eq!(pitch(&single, WindDirection::PositiveX, 0), Some((Windward, 14.036)));
        assert_eq!(pitch(&single, WindDirection::NegativeX, 0), Some((Windward, -14.036)));
        assert_eq!([0, 1].map(|shell| pitch(&single, WindDirection::PositiveY, shell)), [Some((SingleStrip, 14.036)), Some((SingleRest, 14.036))]);
        // Hip on 12 × 20 m, ridge at 8 m from y = 5 to 15: the ends slope 2 on 5, 21.801°.
        let hip = roof_model(&[
            vec![[0.0, 0.0, 6.0], [6.0, 5.0, 8.0], [6.0, 15.0, 8.0], [0.0, 20.0, 6.0]],
            vec![[12.0, 0.0, 6.0], [12.0, 20.0, 6.0], [6.0, 15.0, 8.0], [6.0, 5.0, 8.0]],
            vec![[0.0, 0.0, 6.0], [12.0, 0.0, 6.0], [6.0, 5.0, 8.0]],
            vec![[0.0, 20.0, 6.0], [6.0, 15.0, 8.0], [12.0, 20.0, 6.0]],
        ]);
        let found = |direction| [0, 1, 2, 3].map(|shell| pitch(&hip, direction, shell));
        assert_eq!(found(WindDirection::PositiveX), [Some((Windward, 18.435)), Some((Leeward, 18.435)), Some((HipSide, 18.435)), Some((HipSide, 18.435))]);
        assert_eq!(found(WindDirection::NegativeY), [Some((HipSide, 21.801)), Some((HipSide, 21.801)), Some((Leeward, 21.801)), Some((Windward, 21.801))]);
    }

    /// An invented code: flat up to 10°, pitches up to 50° each by its own slope, a strip of 7 m on every roof.
    #[test]
    fn the_limits_of_the_roofs_are_those_of_the_code() {
        let by = |model: &AnalysisModel, norm: &dyn NormPlugin| super::automatic_wind_assignments(model, WindDirection::PositiveX, norm).sides;
        let read = |side: &WindSide| match side {
            WindSide::Pitch(pitch) => pitch.degrees.round(),
            _ => 0.0,
        };
        let slopes = |model: &AnalysisModel, norm: &dyn NormPlugin| by(model, norm).values().map(read).collect::<Vec<_>>();
        let gable = |left: f64, right: f64| {
            let [low, high] = [left, right].map(|degrees| 20.0 - 6.0 * degrees.to_radians().tan());
            roof_model(&[slope(0.0, low, 6.0, 20.0, 0.0, 6.0), slope(6.0, 20.0, 12.0, high, 0.0, 6.0)])
        };
        assert_eq!((slopes(&gable(18.0, 25.0), &Ntc2018), slopes(&gable(18.0, 25.0), &SampleCode)), (vec![18.0, 18.0], vec![18.0, 25.0]));
        assert_eq!((slopes(&gable(60.0, 60.0), &Ntc2018), slopes(&gable(60.0, 60.0), &SampleCode)), (vec![60.0, 60.0], vec![]));
        let low = roof_model(&[slope(0.0, 6.0, 6.0, 6.0 + 6.0 * 8.0_f64.to_radians().tan(), 0.0, 6.0)]);
        assert_eq!((slopes(&low, &Ntc2018), by(&low, &SampleCode)), (vec![8.0], BTreeMap::from([(0, WindSide::RoofWindward)])));
        // The strip of the Italian code is 6 m deep.
        let strip = |norm: &dyn NormPlugin| by(&box_model(7.0), norm).get(&6).copied();
        assert_eq!((strip(&Ntc2018), strip(&SampleCode)), (None, Some(WindSide::RoofWindward)));
    }

    /// The same code: zones of a vault at 0.4 and 0.6, no coefficients along vaults and canopies, and the lower zone of a tower two
    /// diameters high, its whole height.
    #[test]
    fn the_zones_of_vaults_canopies_and_towers_are_those_of_the_code() {
        use WindVaultZone::*;
        let by = |model: &AnalysisModel, direction, norm: &dyn NormPlugin| super::automatic_wind_assignments(model, direction, norm).sides;
        let vault = by(&vault_model(5.0, 8), WindDirection::PositiveX, &SampleCode);
        let zone = |shell: usize| if let WindSide::Vault(vault) = vault.get(&shell)? { Some(vault.zone) } else { None };
        let zones = [Some(Windward), Some(Windward), Some(Windward), None, None, Some(Leeward), Some(Leeward), Some(Leeward)];
        assert_eq!(std::array::from_fn(|plane| zone(2 * plane)), zones);
        let mut canopy = roof_model(&[slope(0.0, 6.0, 6.0, 6.5, 0.0, 6.0), slope(0.0, 6.0, 6.0, 6.5, 6.0, 12.0)]);
        canopy.project.wind.canopy_blockage = Some(0.0);
        for model in [vault_model(5.0, 8), canopy] {
            let along = |norm: &dyn NormPlugin| by(&model, WindDirection::PositiveY, norm).len();
            assert_eq!((along(&Ntc2018), along(&SampleCode)), (model.shells.len(), 0));
        }
        let tower = round_model(16);
        let lower = |norm: &dyn NormPlugin| {
            let sides = by(&tower, WindDirection::PositiveX, norm);
            sides.values().filter(|side| matches!(side, WindSide::Round(round) if round.lower)).count()
        };
        assert_eq!((lower(&Ntc2018), lower(&SampleCode)), (16, 32));
        assert_eq!(lower(&Eurocode::default()), 0);
    }

    #[test]
    fn roofs_on_which_the_code_is_silent_wait_for_the_user() {
        let found = super::automatic_wind_assignments(&box_model(6.0), WindDirection::PositiveX, &Eurocode::default());
        // The four walls have their faces; the roof waits, beside the inner wall and the inner floor.
        assert_eq!((found.sides.into_keys().collect::<Vec<_>>(), found.unassigned), (vec![0, 1, 2, 3], vec![4, 5, 6, 7]));
        assert!(found.refusal.is_some_and(|refusal| refusal.to_string().contains("roof")));
    }

    #[test]
    fn roofs_outside_the_tables_are_listed() {
        // Vault of three planes, gable with a flat part, single pitch turned by 45°, pitches the same way and then one back.
        let vault = roof_model(&[slope(0.0, 6.0, 3.0, 9.0, 0.0, 6.0), slope(3.0, 9.0, 6.0, 10.0, 0.0, 6.0), slope(6.0, 10.0, 12.0, 6.0, 0.0, 6.0)]);
        let mixed = roof_model(&[slope(0.0, 6.0, 6.0, 8.0, 0.0, 6.0), slope(6.0, 8.0, 12.0, 8.0, 0.0, 6.0)]);
        let turned = roof_model(&[vec![[0.0, 0.0, 6.0], [4.0, 4.0, 8.0], [0.0, 8.0, 8.0], [-4.0, 4.0, 6.0]]]);
        let apart = roof_model(&[slope(0.0, 6.0, 5.0, 8.0, 0.0, 6.0), slope(6.0, 6.0, 12.0, 8.0, 0.0, 6.0)]);
        // The same way without a step: a broken roof.
        let broken = roof_model(&[slope(0.0, 6.0, 6.0, 9.0, 0.0, 6.0), slope(6.0, 9.0, 12.0, 10.0, 0.0, 6.0)]);
        for (model, expected) in [(broken, vec![0, 1]), (vault, vec![0, 1, 2]), (mixed, vec![0, 1]), (turned, vec![0]), (apart, vec![0, 1])] {
            let found = automatic_wind_assignments(&model, WindDirection::PositiveX);
            assert_eq!((found.sides.len(), found.unassigned), (0, expected));
        }
    }

    /// Pitches 6 m wide with a slope of 18.435°, up or down along X, 6 m along Y.
    fn row(rises: &[bool]) -> AnalysisModel {
        let pitch = |(index, rises): (usize, &bool)| {
            let (low, high) = if *rises { (6.0, 8.0) } else { (8.0, 6.0) };
            slope(6.0 * index as f64, low, 6.0 * index as f64 + 6.0, high, 0.0, 6.0)
        };
        roof_model(&rises.iter().enumerate().map(pitch).collect::<Vec<_>>())
    }

    #[test]
    fn rows_of_roofs_take_their_stretches_from_the_windward_side() {
        use WindPitchRow::*;
        use WindPitchZone::*;
        let find = |rises: &[bool], direction| -> Vec<(WindPitchZone, f64, WindPitchRow)> {
            let found = automatic_wind_assignments(&row(rises), direction);
            assert!(found.unassigned.is_empty());
            let read = |side: &WindSide| match side {
                WindSide::Pitch(pitch) => (pitch.zone, (pitch.degrees * 1000.0).round() / 1000.0, pitch.row),
                _ => panic!("{side:?}"),
            };
            found.sides.values().map(read).collect()
        };
        const A: f64 = 18.435;
        // Fig. C3.3.18 (b), and (a) with the wind the other way: the last pitch is then the first stretch.
        assert_eq!(find(&[true; 3], WindDirection::PositiveX), [0, 1, 2].map(|stretch| (Windward, A, Sawtooth(stretch))));
        assert_eq!(find(&[true; 3], WindDirection::NegativeX), [2, 1, 0].map(|stretch| (Windward, -A, Sawtooth(stretch))));
        // (c): a pitch, then valleys, and the last pitch alone.
        let gables = [(Windward, A, Gables(0)), (Windward, -A, Gables(1)), (Leeward, -A, Gables(1)), (Windward, -A, Gables(2))];
        assert_eq!(find(&[true, false, true, false], WindDirection::PositiveX), gables);
        // (d).
        let valleys = [(Windward, -A, Valleys(0)), (Leeward, -A, Valleys(0)), (Windward, -A, Valleys(1)), (Leeward, -A, Valleys(1))];
        assert_eq!(find(&[false, true, false, true], WindDirection::PositiveX), valleys);
        // Along the ridges, all of it in the strip of 6 m.
        assert_eq!(find(&[true; 3], WindDirection::PositiveY), [(SingleStrip, A, Alone); 3]);
        assert_eq!(find(&[true, false, true, false], WindDirection::PositiveY), [(DoubleStrip, A, Alone); 4]);
        assert_eq!(find(&[false, true, false, true], WindDirection::PositiveY), [(DoubleStrip, -A, Alone); 4]);
        assert_eq!(find(&[true, false, true], WindDirection::PositiveY), [(DoubleStrip, -A, Alone); 3]);
    }

    #[test]
    fn the_steps_of_a_sawtooth_roof_are_listed() {
        // Two pitches with the step at x = 6 m and the end wall at x = 12 m.
        let wall = |x: f64, foot: f64| vec![[x, 0.0, foot], [x, 6.0, foot], [x, 6.0, 8.0], [x, 0.0, 8.0]];
        let model = roof_model(&[slope(0.0, 6.0, 6.0, 8.0, 0.0, 6.0), slope(6.0, 6.0, 12.0, 8.0, 0.0, 6.0), wall(6.0, 6.0), wall(12.0, 0.0)]);
        for direction in [WindDirection::PositiveX, WindDirection::PositiveY] {
            assert_eq!(automatic_wind_assignments(&model, direction).unassigned, vec![2], "{direction:?}");
        }
    }

    /// Arc over 20 m with the springings at 6 m, 20 m long along Y, in planes of the same development.
    fn vault_model(rise: f64, planes: usize) -> AnalysisModel {
        let radius = (100.0 + rise * rise) / (2.0 * rise);
        let half = 10.0_f64.atan2(radius - rise);
        let at = |index: usize| {
            let angle = -half + 2.0 * half * index as f64 / planes as f64;
            (10.0 + radius * angle.sin(), 6.0 + rise - radius + radius * angle.cos())
        };
        let strip = |index: usize| {
            let ((a, za), (b, zb)) = (at(index), at(index + 1));
            [slope(a, za, b, zb, 0.0, 6.0), slope(a, za, b, zb, 6.0, 20.0)]
        };
        let mut model = roof_model(&(0..planes).flat_map(strip).collect::<Vec<_>>());
        model.project.wind.height = 6.0 + rise;
        model
    }

    #[test]
    fn vaults_take_their_quarters_from_the_windward_side() {
        use WindVaultZone::*;
        let zones = |model: &AnalysisModel, direction| -> Vec<Option<WindVaultZone>> {
            let sides = automatic_wind_assignments(model, direction).sides;
            let read = |shell: usize| match sides.get(&shell)? {
                WindSide::Vault(vault) => {
                    assert!((vault.rise - 5.0).abs() < 1.0e-6 && (vault.span - 20.0).abs() < 1.0e-6);
                    Some(vault.zone)
                }
                side => panic!("{side:?}"),
            };
            (0..model.shells.len()).step_by(2).map(read).collect()
        };
        let mut vault = vault_model(5.0, 8);
        let quarters = [Windward, Windward, Middle, Middle, Middle, Middle, Leeward, Leeward].map(Some);
        assert_eq!(zones(&vault, WindDirection::PositiveX), quarters);
        assert_eq!(zones(&vault, WindDirection::NegativeX), quarters.into_iter().rev().collect::<Vec<_>>());
        // Six planes: the second and the fifth cross the edge of a quarter.
        assert_eq!(zones(&vault_model(5.0, 6), WindDirection::PositiveX), [Some(Windward), None, Some(Middle), Some(Middle), None, Some(Leeward)]);
        // Along the generatrices, and below f/d = 0.05, a flat roof: strip of min(12 / 2, h) = 6 m.
        let flat = |shell: usize| if shell.is_multiple_of(2) { WindSide::RoofWindward } else { WindSide::Roof };
        assert_eq!(automatic_wind_assignments(&vault, WindDirection::PositiveY).sides, (0..16).map(|shell| (shell, flat(shell))).collect());
        let low = automatic_wind_assignments(&vault_model(0.9, 8), WindDirection::PositiveX);
        assert_eq!(
            [0, 2, 6, 8, 15].map(|shell| low.sides.get(&shell).copied()),
            [Some(WindSide::RoofWindward), Some(WindSide::RoofWindward), Some(WindSide::Roof), Some(WindSide::Roof), Some(WindSide::Roof)]
        );
        // f/d = 0.25, h/d = 0.3: A between 0.4 on the ground and -0.75 or 0.133333, B -0.95, C -0.4; Ce at 8.5 m is
        // 0.04 ln 85 (7 + ln 85) = 2.033428, by 391.199 Pa.
        let sides = automatic_wind_assignments(&vault, WindDirection::PositiveX).sides;
        assert_eq!(add_wind_cases(&mut vault, &sides, &Ntc2018).expect("vault").0, vec![2, 3]);
        for (case, shell, expected) in [(2, 0, -0.29), (3, 0, 0.24), (2, 4, -0.95), (3, 14, -0.4)] {
            let load = vault.surface_loads.iter().find(|load| (load.case, load.shell) == (case, shell)).expect("load");
            assert!((load.pressure - 391.199 * 2.033_428 * expected).abs() < 0.01, "{case} {shell}: {}", load.pressure);
        }
    }

    #[test]
    fn a_mansard_and_an_oblique_vault_are_listed() {
        let mansard = [
            slope(0.0, 6.0, 1.0, 8.0, 0.0, 6.0),
            slope(1.0, 8.0, 4.0, 9.0, 0.0, 6.0),
            slope(4.0, 9.0, 7.0, 8.0, 0.0, 6.0),
            slope(7.0, 8.0, 8.0, 6.0, 0.0, 6.0),
        ];
        let mut oblique = vault_model(5.0, 8);
        for node in &mut oblique.nodes {
            let at = node.position;
            node.position = V3::new(0.8 * at.x - 0.6 * at.y, 0.6 * at.x + 0.8 * at.y, at.z);
        }
        for model in [roof_model(&mansard), oblique] {
            assert!(automatic_wind_assignments(&model, WindDirection::PositiveX).sides.is_empty());
        }
    }

    /// Roof over a circle of 20 m with the edge at 6 m, in rings of the given distance from the axis and height above the edge; the
    /// last one is the crown.
    fn ring_roof(meridians: usize, rings: &[(f64, f64)]) -> AnalysisModel {
        let at = |(distance, height): (f64, f64), index: usize| {
            let (sin, cos) = (std::f64::consts::TAU * index as f64 / meridians as f64).sin_cos();
            [distance * cos, distance * sin, 6.0 + height]
        };
        let ring = |pair: &[(f64, f64)]| -> Vec<Vec<[f64; 3]>> {
            let facet = |index: usize| match pair[1].0 {
                0.0 => vec![at(pair[0], index), at(pair[0], index + 1), at(pair[1], index)],
                _ => vec![at(pair[0], index), at(pair[0], index + 1), at(pair[1], index + 1), at(pair[1], index)],
            };
            (0..meridians).map(facet).collect()
        };
        let mut model = roof_model(&rings.windows(2).flat_map(ring).collect::<Vec<_>>());
        model.project.wind.height = 6.0 + rings[rings.len() - 1].1;
        model
    }

    /// Rise 5 m: radius 12.5 m, 53.130° from the axis to the edge, in six rings.
    fn dome_model(meridians: usize) -> AnalysisModel {
        let ring = |index: usize| {
            let (sin, cos) = (0.8_f64.asin() * (6 - index) as f64 / 6.0).sin_cos();
            (12.5 * sin, 12.5 * cos - 7.5)
        };
        ring_roof(meridians, &(0..=6).map(ring).collect::<Vec<_>>())
    }

    #[test]
    fn domes_go_by_their_development_along_the_wind() {
        let mut dome = dome_model(24);
        let found = automatic_wind_assignments(&dome, WindDirection::NegativeX);
        assert_eq!((found.sides.len(), found.unassigned.len()), (144, 0));
        let place = |shell: usize| {
            let WindSide::Dome(dome) = found.sides[&shell] else { panic!("{:?}", found.sides[&shell]) };
            assert!((dome.rise - 5.0).abs() < 1.0e-6 && (dome.diameter - 20.0).abs() < 1.0e-6);
            dome.place
        };
        // First facet: 48.458° from the axis, 7.5° from the wind: asin(sin 48.458° cos 7.5°) / 53.130° = 0.90171.
        for (shell, expected) in [(0, -0.901_713), (23, -0.901_713), (11, 0.901_713), (12, 0.901_713)] {
            assert!((place(shell) - expected).abs() < 1.0e-5, "{shell}: {}", place(shell));
        }
        assert!((place(5) + place(6)).abs() < 1.0e-9 && place(5) < 0.0);
        let (cases, loads) = add_wind_cases(&mut dome, &found.sides, &Ntc2018).expect("dome");
        assert_eq!((cases, loads.unloaded), (vec![2], vec![]));
        // f/d = 0.25, h/d = 0.3: A = -0.422222 - 1.097778 · 0.05 / 0.75 = -0.495407, B = -0.65 - 0.55 · 0.6 = -0.98, C = -0.3;
        // Ce at 8.5 m 2.033428.
        for (shell, expected) in [(0, -0.98 + 0.901_713 * 0.484_593), (11, -0.98 + 0.901_713 * 0.68)] {
            let load = dome.surface_loads.iter().find(|load| load.shell == shell).expect("load");
            assert!((load.pressure - 391.199 * 2.033_428 * expected).abs() < 0.02, "{shell}: {}", load.pressure);
        }
    }

    #[test]
    fn openings_in_a_dome_take_its_least_and_greatest_pressure() {
        let mut dome = dome_model(24);
        let face = WindFace { area: 100.0, openings: 2.0 };
        let roof = WindFace { openings: 25.0, ..face };
        dome.project.wind.openings = Some(WindOpenings { negative_x: face, positive_x: face, negative_y: face, positive_y: face, roof });
        dome.project.wind.direction = WindDirection::NegativeX;
        let found = automatic_wind_assignments(&dome, WindDirection::NegativeX);
        let (cases, loads) = add_wind_cases(&mut dome, &found.sides, &Ntc2018).expect("dome");
        assert!(cases.len() == 2 && loads.internal_pressure);
        // Of the coefficients of the shells the least is the nearest to the crown, at 0.014361, the greatest at 0.901713 leeward:
        // both read at 8.5 m as the outer ones, Ce 2.033428.
        for (case, internal) in cases.into_iter().zip([-0.973_041, -0.366_835]) {
            let load = dome.surface_loads.iter().find(|load| (load.case, load.shell) == (case, 0)).expect("load");
            let expected = 391.199 * 2.033_428 * (-0.98 + 0.901_713 * 0.484_593 - 0.9 * internal);
            assert!((load.pressure - expected).abs() < 0.02, "{} {expected}", load.pressure);
        }
    }

    #[test]
    fn cones_and_octagonal_domes_are_listed() {
        for model in [ring_roof(24, &[(10.0, 0.0), (0.0, 5.0)]), dome_model(8)] {
            assert!(automatic_wind_assignments(&model, WindDirection::PositiveX).sides.is_empty());
        }
    }

    #[test]
    fn roofs_without_coefficients_are_named() {
        let named = |mut model: AnalysisModel| {
            let sides = automatic_wind_assignments(&model, WindDirection::PositiveX).sides;
            let loads = add_wind_cases(&mut model, &sides, &Ntc2018).expect("cases").1;
            assert!(loads.issues.iter().all(|issue| issue.shells == loads.unloaded));
            (loads.issues.iter().map(|issue| issue.shape).collect::<Vec<_>>(), loads.notes())
        };
        let cone = |sides| ring_roof(sides, &[(10.0, 0.0), (5.0, 2.5), (0.0, 5.0)]);
        let cut = |sides| ring_roof(sides, &[(10.0, 0.0), (6.0, 4.0), (0.0, 4.0)]);
        for (model, shape) in [
            (cone(24), UncoveredRoof::Cone),
            (cone(6), UncoveredRoof::Cone),
            (dome_model(8), UncoveredRoof::PolygonalDome),
            (cut(24), UncoveredRoof::LevelTop),
            (cut(8), UncoveredRoof::LevelTop),
        ] {
            assert_eq!(named(model).0, [shape]);
        }
        // Said once, by name and not again among the others.
        let notes = named(cone(6)).1;
        assert_eq!(
            notes.last().map(String::as_str),
            Some("Vento: cono o piramide senza coefficienti, gusci senza carico: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12")
        );
        assert_eq!(notes.iter().filter(|note| note.contains("senza carico")).count(), 1);
        // A dome has its load; a mansard, on four corners, is only listed.
        assert_eq!(named(dome_model(24)).0, []);
        let mansard = roof_model(&[slope(0.0, 6.0, 3.0, 9.0, 0.0, 6.0), slope(3.0, 9.0, 6.0, 10.0, 0.0, 6.0), slope(6.0, 10.0, 12.0, 6.0, 0.0, 6.0)]);
        assert_eq!(named(mansard).0, []);
    }

    /// Tower of 10 m in diameter and 20 m high, `facets` around and two walls in height: the lower ones come first.
    fn round_model(facets: usize) -> AnalysisModel {
        let at = |index: usize| {
            let (sin, cos) = (std::f64::consts::TAU * index as f64 / facets as f64).sin_cos();
            [5.0 * cos, 5.0 * sin]
        };
        let wall = |index: usize, foot: f64| {
            let ([ax, ay], [bx, by]) = (at(index), at(index + 1));
            vec![[ax, ay, foot], [bx, by, foot], [bx, by, foot + 10.0], [ax, ay, foot + 10.0]]
        };
        let mut model = roof_model(
            &[0.0, 10.0].into_iter().flat_map(|foot| (0..facets).map(move |index| (index, foot))).map(|(index, foot)| wall(index, foot)).collect::<Vec<_>>(),
        );
        model.project.wind.height = 20.0;
        model
    }

    #[test]
    fn walls_on_a_circle_go_by_their_angle() {
        let mut model = round_model(24);
        let found = automatic_wind_assignments(&model, WindDirection::NegativeX);
        assert!(found.unassigned.is_empty());
        // Facets of 15° from the point that faces the wind.
        for (shell, degrees, lower) in [(0, 7.5, true), (5, 82.5, true), (23, 7.5, true), (24, 7.5, false), (35, 172.5, false)] {
            let WindSide::Round(round) = found.sides[&shell] else { panic!("{:?}", found.sides[&shell]) };
            assert!((round.degrees - degrees).abs() < 1.0e-6 && (round.diameter - 10.0).abs() < 1.0e-6 && round.lower == lower, "{shell}: {round:?}");
        }
        let (cases, loads) = add_wind_cases(&mut model, &found.sides, &Ntc2018).expect("tower");
        assert_eq!((cases, loads.unloaded), (vec![2], vec![]));
        // Re = 10 · √(391.199 · 2.137751 / 0.625) / 15·10⁻⁶ = 2.4·10⁷: 1 - 2.5 sin² 9° = 0.938821; Ce 2.606415 above 10 m.
        for (shell, exposure) in [(0, 2.137_751), (24, 2.606_415)] {
            let load = model.surface_loads.iter().find(|load| load.shell == shell).expect("load");
            assert!((load.pressure - 391.199 * exposure * 0.938_821).abs() < 0.01, "{}", load.pressure);
            assert!(load.direction.expect("direction").x < -0.9);
        }
        // The resultant goes with the wind.
        let force = model.surface_loads.iter().fold(V3::ZERO, |sum, load| sum + load.direction.expect("direction") * load.pressure);
        assert!(force.x < -100.0 && force.y.abs() < 1.0e-6);
        // Openings all round are uniform; most of them on one side give 0.90 of the coefficient at its angle, here 0°.
        let face = WindFace { area: 100.0, openings: 2.0 };
        let even = WindOpenings { negative_x: face, positive_x: face, negative_y: face, positive_y: face, roof: face };
        model.project.wind.openings = Some(even);
        assert_eq!(add_wind_cases(&mut model, &found.sides, &Ntc2018).expect("porous").0.len(), 2);
        model.project.wind.openings = Some(WindOpenings { positive_x: WindFace { openings: 25.0, ..face }, ..even });
        model.project.wind.direction = WindDirection::NegativeX;
        let cases = add_wind_cases(&mut model, &found.sides, &Ntc2018).expect("dominant").0;
        assert_eq!(cases.len(), 1);
        // The internal pressure is read at the top, 20 m.
        for (shell, exposure) in [(0, 2.137_751), (24, 2.606_415)] {
            let load = model.surface_loads.iter().find(|load| (load.case, load.shell) == (cases[0], shell)).expect("load");
            let expected = 391.199 * (exposure * 0.938_821 - 2.606_415 * 0.9);
            assert!((load.pressure - expected).abs() < 0.01, "{}", load.pressure);
        }
        // Without the height the walls wait; an octagon is no circle.
        model.project.wind.height = 0.0;
        assert_eq!(automatic_wind_assignments(&model, WindDirection::PositiveX).unassigned.len(), 48);
        let octagon = automatic_wind_assignments(&round_model(8), WindDirection::PositiveX);
        assert!(octagon.sides.values().all(|side| !matches!(side, WindSide::Round(_))) && octagon.unassigned.is_empty());
    }

    #[test]
    fn canopies_are_recognised_and_loaded() {
        use WindCanopyZone::*;
        let canopy = |shells: &[Vec<[f64; 3]>]| {
            let mut model = roof_model(shells);
            model.project.wind.canopy_blockage = Some(0.0);
            model
        };
        let find = |model: &AnalysisModel, direction| -> Vec<Option<(WindCanopyZone, f64, Option<u32>)>> {
            let sides = automatic_wind_assignments(model, direction).sides;
            let read = |shell: usize| match sides.get(&shell) {
                Some(WindSide::Canopy(canopy)) => Some((canopy.zone, (canopy.degrees * 1000.0).round() / 1000.0, canopy.place)),
                None => None,
                side => panic!("{side:?}"),
            };
            (0..model.shells.len()).map(read).collect()
        };
        // One pitch of slope 2 on 12, 9.462°, cut at the middle; the wall below has no table.
        let below = vec![[0.0, 0.0, 0.0], [0.0, 6.0, 0.0], [0.0, 6.0, 6.0], [0.0, 0.0, 6.0]];
        let mut single = canopy(&[slope(0.0, 6.0, 6.0, 7.0, 0.0, 6.0), slope(6.0, 7.0, 12.0, 8.0, 0.0, 6.0), below]);
        assert_eq!(find(&single, WindDirection::PositiveX), [Some((SingleWindwardHalf, 9.462, None)), Some((SingleLeewardHalf, 9.462, None)), None]);
        assert_eq!(find(&single, WindDirection::NegativeX), [Some((SingleLeewardHalf, 9.462, None)), Some((SingleWindwardHalf, 9.462, None)), None]);
        // Along the ridge both shells cross the middle, at y = 3 m.
        assert_eq!(find(&single, WindDirection::PositiveY), [None; 3]);
        // A flat one, and one of 35°, outside the tables.
        let flat = canopy(&[slope(0.0, 6.0, 6.0, 6.0, 0.0, 6.0), slope(6.0, 6.0, 12.0, 6.0, 0.0, 6.0)]);
        assert_eq!(find(&flat, WindDirection::PositiveX), [Some((SingleWindwardHalf, 0.0, None)), Some((SingleLeewardHalf, 0.0, None))]);
        assert_eq!(find(&canopy(&[slope(0.0, 0.0, 5.0, 3.6, 0.0, 6.0)]), WindDirection::PositiveX), [None]);
        // Ridge and valley; then three valleys, numbered from the nearer end; sawtooth canopies have no table.
        let couple = |rises: &[bool]| {
            let mut model = row(rises);
            model.project.wind.canopy_blockage = Some(0.0);
            find(&model, WindDirection::PositiveX)
        };
        assert_eq!(couple(&[true, false]), [Some((DoubleWindward, 18.435, None)), Some((DoubleLeeward, 18.435, None))]);
        assert_eq!(couple(&[false, true]), [Some((DoubleWindward, -18.435, None)), Some((DoubleLeeward, -18.435, None))]);
        let places: Vec<_> = couple(&[false, true, false, true, false, true]).into_iter().map(|side| side.and_then(|side| side.2)).collect();
        assert_eq!(places, [1, 1, 2, 2, 1, 1].map(Some));
        assert_eq!(couple(&[true, false, true, false]).iter().flatten().filter(|side| side.2.is_none()).count(), 4);
        assert_eq!(couple(&[true, true]), [None, None]);

        // Free canopy, 8 m: q = 780.469 Pa; cF = -0.5 - 1.3 · 9.462 / 30 = -0.910031 and 0.2 + 9.462 / 30 = 0.515408, doubled on
        // the windward half: the resultant is q cF on the whole pitch, a quarter of the depth from the edge.
        let sides = automatic_wind_assignments(&single, WindDirection::PositiveX).sides;
        let (cases, loads) = add_wind_cases(&mut single, &sides, &Ntc2018).expect("canopy");
        assert_eq!((cases, loads), (vec![2, 3], WindLoads { unloaded: vec![2], internal_pressure: true, issues: vec![] }));
        let pressures: Vec<(usize, f64)> = single.surface_loads.iter().filter(|load| load.case >= 2).map(|load| (load.shell, load.pressure)).collect();
        for ((shell, found), expected) in pressures.iter().zip([-0.910_031, 0.515_408]) {
            assert!(*shell == 0 && (found - 780.469 * 2.0 * expected).abs() < 0.02, "{found}");
        }
        assert_eq!(pressures.len(), 2);
        // Two pitches: each sign on both, on one and on the other.
        let mut double = row(&[true, false]);
        double.project.wind.canopy_blockage = Some(0.0);
        let sides = automatic_wind_assignments(&double, WindDirection::PositiveX).sides;
        assert_eq!(add_wind_cases(&mut double, &sides, &Ntc2018).expect("canopy").0.len(), 6);
    }

    #[test]
    fn each_state_of_the_wind_has_its_case() {
        let mut model = roof_model(&[slope(0.0, 6.0, 6.0, 8.0, 0.0, 20.0), slope(6.0, 8.0, 12.0, 6.0, 0.0, 20.0)]);
        let sides = automatic_wind_assignments(&model, WindDirection::PositiveX).sides;
        let (cases, loads) = add_wind_cases(&mut model, &sides, &Ntc2018).expect("external pressure alone");
        assert_eq!((cases, &loads), (vec![2, 3], &WindLoads::default()));
        // The coefficients are the global ones: the loading and the validation say that the cladding needs the local ones.
        let said = |model: &AnalysisModel| crate::validate_model(model).issues.iter().filter(|issue| issue.message == cladding_note()).count();
        assert_eq!((loads.notes().len(), &loads.notes()[0]), (2, &cladding_note()));
        assert!(cladding_note().contains("cpe,1"));
        let bare = WindLoads { unloaded: vec![0, 4], internal_pressure: true, issues: vec![] };
        assert_eq!(bare.notes()[1], "Vento: gusci senza carico: 1, 5");
        assert_eq!((said(&roof_model(&[slope(0.0, 6.0, 6.0, 8.0, 0.0, 20.0)])), said(&model)), (0, 1));
        let face = WindFace { area: 100.0, openings: 2.0 };
        model.project.wind.openings = Some(WindOpenings { negative_x: face, positive_x: face, negative_y: face, positive_y: face, roof: face });
        let (cases, loads) = add_wind_cases(&mut model, &sides, &Ntc2018).expect("with the internal pressure");
        assert_eq!((cases, loads.internal_pressure), (vec![4, 5, 6, 7], true));
        assert_eq!(model.exclusive_cases, (2..8).map(|case| (case, WIND_GROUP.to_string())).collect());
        // Class III at 8 m: ce = 0.2² ln 80 (7 + ln 80) = 1.995070; q = 391.199 · 1.995070 = 780.469 Pa. At 18.435° the windward pitch has
        // -1 + 33.435 / 75 = -0.554200 and 18.435 / 75 = 0.245800, the leeward one -0.6 + 3.435 / 100 = -0.565651.
        let pressures = |shell: usize| {
            let loads = model.surface_loads.iter().filter(|load| load.shell == shell && load.case >= 4);
            loads.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), load| (low.min(load.pressure), high.max(load.pressure)))
        };
        for (shell, low, high) in [(0, -0.554_200 - 0.2, 0.245_800 + 0.3), (1, -0.565_651 - 0.2, -0.565_651 + 0.3)] {
            let found = pressures(shell);
            assert!((found.0 - 780.469 * low).abs() < 0.01 && (found.1 - 780.469 * high).abs() < 0.01, "shell {shell}: {found:?}");
        }
        // Without a roof the sign of the roof makes no state of its own.
        let mut walls = wall_model();
        walls.project.wind = WindInput { height: 3.0, width: 1.0, depth: 5.0, ..Default::default() };
        let sides = automatic_wind_assignments(&walls, WindDirection::PositiveX).sides;
        assert_eq!(add_wind_cases(&mut walls, &sides, &Ntc2018).expect("walls").0, vec![2]);
    }
}
