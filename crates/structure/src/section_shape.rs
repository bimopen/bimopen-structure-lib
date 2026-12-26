// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The real shape of a member's section: outline, elastic and plastic moduli, shear stresses and class.
//!
//! The outline is drawn as [y, z] from the centroid along the member's local axes, z upwards. A hollow
//! section is one loop whose two sides of the seam coincide, so every integral over it is exact. A shape
//! is accepted only when its area and inertias agree with those the analysis used; otherwise the section
//! is unknown and the checks that need it must say so.

use crate::{AnalysisError, AnalysisModel, IPlateSection, ProfileKind, Section};
use bimopen_structure_mechanics::outline::beyond;
pub(crate) use bimopen_structure_mechanics::outline::{Moments, chord, chord_ends, extent};
use bimopen_structure_norm_api::{NormPlugin, SteelPlate, SteelShearSection, SteelShearShape};

/// Rolled profiles carry fillets that the plates do not: their area and inertias differ by a few per cent.
const AGREEMENT: f64 = 0.10;
const CIRCLE_SIDES: usize = 144;
/// Cuts across the section where the shear stress is looked for.
const CUTS: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct SectionShape {
    pub kind: ProfileKind,
    pub height: f64,
    pub width: f64,
    pub flange: f64,
    pub web: f64,
    pub outline: Vec<[f64; 2]>,
    pub area: f64,
    pub iy: f64,
    pub iz: f64,
    /// ∫ y z dA: not zero for angles and other sections without an axis of symmetry.
    pub iyz: f64,
}

/// Moduli about the two local axes and the plastic ones, where stress blocks on horizontal and vertical
/// neutral axes are in equilibrium (sections with an axis of symmetry).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionModuli {
    pub elastic: [f64; 2],
    pub plastic: Option<[f64; 2]>,
}

impl SectionShape {
    /// Width of the concrete that carries the shear along the height; that of a round section is its inscribed square.
    pub(crate) fn web_width(&self) -> Option<f64> {
        match self.kind {
            ProfileKind::Rectangle => Some(self.width),
            ProfileKind::I | ProfileKind::Channel | ProfileKind::Tee => Some(self.web),
            ProfileKind::Angle => Some(self.flange),
            ProfileKind::RectangularTube => Some(2.0 * self.web),
            ProfileKind::Circle => Some(self.width / 2.0_f64.sqrt()),
            ProfileKind::CircularTube | ProfileKind::Custom => None,
        }
    }

    /// The shape of a section of the model, from its profile, its polygon or, for a plain rectangle or
    /// circle, from its own properties. None when the data describe no shape or contradict it.
    pub fn of(model: &AnalysisModel, index: usize) -> Option<Self> {
        let section = model.sections.get(index)?;
        if let Some(polygon) = model.project.custom_sections.get(&index) {
            return Self::build(section, ProfileKind::Custom, [0.0; 4], polygon.points.clone());
        }
        if let Some(profile) = model.project.profile_data.get(&index)
            && profile.kind != ProfileKind::Custom
        {
            profile.calculate("")?;
            let [height, width, flange, web] = profile.dimensions;
            let side = if profile.mirrored { -1.0 } else { 1.0 };
            let outline = outline(profile.kind, height, width, flange, web).into_iter().map(|[y, z]| [side * y, z]).collect();
            return Self::build(section, profile.kind, [height, width, flange, web], outline);
        }
        let (height, width) = ((12.0 * section.iy / section.area).sqrt(), (12.0 * section.iz / section.area).sqrt());
        if (width * height / section.area - 1.0).abs() < 1.0e-6 {
            return Self::build(section, ProfileKind::Rectangle, [height, width, 0.0, 0.0], outline(ProfileKind::Rectangle, height, width, 0.0, 0.0));
        }
        let round = 4.0 * std::f64::consts::PI * section.iy / section.area.powi(2);
        if (round - 1.0).abs() < 1.0e-6 && (section.iy / section.iz - 1.0).abs() < 1.0e-6 && (section.it / (2.0 * section.iy) - 1.0).abs() < 1.0e-6 {
            let diameter = (4.0 * section.area / std::f64::consts::PI).sqrt();
            return Self::build(section, ProfileKind::Circle, [diameter, diameter, 0.0, 0.0], outline(ProfileKind::Circle, diameter, diameter, 0.0, 0.0));
        }
        None
    }

