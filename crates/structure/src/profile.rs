// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::Section;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfileKind {
    Custom,
    #[default]
    Rectangle,
    Circle,
    I,
    Tee,
    Angle,
    /// C or U, web on the left.
    Channel,
    RectangularTube,
    CircularTube,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProfileData {
    pub kind: ProfileKind,
    /// Height, width, flange thickness, web thickness. An angle has one thickness, the
    /// first; in a tube they are those of the top and bottom walls and of the sides; a round tube has its
    /// diameter as width and its wall as web.
    pub dimensions: [f64; 4],
    /// Seen in a mirror: the left side and the right one change places.
    pub mirrored: bool,
    /// Stays in the catalogue when nothing uses it.
    pub kept: bool,
}

/// Zero means not given.
impl Default for ProfileData {
    fn default() -> Self {
        Self { kind: ProfileKind::Rectangle, dimensions: [0.0; 4], mirrored: false, kept: false }
    }
}

impl ProfileData {
    pub fn contains_point(&self, x: f64, y: f64) -> bool {
        let [height, width, flange, web] = self.dimensions;
        let x = if self.mirrored { -x } else { x };
        let rectangle = |cx: f64, cy: f64, w: f64, h: f64| (x - cx).abs() <= w * 0.5 && (y - cy).abs() <= h * 0.5;
        let flanges = rectangle(0.0, (height - flange) * 0.5, width, flange) || rectangle(0.0, -(height - flange) * 0.5, width, flange);
        match self.kind {
            ProfileKind::Custom => false,
            ProfileKind::Rectangle => rectangle(0.0, 0.0, width, height),
            ProfileKind::Circle => x.hypot(y) <= width * 0.5,
            ProfileKind::I => flanges || rectangle(0.0, 0.0, web, height - 2.0 * flange),
            ProfileKind::Tee => rectangle(0.0, (height - flange) * 0.5, width, flange) || rectangle(0.0, -flange * 0.5, web, height - flange),
            ProfileKind::Angle => rectangle(-(width - flange) * 0.5, 0.0, flange, height) || rectangle(0.0, -(height - flange) * 0.5, width, flange),
            ProfileKind::Channel => flanges || rectangle(-(width - web) * 0.5, 0.0, web, height),
            ProfileKind::RectangularTube => flanges || (rectangle(0.0, 0.0, width, height) && x.abs() >= width * 0.5 - web),
            ProfileKind::CircularTube => x.hypot(y) <= width * 0.5 && x.hypot(y) >= width * 0.5 - web,
        }
    }

