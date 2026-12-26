// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Calculation data carried over to a model derived again from the project: each goes to the element with the same
//! identity, and what finds none is named.
//!
//! Members are the pieces of a project element, or have no element and lie between the same nodes; nodes are known by their
//! position, shells by their nodes, materials, sections and levels by their name.

use std::collections::{BTreeMap, BTreeSet};

use crate::block::with_free_name;
use crate::cut::{self, Piece, Span, TOLERANCE};
use crate::elements::{self, Moves};
use crate::i18n::trf;
use crate::references::{self, Assigned, Catalogue, Held};
use crate::transform::has_shape;
use crate::{
    AnalysisModel, BlockInstance, CustomSectionData, EntityKind, LinkElement, Material, MaterialData, Member, MemberLoad, MemberReinforcementData,
    PlasticHingeData, ProfileData, ProjectData, RibModel, Section, Support, V3,
};

/// In place of the index of what is no longer there: whoever reads it finds an invalid reference.
pub(crate) const GONE: usize = usize::MAX;

/// Data whose element or load case is no longer there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unplaced {
    pub entity: EntityKind,
    pub name: String,
    /// The field that holds them.
    pub data: &'static str,
}

/// A freshly derived model with the stored calculation data carried over.
#[derive(Clone, Debug, PartialEq)]
pub struct Rebound {
    pub model: AnalysisModel,
    /// Loads and settlements whose member, node or shell is no longer in the project.
    pub dropped_loads: usize,
    /// Stiffness factors and stratigraphies whose member is no longer in the project.
    pub dropped_assignments: usize,
    /// Names shared by materials that differ, with stored values that no fresh one has: the fresh values stay.
    pub homonyms: Vec<String>,
    /// The elements of all that was dropped, these and the rest.
    pub unplaced: Vec<Unplaced>,
    /// Members whose data go past the end they had, with the values of that end: their element has grown.
    pub adapted: Vec<Unplaced>,
}

impl Rebound {
    /// What was not carried over for want of one material of each name.
    pub fn homonyms_message(&self) -> Option<String> {
        let names = self.homonyms.join(", ");
        (!names.is_empty()).then(|| trf("Materiali diversi con lo stesso nome, valori salvati non riportati: {names}", &[("names", &names)]))
    }

    /// What was not carried over: its element is gone, or can no longer have it.
    pub fn unplaced_message(&self) -> Option<String> {
        let names = listed_names(&self.unplaced);
        (!names.is_empty()).then(|| trf("Dati salvati non riportati, elementi cambiati o non più nel progetto: {names}", &[("names", &names)]))
    }

    /// What now covers a stretch that it did not have.
    pub fn adapted_message(&self) -> Option<String> {
        let names = listed_names(&self.adapted);
        (!names.is_empty()).then(|| trf("Elementi allungati, dati estesi con i valori dell'estremo più vicino: {names}", &[("names", &names)]))
    }
}

/// Each element once.
fn listed_names(data: &[Unplaced]) -> String {
    let mut names: Vec<String> = Vec::new();
    for item in data {
        let name = format!("{} {}", item.entity.label(), item.name);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.join(", ")
}

/// Carries the stored calculation data over to a model freshly derived from the project.
///
/// Geometry, levels, sections and members come from `fresh`, with the mechanical values of the materials, the shapes and the
/// shear areas of the sections from `stored`. Load cases, combinations, settings, catalogues and loads come from `stored`.
/// Restraints, links and what is assigned to an element come from `stored` where it has them, else from `fresh`. Where an
/// element is cut or trimmed otherwise its loads, bars, ribs and hinges stay where they are along it, and a stretch it did
/// not have takes what is at the nearest end; a uniform change of temperature or a strain is repeated on each piece.
pub fn rebind(stored: &AnalysisModel, fresh: &AnalysisModel) -> Rebound {
    let mut carrier = Carrier::new(stored, fresh);
    let mut carried = carrier.renamed();
    elements::carry(&mut carried, &mut carrier);
    let project = carrier.project(std::mem::take(&mut carried.project));
    carrier.model(carried, project)
}

struct Carrier<'a> {
    stored: &'a AnalysisModel,
    fresh: &'a AnalysisModel,
    nodes: BTreeMap<usize, usize>,
    shells: BTreeMap<usize, usize>,
    members: Members,
    material_of: BTreeMap<usize, usize>,
    section_of: BTreeMap<usize, usize>,
    /// Those of the new model: the fresh ones and, after them, the stored ones that only a catalogue names.
    materials: Vec<Material>,
    material_data: BTreeMap<usize, MaterialData>,
    sections: Vec<Section>,
    profiles: BTreeMap<usize, ProfileData>,
    polygons: BTreeMap<usize, CustomSectionData>,
    homonyms: Vec<String>,
    unplaced: Vec<Unplaced>,
    adapted: Vec<Unplaced>,
    loads: usize,
    assignments: usize,
}

impl<'a> Carrier<'a> {
    fn new(stored: &'a AnalysisModel, fresh: &'a AnalysisModel) -> Self {
        let nodes = node_map(stored, fresh);
        let mut carrier = Self {
            stored,
            fresh,
            shells: shell_map(stored, fresh, &nodes),
            members: Members::new(stored, fresh, &nodes),
            nodes,
            material_of: BTreeMap::new(),
            section_of: BTreeMap::new(),
            materials: fresh.materials.clone(),
            material_data: fresh.project.material_data.clone(),
            sections: fresh.sections.clone(),
            profiles: fresh.project.profile_data.clone(),
            polygons: fresh.project.custom_sections.clone(),
            homonyms: Vec::new(),
            unplaced: Vec::new(),
            adapted: Vec::new(),
            loads: 0,
            assignments: 0,
        };
        carrier.pair_materials();
        carrier.pair_sections();
        carrier
    }

