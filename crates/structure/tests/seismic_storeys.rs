// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Second-order coefficient of a storey, displacement ductility and seismic weights against hand values.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, DirectionResponse, DirectionalModes, GeometricThetaLevel, NodeLoad, Section, SeismicDirection, Support, displacement_ductility,
    evaluate_geometric_theta, seismic_mass, solve, storey_second_order, storeys,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};

#[test]
fn displacement_ductility_follows_the_three_branches() {
    // NTC 2018 [7.3.9], q = 3: T1 ≥ TC gives 3; T1 = 0.25, TC = 0.5 gives 1 + 2·2 = 5; T1 = 0.05 would give 21, capped at 5·3 − 4 = 11.
    for (period, expected) in [(0.8, 3.0), (0.25, 5.0), (0.05, 11.0)] {
        close(displacement_ductility(3.0, period, 0.5, &Ntc2018).expect("ductility"), expected, 1.0e-12);
    }
}

/// Two cantilever columns of different height of section joined by a beam hinged at both ends: a pure sway.
fn storey(vertical: f64, horizontal: f64) -> (AnalysisModel, f64) {
    let (height, side) = (3.0_f64, 0.30_f64);
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Square", side, side));
    for x in [0.0, 5.0] {
        node(&mut model, [x, 0.0, 0.0], Support::FIXED);
        node(&mut model, [x, 0.0, height], Support::FREE);
    }
    member(&mut model, 0, 1, 0);
    member(&mut model, 2, 3, 0);
    let beam = member(&mut model, 1, 3, 0);
    model.members[beam].releases = [[false, true, true]; 2];
    for (top, share) in [(1, 0.25), (3, 0.75)] {
        model.node_loads.push(NodeLoad { case: 0, node: top, force: V3::new(horizontal / 2.0, 0.0, -vertical * share), moment: V3::ZERO });
    }
    // Two equal columns: δ = (H/2)·h³/(3EI).
    let stiffness = 30.0e9 * side.powi(4) / 12.0;
    (model, horizontal / 2.0 * height.powi(3) / (3.0 * stiffness))
}

#[test]
fn a_storey_has_one_theta_from_its_whole_load_and_shear() {
    let (vertical, horizontal) = (4.0e6, 100_000.0);
    let (model, sway) = storey(vertical, horizontal);
    let results = solve(&model, &Default::default()).expect("frame");
    let cut = storeys(&model);
    assert_eq!(cut.len(), 1);
    let carried = -cut[0].force(&model, &results.displacements, &results.members).expect("force").z;
    let response = DirectionResponse { modes: DirectionalModes { modes: vec![results], correlation: vec![1.0] }, torsion: None };
    let storey = storey_second_order(&model, &cut[0], &response, 0, carried, 3.0, &Ntc2018).expect("theta");
    close(storey.vertical_load, vertical, 1.0e-6);
    close(storey.shear, horizontal, 1.0e-6);
    // The beam is as stiff axially as 5/(E·0.09) m/N: negligible against the sway.
    close(storey.drift, 3.0 * sway, 1.0e-3);
    let theta = vertical * 3.0 * sway / (horizontal * 3.0);
    close(storey.theta, theta, 1.0e-3);
    let expected = if theta > 0.3 { GeometricThetaLevel::ReviewDesign } else { GeometricThetaLevel::NonlinearRequired };
    assert_eq!(storey.level, expected);
}

#[test]
fn a_column_in_tension_has_no_second_order_amplification() {
    let (mut model, _) = storey(-1.0e6, 100_000.0);
    model.node_loads.iter_mut().for_each(|load| load.force.z = load.force.z.abs());
    let results = solve(&model, &Default::default()).expect("frame");
    let check = evaluate_geometric_theta(&model, 0, &results.displacements, &results.members, &Ntc2018).expect("theta");
    assert_eq!(check.compression, 0.0);
    assert_eq!(check.theta, 0.0);
}

#[test]
fn an_uplift_is_not_a_seismic_weight() {
    let (mut model, _) = storey(981_000.0, 0.0);
    close(seismic_mass(&model, 0, SeismicDirection::X), 100_000.0, 1.0e-9);
    model.node_loads[0].force.z = 245_250.0;
    // Only the 735.75 kN pressing on the second column remain.
    close(seismic_mass(&model, 0, SeismicDirection::X), 75_000.0, 1.0e-9);
}
