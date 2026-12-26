// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Meshing of four-sided panels (walls, rectangular floors and rafts) into quadrilateral shells.
//!
//! The panel is cut by a grid that follows its four sides. Every node of the model that
//! already lies on the panel puts a grid line through itself, so columns, beams and other
//! panels meet the mesh at its nodes; between those lines the cells are no larger than the
//! size asked. Panels with more than four sides or with openings are not meshed here.
//! Lengths are metres.

use std::fmt::{Display, Formatter};

use crate::geom::V3;
use crate::i18n::tr;

use crate::model::{AnalysisModel, ElasticFoundation, Node, Shell, Support};

/// A node this close to the panel, or to one of its grid points, is on it (metres).
const TOLERANCE: f64 = 1.0e-4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshError {
    /// The corners are not four distinct points of one plane, in order.
    InvalidPanel,
    InvalidSize,
    InvalidMaterial,
}

impl MeshError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidPanel => tr("Pannello non reticolabile: servono quattro vertici distinti, complanari e in ordine").to_string(),
            Self::InvalidSize => tr("Pannello non reticolabile: la dimensione della maglia deve essere positiva").to_string(),
            Self::InvalidMaterial => tr("Pannello non reticolabile: materiale o spessore non validi").to_string(),
        }
    }
}

impl Display for MeshError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for MeshError {}

/// A panel to mesh: its corners in order around it.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub name: String,
    pub corners: [V3; 4],
    pub material: usize,
    pub thickness: f64,
    /// The soil under a raft.
    pub foundation: Option<ElasticFoundation>,
}

/// What a panel became in the model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelMesh {
    /// The shells, row by row.
    pub shells: Vec<usize>,
    /// The nodes of the grid, row by row; some were in the model already.
    pub nodes: Vec<usize>,
    /// Cells along the first side and along the second.
    pub cells: [usize; 2],
}

/// Meshes a panel into the model with cells up to `max_size` wide.
pub fn mesh_panel(model: &mut AnalysisModel, panel: &Panel, max_size: f64) -> Result<PanelMesh, MeshError> {
    if !(max_size.is_finite() && max_size > 0.0) {
        return Err(MeshError::InvalidSize);
    }
    if panel.material >= model.materials.len() || !(panel.thickness.is_finite() && panel.thickness > 0.0) {
        return Err(MeshError::InvalidMaterial);
    }
    let [a, b, c, d] = panel.corners;
    let normal = (b - a).cross(d - a);
    let sides = [(b - a).len(), (c - b).len(), (d - c).len(), (a - d).len()];
    let flat = normal.len() > 0.0 && ((c - a).dot(normal) / normal.len()).abs() <= TOLERANCE;
    if sides.iter().any(|side| !(side.is_finite() && *side > TOLERANCE)) || !flat || (c - b).cross(d - c).dot(normal) <= 0.0 {
        return Err(MeshError::InvalidPanel);
    }
    let normal = normal * (1.0 / normal.len());
    let at = |u: f64, v: f64| a * ((1.0 - u) * (1.0 - v)) + b * (u * (1.0 - v)) + c * (u * v) + d * ((1.0 - u) * v);

    // The grid lines through the nodes already on the panel.
    let (mut us, mut vs) = (vec![0.0, 1.0], vec![0.0, 1.0]);
    for node in &model.nodes {
        if (node.position - a).dot(normal).abs() > TOLERANCE {
            continue;
        }
        if let Some((u, v)) = parameters(node.position, &at) {
            us.push(u);
            vs.push(v);
        }
    }
    let us = grid_lines(us, sides[0].max(sides[2]), max_size);
    let vs = grid_lines(vs, sides[1].max(sides[3]), max_size);

    let mut nodes = Vec::with_capacity(us.len() * vs.len());
    for v in &vs {
        for u in &us {
            let position = at(*u, *v);
            let index = model.nodes.iter().position(|node| (node.position - position).len() <= TOLERANCE).unwrap_or_else(|| {
                model.nodes.push(Node { name: format!("N{}", model.nodes.len() + 1), position, support: Support::FREE, springs: [0.0; 6], mass: [0.0; 6] });
                model.nodes.len() - 1
            });
            nodes.push(index);
        }
    }
    let (columns, rows) = (us.len() - 1, vs.len() - 1);
    let mut shells = Vec::with_capacity(columns * rows);
    for row in 0..rows {
        for column in 0..columns {
            let corner = |i: usize, j: usize| nodes[(row + j) * us.len() + column + i];
            shells.push(model.shells.len());
            model.shells.push(Shell {
                name: format!("{} {}", panel.name, row * columns + column + 1),
                nodes: vec![corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)],
                material: panel.material,
                thickness: panel.thickness,
                foundation: panel.foundation,
            });
        }
    }
    Ok(PanelMesh { shells, nodes, cells: [columns, rows] })
}

