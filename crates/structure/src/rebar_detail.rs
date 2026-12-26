// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Detailed reinforcement: every bar of the structure as an object with its place.
//!
//! The calculation stores reinforcement as quantities: layers of bars in a member section,
//! stirrup diameter and spacing, a mesh diameter and spacing on a plate. This module turns
//! those quantities into bars: a polyline of the bar's axis in space, its diameter and shape,
//! and a mark shared by the bars that are cut and bent alike. Anchorages and laps are
//! those of the code of the project.
//!
//! One interface for everything that places bars: a [`RebarDetailer`] reads the analysis model
//! and adds bars (or says what it could not draw) to a [`RebarModel`]. [`DETAILERS`] lists
//! them; a calculation that designs new reinforcement adds its detailer there, so the drawing
//! grows with the calculation. Nothing is invented: a bar is placed only where the model holds
//! the reinforcement, and what the data does not settle is reported as a [`MissingDetail`].
//!
//! Lengths are metres, along the bar's axis through the bend points (the bending radii are not
//! deducted); weights are kilograms.

use std::collections::BTreeMap;
use std::f64::consts::FRAC_1_SQRT_2;

use crate::geom::V3;
use crate::i18n::trf;
use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{Answer, NormPlugin, RcAnchorage, RcAnchoredBar, RcBarPlace};
use serde::{Deserialize, Serialize};

use crate::model::{AnalysisModel, MaterialData, MaterialKind, MemberKind, RebarLayerData, Support};

/// Density of reinforcing steel (kg/m³).
const STEEL_DENSITY: f64 = 7850.0;
/// Two members are collinear when the cosine of their angle is above this (5°).
const COLLINEAR: f64 = 0.996;
/// The shape of a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BarShape {
    Straight,
    /// Bent at 90° at one or both ends.
    Bent,
    /// A straight tie with 135° hooks at both ends.
    Hooked,
    /// A closed stirrup with two 135° hooks.
    Stirrup,
}

/// What a bar does in its element.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BarRole {
    /// A bar of a member that runs its whole length.
    Longitudinal,
    /// A shorter bar added where a member needs more (at supports, at midspan).
    Additional,
    Stirrup,
    /// An inner leg of the stirrups.
    Tie,
    /// A stirrup of a beam–column joint.
    JointStirrup,
    /// A bar of a plate or wall mesh.
    Mesh,
    /// A bar of a footing mesh.
    FootingMesh,
}

/// The element a bar belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BarHost {
    Member(usize),
    Shell(usize),
    Node(usize),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bar {
    /// The mark ("posizione"), shared by the bars cut and bent alike; 0 until marks are given.
    pub mark: u32,
    pub host: BarHost,
    /// The project element the host comes from.
    pub element: Option<u64>,
    pub role: BarRole,
    pub shape: BarShape,
    pub diameter: f64,
    /// The bar's axis, end to end.
    pub points: Vec<V3>,
    /// A check of the calculation uses this bar; false for bars no check reads yet.
    pub verified: bool,
}

impl Bar {
    /// The lengths of the straight parts, in order.
    pub fn segments(&self) -> Vec<f64> {
        self.points.windows(2).map(|pair| (pair[1] - pair[0]).len()).collect()
    }

    pub fn length(&self) -> f64 {
        self.segments().iter().sum()
    }

    pub fn weight(&self) -> f64 {
        unit_weight(self.diameter) * self.length()
    }

    /// The angles between consecutive straight parts (degrees, 0 = straight on).
    fn bends(&self) -> Vec<f64> {
        self.points
            .windows(3)
            .map(|three| {
                let (a, b) = (three[1] - three[0], three[2] - three[1]);
                let cosine = a.dot(b) / (a.len() * b.len()).max(f64::MIN_POSITIVE);
                cosine.clamp(-1.0, 1.0).acos().to_degrees()
            })
            .collect()
    }

    /// What makes two bars the same mark: diameter, shape, straight parts and bends to 1 mm and 1°.
    fn mark_key(&self) -> (i64, BarShape, Vec<i64>, Vec<i64>) {
        let millimetres = |value: f64| (value * 1000.0).round() as i64;
        (
            millimetres(self.diameter * 10.0),
            self.shape,
            self.segments().into_iter().map(millimetres).collect(),
            self.bends().into_iter().map(|angle| angle.round() as i64).collect(),
        )
    }
}

/// Mass per metre of a bar (kg/m).
pub fn unit_weight(diameter: f64) -> f64 {
    STEEL_DENSITY * std::f64::consts::PI * diameter * diameter / 4.0
}

/// Something the data does not settle, so it is not drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MissingReason {
    /// The concrete or steel values of the member are not usable.
    Material,
    /// The section is not a rectangle the bars can be placed in.
    Section,
    /// The base of a column has no footing to anchor its bars in.
    BaseAnchorage,
    /// Bent-up shear bars: the data gives their area and spacing, not their place.
    BentBars,
    /// A footing without reinforcement data.
    FootingReinforcement,
    /// A footing on a single pile.
    PileFooting,
    /// The cages of the piles under a footing.
    PileCage,
    /// The bars that tie a footing to its column or to its piles.
    /// Joint stirrups at a node without a column or without a beam.
    JointWithoutMembers,
    /// The confined and dissipative zones of a wall.
    WallZones,
    /// Bars added to a plate and against its punching.
    PlateZones,
    /// A shell whose geometry cannot hold a mesh.
    ShellGeometry,
    /// The code of the project gives no anchorage or no hooks.
    Code,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MissingDetail {
    pub host: BarHost,
    /// The name of the member, node or shell.
    pub name: String,
    pub reason: MissingReason,
}

