// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cylindrical vaults, domes and walls on a circular plan under the wind.

use crate::wind::{COS_FIVE_DEGREES, FIVE_DEGREES, FLAT, RoofRule, TOLERANCE, centre, extent, outward_normal, strips};
use crate::{AnalysisModel, V3, WindDome, WindRound, WindSide, WindVault, WindVaultZone};
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// Nodes farther than this share of the rise from the circle, or from the sphere, make another roof, as a mansard.
const VAULT_TOLERANCE: f64 = 0.02;
/// Fewer planes than the four zones of the vault cannot follow them.
const LEAST_VAULT_PLANES: usize = 4;
/// A plan is circular, and not a polygon, from sixteen sides.
const WIDEST_FACET: f64 = PI / 8.0;

fn flat(point: V3) -> V3 {
    V3::new(point.x, point.y, 0.0)
}

/// Roofs that have no coefficients of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UncoveredRoof {
    /// A pyramid on five sides or more too.
    Cone,
    /// Fewer than sixteen sides.
    PolygonalDome,
    /// Dome or cone with a level top.
    LevelTop,
}

/// Shells of one kind open to the outside, with their outward normal: roofs or vertical walls.
fn outer(model: &AnalysisModel, normals: &[Option<V3>], roof: bool) -> Vec<(usize, V3)> {
    (0..normals.len())
        .filter(|index| normals[*index].is_some_and(|normal| (normal.z.abs() > TOLERANCE) == roof))
        .filter_map(|index| Some((index, outward_normal(model, normals, index)?)))
        .collect()
}

/// Axis and radius of the circle in plan through all the points, with no two neighbours farther than `gap` around it.
fn plan_circle(points: &[V3], gap: f64) -> Option<(V3, f64)> {
    // Circle through a point, the farthest from it, and the farthest from the line of the two.
    let a = *points.first()?;
    let farthest = |distance: &dyn Fn(&V3) -> f64| points.iter().copied().max_by(|p, q| distance(p).total_cmp(&distance(q)));
    let b = farthest(&|point| (*point - a).len())? - a;
    let c = farthest(&|point| b.cross(*point - a).len())? - a;
    let twice = 2.0 * (b.x * c.y - b.y * c.x);
    if twice.abs() <= TOLERANCE {
        return None;
    }
    let (b2, c2) = (b.dot(b), c.dot(c));
    let axis = a + V3::new((c.y * b2 - b.y * c2) / twice, (b.x * c2 - c.x * b2) / twice, 0.0);
    let radius = (a - axis).len();
    let mut angles: Vec<f64> = points.iter().map(|point| (point.y - axis.y).atan2(point.x - axis.x)).collect();
    angles.sort_by(f64::total_cmp);
    let widest = angles.windows(2).map(|pair| pair[1] - pair[0]).fold(angles[0] + 2.0 * PI - angles[angles.len() - 1], f64::max);
    let round = points.iter().all(|point| ((*point - axis).len() - radius).abs() <= 0.01 * radius);
    (round && widest <= gap).then_some((axis, radius))
}

/// Corners of a level edge, without the nodes along its sides.
fn corners(edge: &[V3]) -> Vec<V3> {
    let middle = edge.iter().fold(V3::ZERO, |sum, point| sum + *point) * (1.0 / edge.len().max(1) as f64);
    let angle = |point: &V3| (point.y - middle.y).atan2(point.x - middle.x);
    let mut around = edge.to_vec();
    around.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
    around.dedup_by(|a, b| (*a - *b).len() <= TOLERANCE);
    let count = around.len();
    let turns = |index: usize| {
        let (before, after) = (around[index] - around[(index + count - 1) % count], around[(index + 1) % count] - around[index]);
        before.cross(after).len() > 1.0e-3 * before.len() * after.len()
    };
    (0..count).filter(|index| turns(*index)).map(|index| around[index]).collect()
}