    /// By name; of different ones with one name only equal ones match.
    fn pair_materials(&mut self) {
        let (stored, fresh) = (self.stored, self.fresh);
        let values = |model: &AnalysisModel, index: usize| (model.materials[index].clone(), model.project.material_data.get(&index).copied());
        let one = |model: &AnalysisModel, indices: &[usize]| indices.iter().all(|index| values(model, *index) == values(model, indices[0]));
        let fresh_names = names(&fresh.materials, |material| &material.name);
        for (name, old) in names(&stored.materials, |material| &material.name) {
            let Some(new) = fresh_names.get(name) else { continue };
            if one(stored, &old) && one(fresh, new) {
                self.material_of.extend(old.iter().map(|old| (*old, new[0])));
                for new in new {
                    self.materials[*new] = stored.materials[old[0]].clone();
                    self.material_data.extend(stored.project.material_data.get(&old[0]).map(|data| (*new, *data)));
                }
                continue;
            }
            for index in &old {
                match new.iter().find(|new| values(stored, *index) == values(fresh, **new)) {
                    Some(new) => {
                        self.material_of.insert(*index, *new);
                    }
                    None if self.homonyms.iter().any(|homonym| homonym == name) => {}
                    None => self.homonyms.push(name.to_string()),
                }
            }
        }
    }