    pub fn calculate(&self, name: impl Into<String>) -> Option<Section> {
        let [height, width, t1, t2] = self.dimensions;
        if [height, width, t1, t2].iter().any(|value| !value.is_finite() || *value <= 0.0) && self.kind != ProfileKind::Custom {
            return None;
        }
        match self.kind {
            ProfileKind::Custom => None,
            ProfileKind::Rectangle => Some(Section::rectangular(name, width, height)),
            ProfileKind::Circle => Some(Section::circular(name, width * 0.5)),
            ProfileKind::I if height > 2.0 * t1 && t2 < width => Some(Section::i_symmetric(name, width, height, t1, t2)),
            ProfileKind::Tee if height > t1 && t2 < width => Some(Section::tee(name, width, height, t1, t2)),
            ProfileKind::Angle if height > t1 && width > t1 => Some(Section::angle(name, width, height, t1)),
            ProfileKind::Channel if height > 2.0 * t1 && t2 < width => Some(Section::channel(name, width, height, t1, t2)),
            ProfileKind::RectangularTube if height > 2.0 * t1 && width > 2.0 * t2 => Some(Section::rectangular_tube(name, width, height, t1, t2)),
            ProfileKind::CircularTube if width > 2.0 * t2 => Some(Section::circular_tube(name, width * 0.5, t2)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfileFilterOp {
    #[default]
    Equal,
    AtLeast,
    AtMost,
    NotEqual,
    Between,
}

impl ProfileFilterOp {
    pub fn matches(self, value: f64, first: f64, second: f64) -> bool {
        match self {
            Self::Equal => value == first,
            Self::AtLeast => value >= first,
            Self::AtMost => value <= first,
            Self::NotEqual => value != first,
            Self::Between => value >= first.min(second) && value <= first.max(second),
        }
    }
}

impl Section {
    /// Two flanges and a web at one side, sharp corners; thin-walled open torsion constant.
    pub fn channel(name: impl Into<String>, width: f64, height: f64, flange_thickness: f64, web_thickness: f64) -> Self {
        let clear = height - 2.0 * flange_thickness;
        let (flanges, web) = (2.0 * width * flange_thickness, clear * web_thickness);
        let centroid = (flanges * width + web * web_thickness) / (2.0 * (flanges + web));
        Self {
            name: name.into(),
            area: flanges + web,
            iy: (width * height.powi(3) - (width - web_thickness) * clear.powi(3)) / 12.0,
            iz: (2.0 * flange_thickness * width.powi(3) + clear * web_thickness.powi(3)) / 3.0 - (flanges + web) * centroid.powi(2),
            it: (2.0 * width * flange_thickness.powi(3) + clear * web_thickness.powi(3)) / 3.0,
            ..Self::default()
        }
    }

    /// Rectangular hollow section, sharp corners; torsion constant of the closed cell, 4·Am²/∮ds/t.
    pub fn rectangular_tube(name: impl Into<String>, width: f64, height: f64, flange_thickness: f64, web_thickness: f64) -> Self {
        let (inner_width, inner_height) = (width - 2.0 * web_thickness, height - 2.0 * flange_thickness);
        let (mean_width, mean_height) = (width - web_thickness, height - flange_thickness);
        Self {
            name: name.into(),
            area: width * height - inner_width * inner_height,
            iy: (width * height.powi(3) - inner_width * inner_height.powi(3)) / 12.0,
            iz: (height * width.powi(3) - inner_height * inner_width.powi(3)) / 12.0,
            it: 2.0 * (mean_width * mean_height).powi(2) / (mean_width / flange_thickness + mean_height / web_thickness),
            ..Self::default()
        }
    }

    pub fn circular_tube(name: impl Into<String>, radius: f64, thickness: f64) -> Self {
        let (outer, inner) = (Self::circular(name, radius), Self::circular("", radius - thickness));
        Self { area: outer.area - inner.area, iy: outer.iy - inner.iy, iz: outer.iz - inner.iz, it: outer.it - inner.it, name: outer.name, ..Self::default() }
    }

    pub fn angle(name: impl Into<String>, width: f64, height: f64, thickness: f64) -> Self {
        let area = thickness * (width + height - thickness);
        let horizontal_area = (width - thickness) * thickness;
        let vertical_area = height * thickness;
        let x = (vertical_area * thickness * 0.5 + horizontal_area * (width + thickness) * 0.5) / area;
        let y = (vertical_area * height * 0.5 + horizontal_area * thickness * 0.5) / area;
        let iy = thickness * height.powi(3) / 12.0
            + vertical_area * (height * 0.5 - y).powi(2)
            + horizontal_area * thickness.powi(2) / 12.0
            + horizontal_area * (thickness * 0.5 - y).powi(2);
        let iz = height * thickness.powi(3) / 12.0
            + vertical_area * (thickness * 0.5 - x).powi(2)
            + thickness * (width - thickness).powi(3) / 12.0
            + horizontal_area * ((width + thickness) * 0.5 - x).powi(2);
        Self { name: name.into(), area, iy, iz, it: thickness.powi(3) * (width + height - thickness) / 3.0, ..Self::default() }
    }

    pub fn angle_centroid(width: f64, height: f64, thickness: f64) -> [f64; 2] {
        let area = thickness * (width + height - thickness);
        let horizontal_area = (width - thickness) * thickness;
        let vertical_area = height * thickness;
        [
            (vertical_area * thickness * 0.5 + horizontal_area * (width + thickness) * 0.5) / area,
            (vertical_area * height * 0.5 + horizontal_area * thickness * 0.5) / area,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::{ProfileData, ProfileFilterOp, ProfileKind};
    use crate::Section;

    #[test]
    fn angle_matches_manual_composition_of_two_rectangles() {
        let section = Section::angle("L85x65x15", 0.085, 0.065, 0.015);
        let centroid = Section::angle_centroid(0.085, 0.065, 0.015);
        assert!((section.area - 0.002025).abs() < 1.0e-12);
        assert!((centroid[0] - 0.029537037037037042).abs() < 1.0e-12);
        assert!((centroid[1] - 0.019537037037037037).abs() < 1.0e-12);
        let data = ProfileData { kind: ProfileKind::Angle, dimensions: [0.065, 0.085, 0.015, 0.015], ..Default::default() };
        assert_eq!(data.calculate("L").unwrap().area, section.area);
    }

    #[test]
    fn profile_footprints_distinguish_web_flanges_and_voids() {
        let data = ProfileData { kind: ProfileKind::I, dimensions: [0.30, 0.20, 0.015, 0.010], ..Default::default() };
        assert!(data.contains_point(0.0, 0.0));
        assert!(!data.contains_point(0.08, 0.0));
        assert!(data.contains_point(0.08, 0.14));
        assert!(!data.contains_point(0.11, 0.14));
        let circle = ProfileData { kind: ProfileKind::Circle, dimensions: [0.20, 0.20, 0.01, 0.01], ..Default::default() };
        assert!(circle.contains_point(0.09, 0.0));
        assert!(!circle.contains_point(0.11, 0.0));
    }

    #[test]
    fn all_profile_filter_operators_work() {
        assert!(ProfileFilterOp::Equal.matches(100.0, 100.0, 0.0));
        assert!(ProfileFilterOp::AtLeast.matches(100.0, 90.0, 0.0));
        assert!(ProfileFilterOp::AtMost.matches(100.0, 110.0, 0.0));
        assert!(ProfileFilterOp::NotEqual.matches(100.0, 90.0, 0.0));
        assert!(ProfileFilterOp::Between.matches(100.0, 120.0, 80.0));
        assert!(!ProfileFilterOp::Between.matches(70.0, 120.0, 80.0));
    }
}
