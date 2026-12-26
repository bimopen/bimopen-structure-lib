// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! From the code of practice saved in a project to its module.

use crate::ProjectData;
use bimopen_structure_norm_api::{Answer, NormPlugin, NormRegistry, Refusal};
use std::sync::Arc;

fn module(registry: &NormRegistry, id: &str) -> Answer<Arc<dyn NormPlugin>> {
    registry.get(id).ok_or_else(|| Refusal::not_covered(format!("no module for the code of practice {id} of the project")))
}

impl ProjectData {
    pub fn code_id(&self) -> &str {
        &self.norm_id
    }

    /// The module of the code of the project. One that is not registered is refused by its id, never replaced by another.
    pub fn code(&self, registry: &NormRegistry) -> Answer<Arc<dyn NormPlugin>> {
        module(registry, self.code_id())
    }

    /// The code of the spectra: one of their own, or that of the project.
    pub fn spectrum_code_id(&self) -> &str {
        self.spectrum_norm_id.as_deref().unwrap_or(&self.norm_id)
    }

    /// Refused by its id like `code`.
    pub fn spectrum_code(&self, registry: &NormRegistry) -> Answer<Arc<dyn NormPlugin>> {
        module(registry, self.spectrum_code_id())
    }
}
