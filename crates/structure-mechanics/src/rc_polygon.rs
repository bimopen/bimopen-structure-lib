// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ultimate N–M domain of a reinforced-concrete section of any outline.
//!
//! The section is a polygon (T, L, I, hollow outlines drawn as one loop, circles as many
//! sides) with single bars. Moments are about the centroid of the concrete outline. The plane
//! domain bends about the horizontal axis and a positive moment compresses the top; the biaxial
//! check turns the neutral axis until the resistance lies along the demand. The concrete follows
//! the parabola–rectangle law and resists no tension, the steel is elastic–perfectly plastic.
//! Lengths are metres, forces newtons, compression positive as in the rectangular domain.

use serde::{Deserialize, Serialize};

use crate::InvalidSection;
use crate::outline::{Moments, chord_ends, extent};
use crate::rc::{RcDemand, RcMaterials, RcSectionCheck, ray_intersection};

/// Horizontal strips the outline is cut into for the concrete resultant, besides the cuts at its corners.
const STRIPS: usize = 120;
/// Strain planes per branch of the domain.
const STEPS: usize = 160;
/// Places tried between uniform tension and uniform compression when the two do not enclose the demand.
const SEARCH: u32 = 48;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PolygonBar {
    pub x: f64,
    pub y: f64,
    pub area: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PolygonRcSection {
    /// The outline, in order, as (x, y) with y upwards.
    pub outline: Vec<[f64; 2]>,
    pub bars: Vec<PolygonBar>,
}

impl PolygonRcSection {
    /// The concrete area and the height of its centroid.
    pub fn area_and_centroid(&self) -> (f64, f64) {
        let whole = Moments::of(&self.outline);
        (whole.area.abs(), if whole.area == 0.0 { 0.0 } else { whole.first[1] / whole.area })
    }

    fn mirrored(&self) -> Self {
        Self {
            outline: self.outline.iter().map(|point| [point[0], -point[1]]).collect(),
            bars: self.bars.iter().map(|bar| PolygonBar { y: -bar.y, ..*bar }).collect(),
        }
    }
}

/// Concrete and bars seen across one direction of bending, with levels from the centroid.
struct Layout {
    /// Level, area and centre across the strip of each slice of concrete.
    strips: Vec<[f64; 3]>,
    /// Level, place across and area of each bar.
    bars: Vec<[f64; 3]>,
    top: f64,
    height: f64,
    /// Effective depth: from the top to the farthest bar.
    depth: f64,
}

/// Resultant of a strain plane: compression, moment that compresses the top, moment that compresses
/// the positive side across.
#[derive(Clone, Copy)]
struct Resultant {
    axial: f64,
    along: f64,
    across: f64,
}

impl Layout {
    /// The section with its compressed side turned to the direction (sin, cos) of (x, y).
    fn turned(section: &PolygonRcSection, sin: f64, cos: f64) -> Self {
        let whole = Moments::of(&section.outline);
        let (cx, cy) = (whole.first[0] / whole.area, whole.first[1] / whole.area);
        let turn = |x: f64, y: f64| [(x - cx) * cos - (y - cy) * sin, (x - cx) * sin + (y - cy) * cos];
        let outline: Vec<[f64; 2]> = section.outline.iter().map(|point| turn(point[0], point[1])).collect();
        let bars: Vec<[f64; 3]> = section
            .bars
            .iter()
            .filter(|bar| bar.area > 0.0)
            .map(|bar| {
                let [across, level] = turn(bar.x, bar.y);
                [level, across, bar.area]
            })
            .collect();
        let [bottom, top] = extent(&outline, 1);
        let height = top - bottom;
        let mut cuts: Vec<f64> = outline.iter().map(|point| point[1]).collect();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() < 1.0e-9 * height);
        let mut strips = Vec::with_capacity(STRIPS + cuts.len());
        for pair in cuts.windows(2) {
            let slices = ((pair[1] - pair[0]) / height * STRIPS as f64).ceil().max(1.0) as usize;
            let thickness = (pair[1] - pair[0]) / slices as f64;
            for slice in 0..slices {
                let level = pair[0] + (slice as f64 + 0.5) * thickness;
                let (width, moment) = chord_ends(&outline, 1, level)
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .fold((0.0, 0.0), |(width, moment), ends| (width + ends[1] - ends[0], moment + (ends[1].powi(2) - ends[0].powi(2)) / 2.0));
                if width > 0.0 {
                    strips.push([level, width * thickness, moment / width]);
                }
            }
        }
        let depth = bars.iter().map(|bar| top - bar[0]).fold(0.0_f64, f64::max).max(height * 1.0e-6);
        Self { strips, bars, top, height, depth }
    }

    /// Strain planes of the ultimate state by their pivot (NTC 2018 §4.1.2.3.4.1), from uniform tension
    /// at −1 through the steel at its limit up to 1, the crushed edge up to 2 and point C up to uniform
    /// compression at 3: strain at the top, negative in compression, and growth per metre downwards. Without a limit of the
    /// steel the crushed edge starts from −1, where every bar is plastic in tension.
    fn plane(&self, materials: &RcMaterials, place: f64) -> (f64, f64) {
        let (eps_cu, eps_c2) = (materials.concrete_ultimate_strain, materials.concrete_yield_strain);
        let crushed = |neutral: f64| (-eps_cu, eps_cu / neutral);
        if place > 2.0 {
            let top = -eps_cu + (eps_cu - eps_c2) * (place - 2.0);
            return (top, (-eps_c2 - top) / (self.height * (1.0 - eps_c2 / eps_cu)));
        }
        let Some(eps_su) = materials.steel_ultimate_strain else {
            return if place <= -1.0 { (1.0, 0.0) } else { crushed(self.height * (place + 1.0) / 3.0) };
        };
        let transition = self.depth * eps_cu / (eps_cu + eps_su);
        if place <= 0.0 {
            let top = -place * eps_su;
            (top, (eps_su - top) / self.depth)
        } else if place <= 1.0 {
            let x = transition * place;
            (-eps_su * x / (self.depth - x), eps_su / (self.depth - x))
        } else {
            // The pivot at the edge (eps_cu) holds up to x = h; deeper neutral axes turn about point C (strain eps_c2).
            crushed(transition + (self.height - transition) * (place - 1.0))
        }
    }

    fn resultant(&self, materials: &RcMaterials, (top_strain, curvature): (f64, f64)) -> Resultant {
        let mut sum = Resultant { axial: 0.0, along: 0.0, across: 0.0 };
        let mut add = |force: f64, level: f64, across: f64| {
            sum.axial += force;
            sum.along += force * level;
            sum.across += force * across;
        };
        for [level, area, across] in &self.strips {
            let shortening = -(top_strain + curvature * (self.top - level));
            if shortening <= 0.0 {
                continue;
            }
            let stress = if shortening >= materials.concrete_yield_strain {
                materials.concrete_design_strength
            } else {
                materials.concrete_design_strength * (1.0 - (1.0 - shortening / materials.concrete_yield_strain).powi(2))
            };
            add(stress * area, *level, *across);
        }
        for [level, across, area] in &self.bars {
            let strain = top_strain + curvature * (self.top - level);
            let tension = (materials.steel_elastic_modulus * strain).clamp(-materials.steel_design_strength, materials.steel_design_strength);
            add(-tension * area, *level, *across);
        }
        sum
    }
}

