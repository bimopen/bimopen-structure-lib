// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Discrete longitudinal reinforcement redesign for rectangular RC sections in SI units.

use crate::i18n::tr;
use crate::rc_detailing::BAR_DIAMETERS;
use crate::{PolygonRcSection, RcBiaxialCheck, RcMaterials, RebarLayerData, SectionShape, check_polygon_rc_biaxial};
use std::fmt::{Display, Formatter};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcLongitudinalDesignInput {
    pub cover: f64,
    pub stirrup_diameter: f64,
    pub minimum_clear_spacing: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcLongitudinalDesignResult {
    pub initial_utilization: f64,
    pub diameter: f64,
    pub iterations: usize,
    pub reinforcement: Vec<RebarLayerData>,
    pub check: RcBiaxialCheck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RcLongitudinalDesignError {
    InvalidInput,
    NoValidLayout,
    /// The search along the demand found no ultimate state of the section.
    BendingNotFound,
}

impl RcLongitudinalDesignError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidInput => tr("Riprogettazione longitudinale: dati di sezione, armatura o interferro non validi").into(),
            Self::NoValidLayout => tr("Riprogettazione longitudinale: nessun layout di barre compatibile con gli ingombri soddisfa la verifica").into(),
            Self::BendingNotFound => crate::AnalysisError::BendingNotFound.message(),
        }
    }
}

impl Display for RcLongitudinalDesignError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for RcLongitudinalDesignError {}

/// Bars for a compression and the moments about the horizontal and the vertical axis of a rectangle, checked as the report does.
pub fn redesign_rc_longitudinal(
    shape: &SectionShape,
    materials: &RcMaterials,
    reinforcement: &[RebarLayerData],
    input: RcLongitudinalDesignInput,
    axial_compression: f64,
    moments: [f64; 2],
) -> Result<RcLongitudinalDesignResult, RcLongitudinalDesignError> {
    let (width, height) = (shape.width, shape.height);
    validate(width, height, reinforcement, input)?;
    let checked = |layers: &[RebarLayerData]| {
        let bars = crate::verification::rc_bars(shape, layers, input.cover + input.stirrup_diameter);
        let section = PolygonRcSection { outline: shape.outline.clone(), bars };
        check_polygon_rc_biaxial(&section, materials, axial_compression, moments[0], moments[1]).map_err(|error| match error {
            crate::rc_polygon::RcBendingError::Invalid(_) => RcLongitudinalDesignError::InvalidInput,
            crate::rc_polygon::RcBendingError::NotFound => RcLongitudinalDesignError::BendingNotFound,
        })
    };
    let initial = checked(reinforcement)?;
    if initial.satisfied && max_counts(width, height, reinforcement, input).iter().zip(reinforcement).all(|(maximum, layer)| layer.count <= *maximum) {
        return Ok(RcLongitudinalDesignResult {
            initial_utilization: initial.utilization,
            diameter: reinforcement[0].diameter,
            iterations: 0,
            reinforcement: reinforcement.to_vec(),
            check: initial,
        });
    }
    let mut diameters = vec![reinforcement[0].diameter];
    for diameter in BAR_DIAMETERS {
        if !diameters.contains(&diameter) {
            diameters.push(diameter);
        }
    }
    let mut iterations = 0;
    for diameter in diameters {
        let mut candidate = reinforcement.to_vec();
        for layer in &mut candidate {
            layer.diameter = diameter;
        }
        let maxima = max_counts(width, height, &candidate, input);
        if maxima.contains(&0) {
            continue;
        }
        for (layer, maximum) in candidate.iter_mut().zip(&maxima) {
            layer.count = layer.count.clamp(1, *maximum);
        }
        loop {
            iterations += 1;
            let check = checked(&candidate)?;
            if check.satisfied {
                return Ok(RcLongitudinalDesignResult { initial_utilization: initial.utilization, diameter, iterations, reinforcement: candidate, check });
            }
            let mut best: Option<(usize, RcBiaxialCheck)> = None;
            for (index, maximum) in maxima.iter().enumerate() {
                if candidate[index].count >= *maximum {
                    continue;
                }
                let mut trial = candidate.clone();
                trial[index].count += 1;
                iterations += 1;
                let trial_check = checked(&trial)?;
                if best.as_ref().is_none_or(|(_, best_check)| trial_check.utilization < best_check.utilization) {
                    best = Some((index, trial_check));
                }
            }
            let Some((index, best_check)) = best else { break };
            candidate[index].count += 1;
            if best_check.satisfied {
                iterations += 1;
                let check = checked(&candidate)?;
                return Ok(RcLongitudinalDesignResult { initial_utilization: initial.utilization, diameter, iterations, reinforcement: candidate, check });
            }
        }
    }
    Err(RcLongitudinalDesignError::NoValidLayout)
}

