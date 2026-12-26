// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use serde::{Deserialize, Serialize};

/// The mesh of a footing. Zero means not given: `is_valid` rejects it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FoundationReinforcementData {
    pub material: usize,
    /// Between the first family of bars and the footing.
    pub angle: f64,
    pub diameter: f64,
    pub spacing: [f64; 2],
    /// The same mesh at the top face too.
    pub top: bool,
}

impl FoundationReinforcementData {
    pub fn is_valid(&self) -> bool {
        self.angle.is_finite() && [self.diameter, self.spacing[0], self.spacing[1]].iter().all(|value| value.is_finite() && *value > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::FoundationReinforcementData;

    #[test]
    fn reinforcement_parameters_are_validated() {
        assert!(!FoundationReinforcementData::default().is_valid());
        let data = FoundationReinforcementData { diameter: 0.016, spacing: [0.2; 2], ..Default::default() };
        assert!(data.is_valid());
        assert!(!FoundationReinforcementData { spacing: [0.0, 0.2], ..data.clone() }.is_valid());
        assert!(!FoundationReinforcementData { angle: f64::NAN, ..data }.is_valid());
    }
}
