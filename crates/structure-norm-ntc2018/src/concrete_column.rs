// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Compressed columns, existing joints and redistribution of reinforced concrete.

use bimopen_structure_norm_api::{Answer, RcExistingJoint, RcRedistributionLimits, RcSecondOrder, RcSlenderColumn, Refusal};

/// NTC 2018 §7.4.4.5: 30 % between walls, 20 % between coupling beams.
pub const REDISTRIBUTION: RcRedistributionLimits = RcRedistributionLimits { walls: 0.3, coupling_beams: 0.2 };

/// NTC 2018 §4.1.2.3.4.2: l0/200 and not below 20 mm.
pub fn least_eccentricity(effective_length: f64) -> f64 {
    (effective_length / 200.0).max(0.020)
}

/// λlim of NTC 2018 [4.1.41]; the moments by the nominal curvature of EN 1992-1-1 §5.8.8.
pub fn second_order(column: &RcSlenderColumn) -> Answer<RcSecondOrder> {
    let axial = column.axial_compression;
    let slenderness_limit = 25.0 / column.normalized_axial.sqrt();
    let required = column.slenderness > slenderness_limit;
    // Kr, with nbal = 0.4.
    let ultimate = 1.0 + column.mechanical_ratio;
    let kr = (ultimate - column.normalized_axial) / (ultimate - 0.4);
    if !kr.is_finite() || kr < 0.0 {
        return Err(Refusal::out_of_range("normalized axial force of the column", column.normalized_axial, [0.0, ultimate], "EN 1992-1-1 §5.8.8.3"));
    }
    let axial_factor = kr.min(1.0);
    let beta = 0.35 + column.concrete_characteristic_strength / 200.0e6 - column.slenderness / 150.0;
    let creep_factor = (1.0 + beta * column.effective_creep_ratio).max(1.0);
    let curvature = axial_factor * creep_factor * (column.steel_yield_strain / (0.45 * column.effective_depth));

    // M01 is the lesser one, negative when it bends the other side.
    let [first, last] = column.end_moments;
    let (lesser, greater) = if first.abs() <= last.abs() { (first * last.signum(), last.abs()) } else { (last * first.signum(), first.abs()) };
    let equivalent_first_order_moment = (0.6 * greater + 0.4 * lesser).max(0.4 * greater);
    let second_order_moment = if required { axial * curvature * column.effective_length.powi(2) / 10.0 } else { 0.0 };
    let imperfection_moment = axial * column.height / 300.0;
    // §5.8.8.2: MEd = max(M0Ed + M2, M02), the first-order moments including the imperfection N·ei (§5.2(7)); the end section
    // never takes less than its own first-order moment.
    let design_moment = (equivalent_first_order_moment + second_order_moment + imperfection_moment).max(greater + imperfection_moment);
    Ok(RcSecondOrder {
        slenderness_limit,
        required,
        axial_factor,
        creep_factor,
        curvature,
        equivalent_first_order_moment,
        imperfection_moment,
        second_order_moment,
        design_moment,
    })
}

/// Circolare 2019 [C8.7.2.11] and [C8.7.2.12]: the joint shear stresses that crack and that crush the concrete, the second where
/// N/2Aj + √((N/2Aj)² + (Vj/Aj)²) = 0.5·fc.
pub fn existing_joint_strengths(joint: &RcExistingJoint) -> Answer<[f64; 2]> {
    let axial_stress = joint.concrete_tensile_strength + joint.normalized_axial * joint.concrete_strength;
    if axial_stress < 0.0 {
        let least = -joint.concrete_tensile_strength / joint.concrete_strength;
        return Err(Refusal::out_of_range("normalized axial force of the joint", joint.normalized_axial, [least, 1.0], "Circolare 2019 [C8.7.2.11]"));
    }
    let limit = 0.5 * joint.concrete_strength;
    let compressive = limit * (limit - joint.normalized_axial * joint.concrete_strength);
    Ok([((joint.concrete_tensile_strength + joint.normal_stress) * axial_stress).sqrt(), compressive.max(0.0).sqrt()])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ν = 0.5 and ω = 0.2: λlim = 35.36, Kr = 0.7/0.8; beyond 1 + ω there is no equilibrium.
    #[test]
    fn a_column_beyond_its_axial_resistance_is_refused() {
        let column = RcSlenderColumn {
            effective_length: 4.0,
            slenderness: 46.19,
            height: 4.0,
            effective_depth: 0.26,
            axial_compression: 0.6375e6,
            normalized_axial: 0.5,
            mechanical_ratio: 0.2,
            steel_yield_strain: 1.957e-3,
            concrete_characteristic_strength: 25.0e6,
            effective_creep_ratio: 0.0,
            end_moments: [10.0e3, -40.0e3],
        };
        let found = second_order(&column).expect("within");
        assert!(found.required && (found.slenderness_limit - 35.355).abs() < 1.0e-3 && (found.axial_factor - 0.875).abs() < 1.0e-12);
        // M01 = −10 and M02 = 40 kN·m: 0.6·40 − 0.4·10 = 20 kN·m.
        assert!((found.equivalent_first_order_moment - 20.0e3).abs() < 1.0e-6);
        assert!(matches!(second_order(&RcSlenderColumn { normalized_axial: 1.3, ..column }), Err(Refusal::OutOfRange { .. })));
    }
}