/// The shape of a convex roof on a level edge with five corners or more on a circle, which has no coefficients of its own.
pub(crate) fn roof_shape(model: &AnalysisModel, normals: &[Option<V3>]) -> Option<UncoveredRoof> {
    let roofs = outer(model, normals, true);
    let points: Vec<V3> = roofs.iter().flat_map(|(shell, _)| &model.shells[*shell].nodes).map(|node| model.nodes[*node].position).collect();
    let top = points.iter().copied().max_by(|a, b| a.z.total_cmp(&b.z))?;
    let springing = points.iter().map(|point| point.z).fold(f64::INFINITY, f64::min);
    let height = top.z - springing;
    if height <= TOLERANCE {
        return None;
    }
    let edge: Vec<V3> = points.iter().filter(|point| point.z - springing <= 0.01 * height).map(|point| flat(*point)).collect();
    let corners = corners(&edge);
    let (axis, half) = plan_circle(&corners, 1.01 * 2.0 * PI / 5.0)?;
    let above = |shell: usize, normal: V3, point: V3| normal.dot(point - centre(model, shell));
    let tolerance = VAULT_TOLERANCE * height;
    if roofs.iter().any(|(shell, normal)| points.iter().any(|point| above(*shell, *normal, *point) > tolerance)) {
        return None;
    }
    let (level, sloping): (Vec<_>, Vec<_>) = roofs.iter().partition(|(_, normal)| normal.z >= 1.0 - TOLERANCE);
    let reach = level.iter().flat_map(|(shell, _)| &model.shells[*shell].nodes).map(|node| (flat(model.nodes[*node].position) - axis).len());
    match () {
        // A small level cap only closes the mesh.
        _ if reach.fold(0.0, f64::max) > 0.1 * half => Some(UncoveredRoof::LevelTop),
        _ if sloping.iter().all(|(shell, normal)| above(*shell, *normal, top).abs() <= tolerance) => Some(UncoveredRoof::Cone),
        _ if plan_circle(&corners, 1.01 * WIDEST_FACET).is_none() => Some(UncoveredRoof::PolygonalDome),
        _ => None,
    }
}

/// The sides of a roof that is one spherical dome, up to a hemisphere, with a level edge of at least sixteen sides; `None` for
/// every other roof. Each shell goes by the place of its centre.
pub(crate) fn dome_sides(model: &AnalysisModel, normals: &[Option<V3>], wind: V3, flattest: f64) -> Option<BTreeMap<usize, WindSide>> {
    let shells: Vec<usize> = outer(model, normals, true).into_iter().map(|(shell, _)| shell).collect();
    let points: Vec<V3> = shells.iter().flat_map(|shell| &model.shells[*shell].nodes).map(|node| model.nodes[*node].position).collect();
    let top = points.iter().copied().max_by(|a, b| a.z.total_cmp(&b.z))?;
    let springing = points.iter().map(|point| point.z).fold(f64::INFINITY, f64::min);
    let height = top.z - springing;
    let edge: Vec<V3> = points.iter().filter(|point| point.z - springing <= 0.01 * height).map(|point| flat(*point)).collect();
    let (axis, half) = plan_circle(&edge, 1.01 * WIDEST_FACET)?;
    if height <= flattest * half / 2.0 {
        return None;
    }
    // Sphere through the edge and the highest node.
    let below = ((flat(top) - axis).len().powi(2) + height.powi(2) - half.powi(2)) / (2.0 * height);
    let radius = half.hypot(below);
    let rise = radius + below;
    let middle = axis + V3::new(0.0, 0.0, springing + below);
    let off = |point: V3| ((point - middle).len() - radius).abs();
    // The planes of a cone have their nodes on a sphere, but not their centres.
    let sphere = points.iter().all(|point| off(*point) <= VAULT_TOLERANCE * rise) && shells.iter().all(|shell| off(centre(model, *shell)) <= 0.1 * rise);
    if !sphere || below > VAULT_TOLERANCE * rise {
        return None;
    }
    let widest = (half / radius).asin();
    let side = |shell: usize| {
        let along = (centre(model, shell) - middle).normalized().dot(wind).asin();
        WindSide::Dome(WindDome { place: (along / widest).clamp(-1.0, 1.0), rise, diameter: 2.0 * half })
    };
    Some(shells.into_iter().map(|shell| (shell, side(shell))).collect())
}

