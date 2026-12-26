// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Work planes and vertical frames derived from model nodes.

use crate::i18n::{tr, trf};
use crate::{AnalysisModel, V3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaneDefinition {
    pub name: String,
    pub origin: V3,
    pub normal: V3,
}

impl PlaneDefinition {
    pub fn signed_distance(&self, point: V3) -> f64 {
        self.normal.dot(point - self.origin)
    }

    pub fn contains(&self, point: V3) -> bool {
        self.signed_distance(point).abs() <= 1.0e-6
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaneError {
    InvalidNode,
    Degenerate,
}

impl PlaneError {
    pub fn message(self) -> String {
        match self {
            Self::InvalidNode => tr("Riferimento al nodo non valido").to_string(),
            Self::Degenerate => tr("I nodi non individuano un piano non degenere").to_string(),
        }
    }
}

pub fn frame_from_nodes(model: &AnalysisModel, first: usize, second: usize) -> Result<PlaneDefinition, PlaneError> {
    let (Some(a), Some(b)) = (model.nodes.get(first), model.nodes.get(second)) else { return Err(PlaneError::InvalidNode) };
    let direction = b.position - a.position;
    let normal = V3::new(-direction.y, direction.x, 0.0);
    if normal.len() <= 1.0e-12 {
        return Err(PlaneError::Degenerate);
    }
    Ok(PlaneDefinition { name: trf("Telaio {n}", &[("n", &(model.project.frames.len() + 1))]).to_string(), origin: a.position, normal: normal.normalized() })
}

pub fn plane_from_nodes(model: &AnalysisModel, first: usize, second: usize, third: usize) -> Result<PlaneDefinition, PlaneError> {
    let (Some(a), Some(b), Some(c)) = (model.nodes.get(first), model.nodes.get(second), model.nodes.get(third)) else {
        return Err(PlaneError::InvalidNode);
    };
    let normal = (b.position - a.position).cross(c.position - a.position);
    if normal.len() <= 1.0e-12 {
        return Err(PlaneError::Degenerate);
    }
    Ok(PlaneDefinition {
        name: trf("Piano {n}", &[("n", &(model.project.work_planes.len() + 1))]).to_string(),
        origin: a.position,
        normal: normal.normalized(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_frame_contains_only_nodes_on_its_plane() {
        let model = AnalysisModel::demo();
        let frame = frame_from_nodes(&model, 0, 1).expect("frame");
        assert!((frame.normal.y.abs() - 1.0).abs() < 1.0e-12);
        assert!(frame.contains(model.nodes[0].position));
        assert!(frame.contains(model.nodes[5].position));
        assert!(!frame.contains(model.nodes[2].position));
    }

    #[test]
    fn arbitrary_plane_and_degenerate_inputs_are_checked() {
        let model = AnalysisModel::demo();
        let plane = plane_from_nodes(&model, 4, 5, 6).expect("plane");
        assert!((plane.normal.z.abs() - 1.0).abs() < 1.0e-12);
        assert!(plane.contains(model.nodes[6].position));
        assert!(!plane.contains(model.nodes[0].position));
        assert_eq!(plane_from_nodes(&model, 0, 1, 1), Err(PlaneError::Degenerate));
        assert_eq!(frame_from_nodes(&model, 0, 0), Err(PlaneError::Degenerate));
        assert_eq!(frame_from_nodes(&model, 0, 99), Err(PlaneError::InvalidNode));
    }
}