/// Root of a continuous function that changes sign between two places, by the Illinois false position.
pub(crate) fn root(mut low: (f64, f64), mut high: (f64, f64), scale: f64, mut function: impl FnMut(f64) -> f64) -> f64 {
    let mut side = 0;
    for _ in 0..60 {
        let place = (low.0 * high.1 - high.0 * low.1) / (high.1 - low.1);
        let value = function(place);
        if value.abs() <= 1.0e-9 * scale || (high.0 - low.0).abs() < 1.0e-12 {
            return place;
        }
        if (value > 0.0) == (high.1 > 0.0) {
            high = (place, value);
            if side == 1 {
                low.1 /= 2.0;
            }
            side = 1;
        } else {
            low = (place, value);
            if side == -1 {
                high.1 /= 2.0;
            }
            side = -1;
        }
    }
    (low.0 + high.0) / 2.0
}

/// The line of the plane (axial force, moment over reach) the resistance has to lie on:
/// axial · moment_part − moment/reach · axial_part = offset.
struct Target {
    axial_part: f64,
    moment_part: f64,
    offset: f64,
}

/// The ultimate resultant on the target whose moment has the given direction, found by turning the
/// neutral axis; in the axes of that direction, so that nothing is left across.
fn strongest(section: &PolygonRcSection, materials: &RcMaterials, (sin, cos): (f64, f64), reach: f64, target: &Target) -> Option<Resultant> {
    let concrete = Moments::of(&section.outline).area.abs() * materials.concrete_design_strength;
    let force = concrete + section.bars.iter().map(|bar| bar.area).sum::<f64>() * materials.steel_design_strength;
    let beside = |point: &Resultant| point.axial * target.moment_part - point.along / reach * target.axial_part - target.offset;
    // The line is met on both sides of the origin: only the side of the demand counts.
    let ahead = |point: &Resultant| {
        if target.offset == 0.0 { point.axial * target.axial_part + point.along / reach * target.moment_part > 0.0 } else { point.along > 0.0 }
    };
    let turned = |angle: f64| {
        let layout = Layout::turned(section, sin * angle.cos() + cos * angle.sin(), cos * angle.cos() - sin * angle.sin());
        move |place: f64| {
            let own = layout.resultant(materials, layout.plane(materials, place));
            Resultant {
                axial: own.axial,
                along: own.along * angle.cos() - own.across * angle.sin(),
                across: own.along * angle.sin() + own.across * angle.cos(),
            }
        }
    };
    // For each turn the depth that puts the resultant on the line, and the turn that leaves nothing across.
    let at = |angle: f64| {
        let resolve = turned(angle);
        let off = |place: f64| beside(&resolve(place));
        let forward = |point: &Resultant| target.offset != 0.0 || ahead(point);
        let between = |[low, high]: [(f64, f64); 2]| Some(resolve(root(low, high, force, off))).filter(forward);
        let ends = [(-1.0, off(-1.0)), (3.0, off(3.0))];
        let enclosed = |[low, high]: &[(f64, f64); 2]| (low.1 > 0.0) != (high.1 > 0.0);
        Some(ends).filter(enclosed).and_then(between).or_else(|| {
            let mut before = ends[0];
            (1..=SEARCH).find_map(|step| {
                let place = -1.0 + 4.0 * f64::from(step) / f64::from(SEARCH);
                let after = (place, off(place));
                Some([std::mem::replace(&mut before, after), after]).filter(enclosed).and_then(between)
            })
        })
    };
    let left = |angle: f64| at(angle).map(|point| point.across / reach);
    let straight = left(0.0);
    if straight.is_some_and(|value| value.abs() <= 1.0e-9 * force)
        && let Some(point) = at(0.0).filter(ahead)
    {
        return Some(point);
    }
    // Turning towards the side that is short of moment, the moment left across changes sign.
    let step = -straight.unwrap_or(-1.0).signum() * std::f64::consts::PI / 16.0;
    let solved = |point: &Resultant| ahead(point) && beside(point).abs().max(point.across.abs() / reach) <= 1.0e-6 * force;
    let mut before = straight.map(|value| (0.0, value));
    let found = (1..=32).find_map(|turn| {
        let angle = step * f64::from(turn);
        let after = left(angle).map(|value| (angle, value));
        let bracket = before.zip(after).filter(|(first, last)| (first.1 > 0.0) != (last.1 > 0.0));
        before = after;
        let (first, last) = bracket?;
        at(root(first, last, force, |angle| left(angle).unwrap_or(0.0))).filter(solved)
    });
    // A turn whose resultant meets the line at two depths can jump from one to the other: then the whole surface is searched.
    found.or_else(|| crossing(turned, |point| [beside(point), point.across / reach], ahead, force))
}

