// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::i18n::{tr, trf};
use crate::{AnalysisModel, V3};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AlignmentError {
    NoTargets,
    InvalidReferenceCount,
    DegeneratePlane,
    InvalidNode { index: usize },
}

impl AlignmentError {
    pub fn message(&self) -> String {
        match self {
            Self::NoTargets => tr("Seleziona almeno un nodo da allineare").into(),
            Self::InvalidReferenceCount => tr("Il piano richiede due o tre nodi di riferimento").into(),
            Self::DegeneratePlane => tr("I nodi di riferimento non definiscono un piano valido").into(),
            Self::InvalidNode { index } => trf("Nodo non valido: {index}", &[("index", &(*index + 1))]),
        }
    }
}

pub fn align_nodes(model: &mut AnalysisModel, targets: &[usize], references: &[usize]) -> Result<usize, AlignmentError> {
    if targets.is_empty() {
        return Err(AlignmentError::NoTargets);
    }
    if !matches!(references.len(), 2 | 3) {
        return Err(AlignmentError::InvalidReferenceCount);
    }
    for index in targets.iter().chain(references) {
        if *index >= model.nodes.len() {
            return Err(AlignmentError::InvalidNode { index: *index });
        }
    }
    let first = model.nodes[references[0]].position;
    let second = model.nodes[references[1]].position;
    let third = if references.len() == 2 { first + V3::new(0.0, 0.0, 1.0) } else { model.nodes[references[2]].position };
    let (origin, normal) = plane([&first, &second, &third])?;
    for target in targets {
        let node = &mut model.nodes[*target];
        let distance = dot(node.position - origin, normal);
        node.position = node.position - normal * distance;
    }
    Ok(targets.len())
}

fn plane(points: [&V3; 3]) -> Result<(V3, V3), AlignmentError> {
    let origin = *points[0];
    let first = *points[1] - origin;
    let second = *points[2] - origin;
    let cross = |a: V3, b: V3| V3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
    let normal = cross(first, second);
    let length = normal.len();
    if length <= 1.0e-12 {
        return Err(AlignmentError::DegeneratePlane);
    }
    Ok((origin, normal * (1.0 / length)))
}

fn dot(a: V3, b: V3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node, Support};

    fn model() -> AnalysisModel {
        let mut model = AnalysisModel::default();
        for position in [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [2.0, 2.0, 3.0]] {
            model.nodes.push(Node {
                name: format!("N{}", model.nodes.len() + 1),
                position: V3::new(position[0], position[1], position[2]),
                support: Support::FREE,
                springs: [0.0; 6],
                mass: [0.0; 6],
            });
        }
        model
    }

    #[test]
    fn three_node_plane_projects_orthogonally() {
        let mut model = model();
        assert_eq!(align_nodes(&mut model, &[3], &[0, 1, 2]), Ok(1));
        assert_eq!(model.nodes[3].position, V3::new(2.0, 2.0, 0.0));
        assert_eq!(align_nodes(&mut model, &[3], &[0, 1]), Ok(1));
        assert_eq!(model.nodes[3].position, V3::new(2.0, 0.0, 0.0));
    }

    #[test]
    fn tilted_plane_and_errors_match_hand_values() {
        let mut model = AnalysisModel::default();
        for position in [[0.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0], [2.0, 2.0, 3.0]] {
            model.nodes.push(Node {
                name: String::new(),
                position: V3::new(position[0], position[1], position[2]),
                support: Support::FREE,
                springs: [0.0; 6],
                mass: [0.0; 6],
            });
        }
        assert_eq!(align_nodes(&mut model, &[3], &[0, 1, 2]), Ok(1));
        assert!((model.nodes[3].position.x - 5.0 / 3.0).abs() < 1.0e-12);
        assert!((model.nodes[3].position.y - 5.0 / 3.0).abs() < 1.0e-12);
        assert!((model.nodes[3].position.z - 10.0 / 3.0).abs() < 1.0e-12);
        assert_eq!(align_nodes(&mut model, &[], &[0, 1, 2]), Err(AlignmentError::NoTargets));
        assert_eq!(align_nodes(&mut model, &[3], &[0]), Err(AlignmentError::InvalidReferenceCount));
        assert_eq!(align_nodes(&mut model, &[9], &[0, 1, 2]), Err(AlignmentError::InvalidNode { index: 9 }));
        assert_eq!(align_nodes(&mut model, &[3], &[0, 0, 1]), Err(AlignmentError::DegeneratePlane));
    }
}
