// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::geom::V3;
use crate::{AnalysisModel, AnalysisResult};

pub fn automatic_deformation_scale(model: &AnalysisModel, result: &AnalysisResult) -> f64 {
    let maximum = result.max_translation();
    if maximum <= 1.0e-12 {
        return 1.0;
    }
    let diagonal = model.bounds().map(|(lo, hi)| (hi - lo).len()).unwrap_or(1.0).max(1.0);
    diagonal * 0.12 / maximum
}

pub fn deformed_positions(model: &AnalysisModel, result: &AnalysisResult, scale: f64) -> Option<Vec<V3>> {
    if result.displacements.len() != model.nodes.len() || !scale.is_finite() {
        return None;
    }
    Some(
        model
            .nodes
            .iter()
            .zip(&result.displacements)
            .map(|(node, displacement)| node.position + V3::new(displacement[0], displacement[1], displacement[2]) * scale)
            .collect(),
    )
}