    /// By name and numbers, or by a name that is of one section alone. The stored shape and shear areas go to a section with
    /// the same numbers; to one that has changed they no longer belong.
    fn pair_sections(&mut self) {
        let (stored, fresh) = (self.stored, self.fresh);
        let bare = |section: &Section| Section { shear_areas: None, ..section.clone() };
        let shape = |model: &'a AnalysisModel, index: usize| (model.project.profile_data.get(&index), model.project.custom_sections.get(&index));
        let alike = |model: &'a AnalysisModel, one: usize, other: usize| {
            let (profile, polygon) = shape(model, other);
            has_shape(&model.project, one, profile, polygon) && model.sections[one].shear_areas == model.sections[other].shear_areas
        };
        let equal = |model: &AnalysisModel, section: &Section| -> Vec<usize> {
            (0..model.sections.len()).filter(|index| bare(&model.sections[*index]) == bare(section)).collect()
        };
        let by_name = name_map(&names(&stored.sections, |section| &section.name), &names(&fresh.sections, |section| &section.name));
        for (old, section) in stored.sections.iter().enumerate() {
            let (new, rivals) = (equal(fresh, section), equal(stored, section));
            let (profile, polygon) = shape(stored, old);
            let exact = new.iter().copied().find(|new| has_shape(&fresh.project, *new, profile, polygon));
            let mut place = exact;
            if let Some(first) = new.first() {
                if rivals.iter().all(|rival| alike(stored, *rival, old)) && new.iter().all(|new| alike(fresh, *new, *first)) {
                    place = exact.or(Some(*first));
                    for new in &new {
                        if (profile, polygon) != (None, None) {
                            self.profiles.remove(new);
                            self.polygons.remove(new);
                        }
                        self.profiles.extend(profile.map(|profile| (*new, profile.clone())));
                        self.polygons.extend(polygon.map(|polygon| (*new, polygon.clone())));
                        self.sections[*new].shear_areas = section.shear_areas.or(self.sections[*new].shear_areas);
                    }
                } else if let Some(exact) = exact {
                    self.sections[exact].shear_areas = section.shear_areas.or(self.sections[exact].shear_areas);
                }
            } else if let Some(new) = by_name.get(&old) {
                place = Some(*new);
                let drawn = shape(fresh, *new) != (None, None);
                for (data, lost) in [
                    ("profile_data", profile.is_some() && !drawn),
                    ("custom_sections", polygon.is_some() && !drawn),
                    ("shear_areas", section.shear_areas.is_some() && fresh.sections[*new].shear_areas.is_none()),
                ] {
                    if lost {
                        self.lose(EntityKind::Section, old, data);
                    }
                }
            }
            self.section_of.extend(place.map(|new| (old, new)));
        }
    }

    /// The new index of a material that a catalogue names; one that the project has no more comes along, unless the entry
    /// has never been touched nor `used`.
    fn material(&mut self, old: usize, used: bool) -> usize {
        if let Some(new) = self.material_of.get(&old) {
            return *new;
        }
        if !used {
            return old;
        }
        let Some(material) = self.stored.materials.get(old) else { return GONE };
        let new = self.materials.len();
        self.materials.push(with_free_name(&self.materials, material));
        self.material_data.extend(self.stored.project.material_data.get(&old).map(|data| (new, *data)));
        self.material_of.insert(old, new);
        new
    }

    /// As `material`, for a section.
    fn section(&mut self, old: usize, used: bool) -> usize {
        if let Some(new) = self.section_of.get(&old) {
            return *new;
        }
        if !used {
            return old;
        }
        let Some(section) = self.stored.sections.get(old) else { return GONE };
        let new = self.sections.len();
        self.sections.push(section.clone());
        self.profiles.extend(self.stored.project.profile_data.get(&old).map(|profile| (new, profile.clone())));
        self.polygons.extend(self.stored.project.custom_sections.get(&old).map(|polygon| (new, polygon.clone())));
        self.section_of.insert(old, new);
        new
    }

    fn named(&self, entity: EntityKind, old: usize, data: &'static str) -> Unplaced {
        let stored = self.stored;
        let name = match entity {
            EntityKind::Node => stored.nodes.get(old).map(|node| &node.name),
            EntityKind::Member => stored.members.get(old).map(|member| &member.name),
            EntityKind::Shell => stored.shells.get(old).map(|shell| &shell.name),
            EntityKind::Material => stored.materials.get(old).map(|material| &material.name),
            EntityKind::Section => stored.sections.get(old).map(|section| &section.name),
            EntityKind::Level => stored.levels.get(old).map(|level| &level.name),
            _ => None,
        };
        let name = name.filter(|name| !name.is_empty()).cloned().unwrap_or_else(|| old.saturating_add(1).to_string());
        Unplaced { entity, name, data }
    }

    /// The members of `given` that a piece longer than they were takes the data of.
    fn name_adapted(&mut self, given: &BTreeSet<usize>, data: &'static str) {
        let grown = |span: &Span| span.here[0] < span.old[0] - TOLERANCE || span.here[1] > span.old[1] + TOLERANCE;
        let parts = self.members.sources.values().flat_map(|source| &source.parts);
        let olds: BTreeSet<usize> = parts.filter(|(old, span)| given.contains(old) && grown(span)).map(|(old, _)| *old).collect();
        for old in olds {
            self.adapted.push(self.named(EntityKind::Member, old, data));
        }
    }

    fn name_unplaced(&mut self, entity: EntityKind, old: usize, data: &'static str) {
        let lost = self.named(entity, old, data);
        if !self.unplaced.contains(&lost) {
            self.unplaced.push(lost);
        }
    }

    /// The stored model with the materials and the sections of the new one.
    fn renamed(&mut self) -> AnalysisModel {
        let mut model = self.stored.clone();
        // The levels are the fresh ones.
        model.node_levels.clear();
        references::of_project(&mut model.project, &Assigned::of(self.stored), &mut |catalogue, index, held| match catalogue {
            Catalogue::Material => *index = self.material(*index, held == Held::Set),
            Catalogue::Section => *index = self.section(*index, held == Held::Set),
            // The load cases and the other catalogues are the stored ones.
            _ => {}
        });
        model
    }

    /// The carried project with what the fresh one has of its own. The fields are all named: a new one does not compile until it
    /// has its line here, with `_` when a fresh model never has it; those of the catalogues are in `references`.
    fn project(&mut self, mut project: ProjectData) -> ProjectData {
        let fresh = &self.fresh.project;
        let ProjectData {
            norm_id: _,
            seismic: _,
            usage: _,
            ductility: _,
            existing_building: _,
            p_delta: _,
            frame_pushover: _,
            nonlinear_links: _,
            cyclic_links: _,
            nonlinear_foundations: _,
            non_dissipative: _,
            construction_type: _,
            nominal_life: _,
            q_from_code: _,
            qx: _,
            qy: _,
            qz: _,
            behaviour: _,
            isolated: _,
            regular_elevation: _,
            regular_plan: _,
            spectrum_norm_id: _,
            structural_behaviour: _,
            site_hazards: _,
            seismic_analysis: _,
            soil_category: _,
            topographic_category: _,
            topographic_factor: _,
            geometric_seismic_multiplier: _,
            spectrum: _,
            time_history: _,
            nonlinear_time_history: _,
            timber_service_class: _,
            timber_load_duration: _,
            fundamental_period: _,
            characteristic_period: _,
            // Load cases and combinations are the stored ones.
            case_limit_states: _,
            combination_limit_states: _,
            // With the materials, at the end.
            material_data: _,
            rebar_layers: _,
            shear_reinforcement: _,
            shell_reinforcement,
            shell_base_reinforcement,
            shell_service: _,
            shell_wall_base_reinforcement,
            cover_defaults: _,
            durability: _,
            stiffness_factors: _,
            stratigraphies: _,
            uniaxial_materials,
            snow: _,
            snow_case: _,
            snow_roof_assignments,
            wind: _,
            wind_case: _,
            wind_assignments,
            // With the sections, at the end.
            profile_data: _,
            infill_types: _,
            local_mechanisms: _,
            global_stability: _,
            connector_types: _,
            foundation_types: _,
            // Blocks have materials, sections and elements of their own.
            blocks: _,
            verification_fingerprint: _,
            verification_summaries: _,
            groups: _,
            frames: _,
            work_planes: _,
            // With the sections, at the end.
            custom_sections: _,
            member_ribs,
            member_plastic_hinges,
            member_further_hinges,
            member_section_hinges,
            masonry_piers_left_out: _,
            masonry_capacity_design: _,
            member_wrappings,
            member_wall_reinforcements,
            shell_wall_reinforcements,
            unchecked_works,
            shell_masonry_states,
            secondary_shells,
            shell_masonry_spandrels,
            stairs: _,
            trusses: _,
            floors: _,
            wrapping_types,
            wall_reinforcement_types,
        } = &mut project;

        keep(shell_reinforcement, &fresh.shell_reinforcement);
        keep(shell_base_reinforcement, &fresh.shell_base_reinforcement);
        keep(shell_wall_base_reinforcement, &fresh.shell_wall_base_reinforcement);
        keep(snow_roof_assignments, &fresh.snow_roof_assignments);
        keep(wind_assignments, &fresh.wind_assignments);
        keep(member_ribs, &fresh.member_ribs);

        let laws =
            |hinge: &PlasticHingeData, laws: &mut Vec<_>| PlasticHingeData { material: entry(laws, &fresh.uniaxial_materials, hinge.material), ..*hinge };
        let with_own: Vec<usize> = member_plastic_hinges.keys().chain(member_further_hinges.keys()).copied().collect();
        for (member, hinge) in fresh.member_plastic_hinges.iter().filter(|(member, _)| !with_own.contains(member)) {
            member_plastic_hinges.insert(*member, laws(hinge, uniaxial_materials));
        }
        for (member, hinges) in fresh.member_further_hinges.iter().filter(|(member, _)| !with_own.contains(member)) {
            member_further_hinges.insert(*member, hinges.iter().map(|hinge| laws(hinge, uniaxial_materials)).collect());
        }
        keep(member_section_hinges, &fresh.member_section_hinges);

        choose(member_wrappings, &fresh.member_wrappings, wrapping_types, &fresh.wrapping_types);
        choose(member_wall_reinforcements, &fresh.member_wall_reinforcements, wall_reinforcement_types, &fresh.wall_reinforcement_types);
        choose(shell_wall_reinforcements, &fresh.shell_wall_reinforcements, wall_reinforcement_types, &fresh.wall_reinforcement_types);
        keep(shell_masonry_states, &fresh.shell_masonry_states);
        secondary_shells.extend(fresh.secondary_shells.iter().copied());
        keep(shell_masonry_spandrels, &fresh.shell_masonry_spandrels);
        fresh.unchecked_works.iter().for_each(|work| crate::unread_reinforcement::add(unchecked_works, work.clone()));
        project
    }

    /// The fresh model with the rest of the stored one. The fields are all named, as those of the project.
    fn model(mut self, carried: AnalysisModel, mut project: ProjectData) -> Rebound {
        use EntityKind::Node;
        let (stored, fresh) = (self.stored, self.fresh);
        let mut model = fresh.clone();
        let AnalysisModel {
            name: _,
            project: _,
            nodes: _,
            materials: _,
            sections: _,
            members: _,
            load_cases,
            exclusive_cases,
            combinations,
            node_loads,
            support_settlements,
            member_loads,
            member_point_loads,
            thermal_loads,
            prestrain_loads,
            rigid_links,
            links,
            connections,
            force_joints,
            shells: _,
            block_instances,
            surface_loads,
            shell_thermal_loads,
            shell_edge_loads,
            shell_supports,
            levels: _,
            // The levels are the fresh ones.
            node_levels: _,
            member_stiffness,
            member_stratigraphy,
            node_foundations,
            foundation_reinforcement,
            node_reinforcement,
            member_covers,
            // By element of the project.
            element_section_offsets: _,
            member_reinforcement,
            member_verification,
            shell_covers,
        } = carried;

        model.load_cases = load_cases;
        model.exclusive_cases = exclusive_cases;
        model.combinations = combinations;
        for (old, from) in stored.nodes.iter().enumerate() {
            match self.nodes.get(&old) {
                Some(new) => {
                    let to = &mut model.nodes[*new];
                    (to.support, to.springs, to.mass) = (from.support, from.springs, from.mass);
                }
                None if (from.support, from.springs, from.mass) == (Support::FREE, [0.0; 6], [0.0; 6]) => {}
                None => self.lose(Node, old, "nodes"),
            }
        }

        model.node_loads = node_loads;
        model.support_settlements = support_settlements;
        model.member_loads = member_loads;
        model.member_point_loads = member_point_loads;
        model.thermal_loads = thermal_loads;
        model.prestrain_loads = prestrain_loads;
        model.surface_loads = surface_loads;
        model.shell_thermal_loads = shell_thermal_loads;
        model.shell_edge_loads = shell_edge_loads;
        let mut supports = shell_supports;
        let held: Vec<usize> = supports.iter().map(|support| support.shell).collect();
        supports.extend(fresh.shell_supports.iter().filter(|support| !held.contains(&support.shell)));
        model.shell_supports = supports;

        // A body follows one master: where the project now ties the node otherwise, the project holds.
        for link in rigid_links {
            match model.rigid_links.iter().find(|other| other.slave == link.slave) {
                Some(other) if *other == link => {}
                Some(_) => {
                    let old = self.nodes.iter().find(|(_, new)| **new == link.slave).map_or(link.slave, |(old, _)| *old);
                    self.lose(Node, old, "rigid_links");
                }
                None => model.rigid_links.push(link),
            }
        }
        let mut carried: Vec<LinkElement> = links;
        let own = carried.len();
        for link in &fresh.links {
            if !carried[..own].iter().any(|other| (other.start, other.end) == (link.start, link.end)) {
                let materials = link.materials.map(|law| law.map(|law| entry(&mut project.uniaxial_materials, &fresh.project.uniaxial_materials, law)));
                carried.push(LinkElement { materials, ..link.clone() });
            }
        }
        model.links = carried;
        let mut joined: Vec<crate::ConnectionElement> = connections;
        let own = joined.len();
        for connection in &fresh.connections {
            if !joined[..own].iter().any(|other| (other.start, other.end) == (connection.start, connection.end)) {
                let connector = entry(&mut project.connector_types, &fresh.project.connector_types, connection.connector);
                joined.push(crate::ConnectionElement { connector, ..connection.clone() });
            }
        }
        model.connections = joined;
        let mut joints: Vec<crate::ForceJointData> = force_joints;
        joints.iter_mut().for_each(|joint| joint.plate_material = self.material(joint.plate_material, true));
        let own = joints.len();
        for joint in &fresh.force_joints {
            if !joints[..own].iter().any(|other| (other.node, &other.name) == (joint.node, &joint.name)) {
                let connector = entry(&mut project.connector_types, &fresh.project.connector_types, joint.connector);
                joints.push(crate::ForceJointData { connector, ..joint.clone() });
            }
        }
        model.force_joints = joints;

        model.block_instances = block_instances;
        for instance in &fresh.block_instances {
            if !model
                .block_instances
                .iter()
                .any(|other| (&other.nodes, &other.members, &other.shells) == (&instance.nodes, &instance.members, &instance.shells))
            {
                let block = entry(&mut project.blocks, &fresh.project.blocks, instance.block);
                model.block_instances.push(crate::BlockInstance { block, ..instance.clone() });
            }
        }

        let source = &fresh.project;
        let catalogues = &mut project;
        model.member_stiffness = member_stiffness;
        choose(&mut model.member_stiffness, &fresh.member_stiffness, &mut catalogues.stiffness_factors, &source.stiffness_factors);
        model.member_stratigraphy = member_stratigraphy;
        choose(&mut model.member_stratigraphy, &fresh.member_stratigraphy, &mut catalogues.stratigraphies, &source.stratigraphies);
        // The connector and the stratigraphy of a fresh type are those of the fresh catalogues.
        let mut foundations = node_foundations;
        for (node, data) in &fresh.node_foundations {
            if !foundations.contains_key(node) {
                let mut types = source.foundation_types.clone();
                if let Some(kind) = types.get_mut(data.foundation) {
                    kind.stratigraphy = entry(&mut catalogues.stratigraphies, &source.stratigraphies, kind.stratigraphy);
                }
                let foundation = entry(&mut catalogues.foundation_types, &types, data.foundation);
                foundations.insert(*node, crate::NodeFoundationData { foundation, ..data.clone() });
            }
        }
        model.node_foundations = foundations;
        model.foundation_reinforcement = foundation_reinforcement;
        model.foundation_reinforcement.values_mut().for_each(|data| data.material = self.material(data.material, true));
        keep(&mut model.foundation_reinforcement, &fresh.foundation_reinforcement);
        model.node_reinforcement = node_reinforcement;
        model.node_reinforcement.values_mut().for_each(|data| data.material = self.material(data.material, true));
        keep(&mut model.node_reinforcement, &fresh.node_reinforcement);
        model.member_covers = member_covers;
        keep(&mut model.member_covers, &fresh.member_covers);
        model.member_reinforcement = member_reinforcement;
        keep(&mut model.member_reinforcement, &fresh.member_reinforcement);
        model.member_verification = member_verification;
        keep(&mut model.member_verification, &fresh.member_verification);
        model.shell_covers = shell_covers;
        keep(&mut model.shell_covers, &fresh.shell_covers);

        for old in stored.project.material_data.keys() {
            let homonym = stored.materials.get(*old).is_some_and(|material| self.homonyms.contains(&material.name));
            if !self.material_of.contains_key(old) && !homonym {
                self.lose(EntityKind::Material, *old, "material_data");
            }
        }
        for (data, sections) in [
            ("profile_data", stored.project.profile_data.keys().copied().collect::<Vec<_>>()),
            ("custom_sections", stored.project.custom_sections.keys().copied().collect()),
            ("shear_areas", (0..stored.sections.len()).filter(|index| stored.sections[*index].shear_areas.is_some()).collect()),
        ] {
            for old in sections {
                if !self.section_of.contains_key(&old) {
                    self.lose(EntityKind::Section, old, data);
                }
            }
        }
        model.materials = self.materials;
        model.sections = self.sections;
        project.material_data = self.material_data;
        project.profile_data = self.profiles;
        project.custom_sections = self.polygons;
        model.project = project;
        Rebound {
            model,
            dropped_loads: self.loads,
            dropped_assignments: self.assignments,
            homonyms: self.homonyms,
            unplaced: self.unplaced,
            adapted: self.adapted,
        }
    }
}