/// The sides of a roof that is one cylindrical vault with level springings, `None` for every other roof. The code gives the zones along its
/// development: a shell across their edge has no side, and the whole vault has none when it is oblique to the wind.
pub(crate) fn vault_sides(model: &AnalysisModel, normals: &[Option<V3>], wind: V3, rule: &RoofRule) -> Option<BTreeMap<usize, WindSide>> {
    let roofs = outer(model, normals, true);
    let steepest = roofs.iter().map(|(_, normal)| flat(*normal)).max_by(|a, b| a.len().total_cmp(&b.len()))?;
    if steepest.len() <= rule.flat {
        return None;
    }
    let axis = steepest.normalized();
    let generatrix = V3::new(-axis.y, axis.x, 0.0);
    if roofs.iter().any(|(_, normal)| normal.dot(generatrix).abs() > VAULT_TOLERANCE) {
        return None;
    }
    let section = |shell: usize| model.shells[shell].nodes.iter().map(|node| model.nodes[*node].position).map(|at| (at.dot(axis), at.z)).collect::<Vec<_>>();
    let mut points: Vec<(f64, f64)> = roofs.iter().flat_map(|(shell, _)| section(*shell)).collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    let ((first, springing), (last, other)) = (*points.first()?, *points.last()?);
    let (half, middle) = ((last - first) / 2.0, (first + last) / 2.0);
    let top = points.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let height = top.1 - springing;
    if height <= TOLERANCE {
        return None;
    }
    // Circle through the springings and the highest node.
    let below = ((top.0 - middle).powi(2) + height.powi(2) - half.powi(2)) / (2.0 * height);
    let radius = half.hypot(below);
    let rise = radius + below;
    let tolerance = VAULT_TOLERANCE * rise;
    let on_circle = points.iter().all(|(along, z)| ((along - middle).hypot(z - springing - below) - radius).abs() <= tolerance);
    let mut planes = points.iter().map(|point| point.0).collect::<Vec<_>>();
    planes.dedup_by(|a, b| (*a - *b).abs() <= TOLERANCE);
    // Every stretch between two rows of nodes has its roof.
    let covered = planes.windows(2).all(|pair| {
        let at = (pair[0] + pair[1]) / 2.0;
        roofs.iter().map(|(shell, _)| extent(model, *shell, axis)).any(|(low, high)| low < at && at < high)
    });
    if !on_circle || !covered || (other - springing).abs() > tolerance || below > tolerance || planes.len() <= LEAST_VAULT_PLANES {
        return None;
    }

    let shells: Vec<usize> = roofs.iter().map(|(shell, _)| *shell).collect();
    let towards = axis.dot(wind);
    let along = towards.abs() <= FIVE_DEGREES;
    if !along && towards.abs() < COS_FIVE_DEGREES {
        return Some(BTreeMap::new());
    }
    let span = 2.0 * half;
    if along && !rule.given.vault_along_as_flat {
        return Some(BTreeMap::new());
    }
    if along || rise <= rule.given.flattest_vault * span {
        return Some(strips(model, &shells, wind, rule.given.windward_strip, FLAT));
    }
    let [windward, middle_zone] = rule.given.vault_zones;
    // Share of the development from the windward springing.
    let foot = (-below).atan2(half);
    let share = |(along, z): (f64, f64)| {
        let angle = (z - springing - below).atan2((middle - along) * towards.signum());
        (angle - foot) / (PI - 2.0 * foot)
    };
    let zone = |shell: usize| {
        let (low, high) = section(shell).into_iter().map(share).fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| (low.min(at), high.max(at)));
        let within = |from: f64, to: f64| low >= from - 1.0e-3 && high <= to + 1.0e-3;
        match () {
            _ if within(0.0, windward) => Some(WindVaultZone::Windward),
            _ if within(windward, middle_zone) => Some(WindVaultZone::Middle),
            _ if within(middle_zone, 1.0) => Some(WindVaultZone::Leeward),
            _ => None,
        }
    };
    Some(shells.into_iter().filter_map(|shell| Some((shell, WindSide::Vault(WindVault { zone: zone(shell)?, rise, span })))).collect())
}

/// The outer walls of a circular plan, each with its side, or without when the height of the building, or that of the lower zone
/// in diameters, is not given or the wall is free on both faces with its normal inwards. `None` for the other plans.
pub(crate) fn round_sides(model: &AnalysisModel, normals: &[Option<V3>], wind: V3, lower_zone: Option<f64>) -> Option<BTreeMap<usize, Option<WindSide>>> {
    let walls = outer(model, normals, false);
    let plan = |shell: usize| model.shells[shell].nodes.iter().map(|node| flat(model.nodes[*node].position)).collect::<Vec<_>>();
    let points: Vec<V3> = walls.iter().flat_map(|(shell, _)| plan(*shell)).collect();
    let (axis, radius) = plan_circle(&points, PI / 2.0)?;
    let narrow = |shell: usize| {
        let nodes = plan(shell);
        let widest = nodes.iter().flat_map(|p| nodes.iter().map(move |q| (*p - *q).len())).fold(0.0, f64::max);
        widest <= 2.0 * radius * (WIDEST_FACET / 2.0).sin() * 1.01
    };
    if !walls.iter().all(|(shell, _)| narrow(*shell)) {
        return None;
    }

    let diameter = 2.0 * radius;
    let height = model.project.wind.height;
    let top = model.nodes.iter().map(|node| node.position.z).fold(f64::NEG_INFINITY, f64::max);
    let up = V3::new(0.0, 0.0, 1.0);
    let side = |shell: usize, outward: V3| {
        let zone = lower_zone? * diameter;
        let radial = (flat(centre(model, shell)) - axis).normalized();
        if height.is_nan() || height <= 0.0 || radial.dot(outward) <= 0.0 {
            return None;
        }
        let degrees = (-radial.dot(wind)).clamp(-1.0, 1.0).acos().to_degrees();
        let lower = extent(model, shell, up).1 - (top - height) <= zone + TOLERANCE;
        Some(WindSide::Round(WindRound { degrees, diameter, lower }))
    };
    Some(walls.into_iter().map(|(shell, outward)| (shell, side(shell, outward))).collect())
}