/// Where the line on which both `residuals` vanish crosses the surface of the ultimate resultants, given by turn and place of the strain
/// plane: the triangle of the surface it goes through, made smaller until its corners are close beside `force`. The point of the triangle is
/// on the line, and a mean of resultants never leaves a convex domain.
fn crossing<P: Fn(f64) -> Resultant>(
    turned: impl Fn(f64) -> P,
    residuals: impl Fn(&Resultant) -> [f64; 2],
    ahead: impl Fn(&Resultant) -> bool,
    force: f64,
) -> Option<Resultant> {
    use std::f64::consts::PI;
    type Corner = (f64, f64, Resultant, [f64; 2]);
    let met = |corners: [&Corner; 3]| {
        let [a, b, c] = corners.map(|corner| corner.3);
        let area = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
        let shares = [area(b, c), area(c, a), area(a, b)];
        let whole: f64 = shares.iter().sum();
        let shares = shares.map(|share| share / whole);
        if whole == 0.0 || shares.iter().any(|share| *share < -1.0e-9) {
            return None;
        }
        let mean = |value: fn(&Corner) -> f64| corners.iter().zip(shares).map(|(corner, share)| value(corner) * share).sum::<f64>();
        let point = Resultant { axial: mean(|corner| corner.2.axial), along: mean(|corner| corner.2.along), across: mean(|corner| corner.2.across) };
        let wide = [a, b, c].iter().flatten().fold(0.0_f64, |widest, value| widest.max(value.abs()));
        Some((mean(|corner| corner.0), mean(|corner| corner.1), point, wide)).filter(|(_, _, point, _)| ahead(point))
    };
    // The strips of the concrete leave some ten newtons between two turns however close: there the smallest triangle met is the answer.
    let mut closest: Option<(f64, Resultant)> = None;
    let (mut angles, mut places, mut cells) = ([-PI, PI], [-1.0, 3.0], [64_u32, 96_u32]);
    for _ in 0..40 {
        let [turn, depth] = [(angles, cells[0]), (places, cells[1])].map(|([low, high], cells)| (high - low) / f64::from(cells));
        let row = |number: u32| -> Vec<Corner> {
            let angle = angles[0] + turn * f64::from(number);
            let resolve = turned(angle);
            let corner = |number: u32| {
                let place = places[0] + depth * f64::from(number);
                let point = resolve(place);
                (angle, place, point, residuals(&point))
            };
            (0..=cells[1]).map(corner).collect()
        };
        let mut last = row(0);
        let found = (1..=cells[0]).find_map(|number| {
            let next = row(number);
            let found = last
                .windows(2)
                .zip(next.windows(2))
                .find_map(|(here, there)| met([&here[0], &here[1], &there[1]]).or_else(|| met([&here[0], &there[1], &there[0]])));
            last = next;
            found
        });
        let Some((angle, place, point, wide)) = found else {
            // Between flat triangles and the curved surface the line has moved to a neighbour.
            if cells[0] >= 256 {
                break;
            }
            angles = [angles[0] - 1.5 * (angles[1] - angles[0]), angles[1] + 1.5 * (angles[1] - angles[0])];
            places = [(2.0 * places[0] - places[1]).max(-1.0), (2.0 * places[1] - places[0]).min(3.0)];
            cells = cells.map(|cells| 2 * cells);
            continue;
        };
        if closest.is_none_or(|(least, _)| wide < least) {
            closest = Some((wide, point));
        }
        if wide <= 1.0e-6 * force {
            break;
        }
        angles = [angle - 1.5 * turn, angle + 1.5 * turn];
        places = [(place - 1.5 * depth).max(-1.0), (place + 1.5 * depth).min(3.0)];
        cells = [8, 8];
    }
    closest.filter(|(wide, _)| *wide <= 1.0e-4 * force).map(|(_, point)| point)
}