/// The place (u, v) of a point of the panel's plane, when it falls on the panel.
fn parameters(point: V3, at: &impl Fn(f64, f64) -> V3) -> Option<(f64, f64)> {
    let (mut u, mut v) = (0.5, 0.5);
    for _ in 0..30 {
        let residual = point - at(u, v);
        if residual.len() <= TOLERANCE * 1.0e-3 {
            break;
        }
        let (du, dv) = (at(1.0, v) - at(0.0, v), at(u, 1.0) - at(u, 0.0));
        // Least squares of residual = du·Δu + dv·Δv in the plane.
        let (uu, uv, vv) = (du.dot(du), du.dot(dv), dv.dot(dv));
        let determinant = uu * vv - uv * uv;
        if determinant.abs() <= f64::MIN_POSITIVE {
            return None;
        }
        let (ru, rv) = (residual.dot(du), residual.dot(dv));
        u += (ru * vv - rv * uv) / determinant;
        v += (rv * uu - ru * uv) / determinant;
    }
    let near = |t: f64, length: f64| t >= -TOLERANCE / length && t <= 1.0 + TOLERANCE / length;
    let (side_u, side_v) = ((at(1.0, v) - at(0.0, v)).len(), (at(u, 1.0) - at(u, 0.0)).len());
    ((point - at(u, v)).len() <= TOLERANCE && near(u, side_u) && near(v, side_v)).then(|| (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0)))
}