    /// Width and height of a section that is a rectangle, and of no other.
    pub fn rectangle(model: &AnalysisModel, index: usize) -> Option<(f64, f64)> {
        Self::of(model, index).filter(|shape| shape.kind == ProfileKind::Rectangle).map(|shape| (shape.width, shape.height))
    }

    fn build(section: &Section, kind: ProfileKind, [height, width, flange, web]: [f64; 4], mut outline: Vec<[f64; 2]>) -> Option<Self> {
        let whole = Moments::of(&outline);
        if whole.area <= 0.0 {
            outline.reverse();
        }
        let whole = Moments::of(&outline);
        let centroid = [whole.first[0] / whole.area, whole.first[1] / whole.area];
        for point in &mut outline {
            *point = [point[0] - centroid[0], point[1] - centroid[1]];
        }
        let centred = Moments::of(&outline);
        let agrees = |own: f64, analysis: f64| own > 0.0 && (own / analysis - 1.0).abs() <= AGREEMENT;
        if !agrees(centred.area, section.area) || !agrees(centred.second[1], section.iy) || !agrees(centred.second[0], section.iz) {
            return None;
        }
        let iyz = if centred.product.abs() < 1.0e-9 * section.iy.min(section.iz) { 0.0 } else { centred.product };
        let [bottom, top] = extent(&outline, 1);
        let [left, right] = extent(&outline, 0);
        let (height, width) = if kind == ProfileKind::Custom { (top - bottom, right - left) } else { (height, width) };
        Some(Self { kind, height, width, flange, web, outline, area: section.area, iy: section.iy, iz: section.iz, iyz })
    }

    /// Compression stress at a point of the outline under moments about both axes, positive when they
    /// compress the top and the positive-y side: a plane field in equilibrium with both, Iyz included.
    pub fn bending_stress(&self, [y, z]: [f64; 2], moment_y: f64, moment_z: f64) -> f64 {
        let determinant = self.iy * self.iz - self.iyz.powi(2);
        let vertical = (moment_y * self.iz - moment_z * self.iyz) / determinant;
        let lateral = (moment_z * self.iy - moment_y * self.iyz) / determinant;
        vertical * z + lateral * y
    }

    /// Greatest absolute bending stress on the outline.
    pub fn maximum_bending_stress(&self, moment_y: f64, moment_z: f64) -> f64 {
        self.outline.iter().map(|point| self.bending_stress(*point, moment_y, moment_z).abs()).fold(0.0, f64::max)
    }

    pub fn moduli(&self) -> SectionModuli {
        let reach = |axis: usize| extent(&self.outline, axis).into_iter().map(f64::abs).fold(0.0, f64::max);
        let plastic = |axis: usize| {
            let [mut low, mut high] = extent(&self.outline, axis);
            let area = Moments::of(&self.outline).area;
            for _ in 0..60 {
                let middle = (low + high) / 2.0;
                if beyond(&self.outline, axis, middle).area > area / 2.0 { low = middle } else { high = middle }
            }
            2.0 * beyond(&self.outline, axis, (low + high) / 2.0).first[axis]
        };
        SectionModuli { elastic: [self.iy / reach(1), self.iz / reach(0)], plastic: (self.iyz == 0.0).then(|| [plastic(1), plastic(0)]) }
    }

    /// Least inertia about any axis through the centroid.
    pub fn minimum_inertia(&self) -> f64 {
        (self.iy + self.iz) / 2.0 - ((self.iy - self.iz) / 2.0).hypot(self.iyz)
    }

