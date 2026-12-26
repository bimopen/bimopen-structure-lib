// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Loads given on the project's elements rather than on the members derived from them.
//!
//! A point load sits at a place along a beam or column of the project; a floor load is a
//! pressure on a structural floor, carried to the beams under its edges along the span
//! direction. Both are kept in the project by element, so they survive any change of the
//! derived model. Forces are newtons, lengths metres, pressures N/m² (positive downwards).

use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};

use crate::cut::Piece;
use crate::elements::{self, Places};
use crate::geom::{V2, V3};
use crate::i18n::trf;
use serde::{Deserialize, Serialize};

use crate::model::{AnalysisModel, Member, MemberLoad, Node, NodeLoad, Support};
use crate::project_store::{StoreError, opened};

/// The extension namespace of the loads on elements.
pub const NAMESPACE: &str = "bimopen.structure.loads";
/// The only format that is written and read.
pub const FORMAT: u32 = 1;
/// A point load this close to a node goes on the node (metres).
const NODE_TOLERANCE: f64 = 1.0e-6;
/// A node this close to a floor's edge, in plan or in height, is on it (metres).
const EDGE_TOLERANCE: f64 = 1.0e-3;

/// A force and a couple at a place along a beam or column of the project.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ElementPointLoad {
    pub case: usize,
    /// The project element (beam, column, brace).
    pub element: u64,
    /// Where along the element, 0 at its start and 1 at its end.
    pub ratio: f64,
    /// Global components.
    pub force: V3,
    pub moment: V3,
}

/// A pressure on a structural floor of the project.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloorLoad {
    pub case: usize,
    /// The floor element.
    pub element: u64,
    /// Positive downwards.
    pub pressure: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ElementLoads {
    pub point_loads: Vec<ElementPointLoad>,
    pub floor_loads: Vec<FloorLoad>,
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    format: u32,
    loads: ElementLoads,
}

/// The loads on elements as bytes, to keep where the program likes.
pub fn to_bytes(loads: &ElementLoads) -> Result<Vec<u8>, StoreError> {
    serde_json::to_vec(&Envelope { format: FORMAT, loads: loads.clone() }).map_err(|error| StoreError::Encode { detail: error.to_string() })
}

/// Reads the loads on elements back.
pub fn from_bytes(bytes: &[u8]) -> Result<ElementLoads, StoreError> {
    Ok(opened::<Envelope>(bytes, FORMAT)?.loads)
}

#[derive(Clone, Debug, PartialEq)]
pub enum PointLoadError {
    UnknownElement { element: u64 },
    InvalidRatio { element: u64 },
    InvalidCase { case: usize },
}

impl PointLoadError {
    pub fn message(&self) -> String {
        match self {
            Self::UnknownElement { element } => trf("Carico concentrato: l'elemento {element} non ha aste nel modello di calcolo", &[("element", element)]),
            Self::InvalidRatio { element } => {
                trf("Carico concentrato sull'elemento {element}: la posizione deve stare tra inizio e fine", &[("element", element)])
            }
            Self::InvalidCase { case } => trf("Carico concentrato: la condizione di carico {case} non esiste", &[("case", case)]),
        }
    }
}

impl Display for PointLoadError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for PointLoadError {}

/// A model with a node under every point load.
#[derive(Clone, Debug, PartialEq)]
pub struct Expanded {
    pub model: AnalysisModel,
    /// For every member of `model`, the member of the original model it is a piece of.
    pub origin: Vec<usize>,
}

/// Puts the point loads on the model: each one becomes a load on a node, cutting the member
/// it falls on. The cut is exact for the linear analyses; the pieces keep the thermal and pre-strain
/// loads, the stiffness factors and the strengthening of the member they come from, and have its other loads, bars, ribs and
/// hinges where they are along it.
pub fn expand(model: &AnalysisModel, loads: &[ElementPointLoad]) -> Result<Expanded, PointLoadError> {
    let mut out = model.clone();
    let mut origin: Vec<usize> = (0..model.members.len()).collect();
    let mut places = Places::as_they_are(model);
    let mut cuts = Vec::new();
    for load in loads {
        if load.case >= out.load_cases.len() {
            return Err(PointLoadError::InvalidCase { case: load.case });
        }
        if !(0.0..=1.0).contains(&load.ratio) {
            return Err(PointLoadError::InvalidRatio { element: load.element });
        }
        let mut pieces: Vec<usize> = (0..out.members.len()).filter(|index| out.members[*index].source_element == Some(load.element)).collect();
        let Some(first) = pieces.first().copied() else {
            return Err(PointLoadError::UnknownElement { element: load.element });
        };
        // The first piece keeps the element's start; the others follow by distance from it.
        let start = out.nodes[out.members[first].start].position;
        pieces.sort_by(|a, b| (out.nodes[out.members[*a].start].position - start).len().total_cmp(&(out.nodes[out.members[*b].start].position - start).len()));
        let lengths: Vec<f64> = pieces.iter().map(|index| member_length(&out, *index)).collect();
        let mut distance = load.ratio * lengths.iter().sum::<f64>();
        let mut place = 0;
        while place + 1 < pieces.len() && distance > lengths[place] {
            distance -= lengths[place];
            place += 1;
        }
        let (member, length) = (pieces[place], lengths[place]);
        let node = if distance <= NODE_TOLERANCE {
            out.members[member].start
        } else if distance >= length - NODE_TOLERANCE {
            out.members[member].end
        } else {
            origin.push(origin[member]);
            let line = &mut places.members[origin[member]];
            if let Some(place) = line.iter().position(|piece| piece.member == member) {
                let whole = line[place];
                line[place].end = whole.start + distance;
                line.insert(place + 1, Piece { member: out.members.len(), start: whole.start + distance, end: whole.end });
            }
            split(&mut out, member, distance / length)
        };
        cuts.push(NodeLoad { case: load.case, node, force: load.force, moment: load.moment });
    }
    // The new nodes are named by the new loads alone.
    elements::carry(&mut out, &mut places);
    out.node_loads.extend(cuts);
    Ok(Expanded { model: out, origin })
}