impl Moves for Carrier<'_> {
    fn places(&self, entity: EntityKind, old: usize) -> Vec<usize> {
        match entity {
            EntityKind::Node => self.nodes.get(&old).copied().into_iter().collect(),
            EntityKind::Shell => self.shells.get(&old).copied().into_iter().collect(),
            _ => self.members.pieces(old),
        }
    }

    fn same(&self, member: usize) -> Option<usize> {
        self.members.same(member)
    }

    fn at(&self, member: usize, station: f64) -> Option<(usize, f64)> {
        self.members.at(member, station)
    }

    fn end(&self, member: usize, end: usize) -> Option<usize> {
        self.members.end(member, end)
    }

    fn distributed(&mut self, held: &mut Vec<MemberLoad>) {
        let loads = std::mem::take(held);
        self.name_adapted(&loads.iter().map(|load| load.member).collect(), "member_loads");
        let mut lost = BTreeSet::new();
        for (number, load) in loads.iter().enumerate() {
            let stays = self.members.outside(load.member).is_some_and(|(old, out)| !out.iter().any(|stretch| cut::load_varies(load, old, *stretch)));
            if !stays {
                lost.insert(number);
            }
        }
        let mut output = Vec::new();
        for (piece, source) in &self.members.sources {
            let on = |(old, span): &(usize, Span)| {
                let (old, span) = (*old, *span);
                loads.iter().enumerate().filter(move |(_, load)| load.member == old).map(move |(number, load)| (span, number, load))
            };
            let parts: Vec<_> = source.parts.iter().flat_map(on).collect();
            if !parts.is_empty() {
                let (loads, left_out) = cut::loads_on(&parts, source.new, *piece);
                output.extend(loads.into_iter().map(|(number, load)| (number, *piece, load)));
                lost.extend(left_out);
            }
        }
        for number in lost {
            self.lose_load(EntityKind::Member, loads[number].member, "member_loads");
        }
        output.sort_by_key(|(number, piece, _)| (*number, *piece));
        held.extend(output.into_iter().map(|(_, _, load)| load));
    }

    fn bars(&mut self, held: &mut BTreeMap<usize, MemberReinforcementData>) {
        let bars = std::mem::take(held);
        let mut lost: BTreeSet<usize> = BTreeSet::new();
        self.name_adapted(&bars.keys().copied().collect(), "member_reinforcement");
        for (old, data) in &bars {
            if self.members.outside(*old).is_none_or(|(own, out)| out.iter().any(|stretch| cut::bars_vary(data, own, *stretch))) {
                lost.insert(*old);
            }
        }
        for (piece, source) in &self.members.sources {
            if !source.parts.iter().any(|(old, _)| bars.contains_key(old)) {
                continue;
            }
            // Without bars of its own a member has those of the project.
            let own: Vec<_> = source.parts.iter().map(|(old, span)| (*old, *span, self.stored.member_reinforcement(*old))).collect();
            let wide = |span: &Span| span.here[1] - span.here[0];
            let Some((_, _, base)) = own.iter().rev().max_by(|a, b| wide(&a.1).total_cmp(&wide(&b.1))) else { continue };
            let kind = |data: &MemberReinforcementData| crate::RcShearReinforcement { spacing: 0.0, ..data.shear };
            lost.extend(own.iter().filter(|(_, _, data)| kind(data) != kind(base)).map(|(old, _, _)| *old));
            let parts: Vec<_> = own.iter().map(|(_, span, data)| (*span, data)).collect();
            held.insert(*piece, cut::bars_on(base, &parts, source.new));
        }
        for old in lost {
            self.lose(EntityKind::Member, old, "member_reinforcement");
        }
    }

    fn ribs(&mut self, held: &mut BTreeMap<usize, RibModel>) {
        let ribs = std::mem::take(held);
        let mut lost: BTreeSet<usize> = BTreeSet::new();
        self.name_adapted(&ribs.keys().copied().collect(), "member_ribs");
        for (old, data) in &ribs {
            if self.members.outside(*old).is_none_or(|(own, out)| out.iter().any(|stretch| cut::ribs_along(data, own, *stretch))) {
                lost.insert(*old);
            }
        }
        let none = RibModel::default();
        for (piece, source) in &self.members.sources {
            let own: Vec<usize> = source.parts.iter().map(|(old, _)| *old).filter(|old| ribs.contains_key(old)).collect();
            if own.is_empty() {
                continue;
            }
            let parts: Vec<_> = source.parts.iter().map(|(old, span)| (*span, ribs.get(old).unwrap_or(&none))).collect();
            match cut::ribs_on(&parts, source.new, source.ends) {
                Some(data) => drop(held.insert(*piece, data)),
                None => lost.extend(own),
            }
        }
        for old in lost {
            self.lose(EntityKind::Member, old, "member_ribs");
        }
    }

    /// One that lacks an element is an instance no more.
    fn instance(&mut self, instance: BlockInstance) -> Option<BlockInstance> {
        let nodes: Vec<usize> = instance.nodes.iter().filter_map(|node| self.nodes.get(node).copied()).collect();
        let members: Vec<usize> = instance.members.iter().filter_map(|member| self.members.same(*member)).collect();
        let shells: Vec<usize> = instance.shells.iter().filter_map(|shell| self.shells.get(shell).copied()).collect();
        if [nodes.len(), members.len(), shells.len()] == [instance.nodes.len(), instance.members.len(), instance.shells.len()] {
            return Some(BlockInstance { nodes, members, shells, ..instance });
        }
        let name = self.stored.project.blocks.get(instance.block).map_or_else(String::new, |block| block.name.clone());
        self.unplaced.push(Unplaced { entity: EntityKind::BlockInstance, name, data: "block_instances" });
        None
    }

    fn lose(&mut self, entity: EntityKind, old: usize, data: &'static str) {
        self.assignments += usize::from(matches!(data, "member_stiffness" | "member_stratigraphy"));
        self.name_unplaced(entity, old, data);
    }

    fn lose_load(&mut self, entity: EntityKind, old: usize, data: &'static str) {
        self.loads += 1;
        self.name_unplaced(entity, old, data);
    }
}

