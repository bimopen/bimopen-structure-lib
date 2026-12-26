// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The existing masonry: its type, its state and what was done to it.

use crate::ChoiceId;
use serde::{Deserialize, Serialize};

/// Mean values that a code gives for a type of masonry, each from the least to the greatest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryReference {
    pub compression: [f64; 2],
    /// Without vertical stress, for the failure along the diagonal.
    pub diagonal_shear: [f64; 2],
    /// Without vertical stress, for the sliding along the joints; none for a masonry without regular ones.
    pub sliding_shear: Option<[f64; 2]>,
    pub elastic_modulus: [f64; 2],
    pub shear_modulus: [f64; 2],
    pub unit_weight: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MasonryWorkKind {
    Injections,
    ReinforcedPlaster,
    /// Bars in the joints, with ties between the faces.
    ReinforcedRepointing,
    /// Headers through the wall, stiff in shear.
    ShearConnectors,
    /// Bars through the wall that work in tension alone.
    TensionBars,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasonryWork {
    pub kind: MasonryWorkKind,
    pub both_faces: bool,
    /// What the engineer finds, instead of the greatest one of the code.
    pub coefficient: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MasonryCondition {
    pub masonry: ChoiceId,
    pub thickness: f64,
    pub good_mortar: bool,
    /// Mean compressive strength.
    pub mortar_strength: Option<f64>,
    /// Regular courses of another masonry.
    pub courses: bool,
    /// The faces are bonded across the wall all over it.
    pub connected: bool,
    /// The works bring their own ties between the faces.
    pub tied: bool,
    pub works: Vec<MasonryWork>,
}

/// Factors of the values without the state and the works.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasonryImprovement {
    pub compression: f64,
    pub diagonal_shear: f64,
    pub sliding_shear: f64,
    pub moduli: f64,
    /// Tests on the wall have to confirm them.
    pub to_confirm: bool,
}
