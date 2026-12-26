// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Norm-independent snow pressure assignment to shells in SI units.

use crate::{AnalysisError, AnalysisModel, EntityKind, SurfaceLoad, V3};
use bimopen_structure_norm_api::NormPlugin;
use std::collections::BTreeMap;

pub use bimopen_structure_norm_api::{RoofShape, RoofSide, SnowExposure, SnowInput};

/// The vertical component of the unit normal of a shell (Newell's method), `None` if degenerate.
fn shell_normal_z(model: &AnalysisModel, index: usize) -> Option<f64> {
    let shell = model.shells.get(index)?;
    let points = shell.nodes.iter().map(|node| model.nodes.get(*node).map(|node| node.position)).collect::<Option<Vec<V3>>>()?;
    let mut normal = V3::ZERO;
    for index in 1..points.len().saturating_sub(1) {
        normal = normal + (points[index] - points[0]).cross(points[index + 1] - points[0]);
    }
    let length = normal.len();
    (length > 0.0 && length.is_finite()).then(|| normal.z / length)
}

/// The roof shells: those that reach the top of the model, on whose slope the code leaves some snow. The walls carry none.
pub fn automatic_roof_assignments(model: &AnalysisModel, norm: &dyn NormPlugin) -> Result<BTreeMap<usize, RoofSide>, AnalysisError> {
    let maximum = model.nodes.iter().map(|node| node.position.z).fold(f64::NEG_INFINITY, f64::max);
    let snow = &model.project.snow;
    let mut roofs = BTreeMap::new();
    for (index, shell) in model.shells.iter().enumerate() {
        let vertical = shell_normal_z(model, index).map(f64::abs).filter(|z| *z > 1.0e-6);
        let Some(vertical) = vertical.filter(|_| shell.nodes.iter().any(|node| model.nodes[*node].position.z == maximum)) else { continue };
        let slope_degrees = vertical.min(1.0).acos().to_degrees();
        if norm.snow_shape_coefficient(&SnowInput { shape: RoofShape::SingleSlope, slope_degrees, ..snow.clone() })? > 0.0 {
            roofs.insert(index, RoofSide::First);
        }
    }
    Ok(roofs)
}

