// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Typed errors and import warnings; display text is localized on demand.

use crate::i18n::{tr, trf};
use crate::solver::DOFS;
use std::fmt::{Display, Formatter};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityKind {
    Node,
    Member,
    Material,
    Section,
    Level,
    NodeLoad,
    MemberLoad,
    LoadCase,
    ThermalLoad,
    PrestrainLoad,
    RigidLink,
    Shell,
    SurfaceLoad,
    ShellThermalLoad,
    ShellEdgeLoad,
    ShellSupport,
    Block,
    BlockInstance,
    Solver,
}

impl EntityKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Node => tr("nodo"),
            Self::Member => tr("asta"),
            Self::Material => tr("materiale"),
            Self::Section => tr("sezione"),
            Self::Level => tr("livello"),
            Self::NodeLoad => tr("carico nodale"),
            Self::MemberLoad => tr("carico distribuito"),
            Self::LoadCase => tr("condizione di carico"),
            Self::ThermalLoad => tr("carico termico"),
            Self::PrestrainLoad => tr("carico di pre-deformazione"),
            Self::RigidLink => tr("legame rigido"),
            Self::Shell => tr("elemento shell"),
            Self::SurfaceLoad => tr("carico superficiale"),
            Self::ShellThermalLoad => tr("carico termico shell"),
            Self::ShellEdgeLoad => tr("carico sul bordo shell"),
            Self::ShellSupport => tr("vincolo piastra"),
            Self::Block => tr("blocco"),
            Self::BlockInstance => tr("istanza di blocco"),
            Self::Solver => tr("impostazioni del solutore"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnalysisError {
    InvalidLoadCase {
        case: usize,
    },
    EmptyModel,
    InvalidReference {
        entity: EntityKind,
        index: usize,
    },
    ZeroLength {
        member: usize,
    },
    InvalidProperties {
        entity: EntityKind,
        index: usize,
    },
    NonFinite {
        entity: EntityKind,
        index: usize,
    },
    /// Nothing holds the freedom `dof`: node · 6 + direction.
    Singular {
        dof: usize,
    },
    Unrestrained,
    NotConverged {
        iterations: usize,
    },
    EmptyBucklingMode,
    UnsupportedBuckling {
        member: usize,
    },
    /// Supports or links keep a level declared rigid from moving as one plate.
    RigidLevel {
        level: usize,
    },
    EmptyCombination,
    /// A combination adds two load cases of one exclusive group.
    ExclusiveCases {
        first: usize,
        second: usize,
    },
    IncompatibleCombination,
    MissingVerificationData {
        element: String,
        data: &'static str,
    },
    /// The search along the demand found no ultimate state of the concrete section.
    BendingNotFound,
    /// The code of practice gives no answer, and why.
    Norm {
        refusal: String,
    },
}

impl AnalysisError {
    /// Of the data of one check, or of the code on it: the model and its solution are sound.
    pub(crate) fn is_of_a_check(&self) -> bool {
        matches!(
            self,
            Self::Norm { .. } | Self::MissingVerificationData { .. } | Self::InvalidProperties { .. } | Self::NonFinite { .. } | Self::BendingNotFound
        )
    }

    pub fn message(&self) -> String {
        match self {
            Self::InvalidLoadCase { case } => trf("Condizione di carico non valida: {case}", &[("case", &case)]),
            Self::EmptyModel => tr("Il modello non contiene nodi o aste").to_string(),
            Self::InvalidReference { entity, index } => {
                trf("Riferimento non valido: {entity} {index}", &[("entity", &entity.label()), ("index", &(index + 1))])
            }
            Self::ZeroLength { member } => trf("Asta {member}: lunghezza nulla", &[("member", &(member + 1))]),
            Self::InvalidProperties { entity, index } => trf("Proprietà non valide: {entity} {index}", &[("entity", &entity.label()), ("index", &(index + 1))]),
            Self::NonFinite { entity, index } => trf("Valore non finito: {entity} {index}", &[("entity", &entity.label()), ("index", &(index + 1))]),
            Self::Singular { dof } => trf(
                "Modello labile o matrice singolare al nodo {node}, direzione {direction}",
                &[("node", &(dof / DOFS + 1)), ("direction", &["ux", "uy", "uz", "rx", "ry", "rz"][dof % DOFS])],
            ),
            Self::Unrestrained => tr("Nessun vincolo: il modello può avere moti rigidi liberi").to_string(),
            Self::NotConverged { iterations } => {
                trf("Il solutore sparse non ha raggiunto la convergenza in {iterations} iterazioni", &[("iterations", &iterations)])
            }
            Self::EmptyBucklingMode => tr("Nessun modo di instabilità calcolabile con i carichi assegnati").to_string(),
            Self::UnsupportedBuckling { member } => {
                trf("Asta {member}: condizioni di estremità non supportate dal controllo di Eulero", &[("member", &(member + 1))])
            }
            Self::RigidLevel { level } => trf("Livello {level}: i vincoli o i collegamenti impediscono l'impalcato rigido", &[("level", &(level + 1))]),
            Self::EmptyCombination => tr("La combinazione di carico è vuota o contiene fattori non finiti").to_string(),
            Self::ExclusiveCases { first, second } => trf(
                "Le condizioni di carico {first} e {second} si escludono: una combinazione ne prende una sola",
                &[("first", &(first + 1)), ("second", &(second + 1))],
            ),
            Self::IncompatibleCombination => tr("I risultati combinati appartengono a modelli diversi").to_string(),
            Self::MissingVerificationData { element, data } => {
                let data = tr(data);
                trf("{element}: {data} non definito", &[("element", element), ("data", &data)])
            }
            Self::BendingNotFound => tr("Pressoflessione: nessuno stato ultimo trovato lungo la sollecitazione").to_string(),
            Self::Norm { refusal } => refusal.clone(),
        }
    }
}

impl From<bimopen_structure_norm_api::Refusal> for AnalysisError {
    fn from(refusal: bimopen_structure_norm_api::Refusal) -> Self {
        Self::Norm { refusal: refusal.to_string() }
    }
}

impl From<crate::InvalidSection> for AnalysisError {
    fn from(_: crate::InvalidSection) -> Self {
        Self::InvalidProperties { entity: EntityKind::Section, index: 0 }
    }
}

impl From<crate::rc_polygon::RcBendingError> for AnalysisError {
    fn from(error: crate::rc_polygon::RcBendingError) -> Self {
        match error {
            crate::rc_polygon::RcBendingError::Invalid(invalid) => invalid.into(),
            crate::rc_polygon::RcBendingError::NotFound => Self::BendingNotFound,
        }
    }
}

impl Display for AnalysisError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for AnalysisError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UnverifiedReason;
    use crate::rc_polygon::RcBendingError;

    #[test]
    fn a_resistance_that_is_not_found_leaves_the_check_undone_and_says_so() {
        let error = AnalysisError::from(RcBendingError::NotFound);
        assert!(error.is_of_a_check());
        let reason = UnverifiedReason::refused("Pilastro 1", &error).message();
        assert_eq!(reason, "Pilastro 1: Pressoflessione: nessuno stato ultimo trovato lungo la sollecitazione");
    }
}
