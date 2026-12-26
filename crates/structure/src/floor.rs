// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! One-way floor-load distribution onto real supporting members in SI units.

use crate::{AnalysisError, AnalysisModel, EntityKind, MemberLoad, MemberLoadPoint, V3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FloorSpanDirection {
    #[default]
    X,
    Y,
    Isotropic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloorRecord {
    pub master: usize,
    pub nodes: Vec<usize>,
    pub load_case: usize,
    pub pressure: f64,
    pub span_direction: FloorSpanDirection,
    pub rotation: f64,
}

fn invalid_floor(master: usize) -> AnalysisError {
    AnalysisError::InvalidProperties { entity: EntityKind::Node, index: master }
}

fn generated_loads(model: &AnalysisModel, floor: &FloorRecord) -> Result<Vec<MemberLoad>, AnalysisError> {
    if floor.span_direction == FloorSpanDirection::Isotropic {
        return generated_isotropic_loads(model, floor);
    }
    if floor.master >= model.nodes.len()
        || floor.load_case >= model.load_cases.len()
        || !floor.pressure.is_finite()
        || !floor.rotation.is_finite()
        || floor.nodes.len() != 4
    {
        return Err(invalid_floor(floor.master));
    }
    let unique: BTreeSet<_> = floor.nodes.iter().copied().collect();
    if unique.len() != 4 || unique.iter().any(|index| *index >= model.nodes.len()) {
        return Err(invalid_floor(floor.master));
    }
    let cosine = floor.rotation.cos();
    let sine = floor.rotation.sin();
    let local = |point: V3| V3::new(cosine * point.x + sine * point.y, -sine * point.x + cosine * point.y, point.z);
    let positions: Vec<_> = floor.nodes.iter().map(|index| local(model.nodes[*index].position)).collect();
    let tolerance = 1.0e-7;
    let min_x = positions.iter().map(|point| point.x).fold(f64::INFINITY, f64::min);
    let max_x = positions.iter().map(|point| point.x).fold(f64::NEG_INFINITY, f64::max);
    let min_y = positions.iter().map(|point| point.y).fold(f64::INFINITY, f64::min);
    let max_y = positions.iter().map(|point| point.y).fold(f64::NEG_INFINITY, f64::max);
    let min_z = positions.iter().map(|point| point.z).fold(f64::INFINITY, f64::min);
    let max_z = positions.iter().map(|point| point.z).fold(f64::NEG_INFINITY, f64::max);
    let width = max_x - min_x;
    let depth = max_y - min_y;
    if !width.is_finite() || !depth.is_finite() || width <= tolerance || depth <= tolerance || max_z - min_z > tolerance {
        return Err(invalid_floor(floor.master));
    }
    let on = |value: f64, target: f64| (value - target).abs() <= tolerance;
    let mut area_twice = 0.0;
    let mut convex_sign = 0.0;
    for index in 0..4 {
        let next = (index + 1) % 4;
        let following = (index + 2) % 4;
        let a = positions[index];
        let b = positions[next];
        let c = positions[following];
        area_twice += a.x * b.y - b.x * a.y;
        let cross = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
        if cross.abs() > tolerance {
            if convex_sign != 0.0 && cross.signum() != convex_sign {
                return Err(invalid_floor(floor.master));
            }
            convex_sign = cross.signum();
        }
    }
    let area = area_twice.abs() * 0.5;
    if !area.is_finite() || area <= tolerance || convex_sign == 0.0 {
        return Err(invalid_floor(floor.master));
    }
    let side_length = |horizontal: bool, target: f64| {
        let mut length = 0.0;
        for index in 0..4 {
            let a = positions[index];
            let b = positions[(index + 1) % 4];
            let (support, span) = if horizontal { (a.x, (b.y - a.y).abs()) } else { (a.y, (b.x - a.x).abs()) };
            let other = if horizontal { b.x } else { b.y };
            if on(support, other) && on(support, target) {
                length += span;
            }
        }
        length
    };
    let span = match floor.span_direction {
        FloorSpanDirection::X => width,
        FloorSpanDirection::Y => depth,
        FloorSpanDirection::Isotropic => return Err(invalid_floor(floor.master)),
    };
    let (first_length, second_length) = match floor.span_direction {
        FloorSpanDirection::X => (side_length(true, min_x), side_length(true, max_x)),
        FloorSpanDirection::Y => (side_length(false, min_y), side_length(false, max_y)),
        FloorSpanDirection::Isotropic => return Err(invalid_floor(floor.master)),
    };
    let expected_area = span * (first_length + second_length) * 0.5;
    if first_length <= tolerance || second_length <= tolerance || (area - expected_area).abs() > 1.0e-6 * area.max(1.0) {
        return Err(invalid_floor(floor.master));
    }
    let line_load = floor.pressure * span * 0.5;
    let mut first_side = false;
    let mut second_side = false;
    let mut output = Vec::new();
    for (index, member) in model.members.iter().enumerate() {
        if !unique.contains(&member.start) || !unique.contains(&member.end) {
            continue;
        }
        let a = local(model.nodes[member.start].position);
        let b = local(model.nodes[member.end].position);
        let (side, supporting) = match floor.span_direction {
            FloorSpanDirection::X if on(a.x, b.x) && (a.y - b.y).abs() > tolerance => {
                if on(a.x, min_x) && on(b.x, min_x) {
                    (Some(&mut first_side), true)
                } else if on(a.x, max_x) && on(b.x, max_x) {
                    (Some(&mut second_side), true)
                } else {
                    (None, false)
                }
            }
            FloorSpanDirection::Y if on(a.y, b.y) && (a.x - b.x).abs() > tolerance => {
                if on(a.y, min_y) && on(b.y, min_y) {
                    (Some(&mut first_side), true)
                } else if on(a.y, max_y) && on(b.y, max_y) {
                    (Some(&mut second_side), true)
                } else {
                    (None, false)
                }
            }
            _ => (None, false),
        };
        if supporting {
            output.push(MemberLoad {
                case: floor.load_case,
                member: index,
                global_force_per_length: V3::new(0.0, 0.0, line_load),
                source_floor: Some(floor.master),
                ..Default::default()
            });
            if let Some(side) = side {
                *side = true;
            }
        }
    }
    if !first_side || !second_side || output.is_empty() {
        return Err(invalid_floor(floor.master));
    }
    Ok(output)
}

fn generated_isotropic_loads(model: &AnalysisModel, floor: &FloorRecord) -> Result<Vec<MemberLoad>, AnalysisError> {
    if floor.master >= model.nodes.len()
        || floor.load_case >= model.load_cases.len()
        || !floor.pressure.is_finite()
        || !floor.rotation.is_finite()
        || floor.nodes.len() != 4
    {
        return Err(invalid_floor(floor.master));
    }
    let unique: BTreeSet<_> = floor.nodes.iter().copied().collect();
    if unique.len() != 4 || unique.iter().any(|index| *index >= model.nodes.len()) {
        return Err(invalid_floor(floor.master));
    }
    let cosine = floor.rotation.cos();
    let sine = floor.rotation.sin();
    let local = |point: V3| V3::new(cosine * point.x + sine * point.y, -sine * point.x + cosine * point.y, point.z);
    let positions: Vec<_> = floor.nodes.iter().map(|index| local(model.nodes[*index].position)).collect();
    let tolerance = 1.0e-7;
    let min_x = positions.iter().map(|point| point.x).fold(f64::INFINITY, f64::min);
    let max_x = positions.iter().map(|point| point.x).fold(f64::NEG_INFINITY, f64::max);
    let min_y = positions.iter().map(|point| point.y).fold(f64::INFINITY, f64::min);
    let max_y = positions.iter().map(|point| point.y).fold(f64::NEG_INFINITY, f64::max);
    let min_z = positions.iter().map(|point| point.z).fold(f64::INFINITY, f64::min);
    let max_z = positions.iter().map(|point| point.z).fold(f64::NEG_INFINITY, f64::max);
    let width = max_x - min_x;
    let depth = max_y - min_y;
    if width <= tolerance || depth <= tolerance || max_z - min_z > tolerance {
        return Err(invalid_floor(floor.master));
    }
    let on = |value: f64, target: f64| (value - target).abs() <= tolerance;
    for point in &positions {
        if !(on(point.x, min_x) || on(point.x, max_x)) || !(on(point.y, min_y) || on(point.y, max_y)) {
            return Err(invalid_floor(floor.master));
        }
    }
    for (x, y) in [(min_x, min_y), (min_x, max_y), (max_x, min_y), (max_x, max_y)] {
        if !positions.iter().any(|point| on(point.x, x) && on(point.y, y)) {
            return Err(invalid_floor(floor.master));
        }
    }
    let short_side = width.min(depth);
    let peak_load = floor.pressure * short_side * 0.5;
    let mut supported = [false; 4];
    let mut output = Vec::new();
    for (index, member) in model.members.iter().enumerate() {
        if !unique.contains(&member.start) || !unique.contains(&member.end) {
            continue;
        }
        let a = local(model.nodes[member.start].position);
        let b = local(model.nodes[member.end].position);
        let side = if on(a.y, b.y) && (a.x - b.x).abs() > tolerance {
            if on(a.y, min_y) && on(b.y, min_y) {
                Some(0)
            } else if on(a.y, max_y) && on(b.y, max_y) {
                Some(2)
            } else {
                None
            }
        } else if on(a.x, b.x) && (a.y - b.y).abs() > tolerance {
            if on(a.x, max_x) && on(b.x, max_x) {
                Some(1)
            } else if on(a.x, min_x) && on(b.x, min_x) {
                Some(3)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(side) = side {
            supported[side] = true;
            let side_length = if matches!(side, 0 | 2) { width } else { depth };
            let plateau_fraction = short_side / (2.0 * side_length);
            let fractions = if (plateau_fraction - 0.5).abs() <= 1.0e-12 { vec![0.5] } else { vec![plateau_fraction, 1.0 - plateau_fraction] };
            let points = fractions.into_iter().map(|fraction| MemberLoadPoint { fraction, force: V3::new(0.0, 0.0, peak_load) }).collect();
            output.push(MemberLoad {
                case: floor.load_case,
                member: index,
                global_force_per_length: V3::ZERO,
                global_force_per_length_end: Some(V3::ZERO),
                global_force_per_length_points: points,
                source_floor: Some(floor.master),
                ..Default::default()
            });
        }
    }
    if !supported.into_iter().all(|side| side) {
        return Err(invalid_floor(floor.master));
    }
    Ok(output)
}

pub fn apply_floor_load(model: &mut AnalysisModel, master: usize) -> Result<usize, AnalysisError> {
    let floor = model
        .project
        .floors
        .iter()
        .find(|floor| floor.master == master)
        .cloned()
        .ok_or(AnalysisError::InvalidReference { entity: EntityKind::Node, index: master })?;
    let generated = generated_loads(model, &floor)?;
    model.member_loads.retain(|load| load.source_floor != Some(master));
    let count = generated.len();
    model.member_loads.extend(generated);
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_record_roundtrip_preserves_master_nodes_and_load_data() {
        let record = FloorRecord { master: 8, nodes: vec![4, 5, 6, 7], load_case: 2, pressure: -2500.0, span_direction: FloorSpanDirection::Y, rotation: 0.3 };
        let text = serde_json::to_string(&record).expect("serialize floor");
        let reopened: FloorRecord = serde_json::from_str(&text).expect("deserialize floor");
        assert_eq!(reopened, record);
    }
}
