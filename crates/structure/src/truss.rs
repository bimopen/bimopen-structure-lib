// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::V3;
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

/// Nodes closer than this are the same.
const SAME: f64 = 1.0e-8;

/// The brace of the panel between a station and the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PanelBrace {
    #[default]
    None,
    /// From the bottom of this station to the top of the next.
    Rising,
    /// From the top of this station to the bottom of the next.
    Falling,
}

/// A place along the truss where its chords have a node; where they meet there is one node only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TrussStation {
    pub position: f64,
    pub bottom: f64,
    pub top: f64,
    /// A member from chord to chord.
    pub post: bool,
    pub brace: PanelBrace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrussRole {
    TopChord,
    BottomChord,
    Post,
    Brace,
}

/// A truss in the plane of X and Z, told station by station.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrussData {
    pub name: String,
    pub stations: Vec<TrussStation>,
    /// Of the top chord, the bottom chord, the posts and the braces.
    pub sections: [usize; 4],
}

impl Default for TrussData {
    fn default() -> Self {
        Self { name: tr("Capriata 1").into(), stations: Vec::new(), sections: [0; 4] }
    }
}

impl TrussData {
    /// Stations in order from left to right, the bottom chord never above the top one, with some depth.
    pub fn is_valid(&self) -> bool {
        let depth = |station: &TrussStation| station.top - station.bottom;
        !self.name.trim().is_empty()
            && self.stations.iter().all(|station| [station.position, station.bottom, station.top].into_iter().all(f64::is_finite) && depth(station) >= 0.0)
            && self.stations.windows(2).all(|pair| pair[1].position - pair[0].position > SAME)
            && self.stations.iter().any(|station| depth(station) > SAME)
            && self.stations.len() > 1
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrussRecord {
    pub data: TrussData,
    pub nodes: Vec<usize>,
    pub members: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrussMemberGeometry {
    pub start: usize,
    pub end: usize,
    pub role: TrussRole,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrussGeometry {
    pub nodes: Vec<V3>,
    pub members: Vec<TrussMemberGeometry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrussError {
    InvalidData,
}

pub fn truss_geometry(data: &TrussData) -> Result<TrussGeometry, TrussError> {
    if !data.is_valid() {
        return Err(TrussError::InvalidData);
    }
    let mut geometry = TrussGeometry { nodes: Vec::new(), members: Vec::new() };
    // The bottom and the top node of each station.
    let mut ends: Vec<[usize; 2]> = Vec::new();
    for station in &data.stations {
        let bottom = geometry.nodes.len();
        geometry.nodes.push(V3::new(station.position, 0.0, station.bottom));
        if station.top - station.bottom > SAME {
            geometry.nodes.push(V3::new(station.position, 0.0, station.top));
        }
        ends.push([bottom, geometry.nodes.len() - 1]);
    }
    let mut add = |start: usize, end: usize, role: TrussRole| geometry.members.push(TrussMemberGeometry { start, end, role });
    for (station, [bottom, top]) in data.stations.iter().zip(&ends) {
        if station.post && bottom != top {
            add(*bottom, *top, TrussRole::Post);
        }
    }
    for (station, pair) in data.stations.iter().zip(ends.windows(2)) {
        let [here, next] = [pair[0], pair[1]];
        add(here[1], next[1], TrussRole::TopChord);
        // Between two places where the chords meet they are one member.
        if here[0] != here[1] || next[0] != next[1] {
            add(here[0], next[0], TrussRole::BottomChord);
        }
        // Where the chords meet the brace would lie on one of them.
        let deep = here[0] != here[1] && next[0] != next[1];
        match station.brace {
            PanelBrace::Rising if deep => add(here[0], next[1], TrussRole::Brace),
            PanelBrace::Falling if deep => add(here[1], next[0], TrussRole::Brace),
            _ => {}
        }
    }
    Ok(geometry)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn station(position: f64, bottom: f64, top: f64, post: bool, brace: PanelBrace) -> TrussStation {
        TrussStation { position, bottom, top, post, brace }
    }

    fn truss(stations: Vec<TrussStation>) -> TrussData {
        TrussData { stations, ..Default::default() }
    }

    fn count(geometry: &TrussGeometry, role: TrussRole) -> usize {
        geometry.members.iter().filter(|member| member.role == role).count()
    }

    fn gable() -> TrussData {
        use PanelBrace::{Falling, None, Rising};
        truss(vec![
            station(0.0, 0.0, 0.0, false, None),
            station(1.5, 0.0, 0.5, true, Falling),
            station(3.0, 0.0, 1.0, true, Rising),
            station(4.5, 0.0, 0.5, true, None),
            station(6.0, 0.0, 0.0, false, None),
        ])
    }

    #[test]
    fn a_gable_truss_has_the_members_of_its_drawing() {
        let geometry = truss_geometry(&gable()).expect("truss");
        // Two ends of one node and three stations of two: 8 nodes, 13 members, as many as 2n − 3 asks.
        assert_eq!((geometry.nodes.len(), geometry.members.len()), (8, 13));
        let counts = [TrussRole::TopChord, TrussRole::BottomChord, TrussRole::Post, TrussRole::Brace].map(|role| count(&geometry, role));
        assert_eq!(counts, [4, 4, 3, 2]);
        assert_eq!(geometry.nodes[4], V3::new(3.0, 0.0, 1.0));
        let braces: Vec<_> = geometry.members.iter().filter(|member| member.role == TrussRole::Brace).map(|member| [member.start, member.end]).collect();
        // The two braces: from 1.50 m down to the middle, and from the middle up to 4.50 m.
        assert_eq!(braces, [[2, 3], [3, 6]]);
    }

    #[test]
    fn parallel_chords_have_their_end_posts() {
        let panel = |position| station(position, 0.0, 1.0, true, PanelBrace::Rising);
        let geometry = truss_geometry(&truss([0.0, 2.0, 4.0].map(panel).to_vec())).expect("truss");
        assert_eq!((geometry.nodes.len(), geometry.members.len()), (6, 9));
        // The brace of the last station has no panel.
        assert_eq!(count(&geometry, TrussRole::Brace), 2);
    }

    #[test]
    fn no_member_is_repeated_where_the_chords_meet() {
        let mut data = gable();
        data.stations.iter_mut().for_each(|station| (station.post, station.brace) = (true, PanelBrace::Rising));
        data.stations.insert(1, station(0.5, 0.0, 0.0, true, PanelBrace::Rising));
        let geometry = truss_geometry(&data).expect("truss");
        let mut keys: Vec<_> = geometry.members.iter().map(|member| (member.start.min(member.end), member.start.max(member.end))).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), geometry.members.len());
        assert!(geometry.members.iter().all(|member| member.start != member.end));
    }

    #[test]
    fn stations_out_of_order_or_without_depth_are_rejected() {
        let refused = |data: &TrussData| assert_eq!(truss_geometry(data), Err(TrussError::InvalidData));
        refused(&TrussData::default());
        let mut data = gable();
        data.stations.swap(1, 2);
        refused(&data);
        data = gable();
        data.stations[2].bottom = 1.5;
        refused(&data);
        refused(&truss(vec![TrussStation::default(), station(2.0, 0.0, 0.0, false, PanelBrace::None)]));
    }
}