/// Why the resistance of a section to bending is not known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RcBendingError {
    Invalid(InvalidSection),
    /// No ultimate resultant was found along the demand.
    NotFound,
}

impl From<InvalidSection> for RcBendingError {
    fn from(invalid: InvalidSection) -> Self {
        Self::Invalid(invalid)
    }
}

/// Bending capacity with a given axial force, for the moment that compresses the side towards (x, y);
/// zero when the axial force alone exceeds the section.
pub fn rc_moment_capacity(section: &PolygonRcSection, materials: &RcMaterials, axial_compression: f64, towards: [f64; 2]) -> Result<f64, RcBendingError> {
    validate(section, materials)?;
    let length = towards[0].hypot(towards[1]);
    if !axial_compression.is_finite() || !length.is_finite() || length <= 0.0 {
        return Err(InvalidSection.into());
    }
    let target = Target { axial_part: 0.0, moment_part: 1.0, offset: axial_compression };
    match strongest(section, materials, (towards[0] / length, towards[1] / length), reach(section), &target) {
        Some(point) => Ok(point.along),
        None if check_polygon_rc_biaxial(section, materials, axial_compression, 0.0, 0.0)?.utilization >= 1.0 => Ok(0.0),
        None => Err(RcBendingError::NotFound),
    }
}

/// A section whose farthest bar in tension has just reached its yield strain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcYield {
    pub curvature: f64,
    pub moment: f64,
    pub tension_area: f64,
    pub compression_area: f64,
}

/// The state at yielding for the moment that compresses the side towards (x, y), with a neutral axis across it; `None` when
/// the concrete is crushed first or the whole section is in tension.
pub fn rc_yield_state(
    section: &PolygonRcSection,
    materials: &RcMaterials,
    axial_compression: f64,
    towards: [f64; 2],
) -> Result<Option<RcYield>, InvalidSection> {
    validate(section, materials)?;
    let length = towards[0].hypot(towards[1]);
    if !axial_compression.is_finite() || !length.is_finite() || length <= 0.0 {
        return Err(InvalidSection);
    }
    let layout = Layout::turned(section, towards[0] / length, towards[1] / length);
    let yield_strain = materials.steel_design_strength / materials.steel_elastic_modulus;
    let plane = |neutral: f64| {
        let curvature = yield_strain / (layout.depth - neutral);
        (-curvature * neutral, curvature)
    };
    let off = |neutral: f64| layout.resultant(materials, plane(neutral)).axial - axial_compression;
    let deepest = layout.depth * materials.concrete_ultimate_strain / (materials.concrete_ultimate_strain + yield_strain);
    let (low, high) = ((0.0, off(0.0)), (deepest, off(deepest)));
    if low.1 >= 0.0 || high.1 < 0.0 {
        return Ok(None);
    }
    let force = layout.strips.iter().map(|strip| strip[1]).sum::<f64>() * materials.concrete_design_strength;
    let (top_strain, curvature) = plane(root(low, high, force, off));
    let [mut tension_area, mut compression_area] = [0.0; 2];
    for [level, _, area] in &layout.bars {
        *(if top_strain + curvature * (layout.top - level) > 0.0 { &mut tension_area } else { &mut compression_area }) += area;
    }
    let moment = layout.resultant(materials, (top_strain, curvature)).along;
    Ok(Some(RcYield { curvature, moment, tension_area, compression_area }))
}

