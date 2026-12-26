// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Structural block definitions and geometry instances with remapped references.

use crate::elements::{self, Places};
use crate::rebind::GONE;
use crate::references::{self, Catalogue, Held};
use crate::transform::{give_shape, has_shape, transform_vaults};
use crate::{AnalysisError, AnalysisModel, EntityKind, GeometryTransform, Material, Unplaced, V3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockDefinition {
    pub name: String,
    pub base: V3,
    /// Its elements with all that is on them, and the catalogues they name. The settings of its project stay behind when it is
    /// inserted: an element without data of its own reads the defaults of the project it goes into.
    pub model: AnalysisModel,
}

impl BlockDefinition {
    /// The model as it is, without its own blocks and the results of its checks.
    pub fn new(name: impl Into<String>, base: V3, model: &AnalysisModel) -> Self {
        let mut model = model.clone();
        model.project.blocks.clear();
        model.project.verification_fingerprint = None;
        model.project.verification_summaries.clear();
        Self { name: name.into(), base, model }
    }

    fn valid(&self) -> bool {
        let model = &self.model;
        let project = &model.project;
        let mut named = true;
        // One that lost its entry is refused where it is used, as in any model.
        references::of_model(&mut model.clone(), &mut |catalogue, index, held| {
            named &= held == Held::Born || *index == GONE || *index < entries(model, catalogue);
        });
        let below = |mut keys: Box<dyn Iterator<Item = &usize> + '_>, count: usize| keys.all(|key| *key < count);
        named
            && !model.nodes.is_empty()
            && elements::within(model)
            && model.nodes.iter().all(|node| [node.position.x, node.position.y, node.position.z].into_iter().all(f64::is_finite))
            && model.shells.iter().all(|shell| shell.thickness.is_finite() && shell.thickness > 0.0)
            && below(Box::new(model.exclusive_cases.keys().chain(project.case_limit_states.keys())), model.load_cases.len())
            && below(Box::new(project.material_data.keys()), model.materials.len())
            && below(Box::new(project.member_further_hinges.keys()), model.members.len())
            && below(Box::new(project.profile_data.keys().chain(project.custom_sections.keys())), model.sections.len())
    }
}

/// How many entries a catalogue has.
fn entries(model: &AnalysisModel, catalogue: Catalogue) -> usize {
    let project = &model.project;
    match catalogue {
        Catalogue::Material => model.materials.len(),
        Catalogue::Section => model.sections.len(),
        Catalogue::Level => model.levels.len(),
        Catalogue::Uniaxial => project.uniaxial_materials.len(),
        Catalogue::Stiffness => project.stiffness_factors.len(),
        Catalogue::Stratigraphy => project.stratigraphies.len(),
        Catalogue::Case => model.load_cases.len(),
        Catalogue::Connector => project.connector_types.len(),
        Catalogue::Foundation => project.foundation_types.len(),
        Catalogue::Wrapping => project.wrapping_types.len(),
        Catalogue::WallReinforcement => project.wall_reinforcement_types.len(),
        Catalogue::Infill => project.infill_types.len(),
    }
}

/// An instance put in a model.
#[derive(Clone, Debug, PartialEq)]
pub struct InsertedBlock {
    /// Its place among the instances.
    pub instance: usize,
    /// What the block has and the model could not take.
    pub unplaced: Vec<Unplaced>,
}

/// The instances of a block made again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UpdatedBlocks {
    pub instances: usize,
    /// As in [`InsertedBlock`], each once.
    pub unplaced: Vec<Unplaced>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlockInstance {
    pub block: usize,
    pub origin: V3,
    pub nodes: Vec<usize>,
    pub members: Vec<usize>,
    pub shells: Vec<usize>,
}

fn merge<T>(target: &mut Vec<T>, source: &[T]) -> Vec<usize>
where
    T: Clone + PartialEq,
{
    merge_with(target, &mut (), source, |_, (_, existing), (_, item)| existing == item, |_, _, (_, item)| item.clone())
}

/// As `merge`, for items with data beside them: `same(data, target, source)` compares two items with theirs, and
/// `add(data, targets, source)` gives the item to put after the targets and writes its data.
fn merge_with<T, D>(
    target: &mut Vec<T>,
    data: &mut D,
    source: &[T],
    same: impl Fn(&D, (usize, &T), (usize, &T)) -> bool,
    add: impl Fn(&mut D, &[T], (usize, &T)) -> T,
) -> Vec<usize> {
    let place = |own: (usize, &T)| {
        let found = target.iter().enumerate().position(|existing| same(data, existing, own));
        found.unwrap_or_else(|| {
            let item = add(data, target, own);
            target.push(item);
            target.len() - 1
        })
    };
    source.iter().enumerate().map(place).collect()
}

fn numbered(name: &str, number: usize) -> String {
    format!("{name} ({number})").trim_start().to_string()
}

/// Whether a material is the given one, under its name or under that name with a number.
fn same_material(existing: &Material, given: &Material) -> bool {
    let number = existing.name.strip_prefix(given.name.as_str()).and_then(|rest| rest.trim_start().strip_prefix('(')?.strip_suffix(')')?.parse::<usize>().ok());
    let named = existing.name == given.name || number.is_some_and(|number| existing.name == numbered(&given.name, number));
    named && Material { name: given.name.clone(), ..existing.clone() } == *given
}

/// The material under its name, or with the first free number from 2 on: no two of a model share a name.
pub(crate) fn with_free_name(materials: &[Material], given: &Material) -> Material {
    let free = |name: &String| materials.iter().all(|material| material.name != *name);
    let name = std::iter::once(given.name.clone()).chain((2..).map(|number| numbered(&given.name, number))).find(free);
    Material { name: name.unwrap_or_default(), ..given.clone() }
}

/// The entries of a catalogue that are `used`, joined to those of the model by content, and the place of each.
fn join<T: Clone + PartialEq>(target: &mut Vec<T>, source: &[T], used: &BTreeSet<usize>) -> BTreeMap<usize, usize> {
    let used: Vec<usize> = used.iter().copied().filter(|index| *index < source.len()).collect();
    let items: Vec<T> = used.iter().map(|index| source[*index].clone()).collect();
    used.into_iter().zip(merge(target, &items)).collect()
}

/// Puts a block in the model with its base at `origin`, with all that is on its elements; what the model cannot take is named.
pub fn insert_block(model: &mut AnalysisModel, block: usize, origin: V3) -> Result<InsertedBlock, AnalysisError> {
    let definition = model.project.blocks.get(block).cloned().ok_or(AnalysisError::InvalidReference { entity: EntityKind::Block, index: block })?;
    if ![origin.x, origin.y, origin.z, definition.base.x, definition.base.y, definition.base.z].into_iter().all(f64::is_finite) || !definition.valid() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Block, index: block });
    }
    let base = definition.base;
    let mut source = definition.model;
    let mut unplaced = left_behind(model, &mut source, origin.z - base.z);
    move_by(&mut source, base, origin);
    join_catalogues(model, &mut source, &mut unplaced);
    let after = |held: usize, more: usize| (held..held + more).collect::<Vec<_>>();
    let nodes = after(model.nodes.len(), source.nodes.len());
    let members = after(model.members.len(), source.members.len());
    let shells = after(model.shells.len(), source.shells.len());
    elements::append(model, source);
    model.block_instances.push(BlockInstance { block, origin, nodes, members, shells });
    Ok(InsertedBlock { instance: model.block_instances.len() - 1, unplaced })
}

