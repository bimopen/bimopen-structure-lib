// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::V3;
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

/// Where the next flight goes from the landing at the head of a flight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StairTurn {
    #[default]
    Straight,
    Left,
    Right,
    /// Beside the flight, on its left.
    Back,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StairFlight {
    pub risers: u32,
    /// Not read for the last flight.
    pub turn: StairTurn,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StairParapet {
    pub height: f64,
    pub thickness: f64,
    /// On the left and on the right going up.
    pub sides: [bool; 2],
}

/// Flights between two beams along their edges, and the landings between them. Zero means not given: `is_valid` rejects it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StairData {
    pub name: String,
    /// Of the beams.
    pub section: usize,
    pub width: f64,
    pub riser: f64,
    pub tread: f64,
    pub flights: Vec<StairFlight>,
    /// Along the flight; a landing that turns to the left or to the right is a square on the width.
    pub landing_length: f64,
    pub landing_thickness: f64,
    /// A landing before the first flight and one after the last.
    pub end_landings: [bool; 2],
    /// A beam across the foot of the first flight and one across the head of the last.
    pub end_beams: [bool; 2],
    pub parapet: Option<StairParapet>,
}

impl Default for StairData {
    fn default() -> Self {
        Self {
            name: tr("Scala 1").into(),
            section: 0,
            width: 0.0,
            riser: 0.0,
            tread: 0.0,
            flights: Vec::new(),
            landing_length: 0.0,
            landing_thickness: 0.0,
            end_landings: [false; 2],
            end_beams: [false; 2],
            parapet: None,
        }
    }
}

fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

impl StairData {
    pub fn is_valid(&self) -> bool {
        let landings = self.flights.len() > 1 || self.end_landings.contains(&true);
        !self.name.trim().is_empty()
            && [self.width, self.riser, self.tread].into_iter().all(positive)
            && !self.flights.is_empty()
            && self.flights.iter().all(|flight| flight.risers > 1)
            && (!landings || (positive(self.landing_length) && positive(self.landing_thickness)))
            && self.parapet.is_none_or(|parapet| positive(parapet.height) && positive(parapet.thickness))
    }

    pub fn rise(&self) -> f64 {
        self.flights.iter().map(|flight| f64::from(flight.risers)).sum::<f64>() * self.riser
    }

