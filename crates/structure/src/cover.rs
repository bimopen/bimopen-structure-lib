// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::{AnalysisModel, DurabilityData, ProjectData, environment_for_cracking};
use bimopen_structure_norm_api::{Answer, NormPlugin, Refusal};
use serde::{Deserialize, Serialize};

/// By what surrounds the concrete and by how it is cast. Zero means not given: the code of the project proposes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CoverDefaults {
    pub members: f64,
    /// Slabs and walls.
    pub plates: f64,
    /// Footings, and the members and shells that lie on the soil.
    pub ground: f64,
}

impl ProjectData {
    /// The design life given, or that of the code for the kind of construction.
    pub fn design_life(&self, norm: &dyn NormPlugin) -> Answer<f64> {
        if self.nominal_life == 0.0 { norm.nominal_life(self.construction_type) } else { Ok(self.nominal_life) }
    }

    /// The least cover that the project asks for, or the nominal one of the code; `plate` is a slab or a wall.
    pub fn least_cover(&self, concrete_strength: f64, plate: bool, norm: &dyn NormPlugin) -> Answer<f64> {
        match self.durability {
            DurabilityData { minimum_cover: 0.0, .. } => {
                norm.nominal_cover(&environment_for_cracking(&self.durability, norm)?, concrete_strength, plate, self.design_life(norm)?)
            }
            DurabilityData { minimum_cover, .. } => Ok(minimum_cover),
        }
    }
}

impl AnalysisModel {
    /// The cover of a member: its own, that of the project, or the one that the code proposes for its concrete.
    pub fn member_cover(&self, index: usize, norm: &dyn NormPlugin) -> Answer<f64> {
        let CoverDefaults { members, ground, .. } = self.project.cover_defaults;
        let member = self.members.get(index);
        let given = if member.is_some_and(|member| member.foundation.is_some()) { ground } else { members };
        self.cover(self.member_covers.get(&index).copied(), given, false, member.map(|member| member.material), norm)
    }

    /// As `member_cover`.
    pub fn shell_cover(&self, index: usize, norm: &dyn NormPlugin) -> Answer<f64> {
        let CoverDefaults { plates, ground, .. } = self.project.cover_defaults;
        let shell = self.shells.get(index);
        let given = if shell.is_some_and(|shell| shell.foundation.is_some()) { ground } else { plates };
        self.cover(self.shell_covers.get(&index).copied(), given, true, shell.map(|shell| shell.material), norm)
    }

    /// The cover of the footing under a node, as `member_cover`.
    pub fn footing_cover(&self, node: usize, norm: &dyn NormPlugin) -> Answer<f64> {
        let assigned = self.node_foundations.get(&node);
        let own = assigned.map(|footing| footing.cover).filter(|cover| *cover != 0.0);
        let material = assigned.and_then(|footing| self.project.foundation_types.get(footing.foundation)).map(|footing| footing.material);
        self.cover(own, self.project.cover_defaults.ground, false, material, norm)
    }

    fn cover(&self, own: Option<f64>, given: f64, plate: bool, material: Option<usize>, norm: &dyn NormPlugin) -> Answer<f64> {
        if let Some(cover) = own.or((given != 0.0).then_some(given)) {
            return Ok(cover);
        }
        let strength = material.and_then(|material| self.project.material_data.get(&material)).map_or(0.0, |data| data.concrete_strength);
        if strength > 0.0 { self.project.least_cover(strength, plate, norm) } else { Err(Refusal::missing("concrete strength, for the cover")) }
    }
}
