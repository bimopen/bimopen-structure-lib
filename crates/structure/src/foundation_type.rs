// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

/// How the body of a footing narrows over its base.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FootingShape {
    /// The full height over the whole base.
    #[default]
    Block,
    /// Upright sides up to `edge`, then sloping to the rectangle `top` at the full height.
    Sloped { edge: f64, top: [f64; 2] },
    /// Blocks [width, length, height] from below, over a first one as wide as the base that takes the rest of the height.
    Stepped(Vec<[f64; 3]>),
}

impl FootingShape {
    /// Volume over a base width × length; None when a part is wider than the one below it or higher than the footing.
    pub fn volume(&self, [width, length]: [f64; 2], height: f64) -> Option<f64> {
        let positive = |values: &[f64]| values.iter().all(|value| value.is_finite() && *value > 0.0);
        if !positive(&[width, length, height]) {
            return None;
        }
        match self {
            Self::Block => Some(width * length * height),
            Self::Sloped { edge, top: [a, b] } => {
                let fits = positive(&[*a, *b]) && *a <= width && *b <= length && (0.0..height).contains(edge);
                // The prismatoid: four times the middle section is (width + a)·(length + b).
                let slope = (height - edge) / 6.0 * (width * length + a * b + (width + a) * (length + b));
                fits.then_some(width * length * edge + slope)
            }
            Self::Stepped(steps) => {
                let mut below = [width, length];
                let (mut first, mut volume) = (height, 0.0);
                for step in steps {
                    let [a, b, rise] = *step;
                    if !positive(step) || a > below[0] || b > below[1] {
                        return None;
                    }
                    (below, first, volume) = ([a, b], first - rise, volume + a * b * rise);
                }
                (first > 0.0).then_some(volume + width * length * first)
            }
        }
    }
}

/// A footing under a node. Zero means not given: `is_valid` rejects it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundationData {
    pub name: String,
    pub material: usize,
    pub stratigraphy: usize,
    /// Of the square drawn with its bars.
    pub half_side: f64,
    pub height: f64,
    pub shape: FootingShape,
    /// Under the body, or alone when it has no half side; none for a footing on the ground.
    pub piles: u32,
}

impl Default for FoundationData {
    fn default() -> Self {
        Self { name: tr("Plinto 1").into(), material: 0, stratigraphy: 0, half_side: 0.0, height: 0.0, shape: FootingShape::Block, piles: 0 }
    }
}

/// A cover of zero is not given: `AnalysisModel::footing_cover` takes that of the project or of the code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NodeFoundationData {
    pub foundation: usize,
    pub offset: [f64; 2],
    pub rotation: f64,
    pub cover: f64,
    pub verification: Option<crate::FoundationVerificationData>,
    pub soil_verification: Option<crate::FoundationSoilVerificationData>,
    pub nonlinear: Option<crate::NonlinearFoundationData>,
}

impl Default for NodeFoundationData {
    fn default() -> Self {
        Self { foundation: 0, offset: [0.0; 2], rotation: 0.0, cover: 0.0, verification: None, soil_verification: None, nonlinear: None }
    }
}

impl NodeFoundationData {
    pub fn is_valid(&self) -> bool {
        self.offset.iter().all(|value| value.is_finite())
            && self.rotation.is_finite()
            && self.cover.is_finite()
            && self.cover >= 0.0
            && self.verification.is_none_or(|data| {
                data.width.is_finite()
                    && data.width > 0.0
                    && data.length.is_finite()
                    && data.length > 0.0
                    && data.capacity_pressure.is_finite()
                    && data.capacity_pressure > 0.0
            })
            && self.nonlinear.is_none_or(|data| {
                data.dof < 6
                    && data.ultimate_force.is_finite()
                    && data.ultimate_force > 0.0
                    && data.initial_stiffness.is_finite()
                    && data.initial_stiffness > 0.0
            })
            && self.soil_verification.is_none_or(|data| {
                data.depth.is_finite()
                    && data.depth >= 0.0
                    && data.surcharge.is_finite()
                    && data.surcharge >= 0.0
                    && data.shape_factors.iter().all(|value| value.is_finite() && *value > 0.0)
                    && data.settlement_limit.is_finite()
                    && data.settlement_limit > 0.0
                    && data.time.is_finite()
                    && data.time >= 0.0
                    && data.instantaneous_settlement.is_finite()
                    && data.instantaneous_settlement >= 0.0
                    && data.differential_limit.is_finite()
                    && data.differential_limit > 0.0
            })
    }
}

impl FoundationData {
    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        Self { half_side: 1.5, height: 0.6, ..Self::default() }
    }

    /// Weight of the body over a base width × length, for a density; None when its shape does not fit.
    pub fn weight(&self, base: [f64; 2], density: f64) -> Option<f64> {
        self.shape.volume(base, self.height).map(|volume| crate::foundation_pressure::weight(volume, density))
    }

    pub fn is_valid(&self) -> bool {
        self.half_side.is_finite() && self.half_side > 0.0 && self.height.is_finite() && self.height > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::{FoundationData, NodeFoundationData};

    #[test]
    fn foundation_geometry_is_validated() {
        assert!(!FoundationData::default().is_valid());
        let mut data = FoundationData::sample();
        assert!(data.is_valid());
        data.half_side = 0.0;
        assert!(!data.is_valid());
    }

    #[test]
    fn nodal_foundation_parameters_are_validated() {
        let mut data = NodeFoundationData::default();
        assert!(data.is_valid());
        data.offset[0] = f64::NAN;
        assert!(!data.is_valid());
        data.offset = [0.0; 2];
        data.cover = -0.01;
        assert!(!data.is_valid());
        data.cover = 0.04;
        data.nonlinear = Some(crate::NonlinearFoundationData::default());
        assert!(!data.is_valid());
        data.nonlinear = Some(crate::NonlinearFoundationData { ultimate_force: 100_000.0, initial_stiffness: 1.0e6, ..Default::default() });
        assert!(data.is_valid());
        data.nonlinear.as_mut().expect("nonlinear data").ultimate_force = 0.0;
        assert!(!data.is_valid());
    }
}