/// Takes from a block what is of its own project alone, and names it: the elements of the project its members are pieces of,
/// with the places of their sections, its own instances, and the levels that the model has not got at the same height.
fn left_behind(model: &AnalysisModel, source: &mut AnalysisModel, rise: f64) -> Vec<Unplaced> {
    let mut unplaced = Vec::new();
    let mut name = |entity: EntityKind, name: &str, data: &'static str| {
        let lost = Unplaced { entity, name: name.to_string(), data };
        if !unplaced.contains(&lost) {
            unplaced.push(lost);
        }
    };
    for member in &mut source.members {
        if member.source_element.take().is_some_and(|element| source.element_section_offsets.get(&element).is_some_and(|offset| *offset != [0.0; 2])) {
            name(EntityKind::Member, &member.name, "element_section_offsets");
        }
    }
    for index in 0..std::mem::take(&mut source.block_instances).len() {
        name(EntityKind::BlockInstance, &(index + 1).to_string(), "block_instances");
    }
    let levels = &source.levels;
    source.node_levels.retain(|_, held| {
        let Some(level) = levels.get(*held) else { return false };
        let place = model.levels.iter().position(|other| other == level).filter(|_| rise == 0.0);
        match place {
            Some(place) => *held = place,
            None => name(EntityKind::Level, &level.name, "node_levels"),
        }
        place.is_some()
    });
    // The planes are of the project, on no element.
    source.project.frames.clear();
    source.project.work_planes.clear();
    let masters: BTreeSet<usize> = source.project.floors.iter().map(|floor| floor.master).collect();
    source.member_loads.iter_mut().for_each(|load| load.source_floor = load.source_floor.filter(|master| masters.contains(master)));
    unplaced
}

