// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What is given at fractions of a member, moved to the pieces of the same element cut otherwise.
//!
//! Places are distances along the element (metres): each datum stays where it is, and a stretch the element did not have
//! takes what is at the nearest end.

use std::collections::BTreeMap;

use crate::geom::V3;
use crate::{
    MemberLoad, MemberLoadPoint, MemberReinforcementData, PlasticHingeData, RebarSectionData, RibBeyond, RibData, RibModel, SectionHinges, StirrupBlock,
};

/// Two places closer than this are one (metres).
pub(crate) const TOLERANCE: f64 = 1.0e-6;
/// Where a load jumps it changes over this length (metres).
const JUMP: f64 = 1.0e-7;
/// Two values of a load closer than this, in proportion to the greatest, are the same.
const SAME: f64 = 1.0e-9;

/// A piece of an element, by its distance from the start of the former element (metres).
#[derive(Clone, Copy)]
pub(crate) struct Piece {
    pub member: usize,
    pub start: f64,
    pub end: f64,
}

/// The first piece with a place on it, and the distance of the place from its start.
pub(crate) fn at(line: &[Piece], place: f64) -> Option<(usize, f64)> {
    let piece = line.iter().find(|piece| place >= piece.start - TOLERANCE && place <= piece.end + TOLERANCE)?;
    Some((piece.member, (place - piece.start).clamp(0.0, piece.end - piece.start)))
}

/// The piece with an end of a former member of an element `length` long; the ends of the element stay its ends.
pub(crate) fn with_end(line: &[Piece], old: [f64; 2], length: f64, end: usize) -> Option<usize> {
    let (first, last) = (line.first()?, line.last()?);
    if end == 0 && old[0] <= TOLERANCE {
        return Some(first.member);
    }
    if end == 1 && old[1] >= length - TOLERANCE {
        return Some(last.member);
    }
    let side = |piece: &Piece| if end == 0 { piece.start } else { piece.end };
    line.iter().find(|piece| near(side(piece), old[end])).map(|piece| piece.member)
}

/// The plastic hinges on the piece that `place` gives for a member, an end and the field they come from.
pub(crate) fn hinges_on(
    first: &mut BTreeMap<usize, PlasticHingeData>,
    further: &mut BTreeMap<usize, Vec<PlasticHingeData>>,
    mut place: impl FnMut(usize, usize, &'static str) -> Option<usize>,
) {
    let hinges = std::mem::take(first).into_iter().map(|(member, hinge)| ("member_plastic_hinges", member, hinge));
    let others = std::mem::take(further).into_iter().flat_map(|(member, hinges)| hinges.into_iter().map(move |hinge| (member, hinge)));
    for (data, old, hinge) in hinges.chain(others.map(|(member, hinge)| ("member_further_hinges", member, hinge))) {
        let Some(new) = place(old, hinge.end, data) else { continue };
        if data == "member_plastic_hinges" && !first.contains_key(&new) {
            first.insert(new, hinge);
        } else {
            further.entry(new).or_default().push(hinge);
        }
    }
}

/// As `hinges_on`, for those of a section.
pub(crate) fn section_hinges_on(map: &mut BTreeMap<usize, SectionHinges>, mut place: impl FnMut(usize, usize) -> Option<usize>) {
    for (old, hinges) in std::mem::take(map) {
        for end in (0..2).filter(|end| hinges.ends[*end]) {
            if let Some(new) = place(old, end) {
                map.entry(new).or_insert(SectionHinges { ends: [false; 2], ..hinges }).ends[end] = true;
            }
        }
    }
}

/// A former member under a stretch of a new piece.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    pub old: [f64; 2],
    /// The stretch: beyond the ends of `old` where the element has grown.
    pub here: [f64; 2],
}

impl Span {
    fn fraction(&self, place: f64) -> f64 {
        ((place - self.old[0]) / (self.old[1] - self.old[0])).clamp(0.0, 1.0)
    }

    fn place(&self, fraction: f64) -> f64 {
        self.old[0] + fraction * (self.old[1] - self.old[0])
    }