impl MissingDetail {
    pub fn message(&self) -> String {
        let name: &dyn std::fmt::Display = &self.name;
        let args = [("name", name)];
        match self.reason {
            MissingReason::Material => trf("Asta {name}: dati del calcestruzzo o dell'acciaio mancanti, ferri non generati", &args),
            MissingReason::Section => trf("Asta {name}: sezione non rettangolare o non valida, ferri non generati", &args),
            MissingReason::BaseAnchorage => trf("Asta {name}: ancoraggio alla base non disegnato, manca la fondazione sotto il nodo", &args),
            MissingReason::BentBars => trf("Asta {name}: ferri piegati a taglio non disegnati, la loro posizione non è nei dati", &args),
            MissingReason::FootingReinforcement => trf("Nodo {name}: armatura del plinto non definita", &args),
            MissingReason::PileFooting => trf("Nodo {name}: plinto su palo singolo, armature non disegnate", &args),
            MissingReason::PileCage => trf("Nodo {name}: armature dei pali non disegnate", &args),
            MissingReason::JointWithoutMembers => trf("Nodo {name}: staffe di nodo senza pilastro o senza trave, non disegnate", &args),
            MissingReason::WallZones => trf("Guscio {name}: zone rinforzate della parete non disegnate", &args),
            MissingReason::PlateZones => trf("Guscio {name}: barre aggiuntive e a punzonamento non disegnate", &args),
            MissingReason::Code => trf("{name}: la norma del progetto non dà ancoraggi e uncini, ferri non generati", &args),
            MissingReason::ShellGeometry => trf("Guscio {name}: geometria non valida, rete non generata", &args),
        }
    }
}

/// A row of the bar schedule: one mark.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScheduleRow {
    pub mark: u32,
    pub diameter: f64,
    pub shape: BarShape,
    pub role: BarRole,
    /// The straight parts of one bar.
    pub segments: Vec<f64>,
    /// The length of one bar.
    pub length: f64,
    pub count: usize,
    pub total_length: f64,
    pub weight: f64,
}

/// The bars of the structure and what could not be drawn.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RebarModel {
    pub bars: Vec<Bar>,
    pub missing: Vec<MissingDetail>,
}

impl RebarModel {
    pub fn add(&mut self, bar: Bar) {
        if bar.points.len() >= 2 && bar.diameter > 0.0 && bar.length() > 0.0 {
            self.bars.push(bar);
        }
    }

    pub fn report(&mut self, host: BarHost, name: impl Into<String>, reason: MissingReason) {
        let detail = MissingDetail { host, name: name.into(), reason };
        if !self.missing.contains(&detail) {
            self.missing.push(detail);
        }
    }

    /// Gives every bar its mark: bars cut and bent alike share one, numbered by first appearance.
    pub fn assign_marks(&mut self) {
        let mut marks: BTreeMap<(i64, BarShape, Vec<i64>, Vec<i64>), u32> = BTreeMap::new();
        for bar in &mut self.bars {
            let next = marks.len() as u32 + 1;
            bar.mark = *marks.entry(bar.mark_key()).or_insert(next);
        }
    }

    /// The bar schedule, by mark.
    pub fn schedule(&self) -> Vec<ScheduleRow> {
        let mut rows: BTreeMap<u32, ScheduleRow> = BTreeMap::new();
        for bar in &self.bars {
            let row = rows.entry(bar.mark).or_insert_with(|| ScheduleRow {
                mark: bar.mark,
                diameter: bar.diameter,
                shape: bar.shape,
                role: bar.role,
                segments: bar.segments(),
                length: bar.length(),
                count: 0,
                total_length: 0.0,
                weight: 0.0,
            });
            row.count += 1;
            row.total_length += bar.length();
            row.weight += bar.weight();
        }
        rows.into_values().collect()
    }

    pub fn total_weight(&self) -> f64 {
        self.bars.iter().map(Bar::weight).sum()
    }

    pub fn bars_of(&self, host: BarHost) -> impl Iterator<Item = &Bar> {
        self.bars.iter().filter(move |bar| bar.host == host)
    }
}

/// Something that places bars from what the analysis model holds.
pub trait RebarDetailer {
    fn detail(&self, model: &AnalysisModel, out: &mut RebarModel, norm: &dyn NormPlugin);
}

/// The detailers, in the order they run.
pub const DETAILERS: &[&dyn RebarDetailer] = &[&MemberDetailer, &JointDetailer, &ShellDetailer, &FootingDetailer];

/// Every bar of the model, with marks given.
pub fn detail_model(model: &AnalysisModel, norm: &dyn NormPlugin) -> RebarModel {
    let mut out = RebarModel::default();
    for detailer in DETAILERS {
        detailer.detail(model, &mut out, norm);
    }
    out.assign_marks();
    out
}

/// How well a bar is bonded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bond {
    Good,
    Poor,
}

/// Bond of a bar by its place in the pour, as the code of the project says.
pub(crate) fn bond_of(place: &RcBarPlace, norm: &dyn NormPlugin) -> Answer<Bond> {
    Ok(if norm.bar_well_bonded(place)? { Bond::Good } else { Bond::Poor })
}