fn member_length(model: &AnalysisModel, member: usize) -> f64 {
    (model.nodes[model.members[member].end].position - model.nodes[model.members[member].start].position).len()
}

/// Cuts a member at `t` of its length; the second piece goes last, and what is on the member is left for `carry`. Returns the new node.
fn split(model: &mut AnalysisModel, member: usize, t: f64) -> usize {
    let data = model.members[member].clone();
    let (a, b) = (model.nodes[data.start].position, model.nodes[data.end].position);
    let node = model.nodes.len();
    model.nodes.push(Node { name: format!("N{}", node + 1), position: a + (b - a) * t, support: Support::FREE, springs: [0.0; 6], mass: [0.0; 6] });
    model.members[member].end = node;
    model.members[member].releases[1] = [false; 3];
    model.members.push(Member { start: node, releases: [[false; 3], data.releases[1]], ..data });
    node
}

/// A floor's pressure carried to the members under its edges.
#[derive(Clone, Debug, PartialEq)]
pub struct Distributed {
    pub member_loads: Vec<MemberLoad>,
    /// The force that reached members (N).
    pub applied: f64,
    /// The force of the edge lengths with no member under them (N).
    pub unsupported: f64,
}

/// Carries a pressure on a floor to the members along its edges, one way along `span`.
///
/// Every strip of floor parallel to `span` gives half of its load to each of the two edges
/// it ends on, so an edge parallel to the span carries nothing. `polygon` is the floor's
/// outline in plan, `elevation` the height of the members that carry it. The load on a member
/// varies linearly between its ends.
pub fn distribute(model: &AnalysisModel, case: usize, pressure: f64, polygon: &[V2], elevation: f64, span: V2) -> Distributed {
    let mut out = Distributed { member_loads: Vec::new(), applied: 0.0, unsupported: 0.0 };
    let count = polygon.len();
    let span_length = span.len();
    if count < 3 || span_length <= 0.0 {
        return out;
    }
    let span = span * (1.0 / span_length);
    let area: f64 = (0..count).map(|index| polygon[index].cross(polygon[(index + 1) % count])).sum::<f64>().abs() / 2.0;
    let plan = |node: usize| {
        let p = model.nodes[node].position;
        (V2::new(p.x, p.y), p.z)
    };
    for edge in 0..count {
        let (p, q) = (polygon[edge], polygon[(edge + 1) % count]);
        let length = (q - p).len();
        if length <= EDGE_TOLERANCE {
            continue;
        }
        let along = (q - p) * (1.0 / length);
        let skew = along.cross(span).abs();
        if skew <= 1.0e-9 {
            continue;
        }
        let line_load = |s: f64| pressure * chord(polygon, edge, p + along * s, span) / 2.0 * skew;
        // The place along the edge of a node on it.
        let place = |node: usize| {
            let (point, z) = plan(node);
            let s = (point - p).dot(along);
            let off = (point - p).cross(along).abs();
            ((z - elevation).abs() <= EDGE_TOLERANCE && off <= EDGE_TOLERANCE && s >= -EDGE_TOLERANCE && s <= length + EDGE_TOLERANCE)
                .then_some(s.clamp(0.0, length))
        };
        for (index, member) in model.members.iter().enumerate() {
            let (Some(start), Some(end)) = (place(member.start), place(member.end)) else { continue };
            let covered = (end - start).abs();
            if covered <= EDGE_TOLERANCE {
                continue;
            }
            // Sampled just inside the member, clear of the polygon's corners.
            let inset = covered * 1.0e-6;
            let toward = (end - start).signum();
            let (w_start, w_end) = (line_load(start + toward * inset), line_load(end - toward * inset));
            out.applied += (w_start + w_end) / 2.0 * covered;
            out.member_loads.push(MemberLoad {
                case,
                member: index,
                global_force_per_length: V3::new(0.0, 0.0, -w_start),
                global_force_per_length_end: Some(V3::new(0.0, 0.0, -w_end)),
                ..MemberLoad::default()
            });
        }
    }
    out.unsupported = (pressure * area - out.applied).max(0.0);
    out
}