/// Curvature of the ultimate state under an axial force, for the moment that compresses the side towards (x, y), with a neutral axis
/// across it; `None` when the axial force alone exceeds the section.
pub fn rc_ultimate_curvature(
    section: &PolygonRcSection,
    materials: &RcMaterials,
    axial_compression: f64,
    towards: [f64; 2],
) -> Result<Option<f64>, InvalidSection> {
    validate(section, materials)?;
    let length = towards[0].hypot(towards[1]);
    if !axial_compression.is_finite() || !length.is_finite() || length <= 0.0 {
        return Err(InvalidSection);
    }
    let layout = Layout::turned(section, towards[0] / length, towards[1] / length);
    let off = |place: f64| layout.resultant(materials, layout.plane(materials, place)).axial - axial_compression;
    let (low, high) = ((-1.0, off(-1.0)), (3.0, off(3.0)));
    if low.1 >= 0.0 || high.1 <= 0.0 {
        return Ok(None);
    }
    let force = layout.strips.iter().map(|strip| strip[1]).sum::<f64>() * materials.concrete_design_strength;
    Ok(Some(layout.plane(materials, root(low, high, force, off)).1))
}

fn reach(section: &PolygonRcSection) -> f64 {
    (0..2).map(|axis| extent(&section.outline, axis)).map(|[low, high]| high - low).fold(0.0, f64::max)
}

/// Resistance to an axial force with moments about both axes, along the ray of the demand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcBiaxialCheck {
    pub utilization: f64,
    pub capacity_axial_compression: f64,
    /// Moment about the horizontal axis, positive when it compresses the top.
    pub capacity_moment_x: f64,
    /// Moment about the vertical axis, positive when it compresses the side of positive x.
    pub capacity_moment_y: f64,
    pub satisfied: bool,
}

/// Biaxial bending with axial force: the inclination of the neutral axis and its depth are found so
/// that the resultant of the ultimate strain plane is parallel to the demand (NTC 2018 §4.1.2.3.4.2).
pub fn check_polygon_rc_biaxial(
    section: &PolygonRcSection,
    materials: &RcMaterials,
    axial_compression: f64,
    moment_x: f64,
    moment_y: f64,
) -> Result<RcBiaxialCheck, RcBendingError> {
    if ![axial_compression, moment_x, moment_y].into_iter().all(f64::is_finite) {
        return Err(InvalidSection.into());
    }
    validate(section, materials)?;
    if axial_compression == 0.0 && moment_x == 0.0 && moment_y == 0.0 {
        let zero = RcBiaxialCheck { utilization: 0.0, capacity_axial_compression: 0.0, capacity_moment_x: 0.0, capacity_moment_y: 0.0, satisfied: true };
        return Ok(zero);
    }
    let reach = reach(section);
    // A centred force has no direction of bending: a millionth of the depth gives it one.
    let moment = moment_x.hypot(moment_y);
    let (moment, sin, cos) = if moment > 1.0e-6 * axial_compression.abs() * reach {
        (moment, moment_y / moment, moment_x / moment)
    } else {
        (1.0e-6 * axial_compression.abs() * reach, 0.0, 1.0)
    };
    let scale = axial_compression.hypot(moment / reach);
    let (axial_part, moment_part) = (axial_compression / scale, moment / reach / scale);
    let ray = Target { axial_part, moment_part, offset: 0.0 };
    let point = strongest(section, materials, (sin, cos), reach, &ray).ok_or(RcBendingError::NotFound)?;
    let along = point.axial * axial_part + point.along / reach * moment_part;
    let utilization = scale / along;
    let share = along / scale;
    Ok(RcBiaxialCheck {
        utilization,
        capacity_axial_compression: share * axial_compression,
        capacity_moment_x: share * moment_x,
        capacity_moment_y: share * moment_y,
        satisfied: utilization <= 1.0 + 1.0e-9,
    })
}

