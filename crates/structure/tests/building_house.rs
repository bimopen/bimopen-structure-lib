// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A one-storey masonry house with a timber roof, from its loads to its checks.
#[path = "common/buildings.rs"]
mod buildings;

use bimopen_structure::{VerificationKind, member_forces_at_combined};
use buildings::*;

#[test]
fn the_loads_reach_the_ground() {
    let house = house();
    let results = all(&house.model);
    let total = |case: usize, dof: usize| results[case].1.reactions.iter().map(|value| value[dof]).sum::<f64>();
    // Roofing on 2·8·3.3541 m², snow on 48 m², wind on 24 m².
    near("roofing", total(1, 2), 16.0e3 * 3.0_f64.hypot(1.5), 53.7e3, 1.0e-8);
    near("snow", total(2, 2), 57.6e3, 57.6e3, 1.0e-8);
    near("wind", total(3, 1), -24.0e3, 24.0e3, 1.0e-8);
    // Piers (6·3 + 2·4.5)·0.3 m³ at 1800, rings 16·0.075 at 2500, ridge 0.64 and rafters 10·0.02·3.3541 at 420 kg/m³.
    let mass = 27.0 * 0.3 * 1800.0 + 1.2 * 2500.0 + (0.64 + 0.2 * 3.0_f64.hypot(1.5)) * 420.0;
    near("own weight", total(0, 2), mass * G, 177.9e3, 1.0e-8);
}

#[test]
fn the_ridge_and_the_thrust_of_the_rafters_as_computed_apart() {
    let house = house();
    let results = solved(&house.model, 2);
    near_all("middle pier", &results.reactions[house.bases[0][1]], &[0.0, 2731.905, 11_456.4, -5213.649, 0.0, 0.0], 1.0e-6);
    near_all("gable", &results.reactions[house.gable_bases[0]], &[0.0, 0.0, 13_722.22, 0.0, 0.0, 0.0], 1.0e-6);
    near_all("corner", &results.reactions[house.bases[0][0]], &[1085.488, -688.1699, 1810.693, 573.4765, 1070.161, 1693.293], 1.0e-6);
    near("ridge", results.displacements[house.ridge_nodes[2]][2], -0.006_912_659, 0.0069, 1.0e-6);
}

#[test]
fn all_consistency_checks() {
    check_everything(&house().model);
}

#[test]
fn a_symmetric_house_reacts_symmetrically() {
    let house = house();
    for case in 0..3 {
        let results = solved(&house.model, case);
        for place in 0..3 {
            let (one, other) = (results.reactions[house.bases[0][place]], results.reactions[house.bases[1][place]]);
            near_all("across the ridge", &other, &[one[0], -one[1], one[2], -one[3], one[4], -one[5]], 1.0e-6);
        }
    }
}

/// Between hinges the rafter is a simple beam: across it q = (1.3·82.4 + 1.5·2000 + 1.5·2400·cos α)·cos α, M = q·L²/8.
#[test]
fn bending_and_compression_of_a_rafter() {
    let house = house();
    let results = all(&house.model);
    let rafter = house.rafters[0][2];
    let half = length(&house.model, rafter) / 2.0;
    let middle = member_forces_at_combined(&house.model, &house.model.combinations[0], &results, rafter, half).expect("forces");
    near("moment", middle.moment_y, 7958.106, 7958.0, 1.0e-6);
    let report = report(&house.model, 0);
    // V = q·L/2 = 9490.6 N on the cracked width 0.5·b: 1.42 MPa against 0.9·4/1.5.
    near("shear", worst(&report, rafter, VerificationKind::TimberShearTorsion).utilization, 0.593_162, 0.59, 1.0e-3);
}

#[test]
fn strength_of_a_rafter() {
    let house = house();
    // σm = 11.94 and σc = 1.03 MPa at the middle: (1.03/12.6)² + 11.94/14.4.
    near("bending", worst(&report(&house.model, 0), house.rafters[0][2], VerificationKind::TimberCombined).utilization, 0.835_653, 0.836, 1.0e-3);
}

/// λ = 4.5/0.3 = 15, m = 6·(4.5/200)/0.3 = 0.45: Φ = 0.501 (Tab. 4.5.III), N = 73 232 N against 341.6 kN.
#[test]
fn a_gable_pier_in_compression() {
    let house = house();
    near("compression", worst(&report(&house.model, 0), house.gables[0], VerificationKind::MasonryFlexural).utilization, 0.214_385, 0.214, 1.0e-3);
}

/// The thrust bends the middle pier: at its head e = 16.03/44.26 = 0.36 m, outside a wall 0.30 m thick.
#[test]
fn the_middle_pier_is_refused() {
    let house = house();
    assert!(!worst(&report(&house.model, 0), house.piers[0][1], VerificationKind::MasonryFlexural).satisfied);
}
