// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::i18n::tr;
use crate::{ConnectorData, ConnectorKind};
pub use bimopen_structure_norm_api::JointExposure;
use bimopen_structure_norm_api::{Answer, NormPlugin, SteelHoleDistances};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ForceJointPlateShape {
    #[default]
    Rectangular,
    Circular,
    Annular,
}

impl ForceJointPlateShape {
    pub fn is_circular(self) -> bool {
        matches!(self, Self::Circular | Self::Annular)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ForceJointShearDirection {
    #[default]
    X,
    Y,
}

/// From the centre of the plate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BoltPosition {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeldData {
    pub side: usize,
    pub penetration: f64,
    pub thickness: f64,
    pub start: f64,
    pub end: f64,
}

impl Default for WeldData {
    fn default() -> Self {
        Self { side: 0, penetration: 0.0, thickness: 0.0, start: 0.0, end: 1.0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeldOpeningKind {
    #[default]
    Plug,
    Slot,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeldOpeningData {
    pub kind: WeldOpeningKind,
    pub position: [f64; 2],
    pub diameter: f64,
    pub length: f64,
    pub angle: f64,
}

impl Default for WeldOpeningData {
    fn default() -> Self {
        Self { kind: WeldOpeningKind::Plug, position: [0.0; 2], diameter: 0.0, length: 0.0, angle: 0.0 }
    }
}

impl WeldOpeningData {
    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        Self { diameter: 0.02, length: 0.02, ..Self::default() }
    }

    pub fn area(&self) -> f64 {
        let circle = std::f64::consts::PI * self.diameter * self.diameter * 0.25;
        match self.kind {
            WeldOpeningKind::Plug => circle,
            WeldOpeningKind::Slot => self.diameter * (self.length - self.diameter) + circle,
        }
    }

    pub fn perimeter(&self) -> f64 {
        match self.kind {
            WeldOpeningKind::Plug => std::f64::consts::PI * self.diameter,
            WeldOpeningKind::Slot => 2.0 * (self.length - self.diameter) + std::f64::consts::PI * self.diameter,
        }
    }

    pub fn centers(&self) -> [[f64; 2]; 2] {
        let half_straight = if self.kind == WeldOpeningKind::Slot { (self.length - self.diameter) * 0.5 } else { 0.0 };
        let direction = [self.angle.cos(), self.angle.sin()];
        [
            [self.position[0] - direction[0] * half_straight, self.position[1] - direction[1] * half_straight],
            [self.position[0] + direction[0] * half_straight, self.position[1] + direction[1] * half_straight],
        ]
    }

    fn is_valid(&self) -> bool {
        self.position.iter().all(|value| value.is_finite())
            && self.diameter.is_finite()
            && self.diameter > 0.0
            && self.length.is_finite()
            && (self.kind == WeldOpeningKind::Plug || self.length >= self.diameter)
            && self.angle.is_finite()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct JointRibData {
    pub position: f64,
    pub thickness: f64,
    pub height: f64,
    pub angle: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TStubData {
    pub flange_width: f64,
    pub flange_thickness: f64,
    pub web_height: f64,
    pub web_thickness: f64,
    pub bolt_gauge: f64,
    pub edge_distance: f64,
    pub effective_length: f64,
    pub effective_length_mode_2: f64,
}

impl Default for TStubData {
    fn default() -> Self {
        Self {
            flange_width: 0.0,
            flange_thickness: 0.0,
            web_height: 0.0,
            web_thickness: 0.0,
            bolt_gauge: 0.0,
            edge_distance: 0.0,
            effective_length: 0.0,
            effective_length_mode_2: 0.0,
        }
    }
}

impl TStubData {
    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        Self {
            flange_width: 0.20,
            flange_thickness: 0.015,
            web_height: 0.10,
            web_thickness: 0.008,
            bolt_gauge: 0.10,
            edge_distance: 0.05,
            effective_length: 0.20,
            effective_length_mode_2: 0.20,
        }
    }

    pub fn is_valid(&self) -> bool {
        [
            self.flange_width,
            self.flange_thickness,
            self.web_height,
            self.web_thickness,
            self.bolt_gauge,
            self.edge_distance,
            self.effective_length,
            self.effective_length_mode_2,
        ]
        .iter()
        .all(|value| value.is_finite() && *value > 0.0)
            && self.flange_width >= self.bolt_gauge + 2.0 * self.edge_distance
    }
}

/// The component checks of a joint that are switched on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForceJointChecks {
    pub bolt_shear: bool,
    pub bolt_tension: bool,
    pub bearing: bool,
    pub punching: bool,
    pub block_tear: bool,
    pub gross_tension: bool,
    pub net_tension: bool,
    pub gross_shear: bool,
    pub net_shear: bool,
    pub weld: bool,
    pub rib_shear: bool,
    pub t_stub: bool,
    pub base_plate_t_stub: bool,
    pub base_plate_bending: bool,
    pub support_compression: bool,
    pub anchor_tension: bool,
    pub anchor_shear: bool,
}

impl ForceJointChecks {
    pub const ALL: Self = Self::each(true);
    pub const NONE: Self = Self::each(false);

    const fn each(on: bool) -> Self {
        Self {
            bolt_shear: on,
            bolt_tension: on,
            bearing: on,
            punching: on,
            block_tear: on,
            gross_tension: on,
            net_tension: on,
            gross_shear: on,
            net_shear: on,
            weld: on,
            rib_shear: on,
            t_stub: on,
            base_plate_t_stub: on,
            base_plate_bending: on,
            support_compression: on,
            anchor_tension: on,
            anchor_shear: on,
        }
    }
}

impl Default for ForceJointChecks {
    fn default() -> Self {
        Self::ALL
    }
}

/// A plate with its connectors, welds, ribs and T-stubs. Zero means not given: `is_valid` and the checks reject it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForceJointData {
    pub name: String,
    pub node: usize,
    pub connector: usize,
    pub plate_material: usize,
    pub plate_shape: ForceJointPlateShape,
    pub dimensions: [f64; 2],
    pub thickness: f64,
    pub exposure: JointExposure,
    pub full_penetration: bool,
    /// Hole diameter minus bolt diameter; `None` takes the limit of the code.
    pub hole_allowance: Option<f64>,
    pub anchorage_length: f64,
    pub bond_strength: f64,
    pub compression_area: f64,
    pub compression_strength: f64,
    pub compression_cantilever: f64,
    pub welds: Vec<WeldData>,
    pub weld_openings: Vec<WeldOpeningData>,
    pub bolts: Vec<BoltPosition>,
    pub threads_in_shear_plane: bool,
    pub shear_direction: ForceJointShearDirection,
    pub radial_count: usize,
    pub radial_distance: f64,
    /// Of the first of the `radial_count` connectors of a circular plate.
    pub start_angle: f64,
    pub ribs: Vec<JointRibData>,
    /// Without them no T-stub is checked.
    pub t_stubs: Vec<TStubData>,
    pub checks: ForceJointChecks,
}

impl Default for ForceJointData {
    fn default() -> Self {
        Self {
            name: tr("Unione di forza 1").into(),
            node: 0,
            connector: 0,
            plate_material: 0,
            plate_shape: ForceJointPlateShape::Rectangular,
            dimensions: [0.0; 2],
            thickness: 0.0,
            exposure: JointExposure::Exposed,
            full_penetration: false,
            hole_allowance: None,
            anchorage_length: 0.0,
            bond_strength: 0.0,
            compression_area: 0.0,
            compression_strength: 0.0,
            compression_cantilever: 0.0,
            welds: (0..4).map(|side| WeldData { side, ..Default::default() }).collect(),
            weld_openings: Vec::new(),
            bolts: Vec::new(),
            threads_in_shear_plane: true,
            shear_direction: ForceJointShearDirection::X,
            radial_count: 0,
            radial_distance: 0.0,
            start_angle: 0.0,
            ribs: Vec::new(),
            t_stubs: Vec::new(),
            checks: ForceJointChecks::ALL,
        }
    }
}

impl ForceJointData {
    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        let grid = [-0.10, 0.10];
        Self {
            dimensions: [0.40, 0.40],
            thickness: 0.018,
            hole_allowance: Some(0.002),
            anchorage_length: 0.50,
            welds: (0..4).map(|side| WeldData { side, thickness: 0.008, ..WeldData::default() }).collect(),
            bolts: grid.iter().flat_map(|&x| grid.iter().map(move |&y| BoltPosition { x, y })).collect(),
            radial_count: 4,
            radial_distance: 0.14,
            ..Self::default()
        }
    }

    /// The bolt and the clearance given, or that of the code of practice.
    pub fn hole_diameter(&self, connector: &ConnectorData, norm: &dyn NormPlugin) -> Answer<f64> {
        Ok(connector.diameter + self.hole_allowance.map_or_else(|| norm.steel_hole_clearance(connector.diameter), Ok)?)
    }

    pub fn opening_is_valid(&self, opening: &WeldOpeningData) -> bool {
        if self.plate_shape != ForceJointPlateShape::Rectangular || !opening.is_valid() {
            return false;
        }
        let half = [self.dimensions[0] * 0.5, self.dimensions[1] * 0.5];
        let radius = opening.diameter * 0.5;
        opening.centers().iter().all(|center| (center[0].abs() + radius <= half[0] + 1.0e-12) && (center[1].abs() + radius <= half[1] + 1.0e-12))
    }

    pub fn bolt_positions(&self) -> Vec<BoltPosition> {
        if self.plate_shape.is_circular() {
            return (0..self.radial_count)
                .map(|index| {
                    let angle = self.start_angle + index as f64 * std::f64::consts::TAU / self.radial_count.max(1) as f64;
                    BoltPosition { x: self.radial_distance * angle.cos(), y: self.radial_distance * angle.sin() }
                })
                .collect();
        }
        self.bolts.clone()
    }

    pub fn rib_segment(&self, rib: &JointRibData) -> ([f64; 2], [f64; 2]) {
        if self.plate_shape.is_circular() {
            let direction = [rib.angle.cos(), rib.angle.sin()];
            let normal = [-direction[1], direction[0]];
            let center = [normal[0] * rib.position, normal[1] * rib.position];
            let radius = self.dimensions[0] * 0.5;
            return (
                [center[0] - direction[0] * radius, center[1] - direction[1] * radius],
                [center[0] + direction[0] * radius, center[1] + direction[1] * radius],
            );
        }
        ([rib.position, -self.dimensions[1] * 0.5], [rib.position, self.dimensions[1] * 0.5])
    }

    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
            && self.dimensions.iter().all(|value| value.is_finite() && *value > 0.0)
            && (self.plate_shape != ForceJointPlateShape::Annular || self.dimensions[1] < self.dimensions[0])
            && self.thickness.is_finite()
            && self.thickness > 0.0
            && [self.anchorage_length, self.hole_allowance.unwrap_or(0.0)].iter().all(|value| value.is_finite() && *value >= 0.0)
            && self.bond_strength.is_finite()
            && self.bond_strength >= 0.0
            && self.compression_area.is_finite()
            && self.compression_area >= 0.0
            && self.compression_strength.is_finite()
            && self.compression_strength >= 0.0
            && self.compression_cantilever.is_finite()
            && self.compression_cantilever >= 0.0
            && self.radial_distance.is_finite()
            && (!self.plate_shape.is_circular() || (self.radial_count > 0 && self.radial_distance > 0.0))
            && self.start_angle.is_finite()
            && (self.plate_shape.is_circular() || !self.bolts.is_empty())
            && self.welds.iter().all(|weld| {
                weld.side < 4
                    && weld.penetration.is_finite()
                    && weld.penetration >= 0.0
                    && weld.thickness.is_finite()
                    && (weld.thickness > 0.0 || self.full_penetration)
                    && weld.start.is_finite()
                    && weld.end.is_finite()
                    && weld.start >= 0.0
                    && weld.start < weld.end
                    && weld.end <= 1.0
            })
            && self.weld_openings.iter().all(|opening| self.opening_is_valid(opening))
            && self.ribs.iter().all(|rib| {
                rib.position.is_finite()
                    && rib.position.abs() <= self.dimensions[0] * 0.5
                    && rib.angle.is_finite()
                    && rib.thickness.is_finite()
                    && rib.thickness > 0.0
                    && rib.height.is_finite()
                    && rib.height > 0.0
            })
            && self.t_stubs.iter().all(TStubData::is_valid)
            && self.bolts.iter().all(|bolt| bolt.x.is_finite() && bolt.y.is_finite())
    }

    /// Holes inside the plate, clear of the ribs and at the distances of the code of practice, whatever the direction of the
    /// force; the thickness is that of the plate, the other connected part being unknown here. The largest distances are for bolts
    /// and rivets, not for anchors; screws and nails only must not overlap.
    pub fn validate_bolts(&self, connector: &ConnectorData, norm: &dyn NormPlugin) -> Answer<Result<(), ForceJointError>> {
        let hole = self.hole_diameter(connector, norm)?;
        let steel = !matches!(connector.kind, ConnectorKind::Screw | ConnectorKind::Nail);
        let distances = steel.then(|| norm.steel_hole_distances(hole, self.thickness, self.exposure)).transpose()?;
        Ok(self.place_bolts(connector.kind, hole, distances.as_ref()))
    }

    fn place_bolts(&self, kind: ConnectorKind, hole: f64, distances: Option<&SteelHoleDistances>) -> Result<(), ForceJointError> {
        let hole_radius = hole * 0.5;
        // Whatever the direction of the force: the greater of the two.
        let nearest_edge = distances.map_or(hole_radius, |distances| distances.least_edge[0].max(distances.least_edge[1])) - DISTANCE_TOLERANCE;
        let positions = self.bolt_positions();
        if positions.is_empty() {
            return Err(ForceJointError::NoBolts);
        }
        for (index, bolt) in positions.iter().enumerate() {
            let radius = bolt.x.hypot(bolt.y);
            let outside = match self.plate_shape {
                ForceJointPlateShape::Rectangular => bolt.x.abs() > self.dimensions[0] * 0.5 || bolt.y.abs() > self.dimensions[1] * 0.5,
                ForceJointPlateShape::Circular => radius > self.dimensions[0] * 0.5,
                ForceJointPlateShape::Annular => radius > self.dimensions[0] * 0.5 || radius < self.dimensions[1] * 0.5,
            };
            if outside {
                return Err(ForceJointError::BoltOutside { index });
            }
            let edge_violation = match self.plate_shape {
                ForceJointPlateShape::Rectangular => {
                    self.dimensions[0] * 0.5 - bolt.x.abs() < nearest_edge || self.dimensions[1] * 0.5 - bolt.y.abs() < nearest_edge
                }
                ForceJointPlateShape::Circular => self.dimensions[0] * 0.5 - radius < nearest_edge,
                ForceJointPlateShape::Annular => self.dimensions[0] * 0.5 - radius < nearest_edge || radius - self.dimensions[1] * 0.5 < nearest_edge,
            };
            if edge_violation {
                return Err(ForceJointError::BoltEdge { index });
            }
            if positions[..index]
                .iter()
                .any(|other| distances.map_or((other.x - bolt.x).hypot(other.y - bolt.y) < hole, |distances| self.too_close(other, bolt, distances)))
            {
                return Err(ForceJointError::BoltOverlap { index });
            }
            if let Some(rib) = self.ribs.iter().position(|rib| {
                let (a, b) = self.rib_segment(rib);
                point_segment_distance([bolt.x, bolt.y], a, b) < hole_radius + rib.thickness * 0.5
            }) {
                return Err(ForceJointError::BoltRib { bolt: index, rib });
            }
        }
        match distances {
            Some(distances) if kind == ConnectorKind::Bolt => self.largest_distances(&positions, distances),
            _ => Ok(()),
        }
    }

    /// Staggered lines may stand closer when their holes are far enough apart. On a ring the force has any direction.
    fn too_close(&self, first: &BoltPosition, second: &BoltPosition, distances: &SteelHoleDistances) -> bool {
        let (dx, dy) = ((first.x - second.x).abs(), (first.y - second.y).abs());
        let (along, across) = if self.shear_direction == ForceJointShearDirection::X { (dx, dy) } else { (dy, dx) };
        let reaches = |distance: f64, least: f64| distance >= least - DISTANCE_TOLERANCE;
        let ([spacing, gauge], [line, diagonal]) = (distances.least_spacing, distances.staggered);
        if self.plate_shape.is_circular() {
            return !reaches(dx.hypot(dy), spacing.max(gauge));
        }
        !(reaches(along, spacing) || reaches(across, gauge) || (reaches(dx.hypot(dy), diagonal) && reaches(across, line)))
    }

    fn largest_distances(&self, positions: &[BoltPosition], distances: &SteelHoleDistances) -> Result<(), ForceJointError> {
        let (edge, spacing) = (distances.greatest_edge, distances.greatest_spacing);
        let beyond = |distance: f64, limit: f64| distance > limit + DISTANCE_TOLERANCE;
        let farthest = |key: &dyn Fn(&BoltPosition) -> f64| {
            let index = (0..positions.len()).max_by(|a, b| key(&positions[*a]).total_cmp(&key(&positions[*b]))).expect("bolts");
            (index, key(&positions[index]))
        };
        if self.plate_shape.is_circular() {
            let limit = edge[0].min(edge[1]);
            let (outer, radius) = farthest(&|bolt| bolt.x.hypot(bolt.y));
            if beyond(self.dimensions[0] * 0.5 - radius, limit) {
                return Err(ForceJointError::BoltEdgeFar { index: outer });
            }
            let (inner, radius) = farthest(&|bolt| -bolt.x.hypot(bolt.y));
            if self.plate_shape == ForceJointPlateShape::Annular && beyond(-radius - self.dimensions[1] * 0.5, limit) {
                return Err(ForceJointError::BoltEdgeFar { index: inner });
            }
            let next = |index: usize| (index + 1) % positions.len();
            let far = |index: &usize| {
                let (bolt, other) = (positions[*index], positions[next(*index)]);
                beyond((bolt.x - other.x).hypot(bolt.y - other.y), spacing)
            };
            return (0..positions.len()).find(far).map_or(Ok(()), |index| Err(ForceJointError::BoltSpacingWide { index }));
        }
        let along_x = self.shear_direction == ForceJointShearDirection::X;
        let along = |bolt: &BoltPosition| if along_x { bolt.x } else { bolt.y };
        let across = |bolt: &BoltPosition| if along_x { bolt.y } else { bolt.x };
        let half = if along_x { self.dimensions } else { [self.dimensions[1], self.dimensions[0]] }.map(|side| side * 0.5);
        for sign in [1.0, -1.0] {
            for (index, distance, limit) in
                [(farthest(&|bolt| sign * along(bolt)), half[0], edge[0]), (farthest(&|bolt| sign * across(bolt)), half[1], edge[1])]
                    .map(|((index, reach), half, limit)| (index, half - reach, limit))
            {
                if beyond(distance, limit) {
                    return Err(ForceJointError::BoltEdgeFar { index });
                }
            }
        }
        // Lines along the force, each with its bolts in order.
        let mut order: Vec<usize> = (0..positions.len()).collect();
        order.sort_by(|a, b| across(&positions[*a]).total_cmp(&across(&positions[*b])));
        let lines: Vec<Vec<usize>> = order
            .chunk_by(|a, b| (across(&positions[*a]) - across(&positions[*b])).abs() < DISTANCE_TOLERANCE)
            .map(|line| {
                let mut line = line.to_vec();
                line.sort_by(|a, b| along(&positions[*a]).total_cmp(&along(&positions[*b])));
                line
            })
            .collect();
        for pair in lines.windows(2) {
            if beyond(across(&positions[pair[1][0]]) - across(&positions[pair[0][0]]), spacing) {
                return Err(ForceJointError::BoltSpacingWide { index: pair[1][0] });
            }
        }
        for (place, line) in lines.iter().enumerate() {
            // p1,i: an inner line staggered with its neighbours has a limit of its own.
            let beside =
                |other: &Vec<usize>| other.iter().any(|a| line.iter().any(|b| (along(&positions[*a]) - along(&positions[*b])).abs() < DISTANCE_TOLERANCE));
            let inner = place > 0 && place + 1 < lines.len() && !beside(&lines[place - 1]) && !beside(&lines[place + 1]);
            let limit = if inner { distances.greatest_inner_spacing } else { spacing };
            if let Some(pair) = line.windows(2).find(|pair| beyond(along(&positions[pair[1]]) - along(&positions[pair[0]]), limit)) {
                return Err(ForceJointError::BoltSpacingWide { index: pair[1] });
            }
        }
        Ok(())
    }
}

/// A micrometre, for distances written at their limit.
const DISTANCE_TOLERANCE: f64 = 1.0e-6;

fn point_segment_distance(point: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let direction = [b[0] - a[0], b[1] - a[1]];
    let length_squared = direction[0].powi(2) + direction[1].powi(2);
    if length_squared <= f64::EPSILON {
        return (point[0] - a[0]).hypot(point[1] - a[1]);
    }
    let t = (((point[0] - a[0]) * direction[0] + (point[1] - a[1]) * direction[1]) / length_squared).clamp(0.0, 1.0);
    (point[0] - a[0] - t * direction[0]).hypot(point[1] - a[1] - t * direction[1])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForceJointError {
    NoBolts,
    BoltOutside { index: usize },
    BoltEdge { index: usize },
    BoltOverlap { index: usize },
    BoltRib { bolt: usize, rib: usize },
    BoltEdgeFar { index: usize },
    BoltSpacingWide { index: usize },
}

impl ForceJointError {
    pub fn message(self) -> String {
        match self {
            Self::NoBolts => tr("Nessun mezzo di unione posizionato").into(),
            Self::BoltOutside { index } => trf("Bullone {index}: posizione fuori dalla piastra", &[("index", &(index + 1))]),
            Self::BoltEdge { index } => trf("Bullone {index}: fascia di rispetto oltre il bordo della piastra", &[("index", &(index + 1))]),
            Self::BoltOverlap { index } => trf("Bullone {index}: interasse insufficiente rispetto al foro precedente", &[("index", &(index + 1))]),
            Self::BoltEdgeFar { index } => trf("Bullone {index}: distanza dal bordo oltre il massimo", &[("index", &(index + 1))]),
            Self::BoltSpacingWide { index } => trf("Bullone {index}: interasse oltre il massimo", &[("index", &(index + 1))]),
            Self::BoltRib { bolt, rib } => {
                trf("Bullone {bolt}: fascia di rispetto interferente con la nervatura {rib}", &[("bolt", &(bolt + 1)), ("rib", &(rib + 1))])
            }
        }
    }
}

use crate::i18n::trf;

#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_structure_norm_ntc2018::Ntc2018;

    #[test]
    fn radial_positions_and_geometry_validation_use_real_dimensions() {
        let mut data = ForceJointData { plate_shape: ForceJointPlateShape::Circular, radial_count: 4, radial_distance: 0.10, ..ForceJointData::sample() };
        assert_eq!(data.bolt_positions().len(), 4);
        assert!(data.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered").is_ok());
        data.radial_distance = 0.30;
        assert_eq!(data.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered"), Err(ForceJointError::BoltOutside { index: 0 }));
    }

    #[test]
    fn annular_plate_validates_inner_diameter_and_bolt_clearance() {
        let mut data = ForceJointData {
            plate_shape: ForceJointPlateShape::Annular,
            dimensions: [0.40, 0.20],
            radial_count: 4,
            radial_distance: 0.14,
            ..ForceJointData::sample()
        };
        assert!(data.is_valid());
        assert!(data.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered").is_ok());
        data.radial_distance = 0.05;
        assert_eq!(data.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered"), Err(ForceJointError::BoltOutside { index: 0 }));
        data.radial_distance = 0.105;
        assert_eq!(data.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered"), Err(ForceJointError::BoltEdge { index: 0 }));
        data.radial_distance = 0.14;
        data.dimensions[1] = data.dimensions[0];
        assert!(!data.is_valid());
    }

    #[test]
    fn weld_openings_use_real_areas_and_validate_plate_containment() {
        let plug = WeldOpeningData::sample();
        let slot = WeldOpeningData { kind: WeldOpeningKind::Slot, length: 0.06, angle: std::f64::consts::FRAC_PI_6, ..WeldOpeningData::sample() };
        let mut data = ForceJointData { weld_openings: vec![plug, slot], ..ForceJointData::sample() };
        assert!(data.is_valid());
        let expected_area = std::f64::consts::PI * 0.02 * 0.02 * 0.25 + 0.02 * (0.06 - 0.02) + std::f64::consts::PI * 0.02 * 0.02 * 0.25;
        assert!((data.weld_openings.iter().map(WeldOpeningData::area).sum::<f64>() - expected_area).abs() < 1.0e-12);
        assert!((data.weld_openings[1].perimeter() - (2.0 * (0.06 - 0.02) + std::f64::consts::PI * 0.02)).abs() < 1.0e-12);
        data.weld_openings[0].position[0] = 0.195;
        assert!(!data.is_valid());
    }

    #[test]
    fn overlapping_bolts_are_rejected() {
        let mut data = ForceJointData::sample();
        data.bolts[1] = data.bolts[0];
        assert_eq!(data.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered"), Err(ForceJointError::BoltOverlap { index: 1 }));
    }

    #[test]
    fn hole_clearance_checks_edges_ribs_and_empty_grids() {
        let mut data = ForceJointData { bolts: vec![BoltPosition { x: 0.195, y: 0.0 }], ..ForceJointData::sample() };
        assert_eq!(data.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered"), Err(ForceJointError::BoltEdge { index: 0 }));
        data.bolts.clear();
        assert_eq!(data.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered"), Err(ForceJointError::NoBolts));
        let mut data = ForceJointData::sample();
        data.ribs.push(JointRibData { position: 0.10, thickness: 0.010, height: 0.10, angle: 0.0 });
        assert_eq!(data.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered"), Err(ForceJointError::BoltRib { bolt: 2, rib: 0 }));
    }

    #[test]
    fn a_new_joint_asks_for_its_dimensions() {
        assert!(!ForceJointData::default().is_valid());
        assert!(ForceJointData::sample().is_valid());
        assert!(!TStubData::default().is_valid());
        assert!(!WeldOpeningData::default().is_valid());
    }

    #[test]
    fn hole_follows_the_code_unless_an_allowance_is_given() {
        // M20 → 21 mm, M24 → 25.5 mm.
        let connector = |d1| ConnectorData { diameter: d1, ..ConnectorData::sample() };
        let mut data = ForceJointData { hole_allowance: None, ..ForceJointData::sample() };
        assert!((data.hole_diameter(&connector(0.020), &Ntc2018).expect("covered") - 0.021).abs() < 1.0e-12);
        assert!((data.hole_diameter(&connector(0.024), &Ntc2018).expect("covered") - 0.0255).abs() < 1.0e-12);
        data.hole_allowance = Some(0.0003);
        assert!((data.hole_diameter(&connector(0.020), &Ntc2018).expect("covered") - 0.0203).abs() < 1.0e-12);
    }

    #[test]
    fn a_rib_of_a_circular_plate_keeps_the_holes_off_it() {
        let rib = |angle| JointRibData { thickness: 0.010, height: 0.10, angle, ..JointRibData::default() };
        let mut data = ForceJointData { plate_shape: ForceJointPlateShape::Circular, ribs: vec![rib(0.0)], ..ForceJointData::sample() };
        assert_eq!(data.rib_segment(&data.ribs[0]), ([-0.20, 0.0], [0.20, 0.0]));
        assert_eq!(data.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered"), Err(ForceJointError::BoltRib { bolt: 0, rib: 0 }));
        data.ribs[0] = rib(std::f64::consts::FRAC_PI_4);
        assert!(data.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered").is_ok());
    }

    #[test]
    fn t_stub_dimensions_are_validated() {
        let mut data = ForceJointData { t_stubs: vec![TStubData::sample()], ..ForceJointData::sample() };
        assert!(data.is_valid());
        data.t_stubs[0].flange_width = 0.19;
        assert!(!data.is_valid());
    }

    /// M20 bolts in 22 mm holes: 1.2 d0 = 26.4 mm, 2.2 d0 = 48.4 mm, 2.4 d0 = 52.8 mm.
    fn plate(dimensions: [f64; 2], thickness: f64, exposure: JointExposure, bolts: &[[f64; 2]]) -> Result<(), ForceJointError> {
        let bolts = bolts.iter().map(|[x, y]| BoltPosition { x: *x, y: *y }).collect();
        let connector = ConnectorData { kind: ConnectorKind::Bolt, ..ConnectorData::sample() };
        ForceJointData { dimensions, thickness, exposure, bolts, ..ForceJointData::sample() }.validate_bolts(&connector, &Ntc2018).expect("covered")
    }

    #[test]
    fn holes_keep_the_least_distances_of_the_table() {
        use JointExposure::NotExposed as Open;
        // Edges at 26 and 27 mm, along and across the force.
        assert_eq!(plate([0.10, 0.10], 0.010, Open, &[[0.024, 0.0]]), Err(ForceJointError::BoltEdge { index: 0 }));
        assert_eq!(plate([0.10, 0.10], 0.010, Open, &[[0.0, -0.024]]), Err(ForceJointError::BoltEdge { index: 0 }));
        assert_eq!(plate([0.10, 0.10], 0.010, Open, &[[0.023, -0.023]]), Ok(()));
        let pair = |dx: f64, dy: f64| plate([0.20, 0.20], 0.010, Open, &[[0.0, 0.0], [dx, dy]]);
        let close = Err(ForceJointError::BoltOverlap { index: 1 });
        assert_eq!((pair(0.048, 0.0), pair(0.0484, 0.0)), (close, Ok(())));
        assert_eq!((pair(0.0, 0.052), pair(0.0, 0.0528)), (close, Ok(())));
        // Staggered: L = √(45² + 28²) = 53.0 mm, √(44² + 28²) = 52.2 mm; lines at 26 mm are under 1.2 d0.
        assert_eq!((pair(0.045, 0.028), pair(0.044, 0.028), pair(0.047, 0.026)), (Ok(()), close, close));
        // Force along Y: the two spacings change place.
        let turned = |dx: f64, dy: f64| {
            let bolts = [[0.0, 0.0], [dx, dy]].map(|[x, y]| BoltPosition { x, y }).to_vec();
            let data = ForceJointData { shear_direction: ForceJointShearDirection::Y, bolts, ..ForceJointData::sample() };
            data.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered")
        };
        assert_eq!((turned(0.050, 0.0), turned(0.0, 0.050)), (close, Ok(())));
        // Eight bolts on a ring of 60 mm: chord 2 · 60 · sin 22.5° = 45.9 mm; of 70 mm: 53.6 mm.
        let ring = |radius: f64| {
            let data = ForceJointData { plate_shape: ForceJointPlateShape::Circular, radial_count: 8, radial_distance: radius, ..ForceJointData::sample() };
            data.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered")
        };
        assert_eq!((ring(0.060), ring(0.070)), (close, Ok(())));
    }

    #[test]
    fn holes_keep_the_largest_distances_of_the_table() {
        use JointExposure::*;
        // t = 10 mm: edge 4t + 40 = 80 mm; spacing min(14t, 200) = 140 mm; resistant steel 8t = 80 mm along, 125 mm across.
        let edge = |exposure, along: f64, across: f64| plate([2.0 * along, 2.0 * across], 0.010, exposure, &[[0.0, 0.0]]);
        let far = Err(ForceJointError::BoltEdgeFar { index: 0 });
        assert_eq!((edge(Exposed, 0.080, 0.080), edge(Exposed, 0.081, 0.080), edge(Exposed, 0.080, 0.081)), (Ok(()), far, far));
        assert_eq!(edge(NotExposed, 0.300, 0.300), Ok(()));
        assert_eq!((edge(WeatheringSteel, 0.080, 0.125), edge(WeatheringSteel, 0.081, 0.125), edge(WeatheringSteel, 0.080, 0.126)), (Ok(()), far, far));
        let pair =
            |exposure, thickness: f64, dx: f64, dy: f64| plate([dx + 0.10, dy + 0.10], thickness, exposure, &[[-dx / 2.0, -dy / 2.0], [dx / 2.0, dy / 2.0]]);
        let wide = Err(ForceJointError::BoltSpacingWide { index: 1 });
        for exposure in [Exposed, NotExposed, WeatheringSteel] {
            assert_eq!((pair(exposure, 0.010, 0.140, 0.0), pair(exposure, 0.010, 0.141, 0.0)), (Ok(()), wide));
            assert_eq!((pair(exposure, 0.010, 0.0, 0.140), pair(exposure, 0.010, 0.0, 0.141)), (Ok(()), wide));
        }
        // t = 20 mm: 14t = 280 mm, so 200 mm, and 175 mm for resistant steel.
        assert_eq!((pair(NotExposed, 0.020, 0.200, 0.0), pair(NotExposed, 0.020, 0.201, 0.0)), (Ok(()), wide));
        assert_eq!((pair(WeatheringSteel, 0.020, 0.175, 0.0), pair(WeatheringSteel, 0.020, 0.176, 0.0)), (Ok(()), wide));
        // An inner staggered line of an exposed joint: 28t = 280 mm; the outer lines keep 140 mm.
        let bolts = [[-0.14, -0.06], [0.0, -0.06], [0.14, -0.06], [-0.07, 0.0], [0.07, 0.0], [-0.14, 0.06], [0.0, 0.06], [0.14, 0.06]];
        assert_eq!(plate([0.40, 0.24], 0.010, Exposed, &bolts), Ok(()));
        let mut wider = bolts;
        (wider[3][0], wider[4][0]) = (-0.10, 0.10);
        assert_eq!(plate([0.40, 0.24], 0.010, Exposed, &wider), Ok(()));
        assert_eq!(plate([0.40, 0.24], 0.010, NotExposed, &wider), Err(ForceJointError::BoltSpacingWide { index: 4 }));
        // Anchors have no largest distance.
        let bolts = [-0.30, 0.30].map(|x| BoltPosition { x, y: 0.0 }).to_vec();
        let base = ForceJointData { dimensions: [1.0, 0.60], bolts, ..ForceJointData::sample() };
        assert_eq!(base.validate_bolts(&ConnectorData::sample(), &Ntc2018).expect("covered"), Ok(()));
    }
}