/// The anchorage of a bar of `diameter` in the concrete and steel of `data`.
pub fn anchorage(data: &MaterialData, diameter: f64, bond: Bond, norm: &dyn NormPlugin) -> Result<RcAnchorage, AnalysisError> {
    let fctm = data.concrete_mean_tensile_strength(norm)?;
    let valid = [fctm, data.gamma_concrete, data.yield_strength, data.gamma_rebar, diameter].iter().all(|value| value.is_finite() && *value > 0.0);
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Material, index: 0 });
    }
    Ok(norm.bar_anchorage(&RcAnchoredBar {
        diameter,
        well_bonded: bond == Bond::Good,
        concrete_mean_tensile_strength: fctm,
        concrete_safety_factor: data.gamma_concrete,
        steel_design_strength: data.yield_strength / data.gamma_rebar,
    })?)
}

/// A member's frame: start, axes and length; local z is "up" as in the solver.
#[derive(Clone, Copy)]
pub(crate) struct Frame {
    origin: V3,
    pub(crate) x: V3,
    pub(crate) y: V3,
    pub(crate) z: V3,
    pub(crate) length: f64,
}

impl Frame {
    pub(crate) fn of(model: &AnalysisModel, member: usize) -> Option<Self> {
        let data = model.members.get(member)?;
        let (a, b) = (model.nodes.get(data.start)?.position, model.nodes.get(data.end)?.position);
        let length = (b - a).len();
        if length.is_nan() || length <= 1.0e-9 {
            return None;
        }
        let [x, y, z] = crate::solver::member_axes(model, data);
        // The section of a beam sits where its element's justification puts it, not on the axis.
        let [left, up] = data.source_element.and_then(|element| model.element_section_offsets.get(&element).copied()).unwrap_or([0.0, 0.0]);
        let origin = if x.z.abs() < 0.95 { a + y * left + z * up } else { a };
        Some(Self { origin, x, y, z, length })
    }

    fn at(&self, station: f64, y: f64, z: f64) -> V3 {
        self.origin + self.x * station + self.y * y + self.z * z
    }
}

/// Width (along local y) and height (along local z) of a rectangular section, as the checks take them.
fn dimensions(model: &AnalysisModel, member: usize) -> Option<(f64, f64)> {
    crate::SectionShape::rectangle(model, model.members.get(member)?.section)
}

fn is_reinforced_concrete(model: &AnalysisModel, member: usize) -> Option<&MaterialData> {
    let material = model.members.get(member)?.material;
    model.project.material_data.get(&material).filter(|data| data.kind == MaterialKind::ReinforcedConcrete)
}

pub(crate) fn is_column(model: &AnalysisModel, member: usize, frame: &Frame) -> bool {
    model.members[member].kind == MemberKind::Column || frame.x.z.abs() > 0.95
}

/// How a bar ends at one end of its member.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BarEnd {
    /// Beyond the member's end along its axis (negative: short of it).
    extension: f64,
    /// A 90° leg: its direction and length.
    leg: Option<(V3, f64)>,
}

/// Places the bars of the reinforced-concrete members that have reinforcement of their own:
/// longitudinal, additional, stirrups and ties.
pub struct MemberDetailer;

impl RebarDetailer for MemberDetailer {
    fn detail(&self, model: &AnalysisModel, out: &mut RebarModel, norm: &dyn NormPlugin) {
        for member in 0..model.members.len() {
            if is_reinforced_concrete(model, member).is_some() {
                detail_member(model, member, out, norm);
            }
        }
    }
}

/// One kind of bar of a member: the same depth, side offset and diameter in every stretch.
struct Slot {
    layer: RebarLayerData,
    /// Bars in each stretch of the member.
    counts: Vec<u32>,
}