/// The place in a catalogue of an entry of another, added when it is not there.
fn entry<T: Clone + PartialEq>(catalogue: &mut Vec<T>, source: &[T], index: usize) -> usize {
    let Some(item) = source.get(index) else { return GONE };
    catalogue.iter().position(|other| other == item).unwrap_or_else(|| {
        catalogue.push(item.clone());
        catalogue.len() - 1
    })
}

fn keep<V: Clone>(map: &mut BTreeMap<usize, V>, fresh: &BTreeMap<usize, V>) {
    for (index, value) in fresh {
        map.entry(*index).or_insert_with(|| value.clone());
    }
}

/// As `keep`, for places in a catalogue.
fn choose<T: Clone + PartialEq>(map: &mut BTreeMap<usize, usize>, fresh: &BTreeMap<usize, usize>, catalogue: &mut Vec<T>, source: &[T]) {
    for (index, value) in fresh {
        map.entry(*index).or_insert_with(|| entry(catalogue, source, *value));
    }
}

fn names<T>(items: &[T], name: impl Fn(&T) -> &String) -> BTreeMap<&str, Vec<usize>> {
    let mut names: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, item) in items.iter().enumerate() {
        names.entry(name(item)).or_default().push(index);
    }
    names
}

/// Old index → new index where a name is of one item alone on both sides.
fn name_map(old: &BTreeMap<&str, Vec<usize>>, new: &BTreeMap<&str, Vec<usize>>) -> BTreeMap<usize, usize> {
    let pair = |(name, old): (&&str, &Vec<usize>)| match (old.as_slice(), new.get(name)?.as_slice()) {
        ([old], [new]) => Some((*old, *new)),
        _ => None,
    };
    old.iter().filter_map(pair).collect()
}

