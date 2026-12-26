// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Minimum and maximum envelopes across load cases and combinations.

use crate::{AnalysisError, CombinedResults, MemberResult, Results, ShellResult};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Extrema<T> {
    pub minimum: T,
    pub maximum: T,
}

#[derive(Clone, Debug, Default)]
pub struct EnvelopeResults {
    pub displacements: Vec<[Extrema<f64>; 6]>,
    pub reactions: Vec<[Extrema<f64>; 6]>,
    pub members: Vec<EnvelopeMember>,
    pub shells: Vec<EnvelopeShell>,
}

pub type EnvelopeMember = MemberResult<Extrema<f64>>;
pub type EnvelopeShell = ShellResult<Extrema<f64>>;

pub fn envelope(cases: &[Results], combinations: &[CombinedResults]) -> Result<EnvelopeResults, AnalysisError> {
    let first = cases
        .first()
        .map(|result| (&result.displacements, &result.reactions, &result.members, &result.shells))
        .or_else(|| combinations.first().map(|result| (&result.displacements, &result.reactions, &result.members, &result.shells)));
    let Some((displacements, reactions, members, shells)) = first else {
        return Err(AnalysisError::EmptyCombination);
    };
    let mut output = EnvelopeResults {
        displacements: displacements.iter().map(|row| row.map(|value| Extrema { minimum: value, maximum: value })).collect(),
        reactions: reactions.iter().map(|row| row.map(|value| Extrema { minimum: value, maximum: value })).collect(),
        members: members
            .iter()
            .map(|member| EnvelopeMember {
                local_end_forces: member.local_end_forces.map(|value| Extrema { minimum: value, maximum: value }),
                soil_pressure: member.soil_pressure.map(|end| end.map(|value| Extrema { minimum: value, maximum: value })),
            })
            .collect(),
        shells: shells
            .iter()
            .map(|shell| EnvelopeShell {
                membrane_forces: shell.membrane_forces.map(|value| Extrema { minimum: value, maximum: value }),
                membrane_moments: shell.membrane_moments.map(|axis| axis.map(|value| Extrema { minimum: value, maximum: value })),
                plate_moments: shell.plate_moments.map(|value| Extrema { minimum: value, maximum: value }),
                transverse_shear: shell.transverse_shear.map(|value| Extrema { minimum: value, maximum: value }),
                soil_pressure: shell.soil_pressure.map(|value| Extrema { minimum: value, maximum: value }),
            })
            .collect(),
    };
    for result in cases {
        output.update(result)?;
    }
    for result in combinations {
        output.update(result)?;
    }
    Ok(output)
}

trait EnvelopeData {
    fn displacements(&self) -> &[[f64; 6]];
    fn reactions(&self) -> &[[f64; 6]];
    fn members(&self) -> &[MemberResult];
    fn shells(&self) -> &[ShellResult];
}

impl EnvelopeData for Results {
    fn displacements(&self) -> &[[f64; 6]] {
        &self.displacements
    }
    fn reactions(&self) -> &[[f64; 6]] {
        &self.reactions
    }
    fn members(&self) -> &[MemberResult] {
        &self.members
    }
    fn shells(&self) -> &[ShellResult] {
        &self.shells
    }
}

impl EnvelopeData for CombinedResults {
    fn displacements(&self) -> &[[f64; 6]] {
        &self.displacements
    }
    fn reactions(&self) -> &[[f64; 6]] {
        &self.reactions
    }
    fn members(&self) -> &[MemberResult] {
        &self.members
    }
    fn shells(&self) -> &[ShellResult] {
        &self.shells
    }
}

impl EnvelopeResults {
    fn update<T: EnvelopeData>(&mut self, result: &T) -> Result<(), AnalysisError> {
        if self.displacements.len() != result.displacements().len()
            || self.reactions.len() != result.reactions().len()
            || self.members.len() != result.members().len()
            || self.shells.len() != result.shells().len()
        {
            return Err(AnalysisError::IncompatibleCombination);
        }
        for (target, source) in self.displacements.iter_mut().zip(result.displacements()) {
            for (target, value) in target.iter_mut().zip(source) {
                target.minimum = target.minimum.min(*value);
                target.maximum = target.maximum.max(*value);
            }
        }
        for (target, source) in self.reactions.iter_mut().zip(result.reactions()) {
            for (target, value) in target.iter_mut().zip(source) {
                target.minimum = target.minimum.min(*value);
                target.maximum = target.maximum.max(*value);
            }
        }
        for (target, source) in self.members.iter_mut().zip(result.members()) {
            for (target, value) in target.local_end_forces.iter_mut().zip(source.local_end_forces) {
                target.minimum = target.minimum.min(value);
                target.maximum = target.maximum.max(value);
            }
            for (target, source) in target.soil_pressure.iter_mut().zip(source.soil_pressure) {
                for (target, value) in target.iter_mut().zip(source) {
                    target.minimum = target.minimum.min(value);
                    target.maximum = target.maximum.max(value);
                }
            }
        }
        for (target, source) in self.shells.iter_mut().zip(result.shells()) {
            for (target, value) in target.membrane_forces.iter_mut().zip(source.membrane_forces) {
                target.minimum = target.minimum.min(value);
                target.maximum = target.maximum.max(value);
            }
            for (target, value) in target.membrane_moments.as_flattened_mut().iter_mut().zip(source.membrane_moments.as_flattened()) {
                target.minimum = target.minimum.min(*value);
                target.maximum = target.maximum.max(*value);
            }
            for (target, value) in target.plate_moments.iter_mut().zip(source.plate_moments) {
                target.minimum = target.minimum.min(value);
                target.maximum = target.maximum.max(value);
            }
            for (target, value) in target.transverse_shear.iter_mut().zip(source.transverse_shear) {
                target.minimum = target.minimum.min(value);
                target.maximum = target.maximum.max(value);
            }
            for (target, value) in target.soil_pressure.iter_mut().zip(source.soil_pressure) {
                target.minimum = target.minimum.min(value);
                target.maximum = target.maximum.max(value);
            }
        }
        Ok(())
    }
}