fn detail_member(model: &AnalysisModel, member: usize, out: &mut RebarModel, norm: &dyn NormPlugin) {
    let name = model.members[member].name.clone();
    let host = BarHost::Member(member);
    let (Some(data), Some(frame)) = (is_reinforced_concrete(model, member), Frame::of(model, member)) else { return };
    let Some((width, height)) = dimensions(model, member) else {
        out.report(host, name, MissingReason::Section);
        return;
    };
    if let Err(error) = anchorage(data, 0.016, Bond::Good, norm) {
        out.report(host, name, if matches!(error, AnalysisError::Norm { .. }) { MissingReason::Code } else { MissingReason::Material });
        return;
    }
    // Only reinforcement given to the member (designed or typed in) is drawn: the project's
    // default layers are not sized for its section.
    if !model.member_reinforcement.contains_key(&member) {
        return;
    }
    let element = model.members[member].source_element;
    let Ok(cover) = model.member_cover(member, norm) else {
        out.report(host, name, MissingReason::Code);
        return;
    };
    let reinforcement = model.member_reinforcement(member);
    let stirrup = reinforcement.shear.stirrup_diameter.max(0.0);

    // The stretches of constant reinforcement, and the bars that are alike across them.
    let sections = reinforcement.sections();
    let stretches: Vec<(f64, f64, &[RebarLayerData])> = sections
        .iter()
        .enumerate()
        .map(|(index, section)| (section.start.clamp(0.0, 1.0), sections.get(index + 1).map_or(1.0, |next| next.start.clamp(0.0, 1.0)), &section.layers[..]))
        .filter(|(start, end, _)| end > start)
        .collect();
    let key = |layer: &RebarLayerData| ((layer.depth * 1e4).round() as i64, (layer.position * 1e4).round() as i64, (layer.diameter * 1e5).round() as i64);
    let mut slots: BTreeMap<(i64, i64, i64), Slot> = BTreeMap::new();
    for (index, (_, _, layers)) in stretches.iter().enumerate() {
        for layer in layers.iter().filter(|layer| layer.count > 0 && layer.diameter > 0.0) {
            let slot = slots.entry(key(layer)).or_insert_with(|| Slot { layer: *layer, counts: vec![0; stretches.len()] });
            slot.counts[index] += layer.count;
        }
    }

    for slot in slots.values() {
        let layer = slot.layer;
        let z = height / 2.0 - layer.depth;
        let inner = (width / 2.0 - cover - stirrup - layer.diameter / 2.0).max(0.0);
        let most = slot.counts.iter().copied().max().unwrap_or(0);
        let fewest = slot.counts.iter().copied().min().unwrap_or(0);
        let place = |index: u32| if most == 1 { layer.position } else { layer.position - inner + 2.0 * inner * f64::from(index) / f64::from(most - 1) };
        // The bars present everywhere take places spread over the width; the others fill the rest.
        let continuous: Vec<u32> =
            (0..fewest).map(|bar| if fewest == 1 { most / 2 } else { (f64::from(bar) * f64::from(most - 1) / f64::from(fewest - 1)).round() as u32 }).collect();
        let others: Vec<u32> = (0..most).filter(|index| !continuous.contains(index)).collect();
        let Ok(bond) = bond_of(&RcBarPlace { height, from_top: layer.depth, slope: frame.x.z.abs() }, norm) else {
            out.report(host, name, MissingReason::Code);
            return;
        };
        let Ok(anchor) = anchorage(data, layer.diameter, bond, norm) else { continue };
        for index in &continuous {
            add_member_bar(
                model,
                member,
                &frame,
                (width, height),
                (place(*index), z),
                layer.diameter,
                &anchor,
                (0.0, frame.length),
                BarRole::Longitudinal,
                element,
                out,
                norm,
            );
        }
        // Additional bars: the k-th bar beyond the continuous ones, over each run of stretches that has it.
        for (level, index) in others.iter().enumerate() {
            let needed = fewest + level as u32 + 1;
            let mut run_start: Option<usize> = None;
            for stretch in 0..=stretches.len() {
                let present = stretch < stretches.len() && slot.counts[stretch] >= needed;
                match (present, run_start) {
                    (true, None) => run_start = Some(stretch),
                    (false, Some(first)) => {
                        let from = stretches[first].0 * frame.length;
                        let to = stretches[stretch - 1].1 * frame.length;
                        // Past an inner boundary the bar goes on by its anchorage length.
                        let from = if first == 0 { 0.0 } else { (from - anchor.straight).max(0.0) };
                        let to = if stretch == stretches.len() { frame.length } else { (to + anchor.straight).min(frame.length) };
                        add_member_bar(
                            model,
                            member,
                            &frame,
                            (width, height),
                            (place(*index), z),
                            layer.diameter,
                            &anchor,
                            (from, to),
                            BarRole::Additional,
                            element,
                            out,
                            norm,
                        );
                        run_start = None;
                    }
                    _ => {}
                }
            }
        }
    }

    if add_stirrups(model, member, &frame, (width, height), cover, out, norm).is_err() {
        out.report(host, name.clone(), MissingReason::Code);
    }
    if reinforcement.shear.bent_bars.is_some() {
        out.report(host, name, MissingReason::BentBars);
    }
}

/// A bar of a member from station `from` to `to`, with its ends where it reaches the member's ends.
#[allow(clippy::too_many_arguments)]
fn add_member_bar(
    model: &AnalysisModel,
    member: usize,
    frame: &Frame,
    size: (f64, f64),
    place: (f64, f64),
    diameter: f64,
    anchor: &RcAnchorage,
    (from, to): (f64, f64),
    role: BarRole,
    element: Option<u64>,
    out: &mut RebarModel,
    norm: &dyn NormPlugin,
) {
    let (y, z) = place;
    let start = (from <= 1.0e-9).then(|| bar_end(model, member, frame, size, place, anchor, 0, out, norm)).transpose();
    let end = (to >= frame.length - 1.0e-9).then(|| bar_end(model, member, frame, size, place, anchor, 1, out, norm)).transpose();
    let (Ok(start), Ok(end)) = (start, end) else {
        out.report(BarHost::Member(member), model.members[member].name.clone(), MissingReason::Code);
        return;
    };
    let a = frame.at(from - start.map_or(0.0, |end| end.extension), y, z);
    let b = frame.at(to + end.map_or(0.0, |end| end.extension), y, z);
    if (b - a).dot(frame.x) <= 0.0 {
        return;
    }
    let mut points = Vec::with_capacity(4);
    if let Some((direction, length)) = start.and_then(|end| end.leg) {
        points.push(a + direction * length);
    }
    points.push(a);
    points.push(b);
    if let Some((direction, length)) = end.and_then(|end| end.leg) {
        points.push(b + direction * length);
    }
    let shape = if points.len() > 2 { BarShape::Bent } else { BarShape::Straight };
    out.add(Bar { mark: 0, host: BarHost::Member(member), element, role, shape, diameter, points, verified: true });
}

/// The direction from a bar towards the inside of the section: across the nearer face.
fn inward(frame: &Frame, size: (f64, f64), (y, z): (f64, f64)) -> V3 {
    let (width, height) = size;
    if z.abs() / height >= y.abs() / width { frame.z * if z > 0.0 { -1.0 } else { 1.0 } } else { frame.y * if y > 0.0 { -1.0 } else { 1.0 } }
}