    /// The new piece is the former member.
    fn whole(&self, new: [f64; 2]) -> bool {
        near(self.old[0], new[0]) && near(self.old[1], new[1])
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= TOLERANCE
}

fn within(place: f64, stretch: [f64; 2]) -> bool {
    place > stretch[0] + TOLERANCE && place < stretch[1] - TOLERANCE
}

/// The kinds of distributed load; the first two can have points between the ends.
const KINDS: usize = 5;

fn load_at(load: &MemberLoad, kind: usize, fraction: f64) -> V3 {
    let line = |start: V3, end: Option<V3>| end.map_or(start, |end| start + (end - start) * fraction);
    match kind {
        0 => load.global_force_at(fraction),
        1 => load.local_force_at(fraction),
        2 => line(load.global_moment_per_length, load.global_moment_per_length_end),
        3 => line(load.local_moment_per_length, load.local_moment_per_length_end),
        _ => line(V3::new(load.torsion_per_length, 0.0, 0.0), load.torsion_per_length_end.map(|end| V3::new(end, 0.0, 0.0))),
    }
}

fn load_points(load: &MemberLoad, kind: usize) -> &[MemberLoadPoint] {
    match kind {
        0 => &load.global_force_per_length_points,
        1 => &load.local_force_per_length_points,
        _ => &[],
    }
}

/// The load changes along a stretch of its member.
pub(crate) fn load_varies(load: &MemberLoad, old: [f64; 2], stretch: [f64; 2]) -> bool {
    let span = Span { old, here: stretch };
    (0..KINDS).any(|kind| {
        let at = |place: f64| load_at(load, kind, span.fraction(place));
        let first = at(stretch[0]);
        let inner = load_points(load, kind).iter().map(|point| span.place(point.fraction)).filter(|place| within(*place, stretch));
        inner.chain([stretch[1]]).any(|place| (at(place) - first).len() > SAME * first.len().max(at(place).len()))
    })
}

/// The loads of one piece as one, `None` for the kind that a member cannot have: a moment that is not a straight line.
struct Line {
    start: V3,
    end: V3,
    points: Vec<MemberLoadPoint>,
}

fn line(parts: &[(Span, &MemberLoad)], new: [f64; 2], kind: usize) -> Line {
    let mut places = vec![new[0], new[1]];
    for (span, load) in parts {
        let inner = load_points(load, kind).iter().map(|point| span.place(point.fraction)).filter(|place| within(*place, span.here));
        places.extend(inner.chain(span.old).chain(span.here).filter(|place| within(*place, new)));
    }
    places.sort_by(f64::total_cmp);
    places.dedup_by(|a, b| near(*a, *b));
    // The value on each side of every place.
    let value = |stretch: [f64; 2], place: f64| {
        let middle = (stretch[0] + stretch[1]) / 2.0;
        let there = parts.iter().filter(|(span, _)| middle > span.here[0] && middle < span.here[1]);
        there.fold(V3::ZERO, |sum, (span, load)| sum + load_at(load, kind, span.fraction(place)))
    };
    let sides: Vec<[V3; 2]> = places.windows(2).map(|ends| [ends[0], ends[1]].map(|place| value([ends[0], ends[1]], place))).collect();
    let (start, end) = (sides[0][0], sides[sides.len() - 1][1]);
    let tolerance = SAME * sides.iter().flatten().map(|value| value.len()).fold(0.0, f64::max);
    let fraction = |place: f64| (place - new[0]) / (new[1] - new[0]);
    let mut points: Vec<MemberLoadPoint> = Vec::new();
    let (mut last, mut last_value) = (places[0], start);
    for index in 1..sides.len() {
        let (place, before, after) = (places[index], sides[index - 1][1], sides[index][0]);
        if (after - before).len() > tolerance {
            points.push(MemberLoadPoint { fraction: fraction(place - JUMP / 2.0), force: before });
            points.push(MemberLoadPoint { fraction: fraction(place + JUMP / 2.0), force: after });
        } else {
            let straight = last_value + (sides[index][1] - last_value) * ((place - last) / (places[index + 1] - last));
            if (straight - before).len() <= tolerance {
                continue;
            }
            points.push(MemberLoadPoint { fraction: fraction(place), force: before });
        }
        (last, last_value) = (place, after);
    }
    Line { start, end, points }
}

/// The loads of a stretch of the element on a new piece, and whether a moment or a torsion had to be left out: a member has
/// them along a straight line only.
fn joined(parts: &[(Span, &MemberLoad)], new: [f64; 2], piece: usize) -> (MemberLoad, bool) {
    let mut load = MemberLoad { case: parts[0].1.case, member: piece, source_floor: parts[0].1.source_floor, ..MemberLoad::default() };
    let mut left_out = false;
    for kind in 0..KINDS {
        let Line { start, end, points } = line(parts, new, kind);
        if kind >= 2 && !points.is_empty() {
            left_out = true;
            continue;
        }
        let other = (start != end || !points.is_empty()).then_some(end);
        match kind {
            0 => (load.global_force_per_length, load.global_force_per_length_end, load.global_force_per_length_points) = (start, other, points),
            1 => (load.local_force_per_length, load.local_force_per_length_end, load.local_force_per_length_points) = (start, other, points),
            2 => (load.global_moment_per_length, load.global_moment_per_length_end) = (start, other),
            3 => (load.local_moment_per_length, load.local_moment_per_length_end) = (start, other),
            _ => (load.torsion_per_length, load.torsion_per_length_end) = (start.x, other.map(|end| end.x)),
        }
    }
    (load, left_out)
}

/// The loads of the former members under a new piece, each with its number, and the numbers of those that lose a moment or a
/// torsion. Over one former member each stays by itself; over more, those of one case become one.
pub(crate) fn loads_on(parts: &[(Span, usize, &MemberLoad)], new: [f64; 2], piece: usize) -> (Vec<(usize, MemberLoad)>, Vec<usize>) {
    let one = parts.iter().all(|(span, _, _)| near(span.here[0], new[0]) && near(span.here[1], new[1]));
    let mut groups: Vec<Vec<(Span, usize, &MemberLoad)>> = Vec::new();
    for part in parts {
        let same = |group: &&mut Vec<(Span, usize, &MemberLoad)>| (group[0].2.case, group[0].2.source_floor) == (part.2.case, part.2.source_floor);
        match groups.iter_mut().find(same).filter(|_| !one) {
            Some(group) => group.push(*part),
            None => groups.push(vec![*part]),
        }
    }
    let (mut loads, mut left_out) = (Vec::new(), Vec::new());
    for group in groups {
        let (span, number, load) = group[0];
        if one && span.whole(new) {
            loads.push((number, MemberLoad { member: piece, ..load.clone() }));
            continue;
        }
        let of: Vec<(Span, &MemberLoad)> = group.iter().map(|(span, _, load)| (*span, *load)).collect();
        let (load, short) = joined(&of, new, piece);
        if short {
            let turning = |load: &MemberLoad| (2..KINDS).any(|kind| [0.0, 1.0].iter().any(|end| load_at(load, kind, *end) != V3::ZERO));
            left_out.extend(group.iter().filter(|(_, _, load)| turning(load)).map(|(_, number, _)| *number));
        }
        if load != (MemberLoad { case: load.case, member: piece, source_floor: load.source_floor, ..MemberLoad::default() }) {
            loads.push((number, load));
        }
    }
    (loads, left_out)
}

/// Data that hold from their start on, the first from the beginning of the member.
type Steps<T> = Vec<(f64, T)>;

fn step_at<T: Clone>(steps: &Steps<T>, span: &Span, place: f64) -> Option<T> {
    steps.iter().rfind(|(start, _)| span.place(*start) <= place + TOLERANCE).or_else(|| steps.first()).map(|(_, value)| value.clone())
}

fn steps_vary<T: Clone + PartialEq>(steps: &Steps<T>, old: [f64; 2], stretch: [f64; 2]) -> bool {
    let span = Span { old, here: stretch };
    // The one at the very end of the member is the bars of that end.
    let (first, end) = (step_at(steps, &span, stretch[0]), stretch[1] + if near(stretch[1], old[1]) { 2.0 * TOLERANCE } else { 0.0 });
    steps.iter().any(|(start, value)| within(span.place(*start), [stretch[0], end]) && Some(value) != first.as_ref())
}

fn steps_on<T: Clone + PartialEq>(parts: &[(Span, Steps<T>)], new: [f64; 2]) -> Steps<T> {
    let mut output: Steps<T> = Vec::new();
    let mut push = |place: f64, value: T| {
        if output.last().is_none_or(|(_, last)| *last != value) {
            output.push((((place - new[0]) / (new[1] - new[0])).clamp(0.0, 1.0), value));
        }
    };
    for (span, steps) in parts {
        if let Some(value) = step_at(steps, span, span.here[0]) {
            push(span.here[0], value);
        }
        for (start, value) in steps {
            let place = span.place(*start);
            if within(place, span.here) || (near(place, new[1]) && near(place, span.old[1])) {
                push(place, value.clone());
            }
        }
    }
    output
}

fn section_steps(bars: &MemberReinforcementData) -> Steps<Vec<crate::RebarLayerData>> {
    bars.sections().into_iter().map(|section| (section.start, section.layers)).collect()
}

fn stirrup_steps(bars: &MemberReinforcementData) -> Steps<f64> {
    bars.blocks().into_iter().map(|block| (block.start, block.spacing)).collect()
}

/// The bars or the stirrups change along a stretch of their member.
pub(crate) fn bars_vary(bars: &MemberReinforcementData, old: [f64; 2], stretch: [f64; 2]) -> bool {
    steps_vary(&section_steps(bars), old, stretch) || steps_vary(&stirrup_steps(bars), old, stretch)
}

/// The bars of the former members under a new piece, with the stirrups of `base`: a member has one kind of them, at more
/// spacings.
pub(crate) fn bars_on(base: &MemberReinforcementData, parts: &[(Span, &MemberReinforcementData)], new: [f64; 2]) -> MemberReinforcementData {
    if let [(span, bars)] = parts
        && span.whole(new)
    {
        return (*bars).clone();
    }
    let mut output = base.clone();
    let sections = steps_on(&parts.iter().map(|(span, bars)| (*span, section_steps(bars))).collect::<Vec<_>>(), new);
    let blocks = steps_on(&parts.iter().map(|(span, bars)| (*span, stirrup_steps(bars))).collect::<Vec<_>>(), new);
    output.longitudinal_sections.clear();
    output.stirrup_blocks.clear();
    match sections.as_slice() {
        [(_, layers)] => output.longitudinal = layers.clone(),
        _ => output.longitudinal_sections = sections.into_iter().map(|(start, layers)| RebarSectionData { start, layers }).collect(),
    }
    match blocks.as_slice() {
        [(_, spacing)] => output.shear.spacing = *spacing,
        _ => output.stirrup_blocks = blocks.into_iter().map(|(start, spacing)| StirrupBlock { start, spacing }).collect(),
    }
    output
}

const PLAIN: RibData = RibData { start: 0.0, thickness: None };

/// A rib is along a stretch of its member, the end of the member included.
pub(crate) fn ribs_along(ribs: &RibModel, old: [f64; 2], stretch: [f64; 2]) -> bool {
    let span = Span { old, here: stretch };
    let along = |place: f64| within(place, stretch) || [0, 1].iter().any(|end| near(place, stretch[*end]) && near(place, old[*end]));
    ribs.sections.iter().any(|section| section.thickness.is_some() && along(span.place(section.start)))
}

/// What the panel under a cut has past it, on the `side` of the end when 1; the ends of the former member stay what they were.
fn beyond(ribs: &RibModel, span: &Span, cut: f64, side: usize) -> Option<RibBeyond> {
    if near(cut, span.old[side]) || cut < span.old[0] || cut > span.old[1] {
        return ribs.beyond[side];
    }
    let mut places: Vec<(f64, bool)> = ribs.sections.iter().map(|section| (span.place(section.start), section.thickness.is_some())).collect();
    if side == 0 {
        places.reverse();
    }
    let away = |place: f64| if side == 0 { cut - place } else { place - cut };
    let (place, rib) = *places.iter().find(|(place, _)| away(*place) >= -TOLERANCE)?;
    let width = away(place).max(0.0);
    match ribs.beyond[side].filter(|_| near(place, span.old[side])) {
        Some(more) if !rib => Some(RibBeyond { width: width + more.width, rib: more.rib }),
        more => Some(RibBeyond { width, rib: rib && (more.is_some() || !near(place, span.old[side])) }),
    }
}

/// The ribs of the former members under a new piece, which has the `ends` of the element or is cut there; one where a former
/// member is cut goes to the piece that starts there, or to the last one of the element. `None` when they do not make a model
/// of ribs.
pub(crate) fn ribs_on(parts: &[(Span, &RibModel)], new: [f64; 2], ends: [bool; 2]) -> Option<RibModel> {
    let past = |side: usize| {
        let (span, ribs) = if side == 0 { parts.first()? } else { parts.last()? };
        if ends[side] { None } else { beyond(ribs, span, new[side], side) }
    };
    let past = [past(0), past(1)];
    if let [(span, ribs)] = parts
        && span.whole(new)
        && past == ribs.beyond
    {
        return Some((*ribs).clone());
    }
    // Sections by their place along the element, each with the panel after it.
    let mut line: Vec<(f64, RibData, crate::RibPanelData)> = Vec::new();
    let mut end = PLAIN;
    for (span, ribs) in parts {
        ribs.validate().ok()?;
        let [from, to] = span.here;
        let mut own: Vec<_> = ribs.sections.iter().zip(&ribs.panels).map(|(section, panel)| (span.place(section.start), *section, panel.clone())).collect();
        let closing = *ribs.sections.last()?;
        // Where the element has grown the first and the last panel go on.
        if from < span.old[0] - TOLERANCE {
            let panel = own.first()?.2.clone();
            own.insert(0, (from, PLAIN, panel));
        }
        let mut finish = closing;
        if to > span.old[1] + TOLERANCE {
            let panel = own.last()?.2.clone();
            own.push((span.old[1], closing, panel));
            finish = PLAIN;
        }
        // The panel under the beginning of the stretch, then all that starts along it.
        let first = own.iter().rposition(|(place, _, _)| *place <= from + TOLERANCE)?;
        let here = if near(own[first].0, from) { own[first].1 } else { PLAIN };
        // A rib of the former member that ends here is the same place.
        let here = if here.thickness.is_none() { end } else { here };
        line.push((from, here, own[first].2.clone()));
        line.extend(own[first + 1..].iter().filter(|(place, _, _)| *place < to - TOLERANCE).cloned());
        let at_end = own.iter().find(|(place, _, _)| near(*place, to)).map(|(_, section, _)| *section);
        end = at_end.unwrap_or(if near(to, span.old[1]) || to > span.old[1] { finish } else { PLAIN });
    }
    // Where there is no rib and the panel goes on as it was there is nothing to tell.
    let joints: Vec<f64> = parts.iter().flat_map(|(span, _)| [span.here[0], span.old[0], span.old[1]]).collect();
    let mut kept: Vec<(f64, RibData, crate::RibPanelData)> = Vec::new();
    for item in line {
        let goes_on = |(_, _, before): &(f64, RibData, crate::RibPanelData)| {
            // The width and the ribs at the ends are of the piece, and are set again below.
            let mut before = before.clone();
            (before.panel.panel_width, before.panel.stiffened) = (item.2.panel.panel_width, item.2.panel.stiffened);
            before == item.2
        };
        if !(item.1.thickness.is_none() && joints.iter().any(|joint| near(*joint, item.0)) && kept.last().is_some_and(goes_on)) {
            kept.push(item);
        }
    }
    let length = new[1] - new[0];
    let mut sections: Vec<RibData> = kept.iter().map(|(place, section, _)| RibData { start: (place - new[0]) / length, ..*section }).collect();
    sections.first_mut()?.start = 0.0;
    let closes = ends[1] || parts.last().is_some_and(|(span, _)| near(span.old[1], new[1]));
    sections.push(RibData { start: 1.0, ..if closes { end } else { PLAIN } });
    let mut ribs = RibModel { sections, panels: kept.into_iter().map(|(_, _, panel)| panel).collect(), beyond: past };
    ribs.update_panel_width(length).ok()?;
    ribs.validate().ok()?;
    Some(ribs)
}