/// Moves the nodes of a block, and what is given by its place in the model.
fn move_by(source: &mut AnalysisModel, base: V3, origin: V3) {
    let delta = origin - base;
    source.nodes.iter_mut().for_each(|node| node.position = node.position - base + origin);
    for zone in source.project.shell_reinforcement.values_mut().flatten() {
        (zone.center_x, zone.center_y) = (zone.center_x + delta.x, zone.center_y + delta.y);
    }
    let all = vec![true; source.members.len()];
    transform_vaults(&mut source.project, &all, GeometryTransform::translation(delta));
}

/// Puts the catalogues of a block in those of the model, by content and without repeating them, and its indexes on them.
fn join_catalogues(model: &mut AnalysisModel, source: &mut AnalysisModel, unplaced: &mut Vec<Unplaced>) {
    use Catalogue::{Case, Connector, Foundation, Infill, Material as Materials, Section as Sections, Stiffness};
    use Catalogue::{Stratigraphy, Uniaxial, WallReinforcement, Wrapping};
    let used = |source: &mut AnalysisModel, wanted: Catalogue| {
        let mut used = BTreeSet::new();
        references::of_model(source, &mut |catalogue, index, held| {
            if catalogue == wanted && held == Held::Set {
                used.insert(*index);
            }
        });
        used
    };
    // A foundation that no node has does not bring its soil.
    let foundations = used(source, Foundation);
    for (_, foundation) in source.project.foundation_types.iter_mut().enumerate().filter(|(index, _)| !foundations.contains(index)) {
        *foundation = Default::default();
    }
    let own = source.clone();
    let material = merge_with(
        &mut model.materials,
        &mut model.project.material_data,
        &own.materials,
        |data, (index, existing), (source, given)| {
            same_material(existing, given) && own.project.material_data.get(&source).is_none_or(|own| data.get(&index) == Some(own))
        },
        |data, materials, (source, given)| {
            data.extend(own.project.material_data.get(&source).map(|own| (materials.len(), *own)));
            with_free_name(materials, given)
        },
    );
    let shape = |source: usize| (own.project.profile_data.get(&source), own.project.custom_sections.get(&source));
    let section = merge_with(
        &mut model.sections,
        &mut model.project,
        &own.sections,
        |project, (index, existing), (source, given)| {
            let (profile, polygon) = shape(source);
            existing == given && ((profile, polygon) == (None, None) || has_shape(project, index, profile, polygon))
        },
        |project, sections, (source, given)| {
            let (profile, polygon) = shape(source);
            give_shape(project, sections.len(), profile.cloned(), polygon.cloned());
            given.clone()
        },
    );
    let cases = model.load_cases.len();
    let case = merge(&mut model.load_cases, &own.load_cases);
    let name = |case: usize| own.load_cases[case].name.clone();
    let mut lose = |case: usize, data: &'static str| unplaced.push(Unplaced { entity: EntityKind::LoadCase, name: name(case), data });
    by_case(&mut model.exclusive_cases, &own.exclusive_cases, &case, cases, |case| lose(case, "exclusive_cases"));
    by_case(&mut model.project.case_limit_states, &own.project.case_limit_states, &case, cases, |case| lose(case, "case_limit_states"));

    let listed = |map: Vec<usize>| map.into_iter().enumerate().collect::<BTreeMap<_, _>>();
    let mut places = vec![(Materials, listed(material)), (Sections, listed(section)), (Case, listed(case))];
    let project = &mut model.project;
    let types = &own.project;
    places.push((Uniaxial, join(&mut project.uniaxial_materials, &types.uniaxial_materials, &used(source, Uniaxial))));
    places.push((Stiffness, join(&mut project.stiffness_factors, &types.stiffness_factors, &used(source, Stiffness))));
    places.push((Stratigraphy, join(&mut project.stratigraphies, &types.stratigraphies, &used(source, Stratigraphy))));
    rename(source, &places, false);
    // These name the entries above, and are compared with the new names.
    let types = source.project.clone();
    let places = [
        (Foundation, join(&mut project.foundation_types, &types.foundation_types, &foundations)),
        (Connector, join(&mut project.connector_types, &types.connector_types, &used(source, Connector))),
        (Wrapping, join(&mut project.wrapping_types, &types.wrapping_types, &used(source, Wrapping))),
        (WallReinforcement, join(&mut project.wall_reinforcement_types, &types.wall_reinforcement_types, &used(source, WallReinforcement))),
        (Infill, join(&mut project.infill_types, &types.infill_types, &used(source, Infill))),
    ];
    rename(source, &places, true);
}

