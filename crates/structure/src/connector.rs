// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectorKind {
    #[default]
    Bolt,
    Anchor,
    Screw,
    Nail,
}

/// Zero or an empty class means not given: `is_valid` rejects the connector.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConnectorData {
    pub name: String,
    pub kind: ConnectorKind,
    pub class: String,
    pub length: f64,
    pub diameter: f64,
    pub area: f64,
    pub yield_strength: f64,
    pub ultimate_strength: f64,
    /// Across the flats of the nut.
    pub nut_width: f64,
}

impl Default for ConnectorData {
    fn default() -> Self {
        Self {
            name: tr("Mezzo di unione 1").into(),
            kind: ConnectorKind::Bolt,
            class: String::new(),
            length: 0.0,
            diameter: 0.0,
            area: 0.0,
            yield_strength: 0.0,
            ultimate_strength: 0.0,
            nut_width: 0.0,
        }
    }
}

impl ConnectorData {
    /// M20 class 8.8 anchor.
    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        Self {
            kind: ConnectorKind::Anchor,
            class: "8.8".into(),
            length: 0.5,
            diameter: 0.02,
            area: 245.0e-6,
            yield_strength: 640.0e6,
            ultimate_strength: 800.0e6,
            nut_width: 0.03,
            ..Self::default()
        }
    }

    pub fn is_valid(&self) -> bool {
        self.length.is_finite()
            && self.length > 0.0
            && self.diameter.is_finite()
            && self.diameter > 0.0
            && self.area.is_finite()
            && self.area > 0.0
            && self.yield_strength.is_finite()
            && self.yield_strength > 0.0
            && self.ultimate_strength.is_finite()
            && self.ultimate_strength > 0.0
            && self.nut_width.is_finite()
            && self.nut_width >= 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::ConnectorData;

    #[test]
    fn connector_dimensions_are_validated() {
        assert!(!ConnectorData::default().is_valid());
        let mut data = ConnectorData::sample();
        assert!(data.is_valid());
        data.area = 0.0;
        assert!(!data.is_valid());
        data.area = 245.0e-6;
        data.nut_width = -0.01;
        assert!(!data.is_valid());
    }
}
