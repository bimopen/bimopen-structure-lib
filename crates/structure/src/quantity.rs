// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Material quantities derived from model geometry and reinforcement in SI units.

use crate::{AnalysisModel, MaterialKind, MemberKind};
use std::collections::BTreeMap;

const GRAVITY: f64 = 9.81;
const REINFORCEMENT_DENSITY: f64 = 7850.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantityChapter {
    Concrete,
    Steel,
    Timber,
    Masonry,
    Slabs,
    Reinforcement,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct QuantityRow {
    pub chapter: QuantityChapter,
    pub level: String,
    pub element_kind: String,
    pub material: String,
    pub detail: String,
    pub count: f64,
    pub length: f64,
    pub section_area: f64,
    pub surface_area: f64,
    pub volume: f64,
    pub weight: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuantityReport {
    pub rows: Vec<QuantityRow>,
}

impl QuantityReport {
    pub fn total_weight(&self, chapter: Option<QuantityChapter>) -> f64 {
        self.rows.iter().filter(|row| chapter.is_none_or(|chapter| chapter == row.chapter)).map(|row| row.weight).sum()
    }

    pub fn total_volume(&self, chapter: Option<QuantityChapter>) -> f64 {
        self.rows.iter().filter(|row| chapter.is_none_or(|chapter| chapter == row.chapter)).map(|row| row.volume).sum()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    chapter: QuantityChapter,
    level: String,
    element_kind: String,
    material: String,
    detail: String,
}

#[derive(Clone, Debug, Default)]
struct Totals {
    count: f64,
    length: f64,
    section_area: f64,
    surface_area: f64,
    volume: f64,
    weight: f64,
}

pub fn material_quantities(model: &AnalysisModel) -> QuantityReport {
    let mut rows = BTreeMap::<Key, Totals>::new();
    for (index, member) in model.members.iter().enumerate() {
        let Some(start) = model.nodes.get(member.start) else { continue };
        let Some(end) = model.nodes.get(member.end) else { continue };
        let Some(section) = model.sections.get(member.section) else { continue };
        let Some(material) = model.materials.get(member.material) else { continue };
        let length = (end.position - start.position).len();
        if !length.is_finite() || length <= 0.0 {
            continue;
        }
        let level = level_name(model, member.start);
        let chapter = member_chapter(model, index);
        let volume = section.area * length;
        let (width, height) = equivalent_rectangle(section.area, section.iy);
        add(
            &mut rows,
            Key {
                chapter,
                level: level.clone(),
                element_kind: member_kind_name(member.kind).into(),
                material: material.name.clone(),
                detail: section.name.clone(),
            },
            Totals {
                count: 1.0,
                length,
                section_area: section.area,
                surface_area: 2.0 * (width + height) * length,
                volume,
                weight: material.density * GRAVITY * volume / 1000.0,
            },
        );
        if chapter == QuantityChapter::Concrete {
            add_reinforcement(model, index, &level, member.kind, length, width, height, &mut rows);
        }
    }
    for shell in &model.shells {
        let Some(material) = model.materials.get(shell.material) else { continue };
        let Some(first) = shell.nodes.first() else { continue };
        let area = shell_area(model, shell);
        let volume = area * shell.thickness;
        add(
            &mut rows,
            Key {
                chapter: QuantityChapter::Slabs,
                level: level_name(model, *first),
                element_kind: shell.name.clone(),
                material: material.name.clone(),
                detail: shell.nodes.len().to_string(),
            },
            Totals { count: 1.0, length: 0.0, section_area: area, surface_area: area, volume, weight: material.density * GRAVITY * volume / 1000.0 },
        );
    }
    for (shell_index, data) in &model.project.shell_base_reinforcement {
        let Some(shell) = model.shells.get(*shell_index) else { continue };
        let Ok(lengths) = crate::shell_base_reinforcement_lengths(model, *shell_index, data) else { continue };
        let level = level_name(model, *shell.nodes.first().unwrap_or(&0));
        for direction in 0..2 {
            add(&mut rows, reinforcement_key(level.clone(), shell.name.clone(), data.diameter), reinforcement_totals(lengths.bottom[direction], data.diameter));
            if let Some(top) = data.top {
                add(&mut rows, reinforcement_key(level.clone(), shell.name.clone(), top.diameter), reinforcement_totals(lengths.top[direction], top.diameter));
            }
        }
    }
    for (shell_index, zones) in &model.project.shell_reinforcement {
        let Some(shell) = model.shells.get(*shell_index) else { continue };
        for zone in zones {
            let Ok(layout) = zone.layout() else { continue };
            let legs = zone.column.and_then(|column| column.bars).and_then(|bars| Some((bars.diameter, bars.layout(0.0).ok()?.total_length)));
            for (diameter, length) in [(zone.diameter, layout.total_length)].into_iter().chain(legs).filter(|(_, length)| *length > 0.0) {
                add(
                    &mut rows,
                    reinforcement_key(level_name(model, *shell.nodes.first().unwrap_or(&0)), shell.name.clone(), diameter),
                    reinforcement_totals(length, diameter),
                );
            }
        }
    }
    for (shell_index, data) in &model.project.shell_wall_base_reinforcement {
        let Some(shell) = model.shells.get(*shell_index) else { continue };
        let Some((width, height)) = shell_dimensions(model, shell) else { continue };
        let Ok(layout) = data.layout(width, height) else { continue };
        let mut lengths = vec![(data.vertical_diameter, layout.vertical_length), (data.horizontal_diameter, layout.horizontal_length)];
        if let Some(zones) = data.zones {
            lengths.extend(zones.lengths(width, height, shell.thickness).unwrap_or_default());
        }
        for (diameter, length) in lengths {
            add(
                &mut rows,
                reinforcement_key(level_name(model, *shell.nodes.first().unwrap_or(&0)), shell.name.clone(), diameter),
                reinforcement_totals(length, diameter),
            );
        }
    }
    QuantityReport {
        rows: rows
            .into_iter()
            .map(|(key, totals)| QuantityRow {
                chapter: key.chapter,
                level: key.level,
                element_kind: key.element_kind,
                material: key.material,
                detail: key.detail,
                count: totals.count,
                length: totals.length,
                section_area: totals.section_area,
                surface_area: totals.surface_area,
                volume: totals.volume,
                weight: totals.weight,
            })
            .collect(),
    }
}

fn add_reinforcement(
    model: &AnalysisModel,
    index: usize,
    level: &str,
    kind: MemberKind,
    member_length: f64,
    width: f64,
    height: f64,
    rows: &mut BTreeMap<Key, Totals>,
) {
    let reinforcement = model.member_reinforcement(index);
    let sections = reinforcement.sections();
    let kind = member_kind_name(kind);
    for (section_index, section) in sections.iter().enumerate() {
        let end = sections.get(section_index + 1).map_or(1.0, |next| next.start);
        let length = (end - section.start).max(0.0) * member_length;
        for layer in &section.layers {
            let diameter = layer.diameter;
            add(rows, reinforcement_key(level.into(), kind.into(), diameter), reinforcement_totals(length * f64::from(layer.count), diameter));
        }
    }
    let count = reinforcement.stirrup_stations(member_length).len();
    if count > 0 && reinforcement.shear.stirrup_diameter > 0.0 {
        let diameter = reinforcement.shear.stirrup_diameter;
        add(rows, reinforcement_key(level.into(), kind.into(), diameter), reinforcement_totals(2.0 * (width + height) * count as f64, diameter));
    }
}

fn reinforcement_key(level: String, element_kind: String, diameter: f64) -> Key {
    Key {
        chapter: QuantityChapter::Reinforcement,
        level,
        element_kind,
        material: "Acciaio per armature".into(),
        detail: format!("Ø{:.0} mm", diameter * 1000.0),
    }
}

fn reinforcement_totals(length: f64, diameter: f64) -> Totals {
    let section_area = std::f64::consts::PI * diameter.powi(2) / 4.0;
    let volume = section_area * length;
    Totals { count: 0.0, length, section_area, surface_area: 0.0, volume, weight: REINFORCEMENT_DENSITY * GRAVITY * volume / 1000.0 }
}

fn add(rows: &mut BTreeMap<Key, Totals>, key: Key, value: Totals) {
    let totals = rows.entry(key).or_default();
    totals.count += value.count;
    totals.length += value.length;
    totals.section_area = totals.section_area.max(value.section_area);
    totals.surface_area += value.surface_area;
    totals.volume += value.volume;
    totals.weight += value.weight;
}

fn member_chapter(model: &AnalysisModel, index: usize) -> QuantityChapter {
    let member = &model.members[index];
    match model.project.material_data.get(&member.material).map(|data| data.kind).unwrap_or(MaterialKind::Generic) {
        MaterialKind::ReinforcedConcrete => QuantityChapter::Concrete,
        MaterialKind::Steel => QuantityChapter::Steel,
        MaterialKind::Timber => QuantityChapter::Timber,
        MaterialKind::Masonry => QuantityChapter::Masonry,
        MaterialKind::Generic | MaterialKind::Fibre | MaterialKind::Frcm | MaterialKind::Frc => QuantityChapter::Other,
    }
}

fn member_kind_name(kind: MemberKind) -> &'static str {
    match kind {
        MemberKind::Beam => "Trave",
        MemberKind::Column => "Pilastro",
        MemberKind::Brace => "Controvento",
        MemberKind::Truss => "Biella",
        MemberKind::Wall => "Parete",
        MemberKind::Foundation => "Fondazione",
        MemberKind::Pile => "Palo",
    }
}

fn level_name(model: &AnalysisModel, node: usize) -> String {
    model.node_levels.get(&node).and_then(|level| model.levels.get(*level)).map(|level| level.name.clone()).unwrap_or_else(|| "Non assegnato".into())
}

fn equivalent_rectangle(area: f64, iy: f64) -> (f64, f64) {
    if area <= 0.0 || iy <= 0.0 {
        return (0.0, 0.0);
    }
    let height = (12.0 * iy / area).sqrt();
    (area / height, height)
}

fn shell_dimensions(model: &AnalysisModel, shell: &crate::Shell) -> Option<(f64, f64)> {
    if shell.nodes.len() < 3 {
        return None;
    }
    let origin = model.nodes.get(shell.nodes[0])?.position;
    let edge = model.nodes.get(shell.nodes[1])?.position - origin;
    let x_axis = edge.normalized();
    let normal = edge.cross(model.nodes.get(shell.nodes[2])?.position - origin).normalized();
    if x_axis.len() < 0.5 || normal.len() < 0.5 {
        return None;
    }
    let y_axis = normal.cross(x_axis).normalized();
    let points: Vec<[f64; 2]> = shell
        .nodes
        .iter()
        .filter_map(|node| model.nodes.get(*node))
        .map(|node| {
            let relative = node.position - origin;
            [relative.dot(x_axis), relative.dot(y_axis)]
        })
        .collect();
    let width = points.iter().map(|point| point[0]).fold(f64::NEG_INFINITY, f64::max) - points.iter().map(|point| point[0]).fold(f64::INFINITY, f64::min);
    let height = points.iter().map(|point| point[1]).fold(f64::NEG_INFINITY, f64::max) - points.iter().map(|point| point[1]).fold(f64::INFINITY, f64::min);
    (width > 0.0 && height > 0.0).then_some((width, height))
}

fn shell_area(model: &AnalysisModel, shell: &crate::Shell) -> f64 {
    if shell.nodes.len() < 3 {
        return 0.0;
    }
    let Some(first) = model.nodes.get(shell.nodes[0]).map(|node| node.position) else { return 0.0 };
    shell.nodes[1..]
        .windows(2)
        .filter_map(|pair| {
            let a = model.nodes.get(pair[0])?.position - first;
            let b = model.nodes.get(pair[1])?.position - first;
            Some(a.cross(b).len() / 2.0)
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LevelData, Material, Member, Node, Section, Shell, Support, V3};

    fn node(index: usize, x: f64, y: f64) -> Node {
        Node { name: format!("N{index}"), position: V3::new(x, y, 0.0), support: Support::FIXED, springs: [0.0; 6], mass: [0.0; 6] }
    }

    #[test]
    fn member_and_reinforcement_quantities_match_hand_values() {
        let mut model = AnalysisModel { materials: vec![Material::concrete("C30/37")], ..Default::default() };
        model.sections = vec![Section::rectangular("30×40", 0.30, 0.40)];
        model.nodes = vec![node(0, 0.0, 0.0), node(1, 2.0, 0.0)];
        model.members = vec![Member {
            name: "T1".into(),
            start: 0,
            end: 1,
            material: 0,
            section: 0,
            kind: MemberKind::Beam,
            releases: [[false; 3]; 2],
            foundation: None,
            source_element: None,
            angle: 0.0,
        }];
        model.project.material_data.insert(0, crate::MaterialData { kind: MaterialKind::ReinforcedConcrete, ..Default::default() });
        model.project.rebar_layers = [0.04, 0.36].map(|depth| crate::RebarLayerData { position: 0.0, depth, diameter: 0.016, count: 2 }).to_vec();
        model.project.shear_reinforcement = crate::RcShearReinforcement::sample();
        model.levels = vec![LevelData { name: "Piano 1".into(), height: 3.0, rigid_diaphragm: false }];
        model.node_levels.insert(0, 0);
        model.node_levels.insert(1, 0);
        let report = material_quantities(&model);
        let concrete = report.rows.iter().find(|row| row.chapter == QuantityChapter::Concrete).expect("concrete row");
        assert_eq!(concrete.level, "Piano 1");
        assert!((concrete.length - 2.0).abs() < 1.0e-12);
        assert!((concrete.volume - 0.24).abs() < 1.0e-12);
        assert!((concrete.weight - 5.886).abs() < 1.0e-12);
        assert!((concrete.surface_area - 2.8).abs() < 1.0e-12);
        let longitudinal = report.rows.iter().find(|row| row.chapter == QuantityChapter::Reinforcement && row.detail == "Ø16 mm").expect("longitudinal row");
        assert!((longitudinal.length - 8.0).abs() < 1.0e-12);
        let stirrups = report.rows.iter().find(|row| row.chapter == QuantityChapter::Reinforcement && row.detail == "Ø8 mm").expect("stirrup row");
        assert!((stirrups.length - 29.4).abs() < 1.0e-12);
        let expected_weight =
            7850.0 * 9.81 * (8.0 * std::f64::consts::PI * 0.016_f64.powi(2) / 4.0 + 29.4 * std::f64::consts::PI * 0.008_f64.powi(2) / 4.0) / 1000.0;
        assert!((report.total_weight(Some(QuantityChapter::Reinforcement)) - expected_weight).abs() < 1.0e-12);
    }

    #[test]
    fn shell_quantity_uses_polygon_area() {
        let mut model = AnalysisModel { materials: vec![Material::concrete("C30/37")], ..Default::default() };
        model.nodes = vec![node(0, 0.0, 0.0), node(1, 2.0, 0.0), node(2, 2.0, 2.0), node(3, 0.0, 2.0)];
        model.shells = vec![Shell { name: "Solaio".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.10, foundation: None }];
        let report = material_quantities(&model);
        let slab = report.rows.iter().find(|row| row.chapter == QuantityChapter::Slabs).expect("slab row");
        assert!((slab.section_area - 4.0).abs() < 1.0e-12);
        assert!((slab.volume - 0.4).abs() < 1.0e-12);
        assert!((slab.weight - 9.81).abs() < 1.0e-12);
    }

    #[test]
    fn the_bars_of_a_zone_are_measured_with_their_anchorages() {
        let mut model = AnalysisModel { materials: vec![Material::concrete("C30/37")], ..Default::default() };
        model.nodes = vec![node(0, 0.0, 0.0), node(1, 2.0, 0.0), node(2, 2.0, 2.0), node(3, 0.0, 2.0)];
        model.shells = vec![Shell { name: "Solaio".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.20, foundation: None }];
        // Along X every 10 cm: ten in 1 m, 1 + 2·0.60 = 2.2 m long.
        let zone = crate::ShellReinforcementZone {
            shell: 0,
            center_x: 1.0,
            center_y: 1.0,
            width: 1.0,
            height: 1.0,
            diameter: 0.020,
            spacing: [0.10, 0.0],
            anchorage: 0.60,
            face: None,
            column: None,
        };
        model.project.shell_reinforcement.insert(0, vec![zone]);
        let report = material_quantities(&model);
        let row = report.rows.iter().find(|row| row.detail == "Ø20 mm").expect("zone row");
        assert!((row.length - 22.0).abs() < 1.0e-9, "{}", row.length);
    }
}