/// Pairs the items of one place: the only one on each side, or those with a name that no other there has.
fn pair_by_name(map: &mut BTreeMap<usize, usize>, old: &[usize], new: &[usize], old_name: impl Fn(usize) -> String, new_name: impl Fn(usize) -> String) {
    if let ([old], [new]) = (old, new) {
        map.insert(*old, *new);
        return;
    }
    for index in old {
        let name = old_name(*index);
        let mut found = new.iter().filter(|new| new_name(**new) == name);
        if let (Some(new), None, 1) = (found.next(), found.next(), old.iter().filter(|old| old_name(**old) == name).count()) {
            map.insert(*index, *new);
        }
    }
}

/// Old node index → new node index, by position.
fn node_map(stored: &AnalysisModel, fresh: &AnalysisModel) -> BTreeMap<usize, usize> {
    let places = |model: &AnalysisModel| {
        let mut places: BTreeMap<[i64; 3], Vec<usize>> = BTreeMap::new();
        for (index, node) in model.nodes.iter().enumerate() {
            let key = [node.position.x, node.position.y, node.position.z].map(|c| (c / TOLERANCE).round() as i64);
            places.entry(key).or_default().push(index);
        }
        places
    };
    let new = places(fresh);
    let mut map = BTreeMap::new();
    for (key, old) in places(stored) {
        if let Some(new) = new.get(&key) {
            pair_by_name(&mut map, &old, new, |index| stored.nodes[index].name.clone(), |index| fresh.nodes[index].name.clone());
        }
    }
    map
}