/// The given lines, merged where they coincide, with even cuts between them so that no cell
/// is longer than `max_size` on a side `length` long.
fn grid_lines(mut fixed: Vec<f64>, length: f64, max_size: f64) -> Vec<f64> {
    fixed.sort_by(f64::total_cmp);
    fixed.dedup_by(|a, b| (*a - *b).abs() * length <= TOLERANCE);
    let mut lines = vec![fixed[0]];
    for pair in fixed.windows(2) {
        let cells = ((pair[1] - pair[0]) * length / max_size - 1.0e-9).ceil().max(1.0) as usize;
        lines.extend((1..=cells).map(|cell| pair[0] + (pair[1] - pair[0]) * cell as f64 / cells as f64));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Material, NodeLoad};
    use crate::{Settings, solve};

    /// A wall 4 m long and 3 m high in the plane y = 0.
    fn wall() -> Panel {
        Panel {
            name: "Parete".into(),
            corners: [V3::new(0.0, 0.0, 0.0), V3::new(4.0, 0.0, 0.0), V3::new(4.0, 0.0, 3.0), V3::new(0.0, 0.0, 3.0)],
            material: 0,
            thickness: 0.25,
            foundation: None,
        }
    }

    fn model() -> AnalysisModel {
        let mut model = AnalysisModel::default();
        model.load_cases[0].self_weight_factor = 0.0;
        model.materials.push(Material { name: "C".into(), elastic_modulus: 30.0e9, poisson: 0.0, density: 2500.0, ..Material::default() });
        model
    }

    #[test]
    fn the_grid_respects_the_size_and_numbers_its_cells_by_rows() {
        let mut model = model();
        let mesh = mesh_panel(&mut model, &wall(), 1.0).expect("meshed");
        assert_eq!(mesh.cells, [4, 3]);
        assert_eq!((mesh.shells.len(), mesh.nodes.len(), model.nodes.len()), (12, 20, 20));
        let first = &model.shells[mesh.shells[0]];
        let corners: Vec<V3> = first.nodes.iter().map(|node| model.nodes[*node].position).collect();
        assert_eq!(corners, [V3::new(0.0, 0.0, 0.0), V3::new(1.0, 0.0, 0.0), V3::new(1.0, 0.0, 1.0), V3::new(0.0, 0.0, 1.0)]);
        // A coarser size than the panel leaves one cell.
        assert_eq!(mesh_panel(&mut self::model(), &wall(), 10.0).expect("meshed").cells, [1, 1]);
    }

    #[test]
    fn nodes_already_on_the_panel_become_nodes_of_the_mesh() {
        let mut model = model();
        let on_edge = V3::new(1.3, 0.0, 3.0);
        let inside = V3::new(2.9, 0.0, 1.7);
        let away = V3::new(2.0, 0.5, 1.0);
        for position in [on_edge, inside, away] {
            model.nodes.push(Node { name: String::new(), position, support: Support::FREE, springs: [0.0; 6], mass: [0.0; 6] });
        }
        let mesh = mesh_panel(&mut model, &wall(), 1.0).expect("meshed");
        assert!(mesh.nodes.contains(&0) && mesh.nodes.contains(&1), "the two nodes on the wall are grid nodes");
        assert!(!mesh.nodes.contains(&2), "a node off the plane is left alone");
        // Lines at 1.3 and 2.9 along the wall, at 1.7 up: cells stay within 1 m.
        assert_eq!(mesh.cells, [6, 4]);
        for shell in &mesh.shells {
            let points: Vec<V3> = model.shells[*shell].nodes.iter().map(|node| model.nodes[*node].position).collect();
            assert!((points[1] - points[0]).len() <= 1.0 + 1.0e-9 && (points[3] - points[0]).len() <= 1.0 + 1.0e-9);
        }
    }

    #[test]
    fn two_panels_sharing_a_side_share_its_nodes() {
        let mut model = model();
        let first = mesh_panel(&mut model, &wall(), 1.0).expect("meshed");
        let mut next = wall();
        next.corners = [V3::new(4.0, 0.0, 0.0), V3::new(4.0, 5.0, 0.0), V3::new(4.0, 5.0, 3.0), V3::new(4.0, 0.0, 3.0)];
        let second = mesh_panel(&mut model, &next, 1.0).expect("meshed");
        let shared = second.nodes.iter().filter(|node| first.nodes.contains(node)).count();
        assert_eq!(shared, 4, "the four nodes of the common vertical side");
        assert_eq!(model.nodes.len(), 20 + 6 * 4 - 4);
    }

    #[test]
    fn a_meshed_wall_under_a_uniform_load_shortens_as_a_column() {
        let mut model = model();
        let mesh = mesh_panel(&mut model, &wall(), 1.0).expect("meshed");
        let in_plane = Support { ux: false, uy: true, uz: false, rx: true, ry: true, rz: true };
        for node in &mesh.nodes {
            let position = model.nodes[*node].position;
            model.nodes[*node].support = if position.z == 0.0 { Support::FIXED } else { in_plane };
            // 100 kN/m on the top: 100 kN on the inner nodes, 50 kN on the corners.
            if (position.z - 3.0).abs() < 1.0e-9 {
                let share = if position.x == 0.0 || position.x == 4.0 { 50_000.0 } else { 100_000.0 };
                model.node_loads.push(NodeLoad { case: 0, node: *node, force: V3::new(0.0, 0.0, -share), moment: V3::ZERO });
            }
        }
        let results = solve(&model, &Settings::default()).expect("solved");
        let reaction: f64 = mesh.nodes.iter().map(|node| results.node_reaction(*node).expect("reaction")[2]).sum();
        assert!((reaction - 400_000.0).abs() < 1.0, "{reaction}");
        // With no lateral strain the top comes down by q·H / (E·t) = 100e3·3 / (30e9·0.25) = 0.04 mm.
        for node in mesh.nodes.iter().filter(|node| (model.nodes[**node].position.z - 3.0).abs() < 1.0e-9) {
            let settlement = -results.node_displacement(*node).expect("displacement")[2];
            assert!((settlement - 4.0e-5).abs() / 4.0e-5 < 1.0e-3, "{settlement}");
        }
    }

    /// A square floor of side `side` in the plane z = 0, meshed `cells` by `cells`.
    fn floor(model: &mut AnalysisModel, side: f64, width: f64, cells: usize) -> PanelMesh {
        let panel = Panel {
            name: "Solaio".into(),
            corners: [V3::new(0.0, 0.0, 0.0), V3::new(side, 0.0, 0.0), V3::new(side, width, 0.0), V3::new(0.0, width, 0.0)],
            material: 0,
            thickness: 0.20,
            foundation: None,
        };
        mesh_panel(model, &panel, side / cells as f64).expect("meshed")
    }

    #[test]
    fn a_cantilever_slab_strip_deflects_as_the_beam_formula_says() {
        // 4 m long, 1 m wide, 0.20 m thick, no Poisson effect: EI = 30e9·1·0.2³/12 = 2.0e7 N·m².
        let mut model = model();
        let mesh = floor(&mut model, 4.0, 1.0, 8);
        let bending = Support { ux: true, uy: true, uz: false, rx: false, ry: false, rz: true };
        for node in &mesh.nodes {
            let position = model.nodes[*node].position;
            model.nodes[*node].support = if position.x == 0.0 { Support::FIXED } else { bending };
            if (position.x - 4.0).abs() < 1.0e-9 {
                // 10 kN on the free end, shared by its nodes by tributary width.
                let share = if position.y == 0.0 || (position.y - 1.0).abs() < 1.0e-9 { 0.25 } else { 0.5 };
                model.node_loads.push(NodeLoad { case: 0, node: *node, force: V3::new(0.0, 0.0, -10_000.0 * share), moment: V3::ZERO });
            }
        }
        let results = solve(&model, &Settings::default()).expect("solved");
        // P·L³/(3·EI) = 10.667 mm, plus the shear part P·L/(G·A·5/6) = 0.016 mm.
        let expected = 10_000.0 * 64.0 / (3.0 * 2.0e7) + 10_000.0 * 4.0 / (15.0e9 * 0.2 * 5.0 / 6.0);
        for node in mesh.nodes.iter().filter(|node| (model.nodes[**node].position.x - 4.0).abs() < 1.0e-9) {
            let deflection = -results.node_displacement(*node).expect("displacement")[2];
            assert!((deflection - expected).abs() / expected < 2.0e-2, "{deflection} against {expected}");
        }
    }

    #[test]
    fn a_simply_supported_square_slab_deflects_as_the_plate_solution_says() {
        // Side 6 m, thickness 0.20 m, ν = 0.2, 5 kN/m²: w = 0.00406·q·a⁴/D at the centre.
        let mut model = model();
        model.materials[0].poisson = 0.2;
        let mesh = floor(&mut model, 6.0, 6.0, 12);
        let on_edge = |value: f64| value.abs() < 1.0e-9 || (value - 6.0).abs() < 1.0e-9;
        for node in &mesh.nodes {
            let position = model.nodes[*node].position;
            let edge = on_edge(position.x) || on_edge(position.y);
            model.nodes[*node].support = Support { ux: true, uy: true, uz: edge, rx: false, ry: false, rz: true };
        }
        for shell in &mesh.shells {
            model.surface_loads.push(crate::SurfaceLoad { case: 0, shell: *shell, pressure: 5_000.0, direction: Some(V3::new(0.0, 0.0, -1.0)) });
        }
        let results = solve(&model, &Settings::default()).expect("solved");
        let rigidity = 30.0e9 * 0.2f64.powi(3) / (12.0 * (1.0 - 0.04));
        let expected = 0.00406 * 5_000.0 * 6.0f64.powi(4) / rigidity;
        let centre = mesh.nodes.iter().find(|node| (model.nodes[**node].position - V3::new(3.0, 3.0, 0.0)).len() < 1.0e-9).expect("centre node");
        let deflection = -results.node_displacement(*centre).expect("displacement")[2];
        // The thick-plate element adds a little shear deflection to the thin-plate value.
        assert!((deflection - expected) / expected > -0.02 && (deflection - expected) / expected < 0.05, "{deflection} against {expected}");
    }

    #[test]
    fn panels_that_cannot_be_meshed_are_typed_errors() {
        let mut model = model();
        assert_eq!(mesh_panel(&mut model, &wall(), 0.0), Err(MeshError::InvalidSize));
        assert_eq!(mesh_panel(&mut model, &Panel { thickness: 0.0, ..wall() }, 1.0), Err(MeshError::InvalidMaterial));
        assert_eq!(mesh_panel(&mut model, &Panel { material: 3, ..wall() }, 1.0), Err(MeshError::InvalidMaterial));
        let mut twisted = wall();
        twisted.corners.swap(2, 3);
        assert_eq!(mesh_panel(&mut model, &twisted, 1.0), Err(MeshError::InvalidPanel));
        let mut warped = wall();
        warped.corners[2].y = 0.5;
        assert_eq!(mesh_panel(&mut model, &warped, 1.0), Err(MeshError::InvalidPanel));
        assert!(model.shells.is_empty() && model.nodes.is_empty());
    }
}
