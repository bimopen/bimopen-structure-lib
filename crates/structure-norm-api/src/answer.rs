// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a code of practice answers: a value with its clause, a check, or the reason why it gives none.

use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

/// Where a rule is written, in the words of the code.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clause {
    pub text: String,
}

impl Clause {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

/// Never replaced by a value: the check it was asked for stays "not verified", or fails where the code forbids it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Refusal {
    /// The code says nothing of it, or this module does not have it.
    NotCovered { subject: String },
    /// The code forbids it: a failed check.
    NotAdmitted { clause: Clause, why: String },
    /// The project does not give it.
    MissingDatum { name: String },
    /// A datum without meaning: not finite, or of the wrong sign.
    InvalidDatum { name: String },
    /// Beyond what the clause covers.
    OutOfRange { name: String, value: f64, limits: [f64; 2], clause: Clause },
    /// The module stopped, or could not be loaded: nothing is known of what the code says.
    Failed { module: String, why: String },
}

impl Refusal {
    pub fn not_covered(subject: impl Into<String>) -> Self {
        Self::NotCovered { subject: subject.into() }
    }

    pub fn invalid(name: impl Into<String>) -> Self {
        Self::InvalidDatum { name: name.into() }
    }

    pub fn missing(name: impl Into<String>) -> Self {
        Self::MissingDatum { name: name.into() }
    }

    pub fn out_of_range(name: impl Into<String>, value: f64, limits: [f64; 2], clause: impl Into<String>) -> Self {
        Self::OutOfRange { name: name.into(), value, limits, clause: Clause::new(clause) }
    }
}

impl Display for Refusal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotCovered { subject } => write!(formatter, "not covered by the code: {subject}"),
            Self::NotAdmitted { clause, why } => write!(formatter, "not admitted by {}: {why}", clause.text),
            Self::MissingDatum { name } => write!(formatter, "missing datum: {name}"),
            Self::InvalidDatum { name } => write!(formatter, "invalid datum: {name}"),
            Self::OutOfRange { name, value, limits: [low, high], clause } => write!(formatter, "{name} = {value} outside {low}–{high} of {}", clause.text),
            Self::Failed { module, why } => write!(formatter, "the module {module} failed: {why}"),
        }
    }
}

impl std::error::Error for Refusal {}

pub type Answer<T> = Result<T, Refusal>;

/// A value and the clause that gives it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ruled<T> {
    pub value: T,
    pub clause: Clause,
}

impl<T> Ruled<T> {
    pub fn new(value: T, clause: impl Into<String>) -> Self {
        Self { value, clause: Clause::new(clause) }
    }
}

/// A check done by the module. `satisfied` is not `utilization <= 1`: a slenderness can fail at a low utilization.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CodeCheck {
    pub kind: String,
    pub formula: String,
    pub clause: Clause,
    pub demand: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
    /// Intermediate values of the report, in order.
    pub values: Vec<(String, f64)>,
}