/// How a bar ends at end `which` (0 start, 1 end) of its member.
///
/// - A collinear member of the same kind goes on: the bars lap. The lower column, or the
///   member with the lower index, carries its bars on by the lap length; the other stops at the node.
/// - Other members meet there: the bar enters the deepest of them. Straight when its anchorage
///   fits before the far face (less the cover), else it runs to the far face and turns 90°
///   inwards with the leg that makes up the bent anchorage, at least five diameters.
/// - The base of a column on a footing: down into the footing above its bottom mesh, then a
///   90° foot outwards when the straight part is not enough.
/// - A base with nothing under it is reported; a free end stops at the cover.
#[allow(clippy::too_many_arguments)]
fn bar_end(
    model: &AnalysisModel,
    member: usize,
    frame: &Frame,
    size: (f64, f64),
    place: (f64, f64),
    anchor: &RcAnchorage,
    which: usize,
    out: &mut RebarModel,
    norm: &dyn NormPlugin,
) -> Answer<BarEnd> {
    let data = &model.members[member];
    let node = if which == 0 { data.start } else { data.end };
    let outward = if which == 0 { frame.x * -1.0 } else { frame.x };
    let column = is_column(model, member, frame);
    let others: Vec<(usize, Frame)> = (0..model.members.len())
        .filter(|other| *other != member && (model.members[*other].start == node || model.members[*other].end == node))
        .filter_map(|other| Frame::of(model, other).map(|frame| (other, frame)))
        .collect();
    let straight = BarEnd { extension: 0.0, leg: None };

    if let Some((other, _)) = others.iter().find(|(other, other_frame)| {
        other_frame.x.dot(frame.x).abs() >= COLLINEAR && is_column(model, *other, other_frame) == column && is_reinforced_concrete(model, *other).is_some()
    }) {
        let carries = if column {
            // The node is the top of this column: its bars go up into the column above.
            let other_end = if which == 0 { data.end } else { data.start };
            model.nodes[node].position.z > model.nodes[other_end].position.z
        } else {
            member < *other
        };
        return Ok(if carries { BarEnd { extension: anchor.lap, leg: None } } else { straight });
    }

    // The deepest member met, measured along this bar.
    // Its section may sit off the node (a beam hangs from its top): `shift` is how far its centre
    // lies beyond the node along this bar.
    let at = model.nodes[node].position;
    let support = others
        .iter()
        .filter_map(|(other, other_frame)| {
            dimensions(model, *other)
                .map(|(w, h)| (*other, outward.dot(other_frame.y).abs() * w + outward.dot(other_frame.z).abs() * h, (other_frame.origin - at).dot(outward)))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((other, depth, shift)) = support {
        let cover = match model.member_cover(other, norm) {
            // Timber or masonry without a cover given: that of the bar.
            Err(_) if is_reinforced_concrete(model, other).is_none() => model.member_cover(member, norm)?,
            answer => answer?,
        };
        let room = depth - cover;
        return Ok(if anchor.straight <= room {
            BarEnd { extension: anchor.straight + shift - depth / 2.0, leg: None }
        } else {
            let leg = (anchor.bent - room).max(anchor.bend_end);
            BarEnd { extension: shift + depth / 2.0 - cover, leg: Some((inward(frame, size, place), leg)) }
        });
    }

    let downward = outward.z < -0.5;
    if column && downward && model.nodes[node].support != Support::FREE {
        if let Some(kind) = model.node_foundations.get(&node).and_then(|assigned| model.project.foundation_types.get(assigned.foundation)) {
            let mesh = model.foundation_reinforcement.get(&node).map_or(0.0, |data| data.diameter);
            let room = kind.height - model.footing_cover(node, norm)? - 2.0 * mesh;
            return Ok(if anchor.straight <= room {
                BarEnd { extension: anchor.straight, leg: None }
            } else {
                let leg = (anchor.bent - room).max(anchor.bend_end);
                BarEnd { extension: room, leg: Some((inward(frame, size, place) * -1.0, leg)) }
            });
        }
        out.report(BarHost::Member(member), data.name.clone(), MissingReason::BaseAnchorage);
        return Ok(straight);
    }
    Ok(BarEnd { extension: -model.member_cover(member, norm)?, leg: None })
}

/// The stirrups of a member, with their inner ties, at [`stirrup_positions`].
fn add_stirrups(model: &AnalysisModel, member: usize, frame: &Frame, size: (f64, f64), cover: f64, out: &mut RebarModel, norm: &dyn NormPlugin) -> Answer<()> {
    let hook = norm.stirrup_layout()?.hook_diameters;
    let shear = model.member_reinforcement(member).shear;
    let element = model.members[member].source_element;
    for station in stirrup_positions(model, member, norm)? {
        stirrup_set(frame, size, cover, (shear.stirrup_diameter, hook), (shear.stirrup_legs_x, shear.stirrup_legs_y), station, BarRole::Stirrup)
            .into_iter()
            .for_each(|(role, shape, points)| {
                out.add(Bar { mark: 0, host: BarHost::Member(member), element, role, shape, diameter: shear.stirrup_diameter, points, verified: true })
            });
    }
    Ok(())
}

/// Where a member's stirrups stand along its axis (metres from its start node).
///
/// They fill the clear length between the faces of what the member rests on (half the depth
/// of the deepest member met at each end along the axis; nothing at a restrained base; the
/// cover at a free end). The first and last stand s/2 from the faces, or the greatest distance of the code when less; between them
/// the spacing is the design one of the block each stirrup falls in, exactly; when the last
/// regular one falls short of the last place by more than a centimetre, one more stands there.
pub fn stirrup_positions(model: &AnalysisModel, member: usize, norm: &dyn NormPlugin) -> Answer<Vec<f64>> {
    let furthest = norm.stirrup_layout()?.first;
    let Some(frame) = Frame::of(model, member) else { return Ok(Vec::new()) };
    let blocks = model.member_reinforcement(member).blocks();
    let spacing_at = |station: f64| {
        let fraction = station / frame.length;
        blocks.iter().rfind(|block| block.start <= fraction + 1.0e-9).or_else(|| blocks.first()).map_or(0.0, |block| block.spacing)
    };
    let [first_face, last_face] = support_faces(model, member, &frame, norm)?;
    let last_face = frame.length - last_face;
    let first = first_face + furthest.min(spacing_at(first_face) / 2.0);
    let last = last_face - furthest.min(spacing_at(last_face) / 2.0);
    if !(first.is_finite() && last.is_finite()) || last < first {
        return Ok(Vec::new());
    }
    let mut stations = vec![first];
    loop {
        let current = stations[stations.len() - 1];
        let spacing = spacing_at(current);
        if !(spacing.is_finite() && spacing > 0.0) || stations.len() > 10_000 {
            return Ok(Vec::new());
        }
        let next = current + spacing;
        if next > last + 1.0e-9 {
            break;
        }
        stations.push(next);
    }
    if last - stations[stations.len() - 1] > 0.01 {
        stations.push(last);
    }
    Ok(stations)
}

/// How far from a member's end node the face of what it rests on is, along its axis.
pub(crate) fn support_faces(model: &AnalysisModel, member: usize, frame: &Frame, norm: &dyn NormPlugin) -> Answer<[f64; 2]> {
    Ok([support_face(model, member, frame, 0, norm)?, support_face(model, member, frame, 1, norm)?])
}

fn support_face(model: &AnalysisModel, member: usize, frame: &Frame, which: usize, norm: &dyn NormPlugin) -> Answer<f64> {
    let data = &model.members[member];
    let node = if which == 0 { data.start } else { data.end };
    let outward = if which == 0 { frame.x * -1.0 } else { frame.x };
    let depth = (0..model.members.len())
        .filter(|other| *other != member && (model.members[*other].start == node || model.members[*other].end == node))
        .filter_map(|other| Frame::of(model, other).map(|other_frame| (other, other_frame)))
        .filter(|(_, other_frame)| other_frame.x.dot(frame.x).abs() < COLLINEAR)
        .filter_map(|(other, other_frame)| dimensions(model, other).map(|(w, h)| outward.dot(other_frame.y).abs() * w + outward.dot(other_frame.z).abs() * h))
        .fold(0.0_f64, f64::max);
    let continues = (0..model.members.len()).any(|other| {
        other != member
            && (model.members[other].start == node || model.members[other].end == node)
            && Frame::of(model, other).is_some_and(|other_frame| other_frame.x.dot(frame.x).abs() >= COLLINEAR)
    });
    if depth > 0.0 {
        Ok(depth / 2.0)
    } else if continues || model.nodes[node].support != Support::FREE {
        Ok(0.0)
    } else {
        model.member_cover(member, norm)
    }
}

/// A closed stirrup at `station` of a member's frame and its inner ties.
///
/// The stirrup's axis runs at the cover plus half its diameter from the faces; both 135° hooks
/// are at the top corner on the start side of local y, pointing into the core.
fn stirrup_set(
    frame: &Frame,
    (width, height): (f64, f64),
    cover: f64,
    (diameter, hook_diameters): (f64, f64),
    legs: (u32, u32),
    station: f64,
    role: BarRole,
) -> Vec<(BarRole, BarShape, Vec<V3>)> {
    let (half_y, half_z) = (width / 2.0 - cover - diameter / 2.0, height / 2.0 - cover - diameter / 2.0);
    if !(diameter > 0.0 && half_y > 0.0 && half_z > 0.0) {
        return Vec::new();
    }
    let hook = hook_diameters * diameter * FRAC_1_SQRT_2;
    let at = |y: f64, z: f64| frame.at(station, y, z);
    let corner = at(-half_y, half_z);
    let tip = at(-half_y + hook, half_z - hook);
    let mut set = vec![(role, BarShape::Stirrup, vec![tip, corner, at(half_y, half_z), at(half_y, -half_z), at(-half_y, -half_z), corner, tip])];
    let tie_role = if role == BarRole::Stirrup { BarRole::Tie } else { role };
    for leg in 1..legs.0.saturating_sub(1) {
        let y = -half_y + 2.0 * half_y * f64::from(leg) / f64::from(legs.0 - 1);
        set.push((tie_role, BarShape::Hooked, vec![at(y + hook, half_z - hook), at(y, half_z), at(y, -half_z), at(y - hook, -half_z + hook)]));
    }
    for leg in 1..legs.1.saturating_sub(1) {
        let z = half_z - 2.0 * half_z * f64::from(leg) / f64::from(legs.1 - 1);
        set.push((tie_role, BarShape::Hooked, vec![at(-half_y + hook, z - hook), at(-half_y, z), at(half_y, z), at(half_y - hook, z + hook)]));
    }
    set
}

/// Places the stirrups of beam–column joints that carry joint reinforcement data.
pub struct JointDetailer;

impl RebarDetailer for JointDetailer {
    fn detail(&self, model: &AnalysisModel, out: &mut RebarModel, norm: &dyn NormPlugin) {
        for (node, data) in &model.node_reinforcement {
            let name = model.nodes.get(*node).map_or_else(|| node.to_string(), |node| node.name.clone());
            let meeting: Vec<usize> =
                (0..model.members.len()).filter(|member| model.members[*member].start == *node || model.members[*member].end == *node).collect();
            let column = meeting.iter().copied().find(|member| Frame::of(model, *member).is_some_and(|frame| is_column(model, *member, &frame)));
            let beam_height = meeting
                .iter()
                .filter(|member| Some(**member) != column)
                .filter_map(|member| dimensions(model, *member).map(|(_, height)| height))
                .fold(0.0_f64, f64::max);
            let (Some(column), true) = (column, beam_height > 0.0) else {
                out.report(BarHost::Node(*node), name, MissingReason::JointWithoutMembers);
                continue;
            };
            let (Some(frame), Some(size)) = (Frame::of(model, column), dimensions(model, column)) else { continue };
            if !(data.diameter > 0.0 && data.spacing > 0.0) {
                continue;
            }
            let (Ok(layout), Ok(cover)) = (norm.stirrup_layout(), model.member_cover(column, norm)) else {
                out.report(BarHost::Node(*node), name, MissingReason::Code);
                continue;
            };
            // Evenly over the beams' depth, centred on the node.
            // The beams' section may sit off the node (a beam hangs from its top by default).
            let beam_shift = meeting
                .iter()
                .filter(|member| **member != column)
                .filter_map(|member| model.members[*member].source_element.and_then(|element| model.element_section_offsets.get(&element)))
                .map(|offset| offset[1])
                .next()
                .unwrap_or(0.0);
            let at_node = if model.members[column].start == *node { 0.0 } else { frame.length } + beam_shift * frame.x.z.signum();
            let count = ((beam_height / data.spacing - 1.0e-9).ceil() as usize + 1).max(2);
            for index in 0..count {
                let station = at_node - beam_height / 2.0 + beam_height * index as f64 / (count - 1) as f64;
                for (role, shape, points) in
                    stirrup_set(&frame, size, cover, (data.diameter, layout.hook_diameters), (data.legs_x, data.legs_y), station, BarRole::JointStirrup)
                {
                    out.add(Bar { mark: 0, host: BarHost::Node(*node), element: None, role, shape, diameter: data.diameter, points, verified: true });
                }
            }
        }
    }
}

/// A family of parallel straight bars over a flat convex outline.
struct Family {
    /// The direction of the bars, in the plane.
    along: V3,
    spacing: f64,
    diameter: f64,
}

/// Where the parallel bars of a mesh stand between two edges, centred, the cover left out; none without room.
pub(crate) fn mesh_places([low, high]: [f64; 2], cover: f64, spacing: f64) -> impl Iterator<Item = f64> {
    let room = high - low - 2.0 * cover;
    let count = if room >= 0.0 && spacing > 0.0 { (room / spacing + 1.0e-9).floor() as usize + 1 } else { 0 };
    let first = (low + high) / 2.0 - count.saturating_sub(1) as f64 * spacing / 2.0;
    (0..count).map(move |index| first + index as f64 * spacing)
}

/// The bars of one or two meshes over a flat outline.
///
/// `outline` lies in the plane through `centre` with unit `normal`; the meshes sit at the faces
/// in `faces` (−1 the face against the normal, +1 the other), each face with `outer` against the
/// concrete surface and `inner` just inside it. Bars run between the outline's edges less the cover;
/// across, they are spread evenly between the edges less the cover, no farther apart than the spacing.
#[allow(clippy::too_many_arguments)]
fn mesh_bars(outline: &[V3], centre: V3, normal: V3, thickness: f64, cover: f64, families: [&Family; 2], faces: &[f64], mut place: impl FnMut(V3, V3, f64)) {
    for face in faces {
        let mut depth = cover;
        for family in families {
            let offset = face * (thickness / 2.0 - depth - family.diameter / 2.0);
            depth += family.diameter;
            let across = normal.cross(family.along).normalized();
            let project = |point: V3| ((point - centre).dot(family.along), (point - centre).dot(across));
            let flat: Vec<(f64, f64)> = outline.iter().map(|point| project(*point)).collect();
            let (low, high) = flat.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), point| (low.min(point.1), high.max(point.1)));
            for v in mesh_places([low, high], cover, family.spacing) {
                // Where the line meets the outline's edges.
                let mut crossings: Vec<f64> = Vec::new();
                for edge in 0..flat.len() {
                    let (p, q) = (flat[edge], flat[(edge + 1) % flat.len()]);
                    if (p.1 - v) * (q.1 - v) <= 0.0 && (q.1 - p.1).abs() > 1.0e-12 {
                        crossings.push(p.0 + (v - p.1) / (q.1 - p.1) * (q.0 - p.0));
                    }
                }
                let (Some(start), Some(end)) = (crossings.iter().copied().reduce(f64::min), crossings.iter().copied().reduce(f64::max)) else { continue };
                let (start, end) = (start + cover, end - cover);
                if end > start {
                    let point = |u: f64| centre + family.along * u + across * v + normal * offset;
                    place(point(start), point(end), family.diameter);
                }
            }
        }
    }
}