/// The closed N–M domain of the section, for both signs of the moment.
pub fn rc_polygon_domain(section: &PolygonRcSection, materials: &RcMaterials) -> Result<Vec<RcDemand>, InvalidSection> {
    validate(section, materials)?;
    let mut points = half_domain(section, materials);
    points.extend(half_domain(&section.mirrored(), materials).into_iter().map(|point| RcDemand { moment: -point.moment, ..point }));
    points.sort_by(|a, b| a.moment.atan2(a.axial_compression).total_cmp(&b.moment.atan2(b.axial_compression)));
    Ok(points)
}

/// The demand against the domain, along the ray from the origin.
pub fn check_polygon_rc(section: &PolygonRcSection, materials: &RcMaterials, demand: RcDemand) -> Result<RcSectionCheck, InvalidSection> {
    if !demand.axial_compression.is_finite() || !demand.moment.is_finite() {
        return Err(InvalidSection);
    }
    let domain = rc_polygon_domain(section, materials)?;
    if demand.axial_compression == 0.0 && demand.moment == 0.0 {
        return Ok(RcSectionCheck { utilization: 0.0, capacity_axial_compression: 0.0, capacity_moment: 0.0, satisfied: true });
    }
    let utilization = ray_intersection(&domain, demand).unwrap_or(f64::INFINITY);
    let scale = if utilization.is_finite() && utilization > 0.0 { 1.0 / utilization } else { 0.0 };
    Ok(RcSectionCheck {
        utilization,
        capacity_axial_compression: scale * demand.axial_compression,
        capacity_moment: scale * demand.moment,
        satisfied: utilization <= 1.0 + 1.0e-9,
    })
}

fn validate(section: &PolygonRcSection, materials: &RcMaterials) -> Result<(), InvalidSection> {
    if !materials.is_valid() {
        return Err(InvalidSection);
    }
    let [bottom, top] = extent(&section.outline, 1);
    let finite = section.outline.iter().flatten().all(|value| value.is_finite());
    let bars = section.bars.iter().all(|bar| bar.x.is_finite() && bar.area.is_finite() && bar.area >= 0.0 && bar.y >= bottom && bar.y <= top)
        && section.bars.iter().any(|bar| bar.area > 0.0);
    if section.outline.len() < 3 || !finite || section.area_and_centroid().0 <= 0.0 || !bars {
        return Err(InvalidSection);
    }
    Ok(())
}

