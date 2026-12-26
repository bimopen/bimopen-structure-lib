// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 site effects.

use bimopen_structure_norm_api::{Answer, Choice, ChoiceId, Refusal};

/// NTC 2018 Tab. 3.2.V: category and ST.
const TOPOGRAPHY: [(&str, &str, f64); 4] = [
    ("T1", "Categoria topografica T1", 1.0),
    ("T2", "Categoria topografica T2", 1.2),
    ("T3", "Categoria topografica T3", 1.2),
    ("T4", "Categoria topografica T4", 1.4),
];

/// NTC 2018 Tab. 3.2.II with the expressions of Tab. 3.2.IV: category, SS = first − second·F0·ag/g within its limits, CC = third·TC*^−fourth.
pub struct Subsoil {
    id: &'static str,
    name: &'static str,
    amplification: [f64; 2],
    limits: [f64; 2],
    period: [f64; 2],
}

const SUBSOILS: [Subsoil; 5] = [
    Subsoil { id: "A", name: "Categoria di sottosuolo A", amplification: [1.0, 0.0], limits: [1.0, 1.0], period: [1.0, 0.0] },
    Subsoil { id: "B", name: "Categoria di sottosuolo B", amplification: [1.40, 0.40], limits: [1.00, 1.20], period: [1.10, 0.20] },
    Subsoil { id: "C", name: "Categoria di sottosuolo C", amplification: [1.70, 0.60], limits: [1.00, 1.50], period: [1.05, 0.33] },
    Subsoil { id: "D", name: "Categoria di sottosuolo D", amplification: [2.40, 1.50], limits: [0.90, 1.80], period: [1.25, 0.50] },
    Subsoil { id: "E", name: "Categoria di sottosuolo E", amplification: [2.00, 1.10], limits: [1.00, 1.60], period: [1.15, 0.40] },
];

impl Subsoil {
    /// SS, for F0·ag/g.
    pub fn amplification(&self, ratio: f64) -> f64 {
        (self.amplification[0] - self.amplification[1] * ratio).clamp(self.limits[0], self.limits[1])
    }

    /// CC.
    pub fn period_factor(&self, tc_star: f64) -> f64 {
        self.period[0] * tc_star.powf(-self.period[1])
    }
}

pub fn soil_categories() -> Vec<Choice> {
    SUBSOILS.iter().map(|subsoil| Choice::new(subsoil.id, subsoil.name)).collect()
}

/// §3.2.2: any other subsoil needs its own analysis of the local response.
pub fn subsoil(category: &ChoiceId) -> Answer<&'static Subsoil> {
    SUBSOILS.iter().find(|subsoil| subsoil.id == category.as_str()).ok_or_else(|| Refusal::invalid(format!("soil category {category}")))
}

pub fn topographic_categories() -> Vec<Choice> {
    TOPOGRAPHY.iter().map(|(id, name, _)| Choice::new(id, name)).collect()
}

pub fn topographic_factor(category: &ChoiceId) -> Answer<f64> {
    let row = TOPOGRAPHY.iter().find(|(id, _, _)| *id == category.as_str());
    row.map(|(_, _, factor)| *factor).ok_or_else(|| Refusal::invalid(format!("topographic category {category}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topography_follows_the_table() {
        let factors = topographic_categories().into_iter().map(|category| topographic_factor(&category.id).expect("listed")).collect::<Vec<_>>();
        assert_eq!(factors, [1.0, 1.2, 1.2, 1.4]);
        assert_eq!(topographic_factor(&"T5".into()), Err(Refusal::invalid("topographic category T5")));
    }
}