/// The length of the strip of floor that starts at `point` on edge `edge` and runs along `span`.
fn chord(polygon: &[V2], edge: usize, point: V2, span: V2) -> f64 {
    let count = polygon.len();
    let mut nearest = [f64::INFINITY; 2];
    for other in (0..count).filter(|other| *other != edge) {
        let (a, b) = (polygon[other], polygon[(other + 1) % count]);
        let side = b - a;
        let denominator = span.cross(side);
        if denominator.abs() <= 1.0e-12 {
            continue;
        }
        let t = (a - point).cross(side) / denominator;
        let u = (a - point).cross(span) / denominator;
        if (-1.0e-9..=1.0 + 1.0e-9).contains(&u) && t.abs() > 1.0e-9 {
            let way = usize::from(t < 0.0);
            nearest[way] = nearest[way].min(t.abs());
        }
    }
    // The floor lies on one side of its edge: the strip runs towards the side that is inside.
    let inside = |way: usize| {
        let reach = nearest[way];
        reach.is_finite() && contains(polygon, point + span * (if way == 0 { 1.0 } else { -1.0 } * reach / 2.0))
    };
    if inside(0) {
        nearest[0]
    } else if inside(1) {
        nearest[1]
    } else {
        0.0
    }
}

fn contains(polygon: &[V2], point: V2) -> bool {
    let count = polygon.len();
    let mut inside = false;
    for index in 0..count {
        let (a, b) = (polygon[index], polygon[(index + 1) % count]);
        if (a.y > point.y) != (b.y > point.y) && point.x < a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// The reinforcement of each member of `model` from that of its pieces in `designed` (a copy of
/// `expanded.model` with reinforcement laid out piece by piece): the stretches and stirrup
/// blocks of every piece placed back along the whole member, in order.
pub fn gather_reinforcement(model: &AnalysisModel, expanded: &Expanded, designed: &AnalysisModel) -> BTreeMap<usize, crate::MemberReinforcementData> {
    let mut pieces: BTreeMap<usize, Vec<(f64, f64, usize)>> = BTreeMap::new();
    for (piece, member) in expanded.origin.iter().enumerate() {
        let (Some(data), Some(piece_data)) = (model.members.get(*member), designed.members.get(piece)) else { continue };
        if !designed.member_reinforcement.contains_key(&piece) {
            continue;
        }
        let a = model.nodes[data.start].position;
        let axis = model.nodes[data.end].position - a;
        let length = axis.len();
        if length <= 0.0 {
            continue;
        }
        let along = |node: usize| (designed.nodes[node].position - a).dot(axis) / (length * length);
        pieces.entry(*member).or_default().push((along(piece_data.start), along(piece_data.end), piece));
    }
    let mut gathered = BTreeMap::new();
    for (member, mut parts) in pieces {
        parts.sort_by(|x, y| x.0.total_cmp(&y.0));
        let first = &designed.member_reinforcement[&parts[0].2];
        if parts.len() == 1 {
            gathered.insert(member, first.clone());
            continue;
        }
        let mut whole = first.clone();
        whole.longitudinal_sections.clear();
        whole.stirrup_blocks.clear();
        for (from, to, piece) in &parts {
            let data = &designed.member_reinforcement[piece];
            let place = |start: f64| from + start.clamp(0.0, 1.0) * (to - from);
            for section in data.sections() {
                if whole.longitudinal_sections.last().is_none_or(|last: &crate::RebarSectionData| last.layers != section.layers) {
                    whole.longitudinal_sections.push(crate::RebarSectionData { start: place(section.start), layers: section.layers.clone() });
                }
            }
            for block in data.blocks() {
                if whole.stirrup_blocks.last().is_none_or(|last: &crate::StirrupBlock| (last.spacing - block.spacing).abs() > 1.0e-9) {
                    whole.stirrup_blocks.push(crate::StirrupBlock { start: place(block.start), spacing: block.spacing });
                }
            }
            whole.shear.spacing = whole.shear.spacing.max(data.shear.spacing);
        }
        if let Some(first) = whole.longitudinal_sections.first_mut() {
            first.start = 0.0;
        }
        if let Some(first) = whole.stirrup_blocks.first_mut() {
            first.start = 0.0;
        }
        gathered.insert(member, whole);
    }
    gathered
}