    /// Greatest shear stress of a unit shear along y or z, τ = V·S/(I·b) over all the cuts across it.
    pub fn unit_shear_stress(&self, axis: usize) -> f64 {
        let inertia = if axis == 1 { self.iy } else { self.iz };
        let [low, high] = extent(&self.outline, axis);
        (1..CUTS)
            .map(|cut| low + (high - low) * (cut as f64 + 0.37) / CUTS as f64)
            .map(|cut| beyond(&self.outline, axis, cut).first[axis] / (inertia * chord(&self.outline, axis, cut)))
            .fold(0.0, f64::max)
    }

    /// Shear areas along y and z, by the code of practice; none for a shape of its own.
    pub fn shear_areas(&self, norm: &dyn NormPlugin) -> Result<Option<[f64; 2]>, AnalysisError> {
        let shape = match self.kind {
            ProfileKind::Rectangle | ProfileKind::Circle => SteelShearShape::Solid,
            ProfileKind::I => SteelShearShape::I,
            ProfileKind::Channel => SteelShearShape::Channel,
            ProfileKind::Tee => SteelShearShape::Tee,
            ProfileKind::RectangularTube => SteelShearShape::RectangularTube,
            ProfileKind::CircularTube => SteelShearShape::RoundTube,
            ProfileKind::Angle => SteelShearShape::Angle,
            ProfileKind::Custom => return Ok(None),
        };
        let section = SteelShearSection { shape, area: self.area, height: self.height, width: self.width, flange: self.flange, web: self.web };
        Ok(Some(norm.steel_shear_areas(section)?))
    }

    /// κ of the shear deflection κ·V/(G·A) of a solid section, A·∫S²/(I²·b²)dA: 6/5 and 10/9.
    pub fn shear_deflection_factor(&self) -> Option<f64> {
        match self.kind {
            ProfileKind::Rectangle => Some(6.0 / 5.0),
            ProfileKind::Circle => Some(10.0 / 9.0),
            _ => None,
        }
    }

    /// Areas A/κ along y and z for the slope of shear, `Section::shear_areas`, from its energy: 5/6 and 9/10 of a solid
    /// section, I²/∮(S²/t)ds along the middle line of an I and of a rectangular tube, Cowper's factor without lateral
    /// contraction for a round one. None for the other shapes.
    pub fn deflection_shear_areas(&self) -> Option<[f64; 2]> {
        if let Some(factor) = self.shear_deflection_factor() {
            return Some([self.area / factor; 2]);
        }
        let (h, b, tf, tw) = (self.height, self.width, self.flange, self.web);
        // Flanges of width b and wall tf about the axis across `webs` webs, `start` the first moment where a web begins.
        let walls = |inertia: f64, clear: f64, web: f64, webs: f64, start: f64, flanges: f64| {
            let half = clear / 2.0;
            let along = 2.0 * half * start * start / web + 4.0 / 3.0 * start * half.powi(3) + 4.0 / 15.0 * web * half.powi(5);
            inertia * inertia / (flanges + webs * along)
        };
        let box_wall = |inertia: f64, h: f64, b: f64, tf: f64, tw: f64| {
            let (arm, middle) = ((h - tf) / 2.0, b - tw);
            walls(inertia, h - 2.0 * tf, tw, 2.0, tf * b / 2.0 * arm, tf * arm * arm * middle.powi(3) / 6.0)
        };
        match self.kind {
            ProfileKind::I => {
                let arm = (h - tf) / 2.0;
                Some([walls(self.iz, b, tf, 2.0, 0.0, 0.0), walls(self.iy, h - 2.0 * tf, tw, 1.0, b * tf * arm, tf * arm * arm * b.powi(3) / 6.0)])
            }
            ProfileKind::RectangularTube => Some([box_wall(self.iz, b, h, tw, tf), box_wall(self.iy, h, b, tf, tw)]),
            ProfileKind::CircularTube => {
                let hole = ((b - 2.0 * tw) / b).powi(2);
                let whole = (1.0 + hole).powi(2);
                Some([self.area * 6.0 * whole / (7.0 * whole + 20.0 * hole); 2])
            }
            _ => None,
        }
    }