/// Old shell index → new shell index: the same nodes from the same first one.
fn shell_map(stored: &AnalysisModel, fresh: &AnalysisModel, nodes: &BTreeMap<usize, usize>) -> BTreeMap<usize, usize> {
    let places = |model: &AnalysisModel, node: &dyn Fn(usize) -> Option<usize>| {
        let mut places: BTreeMap<Vec<usize>, Vec<usize>> = BTreeMap::new();
        for (index, shell) in model.shells.iter().enumerate() {
            if let Some(key) = shell.nodes.iter().map(|index| node(*index)).collect::<Option<Vec<_>>>() {
                places.entry(key).or_default().push(index);
            }
        }
        places
    };
    let new = places(fresh, &Some);
    let mut map = BTreeMap::new();
    for (key, old) in places(stored, &|node| nodes.get(&node).copied()) {
        if let Some(new) = new.get(&key) {
            pair_by_name(&mut map, &old, new, |index| stored.shells[index].name.clone(), |index| fresh.shells[index].name.clone());
        }
    }
    map
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Identity {
    /// A piece of an element of the project.
    Element(u64),
    /// A member of the calculation alone, between two nodes of the new model.
    Between(usize, usize),
}

/// Where a stored member is now.
struct Place {
    old: Piece,
    old_length: f64,
    /// The pieces of its element.
    line: Vec<Piece>,
    /// Those that take its data. Each piece takes those of one stored member.
    taken: Vec<usize>,
    /// The element is cut in as many pieces as it was.
    same_cut: bool,
}

/// What a new piece is made of.
struct Source {
    new: [f64; 2],
    /// The stored members under it, along the element.
    parts: Vec<(usize, Span)>,
    /// It starts the element, and it ends it.
    ends: [bool; 2],
}

struct Members {
    places: BTreeMap<usize, Place>,
    sources: BTreeMap<usize, Source>,
}

impl Members {
    /// With as many pieces as before, each piece is the one in the same place; when the element is now cut differently, every
    /// new piece takes the data of the old one it covers most.
    fn new(stored: &AnalysisModel, fresh: &AnalysisModel, nodes: &BTreeMap<usize, usize>) -> Self {
        let new = lines(fresh, &Some);
        let (mut places, mut sources) = (BTreeMap::new(), BTreeMap::new());
        for (identity, old) in lines(stored, &|node| nodes.get(&node).copied()) {
            let Some(line) = new.get(&identity) else { continue };
            let shift = shift(stored, &old, fresh, line);
            let line: Vec<Piece> = line.iter().map(|piece| Piece { start: piece.start + shift, end: piece.end + shift, ..*piece }).collect();
            let same_cut = old.len() == line.len();
            let old_length = old.last().map_or(0.0, |piece| piece.end);
            let mut taken = vec![Vec::new(); old.len()];
            for (place, piece) in line.iter().enumerate() {
                let covered = |old: &Piece| piece.end.min(old.end) - piece.start.max(old.start);
                // The first of those covered as much.
                let most = (0..old.len()).rev().max_by(|a, b| covered(&old[*a]).total_cmp(&covered(&old[*b])));
                taken[if same_cut { place } else { most.unwrap_or_default() }].push(piece.member);
                // The first and the last go on where the element has grown.
                let reach = |index: usize| {
                    let from = if index == 0 { f64::NEG_INFINITY } else { old[index].start };
                    let to = if index + 1 == old.len() { f64::INFINITY } else { old[index].end };
                    [piece.start.max(from), piece.end.min(to)]
                };
                let parts = (0..old.len()).map(|index| (old[index].member, Span { old: [old[index].start, old[index].end], here: reach(index) }));
                let parts = parts.filter(|(_, span)| span.here[1] - span.here[0] > TOLERANCE).collect();
                sources.insert(piece.member, Source { new: [piece.start, piece.end], parts, ends: [place == 0, place + 1 == line.len()] });
            }
            for (old, taken) in old.iter().zip(taken) {
                places.insert(old.member, Place { old: *old, old_length, line: line.clone(), taken, same_cut });
            }
        }
        Self { places, sources }
    }

    fn pieces(&self, old: usize) -> Vec<usize> {
        self.places.get(&old).map(|place| place.taken.clone()).unwrap_or_default()
    }

    /// The member itself, when its element is cut as it was.
    fn same(&self, old: usize) -> Option<usize> {
        self.places.get(&old).filter(|place| place.same_cut).map(|place| place.taken[0])
    }

    /// The piece with an end of the old member; those of the element stay its ends.
    fn end(&self, old: usize, end: usize) -> Option<usize> {
        let place = self.places.get(&old)?;
        if place.same_cut {
            return Some(place.taken[0]);
        }
        cut::with_end(&place.line, [place.old.start, place.old.end], place.old_length, end)
    }

    /// The piece at a distance from the start of the old member, and the distance from its own.
    fn at(&self, old: usize, station: f64) -> Option<(usize, f64)> {
        let place = self.places.get(&old)?;
        let here = place.old.start + station;
        let own: Vec<Piece> = place.line.iter().filter(|piece| place.taken.contains(&piece.member)).copied().collect();
        cut::at(&own, here).or_else(|| cut::at(&place.line, here))
    }

    /// The old member along its element, and its stretches where the element is no longer; `None` when it is there no more.
    fn outside(&self, old: usize) -> Option<([f64; 2], Vec<[f64; 2]>)> {
        let place = self.places.get(&old)?;
        let own = [place.old.start, place.old.end];
        let (from, to) = (place.line.first()?.start, place.line.last()?.end);
        if own[1] <= from + TOLERANCE || own[0] >= to - TOLERANCE {
            return None;
        }
        let stretches = [[own[0], from], [to, own[1]]];
        Some((own, stretches.into_iter().filter(|stretch| stretch[1] - stretch[0] > TOLERANCE).collect()))
    }
}

/// The members of each element, one after the other from its start.
fn lines(model: &AnalysisModel, node: &dyn Fn(usize) -> Option<usize>) -> BTreeMap<Identity, Vec<Piece>> {
    let mut lines: BTreeMap<Identity, Vec<usize>> = BTreeMap::new();
    for (index, member) in model.members.iter().enumerate() {
        let identity = match member.source_element {
            Some(id) => Identity::Element(id),
            None => match (node(member.start), node(member.end)) {
                (Some(start), Some(end)) => Identity::Between(start, end),
                _ => continue,
            },
        };
        lines.entry(identity).or_default().push(index);
    }
    // Of two members between the same nodes nothing tells which is which.
    lines.retain(|identity, line| matches!(identity, Identity::Element(_)) || line.len() == 1);
    let laid = |line: Vec<usize>| {
        let mut end = 0.0;
        let pieces = in_order(model, line).into_iter().map(|member| {
            let start = end;
            end += length(model, &model.members[member]);
            Piece { member, start, end }
        });
        pieces.collect()
    };
    lines.into_iter().map(|(identity, line)| (identity, laid(line))).collect()
}

/// The pieces from the one that begins at no other's end; as they are when they do not follow one another.
fn in_order(model: &AnalysisModel, line: Vec<usize>) -> Vec<usize> {
    let from = |node: usize| line.iter().copied().find(|piece| model.members[*piece].start == node);
    let first = line.iter().copied().find(|piece| !line.iter().any(|other| model.members[*other].end == model.members[*piece].start));
    let chain: Vec<usize> = std::iter::successors(first, |piece| from(model.members[*piece].end)).take(line.len()).collect();
    if chain.len() == line.len() { chain } else { line }
}

/// How far along the stored element the new one starts: on the same axis with another length, where it is; else at its start.
fn shift(stored: &AnalysisModel, old: &[Piece], fresh: &AnalysisModel, new: &[Piece]) -> f64 {
    let ends = |model: &AnalysisModel, line: &[Piece]| {
        let at = |node: usize| model.nodes.get(node).map(|node| node.position);
        Some([at(model.members[line.first()?.member].start)?, at(model.members[line.last()?.member].end)?])
    };
    let (Some([start, end]), Some(now)) = (ends(stored, old), ends(fresh, new)) else { return 0.0 };
    let total = |line: &[Piece]| line.last().map_or(0.0, |piece| piece.end);
    let (length, new_length) = ((end - start).len(), (now[1] - now[0]).len());
    // Moved, or not straight.
    if (total(old) - total(new)).abs() <= TOLERANCE || (total(old) - length).abs() > TOLERANCE || (total(new) - new_length).abs() > TOLERANCE {
        return 0.0;
    }
    let axis = (end - start) * (1.0 / length);
    let along = now.map(|place| (place - start).dot(axis));
    let off = |index: usize| (now[index] - start - axis * along[index]).len();
    let same_axis = off(0) <= TOLERANCE && off(1) <= TOLERANCE && along[0] < along[1] && along[1] > TOLERANCE && along[0] < length - TOLERANCE;
    if same_axis { along[0] } else { 0.0 }
}

fn length(model: &AnalysisModel, member: &Member) -> f64 {
    let at = |node: usize| model.nodes.get(node).map_or(V3::ZERO, |node| node.position);
    (at(member.end) - at(member.start)).len()
}