/// The branch with the top in compression: from uniform tension to uniform compression.
fn half_domain(section: &PolygonRcSection, materials: &RcMaterials) -> Vec<RcDemand> {
    let layout = Layout::turned(section, 0.0, 1.0);
    (0..=3 * STEPS)
        .map(|step| {
            let point = layout.resultant(materials, layout.plane(materials, step as f64 / STEPS as f64));
            RcDemand { axial_compression: point.axial, moment: point.along }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rc::{RebarLayer, RectangularRcSection, check_rectangular_rc};

    const BAR: f64 = 201.0e-6;

    fn rectangle() -> (PolygonRcSection, RectangularRcSection) {
        let (b, h, cover) = (0.30, 0.50, 0.04);
        let polygon = PolygonRcSection {
            outline: vec![[0.0, 0.0], [b, 0.0], [b, h], [0.0, h]],
            bars: vec![PolygonBar { x: 0.15, y: h - cover, area: 2.0 * BAR }, PolygonBar { x: 0.15, y: cover, area: 4.0 * BAR }],
        };
        let plain = RectangularRcSection {
            width: b,
            height: h,
            reinforcement: vec![RebarLayer { area: 2.0 * BAR, depth: cover }, RebarLayer { area: 4.0 * BAR, depth: h - cover }],
        };
        (polygon, plain)
    }

    /// A T: flange 80 × 12 cm over a web 25 × 48 cm, four bars at the bottom of the web.
    fn tee() -> PolygonRcSection {
        PolygonRcSection {
            outline: vec![[-0.125, 0.0], [0.125, 0.0], [0.125, 0.48], [0.40, 0.48], [0.40, 0.60], [-0.40, 0.60], [-0.40, 0.48], [-0.125, 0.48]],
            bars: vec![PolygonBar { x: 0.0, y: 0.05, area: 4.0 * BAR }],
        }
    }

    #[test]
    fn a_rectangle_drawn_as_a_polygon_matches_the_rectangular_domain() {
        let (polygon, plain) = rectangle();
        let materials = RcMaterials::sample();
        for (axial, moment) in [(0.0, 100.0e3), (500.0e3, 150.0e3), (1500.0e3, 80.0e3), (2000.0e3, 0.0), (300.0e3, -90.0e3), (-200.0e3, 30.0e3)] {
            let demand = RcDemand { axial_compression: axial, moment };
            let expected = check_rectangular_rc(&plain, &materials, demand).expect("rectangular").utilization;
            let actual = check_polygon_rc(&polygon, &materials, demand).expect("polygon").utilization;
            assert!((actual - expected).abs() / expected < 5.0e-3, "N {axial} M {moment}: {actual} against {expected}");
        }
    }

    /// Three bars above and two below, uneven in tension.
    fn uneven() -> PolygonRcSection {
        let bars = [(-0.10, 0.35), (0.0, 0.35), (0.10, 0.35), (-0.10, 0.05), (0.10, 0.05)].map(|(x, y)| PolygonBar { x, y, area: BAR }).to_vec();
        PolygonRcSection { outline: vec![[-0.15, 0.0], [0.15, 0.0], [0.15, 0.40], [-0.15, 0.40]], bars }
    }

    /// Demands all around the origin, from centred tension to centred compression, one in `every` of 24 directions of the moment.
    fn demands(every: usize) -> impl Iterator<Item = [f64; 3]> {
        (0..=36).flat_map(move |tilt| {
            let (axial, moment) = (std::f64::consts::PI * (f64::from(tilt) / 36.0 - 0.5)).sin_cos();
            (0..24).step_by(every).map(move |turn| {
                let (sin, cos) = (std::f64::consts::PI * f64::from(turn) / 12.0).sin_cos();
                // One in a thousand of the moment instead of none, as the noise of a frame leaves it.
                [axial * 1.0e6, moment.max(1.0e-3) * 1.0e5 * cos, moment.max(1.0e-3) * 1.0e5 * sin]
            })
        })
    }

    #[test]
    fn every_demand_meets_the_domain_and_a_limit_of_the_bars_never_widens_it() {
        let limited = RcMaterials::sample();
        let free = RcMaterials { steel_ultimate_strain: None, ..limited };
        for section in [uneven(), rectangle().0, tee()] {
            for demand in demands(1) {
                let [free, limited] = [&free, &limited].map(|materials| check_polygon_rc_biaxial(&section, materials, demand[0], demand[1], demand[2]));
                let (free, limited) = (free.expect("free"), limited.expect("limited"));
                // Close to centred tension the strips count some ten newtons on a demand of a meganewton.
                let [free, limited] = [1.0 / free.utilization, 1.0 / limited.utilization];
                assert!(free > limited * (1.0 - 1.0e-3) - 1.0e-4, "{demand:?}: {free} under {limited}");
            }
        }
    }

    /// The ultimate resultants (axial force, moments about x and y) of every turn of the neutral axis at every depth.
    fn sampled(section: &PolygonRcSection, materials: &RcMaterials, turns: u32, depths: u32) -> Vec<Vec<[f64; 3]>> {
        let row = |turn: u32| {
            let (sin, cos) = (std::f64::consts::TAU * f64::from(turn) / f64::from(turns)).sin_cos();
            let layout = Layout::turned(section, sin, cos);
            let point = |depth: u32| {
                let own = layout.resultant(materials, layout.plane(materials, -1.0 + 4.0 * f64::from(depth) / f64::from(depths)));
                [own.axial, own.along * cos - own.across * sin, own.along * sin + own.across * cos]
            };
            (0..=depths).map(point).collect()
        };
        (0..=turns).map(row).collect()
    }

    /// How many times the demand goes into the sampled surface, each time its ray crosses one of the triangles.
    fn crossings(surface: &[Vec<[f64; 3]>], demand: [f64; 3]) -> Vec<f64> {
        let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let less = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let mut found = Vec::new();
        for (row, next) in surface.iter().zip(&surface[1..]) {
            for at in 1..row.len() {
                for [a, b, c] in [[row[at - 1], row[at], next[at]], [row[at - 1], next[at], next[at - 1]]] {
                    let (first, second) = (less(b, a), less(c, a));
                    let normal = cross(first, second);
                    let facing = dot(normal, demand);
                    if facing == 0.0 {
                        continue;
                    }
                    let times = dot(normal, a) / facing;
                    let beside = less(demand.map(|value| value * times), a);
                    let area = dot(normal, normal);
                    let (u, v) = (dot(cross(beside, second), normal) / area, dot(cross(first, beside), normal) / area);
                    if times > 0.0 && u >= -1.0e-9 && v >= -1.0e-9 && u + v <= 1.0 + 1.0e-9 {
                        found.push(times);
                    }
                }
            }
        }
        found
    }

    #[test]
    fn the_capacity_along_a_demand_is_that_of_the_sampled_domain() {
        let limited = RcMaterials::sample();
        let free = RcMaterials { steel_ultimate_strain: None, ..limited };
        for (section, materials) in [(uneven(), limited), (tee(), free)] {
            let surface = sampled(&section, &materials, 180, 240);
            for demand in demands(2) {
                let [axial, moment_x, moment_y] = demand;
                let capacity = 1.0 / check_polygon_rc_biaxial(&section, &materials, axial, moment_x, moment_y).expect("met").utilization;
                let sampled = crossings(&surface, demand);
                // The strips of a shallow neutral axis and the chords of the sample leave under 1%; the domain is met once.
                assert!(!sampled.is_empty(), "{demand:?}");
                for sampled in sampled {
                    assert!((capacity / sampled - 1.0).abs() < 1.0e-2, "{demand:?}: {capacity} against {sampled}");
                }
            }
        }
    }

    #[test]
    fn the_moment_beside_a_force_is_on_the_domain_up_to_its_ends() {
        let materials = RcMaterials { steel_ultimate_strain: None, ..RcMaterials::sample() };
        for section in [uneven(), tee()] {
            let steel = section.bars.iter().map(|bar| bar.area).sum::<f64>() * materials.steel_design_strength;
            let squash = section.area_and_centroid().0 * materials.concrete_design_strength + steel;
            for turn in 0..24 {
                let (sin, cos) = (std::f64::consts::PI * f64::from(turn) / 12.0).sin_cos();
                let capacity = |axial: f64| rc_moment_capacity(&section, &materials, axial, [sin, cos]).expect("met");
                for axial in [-0.5 * steel, 0.2 * squash, 0.5 * squash, 0.7 * squash] {
                    let moment = capacity(axial);
                    let used = check_polygon_rc_biaxial(&section, &materials, axial, moment * cos, moment * sin).expect("met").utilization;
                    // Of a tee under a small force some directions leave no moment at all.
                    assert!(moment == 0.0 || (used - 1.0).abs() < 2.0e-3, "{turn} N {axial} M {moment}: {used}");
                }
                assert_eq!([capacity(-1.01 * steel), capacity(1.01 * squash)], [0.0, 0.0]);
            }
        }
    }

    #[test]
    fn the_extremes_of_the_domain_are_the_squash_and_the_tension_loads() {
        let section = tee();
        let materials = RcMaterials::sample();
        let domain = rc_polygon_domain(&section, &materials).expect("domain");
        let (area, centroid) = section.area_and_centroid();
        // 0.80·0.12 + 0.25·0.48 = 0.216 m²; centroid at (0.096·0.54 + 0.12·0.24)/0.216 = 0.3733 m.
        assert!((area - 0.216).abs() < 1.0e-12 && (centroid - 0.373_333).abs() < 1.0e-5, "{area} {centroid}");
        let steel = 4.0 * BAR * materials.steel_design_strength;
        let squash = domain.iter().map(|point| point.axial_compression).fold(f64::MIN, f64::max);
        let tension = domain.iter().map(|point| point.axial_compression).fold(f64::MAX, f64::min);
        assert!((squash - (area * materials.concrete_design_strength + steel)).abs() / squash < 5.0e-3, "{squash}");
        assert!((tension + steel).abs() / steel < 1.0e-9, "{tension}");
    }

    #[test]
    fn a_tee_resists_more_with_its_flange_compressed() {
        let section = tee();
        let materials = RcMaterials::sample();
        let sagging = check_polygon_rc(&section, &materials, RcDemand { axial_compression: 0.0, moment: 100.0e3 }).expect("check");
        let hogging = check_polygon_rc(&section, &materials, RcDemand { axial_compression: 0.0, moment: -100.0e3 }).expect("check");
        // Sagging: the steel yields and the stress block stays in the flange, so
        // M = As·fyd·(d − 0.416·x) with x = As·fyd / (0.8095·fcd·b): about 166 kN·m.
        let steel = 4.0 * BAR * materials.steel_design_strength;
        let x = steel / (0.8095 * materials.concrete_design_strength * 0.80);
        let expected = steel * (0.55 - 0.416 * x);
        assert!((sagging.capacity_moment - expected).abs() / expected < 2.0e-2, "{} against {expected}", sagging.capacity_moment);
        assert!(hogging.utilization > 10.0 * sagging.utilization, "without top steel the web alone resists almost nothing");
    }

    #[test]
    fn sections_that_cannot_be_checked_are_errors() {
        let materials = RcMaterials::sample();
        let mut section = tee();
        section.bars.clear();
        assert!(rc_polygon_domain(&section, &materials).is_err());
        let mut outside = tee();
        outside.bars[0].y = 0.70;
        assert!(rc_polygon_domain(&outside, &materials).is_err());
        let line = PolygonRcSection { outline: vec![[0.0, 0.0], [1.0, 0.0]], bars: tee().bars };
        assert!(rc_polygon_domain(&line, &materials).is_err());
        assert!(check_polygon_rc(&tee(), &materials, RcDemand { axial_compression: f64::NAN, moment: 0.0 }).is_err());
    }
}