/// Places the meshes of plates and walls from their base reinforcement data.
///
/// A plate's mesh is placed at both faces, direction 1 outermost; a wall's horizontal bars are
/// outermost at both faces, the vertical ones inside them. The checks count the bars by
/// the metre or along a whole wall, not these shell by shell: they are marked as not verified.
pub struct ShellDetailer;

impl RebarDetailer for ShellDetailer {
    fn detail(&self, model: &AnalysisModel, out: &mut RebarModel, norm: &dyn NormPlugin) {
        let mut shells: Vec<usize> = model.project.shell_base_reinforcement.keys().chain(model.project.shell_wall_base_reinforcement.keys()).copied().collect();
        shells.sort_unstable();
        shells.dedup();
        for shell in shells {
            let Some(data) = model.shells.get(shell) else { continue };
            let host = BarHost::Shell(shell);
            let outline: Vec<V3> = data.nodes.iter().filter_map(|node| model.nodes.get(*node).map(|node| node.position)).collect();
            let centre = outline.iter().fold(V3::ZERO, |sum, point| sum + *point) * (1.0 / outline.len().max(1) as f64);
            let normal = if outline.len() >= 3 { (outline[1] - outline[0]).cross(outline[2] - outline[0]) } else { V3::ZERO };
            if outline.len() != data.nodes.len() || outline.len() < 3 || normal.len() <= 1.0e-12 || data.thickness.is_nan() || data.thickness <= 0.0 {
                out.report(host, data.name.clone(), MissingReason::ShellGeometry);
                continue;
            }
            let normal = normal.normalized();
            let first = (outline[1] - outline[0]).normalized();
            let Ok(cover) = model.shell_cover(shell, norm) else {
                out.report(host, data.name.clone(), MissingReason::Code);
                continue;
            };
            let mut place = |a: V3, b: V3, diameter: f64| {
                out.add(Bar { mark: 0, host, element: None, role: BarRole::Mesh, shape: BarShape::Straight, diameter, points: vec![a, b], verified: false });
            };
            if let Some(wall) = model.project.shell_wall_base_reinforcement.get(&shell) {
                let up = V3::new(0.0, 0.0, 1.0);
                let vertical = (up - normal * normal.dot(up)).normalized();
                let horizontal = normal.cross(vertical).normalized();
                let families = [
                    &Family { along: horizontal, spacing: wall.horizontal_spacing, diameter: wall.horizontal_diameter },
                    &Family { along: vertical, spacing: wall.vertical_spacing, diameter: wall.vertical_diameter },
                ];
                mesh_bars(&outline, centre, normal, data.thickness, cover, families, &[-1.0, 1.0], &mut place);
                if wall.zones.is_some() {
                    out.report(host, data.name.clone(), MissingReason::WallZones);
                }
            } else if let Some(plate) = model.project.shell_base_reinforcement.get(&shell) {
                let second = normal.cross(first).normalized();
                let (sin, cos) = plate.angle.sin_cos();
                let one = (first * cos + second * sin).normalized();
                let two = normal.cross(one).normalized();
                let families = [
                    &Family { along: one, spacing: plate.spacing[0], diameter: plate.diameter },
                    &Family { along: two, spacing: plate.spacing[1], diameter: plate.diameter },
                ];
                mesh_bars(&outline, centre, normal, data.thickness, cover, families, &[-1.0, 1.0], &mut place);
            }
            if model.project.shell_reinforcement.get(&shell).is_some_and(|zones| !zones.is_empty()) {
                out.report(host, data.name.clone(), MissingReason::PlateZones);
            }
        }
    }
}