    /// Two risers and a tread: the measure of a step going up.
    pub fn step(&self) -> f64 {
        2.0 * self.riser + self.tread
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StairRecord {
    pub data: StairData,
    pub nodes: Vec<usize>,
    pub members: Vec<usize>,
    pub shells: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StairPart {
    Flight,
    EndBeam,
    Landing,
    Parapet,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StairMemberGeometry {
    pub start: usize,
    pub end: usize,
    pub part: StairPart,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StairShellGeometry {
    pub nodes: Vec<usize>,
    pub part: StairPart,
    pub thickness: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StairGeometry {
    pub nodes: Vec<V3>,
    pub members: Vec<StairMemberGeometry>,
    pub shells: Vec<StairShellGeometry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StairError {
    InvalidData,
}

/// The stair from the middle of its first riser at the origin, going up along X.
pub fn stair_geometry(data: &StairData) -> Result<StairGeometry, StairError> {
    if !data.is_valid() {
        return Err(StairError::InvalidData);
    }
    let mut geometry = StairGeometry::default();
    let half = data.width / 2.0;
    let left_of = |along: V3| V3::new(-along.y, along.x, 0.0);
    let (mut foot, mut along) = (V3::ZERO, V3::new(1.0, 0.0, 0.0));
    if data.end_landings[0] {
        geometry.landing(foot - along * data.landing_length, along * data.landing_length, left_of(along), [-half, half], data);
    }
    for (index, flight) in data.flights.iter().enumerate() {
        let left = left_of(along);
        let head = foot + along * (f64::from(flight.risers - 1) * data.tread) + V3::new(0.0, 0.0, f64::from(flight.risers) * data.riser);
        let last = index + 1 == data.flights.len();
        let edges = [half, -half].map(|side| [foot, head].map(|end| geometry.node(end + left * side)));
        for [start, end] in edges {
            geometry.members.push(StairMemberGeometry { start, end, part: StairPart::Flight });
        }
        for (end, there) in [index == 0, last].into_iter().enumerate() {
            if there && data.end_beams[end] {
                geometry.members.push(StairMemberGeometry { start: edges[0][end], end: edges[1][end], part: StairPart::EndBeam });
            }
        }
        if let Some(parapet) = data.parapet {
            let up = V3::new(0.0, 0.0, parapet.height);
            for (side, [start, end]) in edges.into_iter().enumerate().filter(|(side, _)| parapet.sides[*side]) {
                let offset = left * if side == 0 { half } else { -half };
                let nodes = vec![start, end, geometry.node(head + offset + up), geometry.node(foot + offset + up)];
                geometry.shells.push(StairShellGeometry { nodes, part: StairPart::Parapet, thickness: parapet.thickness });
            }
        }
        if last {
            if data.end_landings[1] {
                geometry.landing(head, along * data.landing_length, left, [-half, half], data);
            }
            break;
        }
        let sideways = matches!(flight.turn, StairTurn::Left | StairTurn::Right);
        let depth = along * if sideways { data.width } else { data.landing_length };
        geometry.landing(head, depth, left, [-half, half], data);
        (foot, along) = match flight.turn {
            StairTurn::Straight => (head + depth, along),
            StairTurn::Left => (head + along * half + left * half, left),
            StairTurn::Right => (head + along * half - left * half, -left),
            StairTurn::Back => {
                geometry.landing(head, depth, left, [half, half + data.width], data);
                (head + left * data.width, -along)
            }
        };
    }
    Ok(geometry)
}

impl StairGeometry {
    fn landing(&mut self, start: V3, depth: V3, left: V3, sides: [f64; 2], data: &StairData) {
        let [right, left] = sides.map(|side| left * side);
        let nodes = [start + right, start + depth + right, start + depth + left, start + left].map(|corner| self.node(corner)).to_vec();
        self.shells.push(StairShellGeometry { nodes, part: StairPart::Landing, thickness: data.landing_thickness });
    }

    fn node(&mut self, position: V3) -> usize {
        self.nodes.iter().position(|node| (*node - position).len() < 1.0e-8).unwrap_or_else(|| {
            self.nodes.push(position);
            self.nodes.len() - 1
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stair(turns: &[StairTurn]) -> StairData {
        StairData {
            width: 1.20,
            riser: 0.17,
            tread: 0.29,
            flights: turns.iter().map(|turn| StairFlight { risers: 9, turn: *turn }).collect(),
            landing_length: 1.30,
            landing_thickness: 0.20,
            ..Default::default()
        }
    }

    /// The middle of the head of the last flight.
    fn arrival(geometry: &StairGeometry) -> V3 {
        let [.., one, two] = &geometry.members[..] else { panic!("{geometry:?}") };
        (geometry.nodes[one.end] + geometry.nodes[two.end]) * 0.5
    }

    #[test]
    fn a_flight_rises_by_its_risers_and_runs_by_its_treads() {
        let data = stair(&[StairTurn::Straight]);
        // Nine risers of 17 cm, eight treads of 29 cm.
        assert!((data.rise() - 1.53).abs() < 1.0e-12 && (data.step() - 0.63).abs() < 1.0e-12);
        let geometry = stair_geometry(&data).expect("stair");
        assert!((arrival(&geometry) - V3::new(2.32, 0.0, 1.53)).len() < 1.0e-9);
        assert_eq!((geometry.nodes.len(), geometry.members.len(), geometry.shells.len()), (4, 2, 0));
    }

    #[test]
    fn each_turn_brings_the_next_flight_where_the_drawing_has_it() {
        use StairTurn::{Back, Left, Right, Straight};
        // Two flights of 2.32 m: straight on beyond 1.30 m of landing; turned from the middle of a side of a square of 1.20 m; beside the first.
        for (turn, x, y) in [(Straight, 5.94, 0.0), (Left, 2.92, 2.92), (Right, 2.92, -2.92), (Back, 0.0, 1.20)] {
            let geometry = stair_geometry(&stair(&[turn, Straight])).expect("stair");
            assert!((arrival(&geometry) - V3::new(x, y, 3.06)).len() < 1.0e-9, "{turn:?} {:?}", arrival(&geometry));
            assert_eq!(geometry.shells.len(), if turn == Back { 2 } else { 1 }, "{turn:?}");
            // Every flight stands on the corners of its landing.
            let landing: Vec<usize> = geometry.shells.iter().flat_map(|shell| shell.nodes.clone()).collect();
            assert!(geometry.members[..2].iter().all(|member| landing.contains(&member.end)), "{turn:?}");
            assert!(geometry.members[2..].iter().all(|member| landing.contains(&member.start)), "{turn:?}");
        }
    }

    #[test]
    fn landings_beams_and_parapets_are_where_they_are_asked() {
        let mut data = stair(&[StairTurn::Straight]);
        data.end_landings = [true; 2];
        data.end_beams = [true, false];
        data.parapet = Some(StairParapet { height: 1.0, thickness: 0.08, sides: [false, true] });
        let geometry = stair_geometry(&data).expect("stair");
        let count = |part: StairPart| {
            geometry.members.iter().filter(|member| member.part == part).count() + geometry.shells.iter().filter(|shell| shell.part == part).count()
        };
        assert_eq!([StairPart::Flight, StairPart::EndBeam, StairPart::Landing, StairPart::Parapet].map(count), [2, 1, 2, 1]);
        let parapet = geometry.shells.iter().find(|shell| shell.part == StairPart::Parapet).expect("parapet");
        assert!(parapet.nodes.iter().all(|node| (geometry.nodes[*node].y + 0.60).abs() < 1.0e-9));
        assert!((geometry.nodes[parapet.nodes[2]].z - 2.53).abs() < 1.0e-9);
    }

    #[test]
    fn invalid_flights_or_dimensions_are_rejected() {
        let refused = |data: StairData| assert_eq!(stair_geometry(&data), Err(StairError::InvalidData));
        refused(StairData::default());
        refused(stair(&[]));
        refused(StairData { width: 0.0, ..stair(&[StairTurn::Straight]) });
        refused(StairData { flights: vec![StairFlight { risers: 1, turn: StairTurn::Straight }], ..stair(&[]) });
        refused(StairData { landing_thickness: 0.0, ..stair(&[StairTurn::Back, StairTurn::Straight]) });
        refused(StairData { parapet: Some(StairParapet::default()), ..stair(&[StairTurn::Straight]) });
    }
}
