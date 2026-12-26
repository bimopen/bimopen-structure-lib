// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Linear static analysis of the earthquake.

use crate::{Answer, Refusal};

pub trait LateralForceRules {
    /// The acceleration at a height (m) above the base over that at another one: the horizontal force at a node goes with it and
    /// with the weight there. Any scale.
    fn lateral_force_shape(&self, height: f64) -> Answer<f64> {
        let _ = height;
        Err(Refusal::not_covered("lateral forces by height"))
    }
}