/// The entries of the catalogues under their new places, those of the types when they are `types`; one that lost its entry stays
/// without.
fn rename(source: &mut AnalysisModel, places: &[(Catalogue, BTreeMap<usize, usize>)], types: bool) {
    references::of_model(source, &mut |catalogue, index, _| {
        let of_types = match catalogue {
            Catalogue::Material | Catalogue::Section | Catalogue::Case | Catalogue::Uniaxial | Catalogue::Stiffness | Catalogue::Stratigraphy => false,
            Catalogue::Foundation | Catalogue::Connector | Catalogue::Wrapping | Catalogue::WallReinforcement | Catalogue::Infill => true,
            // Put in their place with the nodes.
            Catalogue::Level => return,
        };
        if of_types == types {
            let place = places.iter().find(|(of, _)| *of == catalogue).and_then(|(_, places)| places.get(index));
            *index = place.copied().unwrap_or(GONE);
        }
    });
}

/// What a block tells of its load cases: a case that was already in the model keeps what it had, and one that differs is named.
fn by_case<V: Clone + PartialEq>(target: &mut BTreeMap<usize, V>, own: &BTreeMap<usize, V>, places: &[usize], held: usize, mut lose: impl FnMut(usize)) {
    for (case, value) in own {
        let place = places[*case];
        if place >= held && !target.contains_key(&place) {
            target.insert(place, value.clone());
        } else if target.get(&place) != Some(value) {
            lose(*case);
        }
    }
}

pub(crate) fn exclusion_map(length: usize, removed: &[usize]) -> Vec<Option<usize>> {
    let mut map = Vec::with_capacity(length);
    let mut next = 0;
    for index in 0..length {
        if removed.contains(&index) {
            map.push(None);
        } else {
            map.push(Some(next));
            next += 1;
        }
    }
    map
}

fn remove_mapped<T>(items: &mut Vec<T>, map: &[Option<usize>]) {
    *items = std::mem::take(items).into_iter().enumerate().filter_map(|(index, item)| map[index].map(|_| item)).collect();
}