fn validate(width: f64, height: f64, reinforcement: &[RebarLayerData], input: RcLongitudinalDesignInput) -> Result<(), RcLongitudinalDesignError> {
    let valid = width.is_finite()
        && height.is_finite()
        && width > 0.0
        && height > 0.0
        && input.cover.is_finite()
        && input.cover >= 0.0
        && input.stirrup_diameter.is_finite()
        && input.stirrup_diameter > 0.0
        && input.minimum_clear_spacing.is_finite()
        && input.minimum_clear_spacing >= 0.0
        && !reinforcement.is_empty()
        && reinforcement.iter().all(|layer| {
            layer.position.is_finite()
                && layer.depth.is_finite()
                && layer.depth >= input.cover
                && layer.depth <= height - input.cover
                && layer.diameter.is_finite()
                && layer.diameter > 0.0
                && layer.count > 0
        });
    if valid { Ok(()) } else { Err(RcLongitudinalDesignError::InvalidInput) }
}

fn max_counts(width: f64, height: f64, reinforcement: &[RebarLayerData], input: RcLongitudinalDesignInput) -> Vec<u32> {
    reinforcement
        .iter()
        .map(|layer| {
            let inset = input.stirrup_diameter + layer.diameter * 0.5;
            let center_span = width - 2.0 * input.cover - 2.0 * inset;
            let available = center_span - 2.0 * layer.position.abs();
            if !available.is_finite() || available < 0.0 || height <= 2.0 * input.cover {
                0
            } else {
                ((available / (layer.diameter + input.minimum_clear_spacing)).floor() as u32 + 1).min(100)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SampleMaterials;

    fn layers() -> Vec<RebarLayerData> {
        vec![RebarLayerData { position: 0.0, depth: 0.04, diameter: 0.016, count: 2 }, RebarLayerData { position: 0.0, depth: 0.36, diameter: 0.016, count: 2 }]
    }

    fn shape() -> SectionShape {
        let model = crate::AnalysisModel { sections: vec![crate::Section::rectangular("30x40", 0.30, 0.40)], ..Default::default() };
        SectionShape::of(&model, 0).expect("rectangle")
    }

    fn input() -> RcLongitudinalDesignInput {
        RcLongitudinalDesignInput { cover: 0.04, stirrup_diameter: 0.008, minimum_clear_spacing: 0.025 }
    }

    #[test]
    fn longitudinal_redesign_returns_discrete_bars_inside_stirrups() {
        let result = redesign_rc_longitudinal(&shape(), &RcMaterials::sample(), &layers(), input(), 0.0, [250_000.0, 0.0]).expect("longitudinal redesign");
        assert!(result.check.satisfied);
        assert!(result.initial_utilization > 1.0);
        assert!(result.iterations > 0);
        assert_eq!(result.reinforcement.len(), 2);
        assert!((result.diameter - 0.026).abs() < 1.0e-12);
        assert_eq!(result.reinforcement.iter().map(|layer| layer.count).collect::<Vec<_>>(), vec![2, 4]);
        let available = 0.30 - 2.0 * (0.04 + 0.008) - result.diameter;
        for (layer, original) in result.reinforcement.iter().zip(layers()) {
            assert_eq!(layer.position, original.position);
            assert_eq!(layer.depth, original.depth);
            assert_eq!(layer.diameter, result.diameter);
            assert!(layer.count > 0 && layer.count <= 100);
            assert!(f64::from(layer.count - 1) * (layer.diameter + 0.025) <= available + 1.0e-12);
        }
    }

    #[test]
    fn longitudinal_redesign_keeps_satisfied_layout_and_rejects_conflicts() {
        let original = layers();
        let unchanged = redesign_rc_longitudinal(&shape(), &RcMaterials::sample(), &original, input(), 0.0, [20_000.0, 0.0]).expect("already satisfied");
        assert_eq!(unchanged.reinforcement, original);
        assert_eq!(unchanged.iterations, 0);
        let conflict = vec![
            RebarLayerData { position: 0.20, depth: 0.04, diameter: 0.016, count: 2 },
            RebarLayerData { position: 0.20, depth: 0.36, diameter: 0.016, count: 2 },
        ];
        assert_eq!(
            redesign_rc_longitudinal(&shape(), &RcMaterials::sample(), &conflict, input(), 0.0, [250_000.0, 0.0]),
            Err(RcLongitudinalDesignError::NoValidLayout)
        );
        assert_eq!(
            redesign_rc_longitudinal(
                &shape(),
                &RcMaterials::sample(),
                &original,
                RcLongitudinalDesignInput { minimum_clear_spacing: -0.001, ..input() },
                0.0,
                [20_000.0, 0.0],
            ),
            Err(RcLongitudinalDesignError::InvalidInput)
        );
    }
}
