// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Non-destructive input validation with selectable errors and warnings.

use crate::i18n::{tr, trf};
use crate::{AnalysisModel, LinkElementKind, MemberKind, V3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValidationSeverity {
    Error,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValidationEntity {
    None,
    Node(usize),
    Member(usize),
    Shell(usize),
    Material(usize),
    Section(usize),
    Case(usize),
    Combination(usize),
    BlockInstance(usize),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub severity: ValidationSeverity,
    pub entity: ValidationEntity,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ValidationReport {
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    pub fn errors(&self) -> usize {
        self.issues.iter().filter(|issue| issue.severity == ValidationSeverity::Error).count()
    }

    pub fn warnings(&self) -> usize {
        self.issues.iter().filter(|issue| issue.severity == ValidationSeverity::Warning).count()
    }

    pub fn can_calculate(&self) -> bool {
        self.errors() == 0
    }

    pub fn text(&self) -> String {
        self.issues
            .iter()
            .map(|issue| {
                let severity = match issue.severity {
                    ValidationSeverity::Error => tr("Errore"),
                    ValidationSeverity::Warning => tr("Avviso"),
                };
                format!("{severity}: {}", issue.message)
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn error(report: &mut ValidationReport, entity: ValidationEntity, message: String) {
    report.issues.push(ValidationIssue { severity: ValidationSeverity::Error, entity, message });
}

fn warning(report: &mut ValidationReport, entity: ValidationEntity, message: String) {
    report.issues.push(ValidationIssue { severity: ValidationSeverity::Warning, entity, message });
}

fn finite_vector(value: V3) -> bool {
    [value.x, value.y, value.z].into_iter().all(f64::is_finite)
}

fn shell_geometry(model: &AnalysisModel, index: usize, report: &mut ValidationReport) {
    let shell = &model.shells[index];
    let positions = shell.nodes.iter().map(|node| model.nodes[*node].position).collect::<Vec<_>>();
    let normal = (positions[1] - positions[0]).cross(positions[2] - positions[0]);
    let area = normal.len() / 2.0;
    let diagonal = positions.iter().flat_map(|a| positions.iter().map(move |b| (*a - *b).len())).fold(0.0_f64, f64::max);
    if area <= 1.0e-12 || diagonal <= 1.0e-12 {
        error(report, ValidationEntity::Shell(index), trf("Guscio {index}: area nulla", &[("index", &(index + 1))]));
        return;
    }
    if positions.len() == 4 {
        let unit = normal * (1.0 / normal.len());
        let nonplanar = positions.iter().any(|point| (*point - positions[0]).dot(unit).abs() > 1.0e-6 * diagonal.max(1.0));
        if nonplanar {
            error(report, ValidationEntity::Shell(index), trf("Guscio {index}: vertici non complanari", &[("index", &(index + 1))]));
        }
    }
}

pub fn validate_model(model: &AnalysisModel) -> ValidationReport {
    let mut report = ValidationReport::default();
    if model.nodes.is_empty() {
        error(&mut report, ValidationEntity::None, tr("Il modello non contiene nodi").into());
    }
    if !model.nodes.is_empty() && model.members.is_empty() && model.shells.is_empty() && model.links.is_empty() {
        error(&mut report, ValidationEntity::None, tr("Il modello non contiene elementi strutturali").into());
    }
    if model.load_cases.is_empty() {
        error(&mut report, ValidationEntity::None, tr("Il modello non contiene condizioni di carico").into());
    }
    let elastic_support = model.nodes.iter().any(|node| node.springs.iter().any(|value| *value > 0.0))
        || model.members.iter().any(|member| member.foundation.is_some_and(|value| value.normal_modulus > 0.0 || value.tangent_modulus > 0.0))
        || model.shells.iter().any(|shell| shell.foundation.is_some_and(|value| value.normal_modulus > 0.0 || value.tangent_modulus > 0.0))
        || model.links.iter().any(|link| {
            link.kind == LinkElementKind::Generic
                && link.materials.iter().flatten().any(|index| model.project.uniaxial_materials.get(*index).is_some_and(|material| material.stiffness > 0.0))
        });
    if !model.nodes.is_empty()
        && !model.nodes.iter().any(|node| node.support.count() > 0)
        && !model.shell_supports.iter().any(|support| support.support.count() > 0)
        && !elastic_support
    {
        error(&mut report, ValidationEntity::None, tr("Nessun vincolo: il modello può avere moti rigidi liberi").into());
    }
    let mut positions = BTreeMap::new();
    for (index, node) in model.nodes.iter().enumerate() {
        if !finite_vector(node.position)
            || !node.springs.iter().all(|value| value.is_finite() && *value >= 0.0)
            || !node.mass.iter().all(|value| value.is_finite() && *value >= 0.0)
        {
            error(&mut report, ValidationEntity::Node(index), trf("Nodo {index}: coordinate o proprietà non valide", &[("index", &(index + 1))]));
        }
        let key = (node.position.x.to_bits(), node.position.y.to_bits(), node.position.z.to_bits());
        if let Some(previous) = positions.insert(key, index) {
            warning(
                &mut report,
                ValidationEntity::Node(index),
                trf("Nodo {index}: posizione duplicata del nodo {previous}", &[("index", &(index + 1)), ("previous", &(previous + 1))]),
            );
        }
        let connected = model.members.iter().any(|member| member.start == index || member.end == index)
            || model.shells.iter().any(|shell| shell.nodes.contains(&index))
            || model.rigid_links.iter().any(|link| link.master == index || link.slave == index)
            || model.links.iter().any(|link| link.start == index || link.end == index)
            || model.connections.iter().any(|link| link.start == index || link.end == index);
        if !connected {
            warning(&mut report, ValidationEntity::Node(index), trf("Nodo {index}: elemento isolato", &[("index", &(index + 1))]));
        }
    }
    for (index, material) in model.materials.iter().enumerate() {
        if material.elastic_modulus <= 0.0
            || !material.elastic_modulus.is_finite()
            || !(-1.0..0.5).contains(&material.poisson)
            || material.density < 0.0
            || !material.density.is_finite()
            || !material.thermal_expansion.is_finite()
        {
            error(&mut report, ValidationEntity::Material(index), trf("Materiale {index}: proprietà non valide", &[("index", &(index + 1))]));
        }
        if !model.members.iter().any(|member| member.material == index) && !model.shells.iter().any(|shell| shell.material == index) {
            warning(&mut report, ValidationEntity::Material(index), trf("Materiale {index}: non assegnato", &[("index", &(index + 1))]));
        }
    }
    for (index, section) in model.sections.iter().enumerate() {
        if !section.is_valid() {
            error(&mut report, ValidationEntity::Section(index), trf("Sezione {index}: proprietà non valide", &[("index", &(index + 1))]));
        }
        if !model.members.iter().any(|member| member.section == index) {
            warning(&mut report, ValidationEntity::Section(index), trf("Sezione {index}: non assegnata", &[("index", &(index + 1))]));
        }
    }
    let mut member_pairs = BTreeMap::new();
    for (index, member) in model.members.iter().enumerate() {
        if member.start >= model.nodes.len()
            || member.end >= model.nodes.len()
            || member.material >= model.materials.len()
            || member.section >= model.sections.len()
        {
            error(&mut report, ValidationEntity::Member(index), trf("Asta {index}: riferimenti non validi", &[("index", &(index + 1))]));
            continue;
        }
        let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
        if !member.angle.is_finite() {
            let message = crate::AnalysisError::NonFinite { entity: crate::EntityKind::Member, index }.message();
            error(&mut report, ValidationEntity::Member(index), message);
        }
        if length <= 1.0e-8 || !length.is_finite() {
            error(&mut report, ValidationEntity::Member(index), trf("Asta {index}: lunghezza nulla", &[("index", &(index + 1))]));
        }
        let pair = (member.start.min(member.end), member.start.max(member.end));
        if let Some(previous) = member_pairs.insert(pair, index) {
            warning(
                &mut report,
                ValidationEntity::Member(index),
                trf("Asta {index}: estremi duplicati dell'asta {previous}", &[("index", &(index + 1)), ("previous", &(previous + 1))]),
            );
        }
        if let Some(foundation) = member.foundation {
            let valid = [foundation.normal_modulus, foundation.tangent_modulus, foundation.contact_width, foundation.contact_height]
                .iter()
                .all(|value| value.is_finite())
                && foundation.normal_modulus >= 0.0
                && foundation.tangent_modulus >= 0.0
                && foundation.contact_height >= 0.0
                && (foundation.contact_width > 0.0 || (foundation.normal_modulus == 0.0 && foundation.tangent_modulus == 0.0));
            if !valid {
                error(&mut report, ValidationEntity::Member(index), trf("Asta {index}: fondazione elastica non valida", &[("index", &(index + 1))]));
            }
        }
    }
    for (index, shell) in model.shells.iter().enumerate() {
        if !(3..=4).contains(&shell.nodes.len()) || shell.nodes.iter().any(|node| *node >= model.nodes.len()) || shell.material >= model.materials.len() {
            error(&mut report, ValidationEntity::Shell(index), trf("Guscio {index}: riferimenti non validi", &[("index", &(index + 1))]));
            continue;
        }
        if !shell.thickness.is_finite() || shell.thickness <= 0.0 {
            error(&mut report, ValidationEntity::Shell(index), trf("Guscio {index}: spessore non valido", &[("index", &(index + 1))]));
        }
        if shell
            .foundation
            .is_some_and(|foundation| ![foundation.normal_modulus, foundation.tangent_modulus].into_iter().all(|value| value.is_finite() && value >= 0.0))
        {
            error(&mut report, ValidationEntity::Shell(index), trf("Guscio {index}: fondazione elastica non valida", &[("index", &(index + 1))]));
        }
        shell_geometry(model, index, &mut report);
    }
    for (index, load) in model.node_loads.iter().enumerate() {
        if load.node >= model.nodes.len() || load.case >= model.load_cases.len() || !finite_vector(load.force) || !finite_vector(load.moment) {
            error(&mut report, ValidationEntity::None, trf("Carico nodale {index}: riferimento o valore non valido", &[("index", &(index + 1))]));
        }
    }
    for (index, load) in model.member_loads.iter().enumerate() {
        let vectors = [
            load.global_force_per_length,
            load.local_force_per_length,
            load.global_moment_per_length,
            load.local_moment_per_length,
            load.global_force_per_length_end.unwrap_or(V3::ZERO),
            load.local_force_per_length_end.unwrap_or(V3::ZERO),
            load.global_moment_per_length_end.unwrap_or(V3::ZERO),
            load.local_moment_per_length_end.unwrap_or(V3::ZERO),
        ];
        if load.member >= model.members.len()
            || load.case >= model.load_cases.len()
            || !vectors.into_iter().all(finite_vector)
            || !load.torsion_per_length.is_finite()
            || load.torsion_per_length_end.is_some_and(|value| !value.is_finite())
            || !crate::model::valid_member_load_points(&load.global_force_per_length_points)
            || !crate::model::valid_member_load_points(&load.local_force_per_length_points)
        {
            error(&mut report, ValidationEntity::None, trf("Carico distribuito {index}: riferimento o valore non valido", &[("index", &(index + 1))]));
        }
    }
    for (index, load) in model.thermal_loads.iter().enumerate() {
        if load.member >= model.members.len()
            || load.case >= model.load_cases.len()
            || !load.uniform.is_finite()
            || !load.gradient.is_finite()
            || !load.depth.is_finite()
            || (load.gradient != 0.0 && load.depth <= 0.0)
        {
            error(&mut report, ValidationEntity::None, trf("Carico termico {index}: riferimento o valore non valido", &[("index", &(index + 1))]));
        }
    }
    for (index, load) in model.prestrain_loads.iter().enumerate() {
        if load.member >= model.members.len() || load.case >= model.load_cases.len() || !load.strain.is_finite() {
            error(&mut report, ValidationEntity::None, trf("Pre-deformazione {index}: riferimento o valore non valido", &[("index", &(index + 1))]));
        } else if model.members[load.member].kind != MemberKind::Truss {
            error(
                &mut report,
                ValidationEntity::Member(load.member),
                trf("Asta {index}: pre-deformazione su elemento non biella", &[("index", &(load.member + 1))]),
            );
        }
    }
    for (index, load) in model.surface_loads.iter().enumerate() {
        if load.shell >= model.shells.len()
            || load.case >= model.load_cases.len()
            || !load.pressure.is_finite()
            || load.direction.is_some_and(|direction| !finite_vector(direction) || direction.len() <= 1.0e-10)
        {
            error(&mut report, ValidationEntity::None, trf("Carico superficiale {index}: riferimento o valore non valido", &[("index", &(index + 1))]));
        }
    }
    for (index, load) in model.shell_thermal_loads.iter().enumerate() {
        if load.shell >= model.shells.len() || load.case >= model.load_cases.len() || !load.uniform.is_finite() {
            error(&mut report, ValidationEntity::None, trf("Carico termico shell {index}: riferimento o valore non valido", &[("index", &(index + 1))]));
        }
    }
    for (index, load) in model.shell_edge_loads.iter().enumerate() {
        let valid_edge = model.shells.get(load.shell).is_some_and(|shell| load.edge < shell.nodes.len());
        if !valid_edge
            || load.case >= model.load_cases.len()
            || !finite_vector(load.global_start)
            || !finite_vector(load.global_end)
            || !finite_vector(load.local_start)
            || load.local_end.is_some_and(|value| !finite_vector(value))
        {
            error(&mut report, ValidationEntity::None, trf("Carico sul bordo shell {index}: riferimento o valore non valido", &[("index", &(index + 1))]));
        }
    }
    for (index, settlement) in model.support_settlements.iter().enumerate() {
        if settlement.node >= model.nodes.len() || settlement.case >= model.load_cases.len() || !settlement.displacement.into_iter().all(f64::is_finite) {
            error(&mut report, ValidationEntity::None, trf("Cedimento {index}: riferimento o valore non valido", &[("index", &(index + 1))]));
        } else if (0..6).any(|dof| settlement.displacement[dof] != 0.0 && !model.support_at(settlement.node).get(dof)) {
            error(&mut report, ValidationEntity::Node(settlement.node), trf("Cedimento {index}: grado di libertà non vincolato", &[("index", &(index + 1))]));
        }
    }
    for (index, support) in model.shell_supports.iter().enumerate() {
        let valid_edge = model.shells.get(support.shell).is_some_and(|shell| support.edge.is_none_or(|edge| edge < shell.nodes.len()));
        if !valid_edge {
            error(&mut report, ValidationEntity::None, trf("Vincolo piastra {index}: riferimento non valido", &[("index", &(index + 1))]));
        }
    }
    for (index, link) in model.rigid_links.iter().enumerate() {
        if link.master >= model.nodes.len() || link.slave >= model.nodes.len() || link.master == link.slave {
            error(&mut report, ValidationEntity::None, trf("Legame rigido {index}: riferimento non valido", &[("index", &(index + 1))]));
        }
    }
    for (index, link) in model.links.iter().enumerate() {
        if link.start >= model.nodes.len() || link.end >= model.nodes.len() || link.start == link.end {
            error(&mut report, ValidationEntity::None, trf("Link {index}: riferimento non valido", &[("index", &(index + 1))]));
        }
    }
    for (index, link) in model.connections.iter().enumerate() {
        if link.start >= model.nodes.len() || link.end >= model.nodes.len() || link.connector >= model.project.connector_types.len() {
            error(&mut report, ValidationEntity::None, trf("Unione {index}: riferimento non valido", &[("index", &(index + 1))]));
        }
    }
    for case in model.exclusive_cases.keys().filter(|case| **case >= model.load_cases.len()) {
        error(&mut report, ValidationEntity::None, crate::AnalysisError::InvalidLoadCase { case: *case }.message());
    }
    if model.exclusive_cases.values().any(|group| group == crate::WIND_GROUP) {
        warning(&mut report, ValidationEntity::None, crate::wind::cladding_note());
    }
    for (index, combination) in model.combinations.iter().enumerate() {
        if combination.terms.is_empty() || combination.terms.iter().any(|term| term.case >= model.load_cases.len() || !term.factor.is_finite()) {
            error(
                &mut report,
                ValidationEntity::Combination(index),
                trf("Combinazione {index}: vuota o con riferimenti non validi", &[("index", &(index + 1))]),
            );
        }
        if let Err(refusal) = combination.check_exclusive(model) {
            error(&mut report, ValidationEntity::Combination(index), format!("{}: {}", combination.name, refusal.message()));
        }
    }
    for (index, instance) in model.block_instances.iter().enumerate() {
        if instance.block >= model.project.blocks.len()
            || instance.nodes.iter().any(|node| *node >= model.nodes.len())
            || instance.members.iter().any(|member| *member >= model.members.len())
            || instance.shells.iter().any(|shell| *shell >= model.shells.len())
        {
            error(&mut report, ValidationEntity::BlockInstance(index), trf("Istanza {index}: riferimenti non validi", &[("index", &(index + 1))]));
        }
    }
    let has_load = !model.node_loads.is_empty()
        || !model.member_loads.is_empty()
        || !model.thermal_loads.is_empty()
        || !model.prestrain_loads.is_empty()
        || !model.surface_loads.is_empty()
        || !model.shell_thermal_loads.is_empty()
        || !model.shell_edge_loads.is_empty()
        || !model.support_settlements.is_empty();
    if !has_load && model.load_cases.iter().all(|case| case.self_weight_factor == 0.0) {
        warning(&mut report, ValidationEntity::None, tr("Nessun carico applicato: verifica peso proprio e condizioni").into());
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MemberLoad, PrestrainLoad, Shell};

    #[test]
    fn demo_has_no_errors() {
        let report = validate_model(&AnalysisModel::demo());
        assert_eq!(report.errors(), 0);
        assert!(report.can_calculate());
    }

    #[test]
    fn errors_and_warnings_are_classified_and_selectable() {
        let mut model = AnalysisModel::demo();
        model.nodes[0].position.x = f64::NAN;
        model.members[0].end = model.members[0].start;
        model.prestrain_loads.push(PrestrainLoad { case: 0, member: 1, strain: 0.001 });
        model.member_loads.push(MemberLoad { case: usize::MAX, member: 0, ..Default::default() });
        model.combinations.push(Default::default());
        model.nodes.push(model.nodes[0].clone());
        model.shells.push(Shell { name: "Warped".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.2, foundation: None });
        let report = validate_model(&model);
        assert!(report.errors() >= 5);
        assert!(report.warnings() >= 1);
        assert!(!report.can_calculate());
        assert!(report.issues.iter().any(|issue| issue.entity == ValidationEntity::Node(0)));
        assert!(report.issues.iter().any(|issue| issue.entity == ValidationEntity::Combination(0)));
        assert!(report.text().contains(&tr("Errore").to_string()));
    }

    #[test]
    fn nonplanar_quad_is_an_error() {
        let mut model = AnalysisModel::demo();
        model.nodes[7].position.z += 0.1;
        model.shells.push(Shell { name: "Q4".into(), nodes: vec![4, 5, 6, 7], material: 0, thickness: 0.2, foundation: None });
        let report = validate_model(&model);
        assert!(report.issues.iter().any(|issue| issue.entity == ValidationEntity::Shell(0) && issue.severity == ValidationSeverity::Error));
    }
}