pub fn delete_block_instance(model: &mut AnalysisModel, instance: usize) -> Result<(), AnalysisError> {
    let data = model.block_instances.get(instance).cloned().ok_or(AnalysisError::InvalidReference { entity: EntityKind::BlockInstance, index: instance })?;
    if data.nodes.iter().any(|index| *index >= model.nodes.len())
        || data.members.iter().any(|index| *index >= model.members.len())
        || data.shells.iter().any(|index| *index >= model.shells.len())
    {
        return Err(AnalysisError::InvalidReference { entity: EntityKind::BlockInstance, index: instance });
    }
    let nodes = exclusion_map(model.nodes.len(), &data.nodes);
    let members = exclusion_map(model.members.len(), &data.members);
    let shells = exclusion_map(model.shells.len(), &data.shells);
    let external_member =
        model.members.iter().enumerate().any(|(index, member)| members[index].is_some() && (nodes[member.start].is_none() || nodes[member.end].is_none()));
    let external_shell = model.shells.iter().enumerate().any(|(index, shell)| shells[index].is_some() && shell.nodes.iter().any(|node| nodes[*node].is_none()));
    if external_member || external_shell {
        return Err(AnalysisError::InvalidReference { entity: EntityKind::BlockInstance, index: instance });
    }
    model.block_instances.remove(instance);
    // A group, a stair or a truss of these elements alone goes with them.
    let gone = |lists: [(&[usize], &[Option<usize>]); 3]| {
        let mut held = lists.iter().flat_map(|(list, map)| list.iter().map(|index| map.get(*index).copied().flatten())).peekable();
        held.peek().is_some() && held.all(|place| place.is_none())
    };
    let project = &mut model.project;
    project.groups.retain(|group| !gone([(&[], &nodes), (&group.members, &members), (&group.shells, &shells)]));
    project.stairs.retain(|stair| !gone([(&stair.nodes, &nodes), (&stair.members, &members), (&stair.shells, &shells)]));
    project.trusses.retain(|truss| !gone([(&truss.nodes, &nodes), (&truss.members, &members), (&[], &shells)]));
    renumber(model, nodes, &members, shells);
    Ok(())
}

/// Takes away the elements without a place in the maps, with what is theirs, and renumbers all that names the others. No member
/// or shell that stays may have a node that goes.
pub(crate) fn renumber(model: &mut AnalysisModel, nodes: Vec<Option<usize>>, members: &[Option<usize>], shells: Vec<Option<usize>>) {
    let mut places = Places::of(model, nodes, members, shells);
    elements::carry(model, &mut places);
    remove_mapped(&mut model.members, members);
    remove_mapped(&mut model.shells, &places.shells);
    elements::on_nodes(model, |node| places.nodes[node].expect("no node of what stays goes"));
    remove_mapped(&mut model.nodes, &places.nodes);
}

pub fn explode_block_instance(model: &mut AnalysisModel, instance: usize) -> Result<(), AnalysisError> {
    if instance >= model.block_instances.len() {
        return Err(AnalysisError::InvalidReference { entity: EntityKind::BlockInstance, index: instance });
    }
    model.block_instances.remove(instance);
    Ok(())
}

/// Makes the instances of a block again from its definition: what was put on their elements since goes with them.
pub fn update_block_instances(model: &mut AnalysisModel, block: usize) -> Result<UpdatedBlocks, AnalysisError> {
    if block >= model.project.blocks.len() {
        return Err(AnalysisError::InvalidReference { entity: EntityKind::Block, index: block });
    }
    let origins: Vec<V3> = model.block_instances.iter().filter(|instance| instance.block == block).map(|instance| instance.origin).collect();
    let mut updated = UpdatedBlocks { instances: origins.len(), ..Default::default() };
    for origin in &origins {
        let instance = model.block_instances.iter().position(|instance| instance.block == block).expect("target instance");
        delete_block_instance(model, instance)?;
        for lost in insert_block(model, block, *origin)?.unplaced {
            if !updated.unplaced.contains(&lost) {
                updated.unplaced.push(lost);
            }
        }
    }
    Ok(updated)
}

