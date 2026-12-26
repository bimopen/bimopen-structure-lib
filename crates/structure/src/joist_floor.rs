// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Simply supported joist generation on rectangular floor records in SI units.

use crate::{AnalysisError, AnalysisModel, EntityKind, FloorRecord, FloorSpanDirection, Member, MemberKind, MemberLoad, Node, Section, Support, V3};
use serde::{Deserialize, Serialize};

/// Zero means not given: `is_valid` rejects it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct JoistFloorData {
    pub block_height: f64,
    pub block_width: f64,
    pub joist_width: f64,
    pub joist_spacing: f64,
    pub topping_thickness: f64,
    pub block_area_weight: f64,
    pub concrete_density: f64,
    pub double_joist: bool,
}

impl JoistFloorData {
    pub fn is_valid(&self) -> bool {
        self.total_thickness().is_finite()
            && [self.block_height, self.block_width, self.joist_width, self.joist_spacing, self.topping_thickness, self.concrete_density]
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && self.block_area_weight.is_finite()
            && self.block_area_weight >= 0.0
            && self.block_width + self.actual_joist_width() <= self.joist_spacing + 1.0e-12
    }

    pub fn total_thickness(&self) -> f64 {
        self.block_height + self.topping_thickness
    }

    pub fn actual_joist_width(&self) -> f64 {
        self.joist_width * if self.double_joist { 2.0 } else { 1.0 }
    }

    pub fn concrete_volume_per_area(&self) -> f64 {
        (self.actual_joist_width() * self.block_height + self.topping_thickness * self.joist_spacing) / self.joist_spacing
    }

    pub fn self_weight_per_area(&self) -> Result<f64, AnalysisError> {
        if !self.is_valid() {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
        }
        Ok(self.concrete_density * 9.81 * self.concrete_volume_per_area() + self.block_area_weight)
    }

    pub fn line_load_from_pressure(&self, pressure: f64) -> Result<f64, AnalysisError> {
        if !self.is_valid() || !pressure.is_finite() {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
        }
        Ok(pressure * self.joist_spacing)
    }

