// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Internal-force sampling along members; all values are expressed in SI units.

use crate::geom::V3;
use crate::{AnalysisError, AnalysisModel, EntityKind, LoadCombination, Results};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MemberForces {
    pub axial: f64,
    pub shear_y: f64,
    pub shear_z: f64,
    pub torsion: f64,
    pub moment_y: f64,
    pub moment_z: f64,
}

pub fn member_forces_at(model: &AnalysisModel, results: &Results, member: usize, station: f64) -> Result<MemberForces, AnalysisError> {
    let data = model.members.get(member).ok_or(AnalysisError::InvalidReference { entity: EntityKind::Member, index: member })?;
    let end = results.member_end_forces(member).ok_or(AnalysisError::InvalidReference { entity: EntityKind::Member, index: member })?;
    let a = model.nodes[data.start].position;
    let b = model.nodes[data.end].position;
    let direction = b - a;
    let length = direction.len();
    if length <= 1.0e-8 || !length.is_finite() {
        return Err(AnalysisError::ZeroLength { member });
    }
    if !station.is_finite() || station < 0.0 || station > length {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: member });
    }
    let material = &model.materials[data.material];
    let section = &model.sections[data.section];
    let [x_axis, y_axis, z_axis] = crate::solver::member_axes(model, data);
    let weight = V3::new(0.0, 0.0, -9.81 * material.density * section.area * model.load_cases[results.case].self_weight_factor);
    let mut global_start = weight;
    let mut global_end = weight;
    let mut start = V3::ZERO;
    let mut end_load = V3::ZERO;
    let mut torsion_start = 0.0;
    let mut torsion_end = 0.0;
    let mut global_moment_start = V3::ZERO;
    let mut global_moment_end = V3::ZERO;
    let mut local_moment_start = V3::ZERO;
    let mut local_moment_end = V3::ZERO;
    for load in model.member_loads.iter().filter(|load| load.case == results.case && load.member == member) {
        global_start = global_start + load.global_force_per_length;
        global_end = global_end + load.global_force_per_length_end.unwrap_or(load.global_force_per_length);
        start = start + load.local_force_per_length;
        end_load = end_load + load.local_force_per_length_end.unwrap_or(load.local_force_per_length);
        torsion_start += load.torsion_per_length;
        torsion_end += load.torsion_per_length_end.unwrap_or(load.torsion_per_length);
        global_moment_start = global_moment_start + load.global_moment_per_length;
        global_moment_end = global_moment_end + load.global_moment_per_length_end.unwrap_or(load.global_moment_per_length);
        local_moment_start = local_moment_start + load.local_moment_per_length;
        local_moment_end = local_moment_end + load.local_moment_per_length_end.unwrap_or(load.local_moment_per_length);
    }
    start = start + V3::new(global_start.dot(x_axis), global_start.dot(y_axis), global_start.dot(z_axis));
    end_load = end_load + V3::new(global_end.dot(x_axis), global_end.dot(y_axis), global_end.dot(z_axis));
    let moment_start = local_moment_start
        + V3::new(global_moment_start.dot(x_axis), global_moment_start.dot(y_axis), global_moment_start.dot(z_axis))
        + V3::new(torsion_start, 0.0, 0.0);
    let moment_end = local_moment_end
        + V3::new(global_moment_end.dot(x_axis), global_moment_end.dot(y_axis), global_moment_end.dot(z_axis))
        + V3::new(torsion_end, 0.0, 0.0);
    let increment = (end_load - start) * (1.0 / length);
    let mut point = MemberForces::default();
    for load in model.member_point_loads.iter().filter(|load| load.case == results.case && load.member == member && load.station <= station) {
        let force = load.local_force + V3::new(load.global_force.dot(x_axis), load.global_force.dot(y_axis), load.global_force.dot(z_axis));
        let moment = load.local_moment + V3::new(load.global_moment.dot(x_axis), load.global_moment.dot(y_axis), load.global_moment.dot(z_axis));
        let arm = station - load.station;
        point.axial += force.x;
        point.shear_y += force.y;
        point.shear_z += force.z;
        point.torsion += moment.x;
        point.moment_y += moment.y + force.z * arm;
        point.moment_z += -moment.z + force.y * arm;
    }
    let piecewise = model
        .member_loads
        .iter()
        .filter(|load| {
            load.case == results.case
                && load.member == member
                && (!load.global_force_per_length_points.is_empty() || !load.local_force_per_length_points.is_empty())
        })
        .fold(MemberForces::default(), |sum, load| {
            let correction = piecewise_force_correction(load, length, station, x_axis, y_axis, z_axis);
            MemberForces {
                axial: sum.axial + correction.axial,
                shear_y: sum.shear_y + correction.shear_y,
                shear_z: sum.shear_z + correction.shear_z,
                torsion: sum.torsion,
                moment_y: sum.moment_y + correction.moment_y,
                moment_z: sum.moment_z + correction.moment_z,
            }
        });
    Ok(MemberForces {
        axial: -end[0] - start.x * station - increment.x * station.powi(2) / 2.0 - point.axial + piecewise.axial,
        shear_y: -end[1] - start.y * station - increment.y * station.powi(2) / 2.0 - point.shear_y + piecewise.shear_y,
        shear_z: -end[2] - start.z * station - increment.z * station.powi(2) / 2.0 - point.shear_z + piecewise.shear_z,
        torsion: -end[3] - moment_start.x * station - (moment_end.x - moment_start.x) * station.powi(2) / (2.0 * length) - point.torsion,
        moment_y: end[4]
            + end[2] * station
            + start.z * station.powi(2) / 2.0
            + increment.z * station.powi(3) / 6.0
            + moment_start.y * station
            + (moment_end.y - moment_start.y) * station.powi(2) / (2.0 * length)
            + point.moment_y
            + piecewise.moment_y,
        moment_z: -end[5] + end[1] * station + start.y * station.powi(2) / 2.0 + increment.y * station.powi(3) / 6.0
            - moment_start.z * station
            - (moment_end.z - moment_start.z) * station.powi(2) / (2.0 * length)
            + point.moment_z
            + piecewise.moment_z,
    })
}

