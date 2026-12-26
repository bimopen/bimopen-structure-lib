// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Accidental eccentricity of the masses as torques at every level.
//!
//! A share of the dimension of the building across the action, that the code gives, the same on every floor.
//! Its effects are those of static torques, the horizontal force of the level times the eccentricity.

use crate::{AnalysisModel, NodeLoad, V3, spectrum::plan_dimensions};

/// The torques of the lateral forces along `axis` (0 = x, 1 = y) as loads of `case`. On each level the torque is spread as
/// horizontal forces proportional to the lateral force of the node and to its distance from their centre: no resultant force,
/// and the same effect with or without a rigid floor. A level whose force is on one vertical takes a concentrated moment.
pub fn accidental_torques(model: &AnalysisModel, lateral: &[NodeLoad], axis: usize, ratio: f64, case: usize) -> Vec<NodeLoad> {
    let eccentricity = ratio * plan_dimensions(model)[1 - axis];
    let mut order: Vec<(f64, usize, f64)> = lateral
        .iter()
        .map(|load| (model.nodes[load.node].position.z, load.node, if axis == 0 { load.force.x } else { load.force.y }))
        .filter(|(_, _, force)| *force != 0.0)
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut output = Vec::new();
    for level in order.chunk_by(|a, b| (a.0 - b.0).abs() <= 1.0e-6) {
        let force: f64 = level.iter().map(|(_, _, force)| force).sum();
        let torque = force * eccentricity;
        let mean = |coordinate: fn(V3) -> f64| level.iter().map(|(_, node, force)| coordinate(model.nodes[*node].position) * force).sum::<f64>() / force;
        let (x, y) = (mean(|point| point.x), mean(|point| point.y));
        let arm = |node: usize| (model.nodes[node].position.x - x, model.nodes[node].position.y - y);
        let polar: f64 = level.iter().map(|(_, node, force)| force * (arm(*node).0.powi(2) + arm(*node).1.powi(2))).sum();
        if polar <= 1.0e-6 * force.abs() {
            let Some((_, node, _)) = level.iter().max_by(|a, b| a.2.abs().total_cmp(&b.2.abs())) else { continue };
            output.push(NodeLoad { case, node: *node, force: V3::ZERO, moment: V3::new(0.0, 0.0, torque) });
            continue;
        }
        for (_, node, force) in level {
            let (dx, dy) = arm(*node);
            let share = torque * force / polar;
            output.push(NodeLoad { case, node: *node, force: V3::new(-share * dy, share * dx, 0.0), moment: V3::ZERO });
        }
    }
    output
}