    /// Greatest Saint-Venant shear stress of a unit torque; warping is not considered.
    pub fn unit_torsion_stress(&self, torsion_constant: f64) -> Option<f64> {
        let (h, b, tf, tw) = (self.height, self.width, self.flange, self.web);
        Some(match self.kind {
            ProfileKind::Rectangle => (3.0 * h.max(b) + 1.8 * h.min(b)) / (h * b).powi(2),
            ProfileKind::Circle | ProfileKind::CircularTube => b / 2.0 / torsion_constant,
            ProfileKind::RectangularTube => 1.0 / (2.0 * (h - tf) * (b - tw) * tf.min(tw)),
            ProfileKind::I | ProfileKind::Channel | ProfileKind::Tee => tf.max(tw) / torsion_constant,
            ProfileKind::Angle => tf / torsion_constant,
            ProfileKind::Custom => return None,
        })
    }

    /// The plates of an I or H profile, for the class-4 functions.
    pub fn i_plates(&self) -> Option<IPlateSection> {
        (self.kind == ProfileKind::I).then(|| IPlateSection {
            flange_outstand: (self.width - self.web) / 2.0,
            flange_thickness: self.flange,
            web_clear_depth: self.height - 2.0 * self.flange,
            web_thickness: self.web,
        })
    }

    /// Class of a steel section under its own stresses; None when the
    /// outline does not say which plates it is made of. Fillets left out make the plates longer, never
    /// shorter; an outstand compressed anywhere counts as compressed throughout.
    pub fn steel_class(&self, compression: f64, moment_y: f64, moment_z: f64, yield_strength: f64, norm: &dyn NormPlugin) -> Result<Option<u8>, AnalysisError> {
        let epsilon = || crate::steel::steel_epsilon(yield_strength, norm);
        let class = |ratio: f64, limits: [f64; 3]| 1 + limits.iter().take_while(|limit| ratio > **limit * (1.0 + 1.0e-12)).count() as u8;
        let (h, b, tf, tw) = (self.height, self.width, self.flange, self.web);
        let clear = h - 2.0 * tf;
        let axial = compression / self.area;
        let anywhere = axial + self.maximum_bending_stress(moment_y, moment_z) > 1.0e-9 * yield_strength;
        let grown = |limits: [f64; 3], factor: f64| limits.map(|limit| limit * factor);
        let limits = |plate: SteelPlate| Ok::<_, AnalysisError>(grown(norm.steel_plate_limits(plate)?, epsilon()?));
        let outstand =
            |width: f64, thickness: f64| if anywhere { Ok::<_, AnalysisError>(class(width / thickness, limits(SteelPlate::Outstand)?)) } else { Ok(1) };
        // An internal plate along one axis: `own` is the moment that bends it in its plane, `other` shifts it whole.
        let internal = |length: f64, thickness: f64, count: f64, half: f64, own: f64, own_inertia: f64, other: f64| {
            let gradient = own.abs() * half / own_inertia;
            let (high, low) = (axial + other + gradient, axial + other - gradient);
            if high <= 1.0e-9 * yield_strength {
                return Ok(1);
            }
            let compressed = if other > 1.0e-3 * yield_strength {
                1.0
            } else if gradient <= 1.0e-9 * yield_strength {
                if axial > 0.0 { 1.0 } else { 0.0 }
            } else {
                (0.5 * (1.0 + compression / (count * length * thickness * yield_strength))).clamp(0.0, 1.0)
            };
            Ok::<_, AnalysisError>(class(length / thickness, limits(SteelPlate::Internal { compressed, stress_ratio: low / high })?))
        };
        let lateral = moment_z.abs() / self.iz;
        Ok(Some(match self.kind {
            ProfileKind::Rectangle | ProfileKind::Circle => 1,
            ProfileKind::I => outstand((b - tw) / 2.0, tf)?.max(internal(clear, tw, 1.0, clear / 2.0, moment_y, self.iy, 0.0)?),
            ProfileKind::Channel => {
                let reach = extent(&self.outline, 0).into_iter().map(f64::abs).fold(0.0, f64::max);
                outstand(b - tw, tf)?.max(internal(clear, tw, 1.0, clear / 2.0, moment_y, self.iy, lateral * reach)?)
            }
            ProfileKind::Tee => outstand((b - tw) / 2.0, tf)?.max(outstand(h - tf, tw)?),
            ProfileKind::RectangularTube => {
                let inner = b - 2.0 * tw;
                internal(clear, tw, 2.0, clear / 2.0, moment_y, self.iy, lateral * b / 2.0)?.max(internal(
                    inner,
                    tf,
                    2.0,
                    inner / 2.0,
                    moment_z,
                    self.iz,
                    moment_y.abs() / self.iy * h / 2.0,
                )?)
            }
            ProfileKind::CircularTube => class(b / tw, grown(norm.steel_plate_limits(SteelPlate::RoundTube)?, epsilon()?.powi(2))),
            ProfileKind::Angle => {
                let (limits, epsilon) = (norm.steel_angle_limits()?, epsilon()?);
                let slender = h.max(b) / tf > limits.leg * epsilon || (h + b) / (2.0 * tf) > limits.mean * epsilon;
                if anywhere && slender { 4 } else { outstand(h.max(b) - tf, tf)?.max(3) }
            }
            ProfileKind::Custom => return Ok(None),
        }))
    }
}

