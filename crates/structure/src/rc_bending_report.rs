// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bending with axial force of a reinforced-concrete section, as the verification report shows it.

use crate::i18n::tr;
use crate::verification::{push_entry, value};
use crate::wrapping::ConfinedCore;
use crate::{AnalysisError, PolygonRcSection, RcMaterials, VerificationCase, VerificationKind, VerificationLimitState, VerificationReport};
use bimopen_structure_norm_api::NormPlugin;

/// One section of a member and what is needed to check it in bending.
pub(crate) struct BendingSection<'a> {
    pub member: usize,
    pub case: VerificationCase,
    pub limit_state: VerificationLimitState,
    pub station: f64,
    pub section: &'a PolygonRcSection,
    pub materials: &'a RcMaterials,
    /// Of a column with a wrap.
    pub confined: Option<ConfinedCore>,
    /// Of the capacity in bending that counts.
    pub share: f64,
}

impl BendingSection<'_> {
    /// The resistance to a compression and the two moments, in the order the redesign reads its values.
    pub fn check(
        &self,
        report: &mut VerificationReport,
        axial_compression: f64,
        [moment_y, moment_z]: [f64; 2],
        formula: &'static str,
    ) -> Result<(), AnalysisError> {
        let confined = self.confined.filter(|core| core.holds(axial_compression, moment_y, moment_z));
        let mut materials = *self.materials;
        if let Some(core) = confined {
            materials.concrete_design_strength = core.strength;
        }
        let check = crate::check_polygon_rc_biaxial(self.section, &materials, axial_compression, moment_y / self.share, moment_z / self.share)?;
        let mut values = vec![
            value("N [N]", axial_compression),
            value("My [N·m]", moment_y),
            value("N capacità [N]", check.capacity_axial_compression),
            value("My capacità [N·m]", self.share * check.capacity_moment_x),
            value("Armatura longitudinale [m²]", self.section.bars.iter().map(|bar| bar.area).sum()),
            value("Mz [N·m]", moment_z),
            value("Mz capacità [N·m]", self.share * check.capacity_moment_y),
        ];
        values.extend(confined.map(|core| value("Resistenza del nucleo confinato [Pa]", core.strength)));
        push_entry(
            report,
            self.member,
            self.case,
            self.limit_state,
            self.station,
            VerificationKind::RcFlexure,
            check.utilization,
            check.satisfied,
            formula,
            values,
        );
        Ok(())
    }

    /// A compressed column whose moments are under N·e, with the least eccentricity e of the code.
    pub fn least_eccentricity(
        &self,
        report: &mut VerificationReport,
        axial_compression: f64,
        moments: [f64; 2],
        effective_length: f64,
        norm: &dyn NormPlugin,
    ) -> Result<(), AnalysisError> {
        for raised in crate::rc_minimum_eccentricity_moments(axial_compression, moments, effective_length, norm)? {
            if raised != moments {
                self.check(report, axial_compression, raised, tr("N–M con l'eccentricità minima: domanda/capacità"))?;
            }
        }
        Ok(())
    }

    /// The base of a ground-floor column bent by no less than Mc,Rd of the section at its top, one direction of the earthquake
    /// at a time.
    pub fn ground_floor_base(
        &self,
        report: &mut VerificationReport,
        axial_compression: f64,
        moments: [f64; 2],
        top: &PolygonRcSection,
        top_compression: f64,
    ) -> Result<(), AnalysisError> {
        for axis in 0..2 {
            let sign = if moments[axis] < 0.0 { -1.0 } else { 1.0 };
            let towards = if axis == 0 { [0.0, sign] } else { [sign, 0.0] };
            let capacity = crate::rc_moment_capacity(top, self.materials, top_compression, towards)?;
            if self.share * capacity > moments[axis].abs() {
                let mut raised = moments;
                raised[axis] = sign * self.share * capacity;
                self.check(report, axial_compression, raised, tr("Base del pilastro: N–M con Mc,Rd della sommità"))?;
            }
        }
        Ok(())
    }
}