    pub fn gross_joist_area(&self) -> f64 {
        self.actual_joist_width() * self.total_thickness()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct JoistFloorGenerationInput {
    pub floor: FloorRecord,
    pub joists: JoistFloorData,
    pub material: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct JoistFloorGeneration {
    pub section: usize,
    pub members: Vec<usize>,
    pub joist_count: usize,
    pub total_line_load: f64,
}

pub fn generate_joist_floor(model: &mut AnalysisModel, input: &JoistFloorGenerationInput) -> Result<JoistFloorGeneration, AnalysisError> {
    let mut working = model.clone();
    let result = generate_joist_floor_transaction(&mut working, input)?;
    *model = working;
    Ok(result)
}

fn generate_joist_floor_transaction(model: &mut AnalysisModel, input: &JoistFloorGenerationInput) -> Result<JoistFloorGeneration, AnalysisError> {
    let joists = input.joists;
    if !joists.is_valid()
        || input.material >= model.materials.len()
        || input.floor.master >= model.nodes.len()
        || input.floor.load_case >= model.load_cases.len()
        || input.floor.span_direction == FloorSpanDirection::Isotropic
        || input.floor.nodes.len() != 4
        || !input.floor.pressure.is_finite()
        || !input.floor.rotation.is_finite()
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let positions = input.floor.nodes.iter().map(|index| model.nodes.get(*index).map(|node| node.position)).collect::<Option<Vec<_>>>();
    let Some(positions) = positions else { return Err(AnalysisError::InvalidReference { entity: EntityKind::Node, index: input.floor.master }) };
    if positions.iter().enumerate().any(|(index, a)| positions[..index].iter().any(|b| (*a - *b).len() <= 1.0e-9)) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let cosine = input.floor.rotation.cos();
    let sine = input.floor.rotation.sin();
    let local = |point: V3| V3::new(cosine * point.x + sine * point.y, -sine * point.x + cosine * point.y, point.z);
    let local_positions = positions.iter().copied().map(local).collect::<Vec<_>>();
    let min_x = local_positions.iter().map(|point| point.x).fold(f64::INFINITY, f64::min);
    let max_x = local_positions.iter().map(|point| point.x).fold(f64::NEG_INFINITY, f64::max);
    let min_y = local_positions.iter().map(|point| point.y).fold(f64::INFINITY, f64::min);
    let max_y = local_positions.iter().map(|point| point.y).fold(f64::NEG_INFINITY, f64::max);
    let min_z = local_positions.iter().map(|point| point.z).fold(f64::INFINITY, f64::min);
    let max_z = local_positions.iter().map(|point| point.z).fold(f64::NEG_INFINITY, f64::max);
    let width = max_x - min_x;
    let depth = max_y - min_y;
    let area = local_positions
        .iter()
        .enumerate()
        .map(|(index, a)| a.x * local_positions[(index + 1) % 4].y - local_positions[(index + 1) % 4].x * a.y)
        .sum::<f64>()
        .abs()
        * 0.5;
    if width <= 1.0e-8 || depth <= 1.0e-8 || max_z - min_z > 1.0e-7 || (area - width * depth).abs() > 1.0e-6 * area.max(1.0) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let section = model.sections.len();
    model.sections.push(Section::rectangular("Travetto", joists.actual_joist_width(), joists.total_thickness()));
    let line_load = joists.line_load_from_pressure(input.floor.pressure)?;
    let (first, second) = if input.floor.span_direction == FloorSpanDirection::X { (min_y, max_y) } else { (min_x, max_x) };
    let span = if input.floor.span_direction == FloorSpanDirection::X { width } else { depth };
    let mut joist_count = 0;
    let mut members = Vec::new();
    let mut current = first + joists.joist_spacing * 0.5;
    while current < second - 1.0e-9 {
        let (local_start, local_end) = if input.floor.span_direction == FloorSpanDirection::X {
            ([min_x, current, min_z], [max_x, current, min_z])
        } else {
            ([current, min_y, min_z], [current, max_y, min_z])
        };
        let to_world = |point: [f64; 3]| V3::new(cosine * point[0] - sine * point[1], sine * point[0] + cosine * point[1], point[2]);
        let start = add_joist_node(model, to_world(local_start));
        let end = add_joist_node(model, to_world(local_end));
        let member = model.members.len();
        model.members.push(Member {
            name: format!("T{}", joist_count + 1),
            start,
            end,
            material: input.material,
            section,
            kind: MemberKind::Beam,
            releases: [[false; 3]; 2],
            foundation: None,
            source_element: None,
            angle: 0.0,
        });
        model.member_loads.push(MemberLoad {
            case: input.floor.load_case,
            member,
            global_force_per_length: V3::new(0.0, 0.0, line_load),
            source_floor: Some(input.floor.master),
            ..Default::default()
        });
        members.push(member);
        joist_count += 1;
        if joist_count > 10_000 {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
        }
        current += joists.joist_spacing;
    }
    if joist_count == 0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    Ok(JoistFloorGeneration { section, members, joist_count, total_line_load: line_load * joist_count as f64 * span })
}

fn add_joist_node(model: &mut AnalysisModel, position: V3) -> usize {
    if let Some(index) = model.nodes.iter().position(|node| (node.position - position).len() <= 1.0e-9) {
        return index;
    }
    let index = model.nodes.len();
    model.nodes.push(Node { name: format!("T{}", index + 1), position, support: Support::PINNED, springs: [0.0; 6], mass: [0.0; 6] });
    index
}

#[cfg(test)]
mod tests {
    use super::JoistFloorData;

    #[test]
    fn joist_floor_geometry_weight_and_pressure_conversion_match_hand_values() {
        assert!(!JoistFloorData::default().is_valid());
        let data = JoistFloorData {
            block_height: 0.20,
            block_width: 0.40,
            joist_width: 0.10,
            joist_spacing: 0.50,
            topping_thickness: 0.05,
            block_area_weight: 800.0,
            concrete_density: 2400.0,
            ..Default::default()
        };
        assert!((data.total_thickness() - 0.25).abs() < 1.0e-12);
        assert!((data.concrete_volume_per_area() - 0.09).abs() < 1.0e-12);
        assert!((data.self_weight_per_area().expect("joist weight") - 2_918.96).abs() < 1.0e-9);
        assert!((data.line_load_from_pressure(3_000.0).expect("joist line load") - 1_500.0).abs() < 1.0e-12);
        assert!((data.gross_joist_area() - 0.025).abs() < 1.0e-12);
        let double = JoistFloorData { double_joist: true, block_width: 0.30, ..data };
        assert!((double.concrete_volume_per_area() - 0.13).abs() < 1.0e-12);
        assert!((double.self_weight_per_area().expect("double weight") - 3_860.72).abs() < 1.0e-9);
        assert!((double.gross_joist_area() - 0.05).abs() < 1.0e-12);
        let invalid = JoistFloorData { block_width: 0.45, ..data };
        assert!(!invalid.is_valid());
    }
}