/// Outline of a profile, counter-clockwise, before it is moved to its centroid.
pub(crate) fn outline(kind: ProfileKind, height: f64, width: f64, flange: f64, web: f64) -> Vec<[f64; 2]> {
    let (h, b, tf, tw) = (height, width, flange, web);
    let rectangle = |b: f64, h: f64| vec![[-b / 2.0, -h / 2.0], [b / 2.0, -h / 2.0], [b / 2.0, h / 2.0], [-b / 2.0, h / 2.0]];
    let circle = |radius: f64| {
        (0..CIRCLE_SIDES)
            .map(|side| {
                let angle = std::f64::consts::TAU * side as f64 / CIRCLE_SIDES as f64;
                [radius * angle.cos(), radius * angle.sin()]
            })
            .collect::<Vec<_>>()
    };
    // Out along the outer loop, across the seam, back along the inner one.
    let hollow = |mut outer: Vec<[f64; 2]>, inner: Vec<[f64; 2]>| {
        outer.push(outer[0]);
        outer.push(inner[0]);
        outer.extend(inner.into_iter().rev());
        outer
    };
    match kind {
        ProfileKind::Custom => Vec::new(),
        ProfileKind::Rectangle => rectangle(b, h),
        ProfileKind::Circle => circle(b / 2.0),
        ProfileKind::RectangularTube => hollow(rectangle(b, h), rectangle(b - 2.0 * tw, h - 2.0 * tf)),
        ProfileKind::CircularTube => hollow(circle(b / 2.0), circle(b / 2.0 - tw)),
        ProfileKind::I => vec![
            [-b / 2.0, 0.0],
            [b / 2.0, 0.0],
            [b / 2.0, tf],
            [tw / 2.0, tf],
            [tw / 2.0, h - tf],
            [b / 2.0, h - tf],
            [b / 2.0, h],
            [-b / 2.0, h],
            [-b / 2.0, h - tf],
            [-tw / 2.0, h - tf],
            [-tw / 2.0, tf],
            [-b / 2.0, tf],
        ],
        ProfileKind::Tee => {
            vec![[-tw / 2.0, 0.0], [tw / 2.0, 0.0], [tw / 2.0, h - tf], [b / 2.0, h - tf], [b / 2.0, h], [-b / 2.0, h], [-b / 2.0, h - tf], [-tw / 2.0, h - tf]]
        }
        ProfileKind::Channel => vec![[0.0, 0.0], [b, 0.0], [b, tf], [tw, tf], [tw, h - tf], [b, h - tf], [b, h], [0.0, h]],
        ProfileKind::Angle => vec![[0.0, 0.0], [b, 0.0], [b, tf], [tf, tf], [tf, h], [0.0, h]],
    }
}
