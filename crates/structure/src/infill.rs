// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InfillLayer {
    pub thickness: f64,
    pub unit_weight: f64,
    /// Rigidly held by the frame around it: the arch forms in it.
    pub connected: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfillData {
    pub name: String,
    /// Design compressive strength of the masonry fd, read by the arch mechanism.
    pub masonry_strength: f64,
    pub layers: Vec<InfillLayer>,
}

impl Default for InfillData {
    fn default() -> Self {
        Self { name: tr("Tamponatura 1").into(), masonry_strength: 0.0, layers: Vec::new() }
    }
}

impl InfillData {
    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        let masonry = InfillLayer { thickness: 0.08, unit_weight: 10_000.0, connected: true };
        Self { masonry_strength: 2.0e6, layers: vec![masonry], ..Self::default() }
    }

    pub fn total_thickness(&self) -> f64 {
        self.layers.iter().map(|layer| layer.thickness).sum()
    }

    pub fn total_area_weight(&self) -> f64 {
        self.layers.iter().map(|layer| layer.thickness * layer.unit_weight).sum()
    }

    pub fn is_valid(&self) -> bool {
        self.masonry_strength.is_finite()
            && self.masonry_strength >= 0.0
            && !self.layers.is_empty()
            && self.layers.iter().all(|layer| layer.thickness.is_finite() && layer.thickness > 0.0 && layer.unit_weight.is_finite() && layer.unit_weight >= 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::{InfillData, InfillLayer};

    #[test]
    fn rigid_infill_sums_thickness_and_area_weight() {
        assert!(!InfillData::default().is_valid());
        let mut data = InfillData::sample();
        data.layers.push(InfillLayer { thickness: 0.02, unit_weight: 16_000.0, connected: false });
        assert!((data.total_thickness() - 0.1).abs() < 1.0e-12);
        assert!((data.total_area_weight() - 1120.0).abs() < 1.0e-9);
        assert!(data.is_valid());
        data.layers[0].thickness = 0.0;
        assert!(!data.is_valid());
    }
}
