// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Removal of the catalogue entries that nothing names; the others keep whoever names them.

use crate::AnalysisModel;
use crate::references::{self, Catalogue};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CleanupOptions {
    pub materials: bool,
    pub sections: bool,
    pub levels: bool,
    pub uniaxial_materials: bool,
    pub stiffness_factors: bool,
    pub stratigraphies: bool,
}

impl CleanupOptions {
    pub fn all() -> Self {
        Self { materials: true, sections: true, levels: true, uniaxial_materials: true, stiffness_factors: true, stratigraphies: true }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CleanupSummary {
    pub materials: usize,
    pub sections: usize,
    pub levels: usize,
    pub uniaxial_materials: usize,
    pub stiffness_factors: usize,
    pub stratigraphies: usize,
}

impl CleanupSummary {
    pub fn total(self) -> usize {
        self.materials + self.sections + self.levels + self.uniaxial_materials + self.stiffness_factors + self.stratigraphies
    }
}

pub fn cleanup_counts(model: &AnalysisModel) -> CleanupSummary {
    let mut model = model.clone();
    let mut count = |catalogue: Catalogue| unused(&mut model, catalogue).len();
    CleanupSummary {
        materials: count(Catalogue::Material),
        sections: count(Catalogue::Section),
        levels: count(Catalogue::Level),
        uniaxial_materials: count(Catalogue::Uniaxial),
        stiffness_factors: count(Catalogue::Stiffness),
        stratigraphies: count(Catalogue::Stratigraphy),
    }
}

pub fn cleanup_model(model: &mut AnalysisModel, options: CleanupOptions) -> CleanupSummary {
    let mut remove = |asked: bool, catalogue: Catalogue| if asked { clean(model, catalogue) } else { 0 };
    CleanupSummary {
        materials: remove(options.materials, Catalogue::Material),
        sections: remove(options.sections, Catalogue::Section),
        levels: remove(options.levels, Catalogue::Level),
        uniaxial_materials: remove(options.uniaxial_materials, Catalogue::Uniaxial),
        stiffness_factors: remove(options.stiffness_factors, Catalogue::Stiffness),
        stratigraphies: remove(options.stratigraphies, Catalogue::Stratigraphy),
    }
}

/// The entries that nothing names. The first of a catalogue is what an element has without a choice, and stays; materials and
/// sections have no such one.
fn unused(model: &mut AnalysisModel, catalogue: Catalogue) -> BTreeSet<usize> {
    let count = match catalogue {
        Catalogue::Material => model.materials.len(),
        Catalogue::Section => model.sections.len(),
        Catalogue::Level => model.levels.len(),
        Catalogue::Uniaxial => model.project.uniaxial_materials.len(),
        Catalogue::Stiffness => model.project.stiffness_factors.len(),
        Catalogue::Stratigraphy => model.project.stratigraphies.len(),
        // A load case without loads is still one of the user: `arrange_load_cases` takes them away.
        Catalogue::Case => 0,
        // No option of the cleaning takes these away.
        Catalogue::Connector | Catalogue::Foundation | Catalogue::Wrapping | Catalogue::WallReinforcement | Catalogue::Infill => 0,
    };
    let first = usize::from(!matches!(catalogue, Catalogue::Material | Catalogue::Section));
    let mut unused: BTreeSet<usize> = (first..count).collect();
    references::of_model(model, &mut |of, index, _| {
        if of == catalogue {
            unused.remove(index);
        }
    });
    if catalogue == Catalogue::Section {
        unused.retain(|index| !model.project.profile_data.get(index).is_some_and(|profile| profile.kept));
    }
    unused
}

fn clean(model: &mut AnalysisModel, catalogue: Catalogue) -> usize {
    let removed = unused(model, catalogue);
    let place = |index: usize| index - removed.range(..index).count();
    references::of_model(model, &mut |of, index, _| {
        if of == catalogue {
            *index = place(*index);
        }
    });
    let project = &mut model.project;
    match catalogue {
        Catalogue::Material => {
            drop_items(&mut model.materials, &removed);
            drop_values(&mut project.material_data, &removed, place);
        }
        Catalogue::Section => {
            drop_items(&mut model.sections, &removed);
            drop_values(&mut project.profile_data, &removed, place);
            drop_values(&mut project.custom_sections, &removed, place);
        }
        Catalogue::Level => drop_items(&mut model.levels, &removed),
        Catalogue::Uniaxial => drop_items(&mut project.uniaxial_materials, &removed),
        Catalogue::Stiffness => drop_items(&mut project.stiffness_factors, &removed),
        Catalogue::Stratigraphy => drop_items(&mut project.stratigraphies, &removed),
        Catalogue::Case | Catalogue::Connector | Catalogue::Foundation => {}
        Catalogue::Wrapping | Catalogue::WallReinforcement | Catalogue::Infill => {}
    }
    removed.len()
}

fn drop_items<T>(items: &mut Vec<T>, removed: &BTreeSet<usize>) {
    let mut index = 0;
    items.retain(|_| {
        index += 1;
        !removed.contains(&(index - 1))
    });
}

fn drop_values<V>(values: &mut BTreeMap<usize, V>, removed: &BTreeSet<usize>, place: impl Fn(usize) -> usize) {
    let kept = std::mem::take(values).into_iter().filter(|(index, _)| !removed.contains(index));
    *values = kept.map(|(index, value)| (place(index), value)).collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LevelData, LinkElement, Material, Section};

    #[test]
    fn counts_include_only_removable_entries() {
        let mut model = AnalysisModel::demo();
        model.materials.push(Material::steel("Unused"));
        model.sections.push(Section::rectangular("Unused", 0.2, 0.2));
        model.levels.push(LevelData { name: "Unused".into(), height: 3.0, rigid_diaphragm: false });
        model.project.uniaxial_materials.push(Default::default());
        model.project.stiffness_factors.push(Default::default());
        model.project.stratigraphies.push(Default::default());
        let counts = cleanup_counts(&model);
        assert_eq!(counts.total(), 6);
        let removed = cleanup_model(&mut model, CleanupOptions::all());
        assert_eq!(removed, counts);
        assert_eq!(cleanup_counts(&model).total(), 0);
        assert_eq!(model.materials.len(), 1);
        assert_eq!(model.sections.len(), 2);
    }

    #[test]
    fn used_entries_are_reindexed_after_removing_previous_unused_entries() {
        let mut model = AnalysisModel::demo();
        model.project.uniaxial_materials.push(Default::default());
        model.links.push(LinkElement { materials: [Some(1); 6], ..Default::default() });
        model.project.stiffness_factors.extend([Default::default(), Default::default()]);
        model.member_stiffness.insert(0, 2);
        model.project.stratigraphies.push(Default::default());
        model.member_stratigraphy.insert(0, 1);
        let removed = cleanup_model(&mut model, CleanupOptions::all());
        assert_eq!(removed.uniaxial_materials, 0);
        assert_eq!(removed.stiffness_factors, 1);
        assert_eq!(removed.stratigraphies, 0);
        assert_eq!(model.links[0].materials, [Some(1); 6]);
        assert_eq!(model.member_stiffness[&0], 1);
        assert_eq!(model.member_stratigraphy[&0], 1);
    }

    #[test]
    fn partial_options_leave_other_catalogs_unchanged() {
        let mut model = AnalysisModel::demo();
        model.materials.push(Material::steel("Unused"));
        model.sections.push(Section::rectangular("Unused", 0.2, 0.2));
        let removed = cleanup_model(&mut model, CleanupOptions { materials: true, ..Default::default() });
        assert_eq!(removed.total(), 1);
        assert_eq!(model.materials.len(), 1);
        assert_eq!(model.sections.len(), 3);
    }
}