pub fn apply_snow_loads(model: &mut AnalysisModel, case: usize, assignments: &BTreeMap<usize, RoofSide>, pressure: f64) -> Result<(), AnalysisError> {
    if case >= model.load_cases.len() {
        return Err(AnalysisError::InvalidLoadCase { case });
    }
    if !pressure.is_finite() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::SurfaceLoad, index: 0 });
    }
    model.surface_loads.retain(|load| load.case != case);
    for (index, side) in assignments {
        if *side == RoofSide::None {
            continue;
        }
        if *index >= model.shells.len() {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::Shell, index: *index });
        }
        // qs acts vertically and is referred to the horizontal projection of the
        // roof. On a surface sloped by α the load per unit of its own area is qs·cos α, downward.
        let cosine = shell_normal_z(model, *index).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: *index })?.abs();
        model.surface_loads.push(SurfaceLoad { case, shell: *index, pressure: pressure * cosine, direction: Some(V3::new(0.0, 0.0, -1.0)) });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_structure_norm_eurocode::Eurocode;
    use bimopen_structure_norm_ntc2018::Ntc2018;
    use bimopen_structure_norm_sample::SampleCode;

    #[test]
    fn assignments_replace_only_the_snow_case() {
        let mut model = AnalysisModel::demo();
        model.shells.push(crate::Shell { name: "Solaio".into(), nodes: vec![4, 5, 6, 7], material: 0, thickness: 0.2, foundation: None });
        model.load_cases.push(crate::LoadCase { name: "Neve".into(), self_weight_factor: 0.0 });
        model.surface_loads.push(SurfaceLoad { case: 0, shell: 99, pressure: -1.0, direction: None });
        let assignments = automatic_roof_assignments(&model, &Ntc2018).expect("roofs");
        apply_snow_loads(&mut model, 1, &assignments, 800.0).expect("snow assignment");
        assert_eq!(model.surface_loads.len(), 2);
        assert!(model.surface_loads.iter().any(|load| load.case == 0));
        let down = Some(V3::new(0.0, 0.0, -1.0));
        assert!(model.surface_loads.iter().any(|load| load.case == 1 && load.pressure == 800.0 && load.direction == down));
        apply_snow_loads(&mut model, 1, &BTreeMap::from([(0, RoofSide::Second)]), 800.0).expect("replace snow case");
        assert_eq!(model.surface_loads.len(), 2);
        assert!(model.surface_loads.iter().any(|load| load.case == 0));
        assert!(model.surface_loads.iter().any(|load| load.case == 1 && load.direction == down));
    }

    fn node(model: &mut AnalysisModel, position: [f64; 3]) -> usize {
        model.nodes.push(crate::Node {
            name: String::new(),
            position: V3::new(position[0], position[1], position[2]),
            support: crate::Support::FREE,
            springs: [0.0; 6],
            mass: [0.0; 6],
        });
        model.nodes.len() - 1
    }

    fn wall_and_pitch(degrees: f64) -> AnalysisModel {
        let mut model = AnalysisModel { nodes: Vec::new(), shells: Vec::new(), ..Default::default() };
        let rise = 4.0 * degrees.to_radians().tan();
        for corners in [
            [[0.0, 0.0, 0.0], [0.0, 5.0, 0.0], [0.0, 5.0, 3.0], [0.0, 0.0, 3.0]],
            [[4.0, 0.0, 3.0 - rise], [4.0, 5.0, 3.0 - rise], [0.0, 5.0, 3.0], [0.0, 0.0, 3.0]],
        ] {
            let nodes = corners.map(|corner| node(&mut model, corner)).to_vec();
            model.shells.push(crate::Shell { name: String::new(), nodes, material: 0, thickness: 0.2, foundation: None });
        }
        model
    }

    #[test]
    fn the_code_says_which_slopes_carry_snow() {
        let roofs = |model: &AnalysisModel, norm: &dyn NormPlugin| automatic_roof_assignments(model, norm).map(|found| found.into_keys().collect::<Vec<_>>());
        let ntc = |degrees| roofs(&wall_and_pitch(degrees), &Ntc2018).expect("roofs");
        assert_eq!((ntc(59.0), ntc(61.0)), (vec![1], vec![]));
        // By the Italian code, where the snow cannot slide the coefficient is not below 0.8, whatever the slope.
        let mut held = wall_and_pitch(70.0);
        held.project.snow.prevent_sliding = true;
        assert_eq!(roofs(&held, &Ntc2018).expect("roofs"), [1]);
        // An invented code with nothing from 20° on, and one that is silent.
        let sample = |degrees| roofs(&wall_and_pitch(degrees), &SampleCode).expect("roofs");
        assert_eq!((sample(19.0), sample(30.0)), (vec![1], vec![]));
        let refusal = roofs(&wall_and_pitch(30.0), &Eurocode::default()).expect_err("silent code").message();
        assert!(refusal.contains("snow shape"), "{refusal}");
    }

    #[test]
    fn walls_get_no_snow_and_sloped_roofs_get_qs_on_the_horizontal_projection() {
        // A 5 m × 3 m wall reaching the top (x = 0) and a 30° roof falda 5 m long (along y) and
        // 4/cos30° = 4.6188 m wide in slope, from z = 3 − 4·tan30° at x = 4 m up to z = 3 m at x = 0.
        let mut model = AnalysisModel { nodes: Vec::new(), shells: Vec::new(), ..Default::default() };
        model.load_cases = vec![crate::LoadCase { name: "Neve".into(), self_weight_factor: 0.0 }];
        let wall = [[0.0, 0.0, 0.0], [0.0, 5.0, 0.0], [0.0, 5.0, 3.0], [0.0, 0.0, 3.0]].map(|p| node(&mut model, p));
        let rise = 4.0 * 30.0_f64.to_radians().tan();
        let roof = [[4.0, 0.0, 3.0 - rise], [4.0, 5.0, 3.0 - rise], [0.0, 5.0, 3.0], [0.0, 0.0, 3.0]].map(|p| node(&mut model, p));
        model.shells.push(crate::Shell { name: "Parete".into(), nodes: wall.to_vec(), material: 0, thickness: 0.2, foundation: None });
        model.shells.push(crate::Shell { name: "Falda".into(), nodes: roof.to_vec(), material: 0, thickness: 0.2, foundation: None });
        let assignments = automatic_roof_assignments(&model, &Ntc2018).expect("roofs");
        assert_eq!(assignments, BTreeMap::from([(1, RoofSide::First)]));
        // qs = 800 N/m²: per unit sloped area 800·cos30° = 692.82 N/m², vertical (−Z).
        // Resultant = 692.82 · (5 · 4.6188) = 16000 N = qs · horizontal projection 5 · 4 m².
        apply_snow_loads(&mut model, 0, &assignments, 800.0).expect("snow");
        assert_eq!(model.surface_loads.len(), 1);
        let load = &model.surface_loads[0];
        assert_eq!(load.direction, Some(V3::new(0.0, 0.0, -1.0)));
        assert!((load.pressure - 800.0 * 30.0_f64.to_radians().cos()).abs() < 1.0e-9);
        let sloped_area = 5.0 * 4.0 / 30.0_f64.to_radians().cos();
        assert!((load.pressure * sloped_area - 16_000.0).abs() < 1.0e-6);
    }
}
