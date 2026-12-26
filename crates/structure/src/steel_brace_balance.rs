// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The diagonals that a storey of a concentric bracing pulls in the two senses of a direction, in SI units.

use crate::i18n::trf;
use crate::steel_bracing::{DissipativeFrame, heading, length_of, on_plan};
use crate::verification::value;
use crate::{SteelBracing, UnverifiedReason, V3, VerificationKind};

/// The diagonals of a storey along a direction on plan.
struct Row {
    way: V3,
    braces: Vec<usize>,
    /// Areas on plan of those that lengthen when the storey moves along the direction, and against it.
    pulled: [f64; 2],
}

impl DissipativeFrame<'_> {
    /// `first` says why there is nothing to compare with.
    pub(crate) fn balance(&mut self, first: usize) {
        let kind = VerificationKind::SteelBraceAnalysis;
        let greatest = match self.norm.brace_area_difference() {
            Ok(Some(greatest)) => greatest,
            Ok(None) => return,
            Err(refusal) => return self.open(first, kind, self.refused(first, &refusal.into())),
        };
        for storey in crate::storeys(self.model) {
            for row in self.rows(storey.through()) {
                let alone: Vec<usize> = row.braces.iter().copied().filter(|brace| self.half_of_a_cross(*brace)).collect();
                for brace in &alone {
                    let message = trf(
                        "{element}: l'altra diagonale della croce non è nel modello, e il piano non si confronta nei due versi",
                        &[("element", &self.member(*brace).name)],
                    );
                    self.open(*brace, kind, UnverifiedReason::Refused { message });
                }
                if !alone.is_empty() {
                    continue;
                }
                let [along, against] = row.pulled;
                let difference = (along - against).abs() / (along + against);
                let values = vec![
                    value("Diagonali tese in un verso, area sul piano [m²]", along),
                    value("Diagonali tese nell'altro verso, area sul piano [m²]", against),
                    value("Differenza sulla somma [-]", difference),
                    value("Differenza massima [-]", greatest),
                ];
                let formula = trf(
                    "Diagonali tese nei due versi in direzione {way}, piano da {lower} a {upper} m",
                    &[("way", &heading(row.way)), ("lower", &format!("{:.2}", storey.lower)), ("upper", &format!("{:.2}", storey.upper))],
                );
                // Equal areas differ by the rounding of the coordinates.
                self.push(row.braces[0], 0.0, kind, difference / greatest, difference <= greatest + 1.0e-9, &formula, values);
            }
        }
    }

    /// The diagonals through a storey by their direction on plan.
    fn rows(&self, through: &[(usize, usize)]) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        for (brace, below) in through.iter().filter(|(member, _)| self.braces.contains(member)) {
            let Some(way) = on_plan(self.model, *brace) else { continue };
            let upwards = if *below == 0 { way } else { way * -1.0 };
            let member = self.member(*brace);
            let along = self.model.nodes[member.end].position - self.model.nodes[member.start].position;
            let area = self.model.sections[member.section].area * along.x.hypot(along.y) / length_of(self.model, *brace);
            let place = rows.iter().position(|row| row.way.dot(way).abs() > 1.0 - 1.0e-3).unwrap_or_else(|| {
                rows.push(Row { way, braces: Vec::new(), pulled: [0.0; 2] });
                rows.len() - 1
            });
            let row = &mut rows[place];
            row.braces.push(*brace);
            row.pulled[usize::from(row.way.dot(upwards) < 0.0)] += area;
        }
        rows
    }

    /// A model may hold only the diagonal of a cross that its loads pull.
    fn half_of_a_cross(&self, brace: usize) -> bool {
        self.layout(brace) == Some(SteelBracing::Crossed) && !self.braces.iter().any(|other| *other != brace && self.oppose(brace, *other))
    }
}