/// Places the meshes of footings under nodes, from their reinforcement data.
///
/// A footing is the square of its type, top at the node, moved by the
/// node's offset and turned by its rotation; the bottom mesh lies over the footing's cover, the
/// top one (when present, with the same bars) under it.
pub struct FootingDetailer;

impl RebarDetailer for FootingDetailer {
    fn detail(&self, model: &AnalysisModel, out: &mut RebarModel, norm: &dyn NormPlugin) {
        for (node, assigned) in &model.node_foundations {
            let Some(position) = model.nodes.get(*node).map(|node| node.position) else { continue };
            let name = model.nodes[*node].name.clone();
            let host = BarHost::Node(*node);
            let Some(kind) = model.project.foundation_types.get(assigned.foundation) else { continue };
            if kind.piles > 0 && kind.half_side <= 0.0 {
                out.report(host, name, MissingReason::PileFooting);
                continue;
            }
            let Some(data) = model.foundation_reinforcement.get(node) else {
                out.report(host, name, MissingReason::FootingReinforcement);
                continue;
            };
            if !(kind.half_side > 0.0 && kind.height > 0.0 && data.diameter > 0.0) {
                continue;
            }
            let Ok(cover) = model.footing_cover(*node, norm) else {
                out.report(host, name, MissingReason::Code);
                continue;
            };
            let normal = V3::new(0.0, 0.0, 1.0);
            let centre = V3::new(position.x + assigned.offset[0], position.y + assigned.offset[1], position.z - kind.height / 2.0);
            let (sin, cos) = assigned.rotation.sin_cos();
            let (u, v) = (V3::new(cos, sin, 0.0), V3::new(-sin, cos, 0.0));
            let half = kind.half_side;
            let outline = [centre + u * -half + v * -half, centre + u * half + v * -half, centre + u * half + v * half, centre + u * -half + v * half];
            let (sin, cos) = (assigned.rotation + data.angle).sin_cos();
            let one = V3::new(cos, sin, 0.0);
            let families = [
                &Family { along: one, spacing: data.spacing[0], diameter: data.diameter },
                &Family { along: normal.cross(one), spacing: data.spacing[1], diameter: data.diameter },
            ];
            let faces: &[f64] = if data.top { &[-1.0, 1.0] } else { &[-1.0] };
            mesh_bars(&outline, centre, normal, kind.height, cover, families, faces, |a, b, diameter| {
                out.add(Bar {
                    mark: 0,
                    host,
                    element: None,
                    role: BarRole::FootingMesh,
                    shape: BarShape::Straight,
                    diameter,
                    points: vec![a, b],
                    verified: true,
                });
            });
            if kind.piles > 0 {
                out.report(host, name, MissingReason::PileCage);
            }
        }
    }
}