pub fn delete_block_definition(model: &mut AnalysisModel, block: usize) -> Result<(), AnalysisError> {
    if block >= model.project.blocks.len() {
        return Err(AnalysisError::InvalidReference { entity: EntityKind::Block, index: block });
    }
    if model.block_instances.iter().any(|instance| instance.block == block) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Block, index: block });
    }
    model.project.blocks.remove(block);
    for instance in &mut model.block_instances {
        if instance.block > block {
            instance.block -= 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MemberLoad, solve};

    fn definition(model: &AnalysisModel, name: &str) -> BlockDefinition {
        BlockDefinition::new(name, model.nodes[0].position, model)
    }

    #[test]
    fn insertion_clones_real_geometry_loads_and_solvable_references() {
        let mut original = AnalysisModel::demo();
        original.member_loads.push(MemberLoad { case: 0, member: 0, source_floor: Some(0), ..Default::default() });
        original.member_point_loads.push(crate::MemberPointLoad { case: 0, member: 0, station: 1.0, ..Default::default() });
        let mut model = original.clone();
        model.project.blocks.push(definition(&original, "Telaio"));
        insert_block(&mut model, 0, V3::new(10.0, 0.0, 0.0)).expect("insert block");
        insert_block(&mut model, 0, V3::new(20.0, 0.0, 0.0)).expect("insert second block");
        assert_eq!(model.nodes.len(), original.nodes.len() * 3);
        assert_eq!(model.members.len(), original.members.len() * 3);
        assert_eq!(model.member_loads.len(), original.member_loads.len() * 3);
        assert_eq!(model.member_point_loads.len(), original.member_point_loads.len() * 3);
        assert!(model.member_loads.iter().skip(original.member_loads.len()).all(|load| load.source_floor.is_none()));
        assert_eq!(model.block_instances.len(), 2);
        assert_eq!(model.nodes[original.nodes.len()].position.x, original.nodes[0].position.x + 10.0);
        let results = solve(&model, &Default::default()).expect("all instances are solvable");
        assert_eq!(results.members.len(), model.members.len());
    }

    #[test]
    fn invalid_definition_is_rejected_without_partial_changes() {
        let mut model = AnalysisModel::demo();
        let original = model.clone();
        let mut definition = definition(&original, "Corrotto");
        definition.model.member_loads.push(MemberLoad { case: 0, member: usize::MAX, ..Default::default() });
        model.project.blocks.push(definition);
        assert!(insert_block(&mut model, 0, V3::ZERO).is_err());
        assert_eq!(model.nodes, original.nodes);
        assert_eq!(model.members, original.members);
        assert!(model.block_instances.is_empty());
    }

    #[test]
    fn update_delete_explode_and_definition_guards_preserve_the_model() {
        let mut model = AnalysisModel::demo();
        let original = model.clone();
        model.project.blocks.push(definition(&original, "Telaio"));
        insert_block(&mut model, 0, V3::new(10.0, 0.0, 0.0)).expect("first");
        insert_block(&mut model, 0, V3::new(20.0, 0.0, 0.0)).expect("second");
        model.project.blocks[0].model.members[0].name = "Aggiornata".into();
        assert_eq!(update_block_instances(&mut model, 0).expect("update").instances, 2);
        assert_eq!(model.members[original.members.len()].name, "Aggiornata");
        assert_eq!(model.members[original.members.len() * 2].name, "Aggiornata");
        delete_block_instance(&mut model, 0).expect("delete first instance");
        assert_eq!(model.nodes.len(), original.nodes.len() * 2);
        assert_eq!(model.block_instances.len(), 1);
        assert_eq!(model.block_instances[0].nodes[0], original.nodes.len());
        assert!(solve(&model, &Default::default()).is_ok());
        assert!(delete_block_definition(&mut model, 0).is_err());
        explode_block_instance(&mut model, 0).expect("explode");
        assert!(model.block_instances.is_empty());
        assert_eq!(model.members.len(), original.members.len() * 2);
        delete_block_definition(&mut model, 0).expect("unused definition");
        assert!(model.project.blocks.is_empty());
    }

    #[test]
    fn deleting_an_instance_renumbers_what_names_the_elements_after_it() {
        let mut model = AnalysisModel::demo();
        model.shells.push(crate::Shell { name: "S".into(), nodes: vec![4, 5, 6, 7], material: 0, thickness: 0.2, foundation: None });
        let [nodes, members, shells] = [model.nodes.len(), model.members.len(), model.shells.len()];
        model.project.blocks.push(definition(&model, "Frame"));
        insert_block(&mut model, 0, V3::new(10.0, 0.0, 0.0)).expect("first");
        insert_block(&mut model, 0, V3::new(20.0, 0.0, 0.0)).expect("second");
        // For each copy of the frame, the original first: its first node, member and shell.
        let [node, member, shell] = [nodes, members, shells].map(|count| [0, count, 2 * count]);
        let project = &mut model.project;
        let zone = |shell| crate::ShellReinforcementZone {
            shell,
            center_x: 0.0,
            center_y: 0.0,
            width: 1.0,
            height: 1.0,
            diameter: 0.01,
            spacing: [0.2; 2],
            anchorage: 0.4,
            face: None,
            column: None,
        };
        let summary = |member| crate::VerificationElementSummary { member, name: String::new(), utilization: None, satisfied: None, governing: None };
        let group = |name: &str, members: Vec<usize>, shells: Vec<usize>| crate::ElementGroup { name: name.into(), members, shells, ..Default::default() };
        project.groups = vec![group("Members", member.to_vec(), Vec::new()), group("Shells", Vec::new(), shell.to_vec())];
        project.member_ribs = member.map(|index| (index, crate::RibModel::default())).into();
        project.shell_reinforcement = shell.map(|shell| (shell, vec![zone(shell)])).into();
        project.snow_roof_assignments = shell.map(|index| (index, Default::default())).into();
        project.wind_assignments = shell.map(|index| (index, Default::default())).into();
        project.local_mechanisms = shell.map(|shell| crate::LocalMechanismData { shell, ..Default::default() }).into();
        project.verification_summaries = member.map(summary).into();
        project.unchecked_works = vec![crate::UncheckedWork { members: vec![member[1]], ..Default::default() }];
        project.frame_pushover.control_node = node[2];
        project.cyclic_links.control_node = node[1];
        model.member_loads = node.map(|master| MemberLoad { source_floor: Some(master), ..Default::default() }).into();

        delete_block_instance(&mut model, 0).expect("delete");
        let project = &model.project;
        assert_eq!(project.groups[0].members, [0, members]);
        assert_eq!(project.groups[1].shells, [0, shells]);
        assert_eq!(project.member_ribs.keys().copied().collect::<Vec<_>>(), [0, members]);
        assert_eq!(project.shell_reinforcement.iter().map(|(shell, zones)| [*shell, zones[0].shell]).collect::<Vec<_>>(), [[0; 2], [shells; 2]]);
        assert_eq!(project.snow_roof_assignments.keys().copied().collect::<Vec<_>>(), [0, shells]);
        assert_eq!(project.wind_assignments.keys().copied().collect::<Vec<_>>(), [0, shells]);
        assert_eq!(project.local_mechanisms.iter().map(|data| data.shell).collect::<Vec<_>>(), [0, shells]);
        assert_eq!(project.verification_summaries.iter().map(|data| data.member).collect::<Vec<_>>(), [0, members]);
        assert!(project.unchecked_works.is_empty());
        assert_eq!(project.frame_pushover.control_node, nodes);
        // The analysis whose node is gone is refused, not run on another one.
        assert!(project.cyclic_links.control_node >= model.nodes.len());
        assert_eq!(model.member_loads.iter().map(|load| load.source_floor).collect::<Vec<_>>(), [Some(0), None, Some(nodes)]);
    }
}
