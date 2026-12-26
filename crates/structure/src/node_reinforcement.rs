// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use serde::{Deserialize, Serialize};

/// Zero means not given: `is_valid` rejects it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NodeReinforcementData {
    pub material: usize,
    pub diameter: f64,
    pub spacing: f64,
    pub legs_x: u32,
    pub legs_y: u32,
}

impl Default for NodeReinforcementData {
    fn default() -> Self {
        Self { material: 0, diameter: 0.0, spacing: 0.0, legs_x: 0, legs_y: 0 }
    }
}

impl NodeReinforcementData {
    pub fn is_valid(&self) -> bool {
        self.diameter.is_finite()
            && self.diameter > 0.0
            && self.spacing.is_finite()
            && self.spacing > 0.0
            && self.legs_x >= 2
            && self.legs_y >= 2
            && self.legs_x <= 20
            && self.legs_y <= 20
    }
}

#[cfg(test)]
mod tests {
    use super::NodeReinforcementData;

    #[test]
    fn node_reinforcement_parameters_are_validated() {
        assert!(!NodeReinforcementData::default().is_valid());
        let mut data = NodeReinforcementData { diameter: 0.010, spacing: 0.050, legs_x: 2, legs_y: 2, ..Default::default() };
        assert!(data.is_valid());
        data.diameter = 0.0;
        assert!(!data.is_valid());
        data.diameter = 0.010;
        data.spacing = f64::NAN;
        assert!(!data.is_valid());
        data.spacing = 0.05;
        data.legs_x = 1;
        assert!(!data.is_valid());
    }
}