fn piecewise_force_correction(load: &crate::MemberLoad, length: f64, station: f64, x_axis: V3, y_axis: V3, z_axis: V3) -> MemberForces {
    let local = |global: V3, local: V3| local + V3::new(global.dot(x_axis), global.dot(y_axis), global.dot(z_axis));
    let start = local(load.global_force_per_length, load.local_force_per_length);
    let end =
        local(load.global_force_per_length_end.unwrap_or(load.global_force_per_length), load.local_force_per_length_end.unwrap_or(load.local_force_per_length));
    let (linear, linear_x) = integrate_force_segments(length, station, &[(0.0, start), (1.0, end)]);
    let mut fractions = vec![0.0, 1.0];
    fractions.extend(load.global_force_per_length_points.iter().map(|point| point.fraction));
    fractions.extend(load.local_force_per_length_points.iter().map(|point| point.fraction));
    fractions.sort_by(|a, b| a.total_cmp(b));
    fractions.dedup();
    let sequence = fractions.into_iter().map(|fraction| (fraction, local(load.global_force_at(fraction), load.local_force_at(fraction)))).collect::<Vec<_>>();
    let (piecewise, piecewise_x) = integrate_force_segments(length, station, &sequence);
    let force = piecewise - linear;
    let moment = force * station - (piecewise_x - linear_x);
    MemberForces { axial: -force.x, shear_y: -force.y, shear_z: -force.z, torsion: 0.0, moment_y: moment.z, moment_z: moment.y }
}

fn integrate_force_segments(length: f64, station: f64, points: &[(f64, V3)]) -> (V3, V3) {
    let mut integral = V3::ZERO;
    let mut moment = V3::ZERO;
    for interval in points.windows(2) {
        let [(start_fraction, start), (end_fraction, end)] = interval else { continue };
        let x0 = start_fraction * length;
        let x1 = (end_fraction * length).min(station);
        let width = x1 - x0;
        if width <= 0.0 {
            continue;
        }
        let full_width = (end_fraction - start_fraction) * length;
        let slope = (*end - *start) * (1.0 / full_width);
        let q0 = *start;
        integral = integral + q0 * width + slope * width.powi(2) * 0.5;
        moment = moment + q0 * (x0 * width + width.powi(2) * 0.5) + slope * (x0 * width.powi(2) * 0.5 + width.powi(3) / 3.0);
    }
    (integral, moment)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MemberDeformation {
    pub translation: [f64; 3],
    pub rotation: [f64; 3],
}

pub fn member_deformation_at(model: &AnalysisModel, displacements: &[[f64; 6]], member: usize, station: f64) -> Result<MemberDeformation, AnalysisError> {
    let data = model.members.get(member).ok_or(AnalysisError::InvalidReference { entity: EntityKind::Member, index: member })?;
    let a = model.nodes.get(data.start).ok_or(AnalysisError::InvalidReference { entity: EntityKind::Node, index: data.start })?;
    let b = model.nodes.get(data.end).ok_or(AnalysisError::InvalidReference { entity: EntityKind::Node, index: data.end })?;
    let ua = *displacements.get(data.start).ok_or(AnalysisError::InvalidReference { entity: EntityKind::Node, index: data.start })?;
    let ub = *displacements.get(data.end).ok_or(AnalysisError::InvalidReference { entity: EntityKind::Node, index: data.end })?;
    let direction = b.position - a.position;
    let length = direction.len();
    if length <= 1.0e-8 || !length.is_finite() {
        return Err(AnalysisError::ZeroLength { member });
    }
    if !station.is_finite() || station < 0.0 || station > length {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: member });
    }
    let [x_axis, y_axis, z_axis] = crate::solver::member_axes(model, data);
    let t = station / length;
    let a_translation = V3::new(ua[0], ua[1], ua[2]);
    let b_translation = V3::new(ub[0], ub[1], ub[2]);
    let a_rotation = V3::new(ua[3], ua[4], ua[5]);
    let b_rotation = V3::new(ub[3], ub[4], ub[5]);
    let local_a = [x_axis.dot(a_translation), y_axis.dot(a_translation), z_axis.dot(a_translation)];
    let local_b = [x_axis.dot(b_translation), y_axis.dot(b_translation), z_axis.dot(b_translation)];
    let local_ra = [x_axis.dot(a_rotation), y_axis.dot(a_rotation), z_axis.dot(a_rotation)];
    let local_rb = [x_axis.dot(b_rotation), y_axis.dot(b_rotation), z_axis.dot(b_rotation)];
    let [across_y, across_z] = crate::solver::sliding_shares(model, member, length).map(|share| crate::solver::bending_shapes(length, t, share).place);
    let bent = |shape: [f64; 4], ends: [f64; 4]| shape[0] * ends[0] + shape[1] * ends[1] + shape[2] * ends[2] + shape[3] * ends[3];
    Ok(MemberDeformation {
        translation: [
            local_a[0] + (local_b[0] - local_a[0]) * t,
            bent(across_y, [local_a[1], local_ra[2], local_b[1], local_rb[2]]),
            bent(across_z, [local_a[2], -local_ra[1], local_b[2], -local_rb[1]]),
        ],
        rotation: std::array::from_fn(|axis| local_ra[axis] + (local_rb[axis] - local_ra[axis]) * t),
    })
}

