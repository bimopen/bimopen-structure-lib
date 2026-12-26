// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisModel, LinkElement, LinkElementKind, NodeLoad, Support, UniaxialKind, V3, solve};
use common::node;

#[test]
fn generic_link_uses_elastic_uniaxial_stiffness() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.project.uniaxial_materials[0].stiffness = 1000.0;
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support { ux: false, uy: true, uz: true, rx: true, ry: true, rz: true });
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(100.0, 0.0, 0.0), moment: V3::ZERO });
    model.links.push(LinkElement::default());
    let result = solve(&model, &Default::default()).expect("elastic link solution");
    assert!((result.displacements[1][0] - 0.1).abs() < 1.0e-10);
}

#[test]
fn rigid_link_uses_body_constraints() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support::FREE);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(100.0, 0.0, 0.0), moment: V3::ZERO });
    model.links.push(LinkElement { kind: LinkElementKind::Rigid, ..LinkElement::default() });
    let result = solve(&model, &Default::default()).expect("rigid link solution");
    assert!(result.displacements.iter().flatten().all(|value| value.abs() < 1.0e-12));
}

#[test]
fn nonlinear_uniaxial_material_is_not_silently_linearized() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.project.uniaxial_materials[0].kind = UniaxialKind::Gap;
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support::FREE);
    model.links.push(LinkElement::default());
    assert!(solve(&model, &Default::default()).is_err());
}