pub fn member_forces_at_combined(
    model: &AnalysisModel,
    combination: &LoadCombination,
    solved: &[(usize, Results)],
    member: usize,
    station: f64,
) -> Result<MemberForces, AnalysisError> {
    combination.check_exclusive(model)?;
    let mut output = MemberForces::default();
    for term in &combination.terms {
        let results =
            solved.iter().find(|(case, _)| *case == term.case).map(|(_, results)| results).ok_or(AnalysisError::InvalidLoadCase { case: term.case })?;
        let values = member_forces_at(model, results, member, station)?;
        output.axial += term.factor * values.axial;
        output.shear_y += term.factor * values.shear_y;
        output.shear_z += term.factor * values.shear_z;
        output.torsion += term.factor * values.torsion;
        output.moment_y += term.factor * values.moment_y;
        output.moment_z += term.factor * values.moment_z;
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solve;

    #[test]
    fn deformation_endpoints_match_transformed_nodal_values() {
        let model = AnalysisModel::demo();
        let results = solve(&model, &Default::default()).expect("demo results");
        let member = &model.members[0];
        let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
        let [x_axis, y_axis, z_axis] = crate::solver::member_axes(&model, member);
        for (station, node) in [(0.0, member.start), (length, member.end)] {
            let deformation = member_deformation_at(&model, &results.displacements, 0, station).expect("endpoint deformation");
            let actual = [
                deformation.translation[0],
                deformation.translation[1],
                deformation.translation[2],
                deformation.rotation[0],
                deformation.rotation[1],
                deformation.rotation[2],
            ];
            let values = results.displacements[node];
            let translation = V3::new(values[0], values[1], values[2]);
            let rotation = V3::new(values[3], values[4], values[5]);
            let expected =
                [x_axis.dot(translation), y_axis.dot(translation), z_axis.dot(translation), x_axis.dot(rotation), y_axis.dot(rotation), z_axis.dot(rotation)];
            for (actual, expected) in actual.into_iter().zip(expected) {
                assert!((actual - expected).abs() < 1.0e-9);
            }
        }
        let start = member_deformation_at(&model, &results.displacements, 0, 0.0).expect("start");
        let end = member_deformation_at(&model, &results.displacements, 0, length).expect("end");
        let middle = member_deformation_at(&model, &results.displacements, 0, length * 0.5).expect("middle");
        assert!((middle.translation[0] - (start.translation[0] + end.translation[0]) * 0.5).abs() < 1.0e-12);
        for axis in 0..3 {
            assert!((middle.rotation[axis] - (start.rotation[axis] + end.rotation[axis]) * 0.5).abs() < 1.0e-12);
        }
    }

    #[test]
    fn deformation_at_zero_length_and_outside_station_is_rejected() {
        let model = AnalysisModel::demo();
        let results = solve(&model, &Default::default()).expect("demo results");
        assert!(member_deformation_at(&model, &results.displacements, 0, -0.001).is_err());
        assert!(member_deformation_at(&model, &results.displacements, usize::MAX, 0.0).is_err());
    }
}
