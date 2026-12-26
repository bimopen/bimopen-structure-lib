// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Every place of a model that names a node, a member or a shell by its index, in the one list that deletions, cuts, copies and
//! `rebind` go through.
//!
//! The fields are all named: a new one does not compile until it has its line here, with `_` when it holds no such index.

use std::collections::BTreeMap;

use crate::cut::{self, Piece, Span};
use crate::rebind::GONE;
use crate::{AnalysisModel, BlockInstance, EntityKind, MemberLoad, MemberReinforcementData, ProjectData, RibModel};

/// Where the elements of a model go. What has no place is lost, and told to `lose`.
pub(crate) trait Moves {
    /// The elements that take the data of a former one.
    fn places(&self, entity: EntityKind, old: usize) -> Vec<usize>;
    /// The member itself, when it is not cut otherwise.
    fn same(&self, member: usize) -> Option<usize>;
    /// The member at a distance from the start of a former one, and the distance from its own.
    fn at(&self, member: usize, station: f64) -> Option<(usize, f64)>;
    /// The member with an end of a former one.
    fn end(&self, member: usize, end: usize) -> Option<usize>;
    /// The distributed loads where they are along their members.
    fn distributed(&mut self, loads: &mut Vec<MemberLoad>);
    /// The bars where they are along their members.
    fn bars(&mut self, bars: &mut BTreeMap<usize, MemberReinforcementData>);
    /// The ribs where they are along their members.
    fn ribs(&mut self, ribs: &mut BTreeMap<usize, RibModel>);
    fn instance(&mut self, instance: BlockInstance) -> Option<BlockInstance>;
    fn lose(&mut self, _entity: EntityKind, _old: usize, _data: &'static str) {}
    fn lose_load(&mut self, _entity: EntityKind, _old: usize, _data: &'static str) {}

    fn node(&self, old: usize) -> Option<usize> {
        self.places(EntityKind::Node, old).first().copied()
    }

    /// Values by element.
    fn keyed<V: Clone>(&mut self, entity: EntityKind, data: &'static str, map: &mut BTreeMap<usize, V>) {
        for (old, value) in std::mem::take(map) {
            let new = self.places(entity, old);
            if new.is_empty() {
                self.lose(entity, old, data);
            }
            map.extend(new.into_iter().map(|new| (new, value.clone())));
        }
    }

    /// Elements in a list.
    fn listed(&mut self, entity: EntityKind, data: &'static str, list: &mut Vec<usize>) {
        for old in std::mem::take(list) {
            let new = self.places(entity, old);
            if new.is_empty() {
                self.lose(entity, old, data);
            }
            list.extend(new);
        }
    }

    /// Items with their element, one for each that takes its place.
    fn assigned<T: Clone>(&mut self, entity: EntityKind, data: &'static str, items: &mut Vec<T>, element: impl Fn(&mut T) -> &mut usize) {
        for mut item in std::mem::take(items) {
            let old = *element(&mut item);
            let new = self.places(entity, old);
            if new.is_empty() {
                self.lose(entity, old, data);
            }
            for new in new {
                *element(&mut item) = new;
                items.push(item.clone());
            }
        }
    }

    /// As `assigned`, for loads.
    fn loaded<T: Clone>(&mut self, entity: EntityKind, data: &'static str, loads: &mut Vec<T>, element: impl Fn(&mut T) -> &mut usize) {
        for load in loads.iter_mut() {
            let old = *element(load);
            if self.places(entity, old).is_empty() {
                self.lose_load(entity, old, data);
            }
        }
        loads.retain_mut(|load| !self.places(entity, *element(load)).is_empty());
        self.assigned(entity, data, loads, element);
    }

    /// What lies between two nodes; the first of them that is gone is named.
    fn between<T>(&mut self, data: &'static str, items: &mut Vec<T>, ends: impl Fn(&mut T) -> [&mut usize; 2]) {
        items.retain_mut(|item| {
            let ends = ends(item);
            for end in ends {
                match self.node(*end) {
                    Some(new) => *end = new,
                    None => {
                        self.lose(EntityKind::Node, *end, data);
                        return false;
                    }
                }
            }
            true
        });
    }

    /// The control node of an analysis, refused when run without it; one never `set` loses its node without a word.
    fn control(&mut self, node: &mut usize, data: &'static str, set: bool, count: usize) {
        let old = *node;
        if let Some(new) = self.node(old) {
            *node = new;
        } else if old < count {
            if set {
                self.lose(EntityKind::Node, old, data);
            }
            *node = GONE;
        }
    }
}

/// Every index of an element on the element that has its place. The nodes, the members and the shells are left as they are.
pub(crate) fn carry(model: &mut AnalysisModel, by: &mut impl Moves) {
    use EntityKind::{Member, Node, Shell};
    let count = model.nodes.len();
    let pushed = crate::uncarried_analyses(model).contains(&crate::UncarriedAnalysis::Pushover);
    let AnalysisModel {
        name: _,
        project,
        nodes: _,
        materials: _,
        sections: _,
        members: _,
        load_cases: _,
        exclusive_cases: _,
        combinations: _,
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
        node_levels,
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
    } = model;
    carry_project(project, by, pushed, count);
    macro_rules! keyed {
        ($entity:ident: $($field:ident),*) => {
            $(by.keyed($entity, stringify!($field), $field);)*
        };
    }
    by.loaded(Node, "node_loads", node_loads, |load| &mut load.node);
    by.loaded(Node, "support_settlements", support_settlements, |load| &mut load.node);
    by.distributed(member_loads);
    for load in member_loads {
        load.source_floor = load.source_floor.and_then(|master| by.node(master));
    }
    by.loaded(Member, "thermal_loads", thermal_loads, |load| &mut load.member);
    by.loaded(Member, "prestrain_loads", prestrain_loads, |load| &mut load.member);
    by.loaded(Shell, "surface_loads", surface_loads, |load| &mut load.shell);
    by.loaded(Shell, "shell_thermal_loads", shell_thermal_loads, |load| &mut load.shell);
    by.loaded(Shell, "shell_edge_loads", shell_edge_loads, |load| &mut load.shell);
    member_point_loads.retain_mut(|load| {
        let new = by.at(load.member, load.station);
        match new {
            Some(new) => (load.member, load.station) = new,
            None => by.lose_load(Member, load.member, "member_point_loads"),
        }
        new.is_some()
    });
    by.assigned(Shell, "shell_supports", shell_supports, |support| &mut support.shell);
    by.between("rigid_links", rigid_links, |link| [&mut link.master, &mut link.slave]);
    by.between("links", links, |link| [&mut link.start, &mut link.end]);
    by.between("connections", connections, |link| [&mut link.start, &mut link.end]);
    by.assigned(Node, "force_joints", force_joints, |joint| &mut joint.node);
    *block_instances = std::mem::take(block_instances).into_iter().filter_map(|instance| by.instance(instance)).collect();
    keyed!(Member: member_stiffness, member_stratigraphy);
    keyed!(Node: node_levels, node_foundations, foundation_reinforcement, node_reinforcement);
    keyed!(Member: member_covers);
    by.bars(member_reinforcement);
    keyed!(Member: member_verification);
    keyed!(Shell: shell_covers);
}

/// `pushed` tells that the pushover of the project was set, `count` how many nodes there were.
fn carry_project(project: &mut ProjectData, by: &mut impl Moves, pushed: bool, count: usize) {
    use EntityKind::{Member, Node, Shell};
    let ProjectData {
        norm_id: _,
        seismic: _,
        usage: _,
        ductility: _,
        existing_building: _,
        p_delta: _,
        frame_pushover,
        nonlinear_links: _,
        cyclic_links,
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
        case_limit_states: _,
        combination_limit_states: _,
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
        uniaxial_materials: _,
        snow: _,
        snow_case: _,
        snow_roof_assignments,
        wind: _,
        wind_case: _,
        wind_assignments,
        profile_data: _,
        infill_types: _,
        local_mechanisms,
        global_stability: _,
        connector_types: _,
        foundation_types: _,
        // Blocks have elements of their own.
        blocks: _,
        verification_fingerprint: _,
        verification_summaries,
        groups,
        frames: _,
        work_planes: _,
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
        stairs,
        trusses,
        floors,
        wrapping_types: _,
        wall_reinforcement_types: _,
    } = project;
    macro_rules! keyed {
        ($entity:ident: $($field:ident),*) => {
            $(by.keyed($entity, stringify!($field), $field);)*
        };
    }
    by.control(&mut frame_pushover.control_node, "frame_pushover", pushed, count);
    let set = *cyclic_links != Default::default();
    by.control(&mut cyclic_links.control_node, "cyclic_links", set, count);

    keyed!(Shell: shell_reinforcement);
    for (shell, zones) in shell_reinforcement {
        zones.iter_mut().for_each(|zone| zone.shell = *shell);
    }
    keyed!(Shell: shell_base_reinforcement, shell_wall_base_reinforcement, snow_roof_assignments, wind_assignments);
    by.ribs(member_ribs);
    cut::hinges_on(member_plastic_hinges, member_further_hinges, |old, end, data| ending(by, old, end, data));
    cut::section_hinges_on(member_section_hinges, |old, end| ending(by, old, end, "member_section_hinges"));
    keyed!(Member: member_wrappings, member_wall_reinforcements);
    keyed!(Shell: shell_wall_reinforcements, shell_masonry_states);
    let mut secondary = std::mem::take(secondary_shells).into_iter().map(|shell| (shell, ())).collect();
    by.keyed(Shell, "secondary_shells", &mut secondary);
    *secondary_shells = secondary.into_keys().collect();
    keyed!(Shell: shell_masonry_spandrels);
    by.assigned(Shell, "local_mechanisms", local_mechanisms, |data| &mut data.shell);
    // Results of checks, not data: those of a member cut otherwise or gone hold no more.
    verification_summaries.retain_mut(|summary| {
        let new = by.same(summary.member);
        match new {
            Some(new) => summary.member = new,
            None => by.lose(Member, summary.member, "verification_summaries"),
        }
        new.is_some()
    });
    for group in groups {
        by.listed(Member, "groups", &mut group.members);
        by.listed(Shell, "groups", &mut group.shells);
    }
    for work in unchecked_works.iter_mut() {
        by.listed(Member, "unchecked_works", &mut work.members);
        by.listed(Node, "unchecked_works", &mut work.nodes);
        by.listed(Shell, "unchecked_works", &mut work.shells);
    }
    unchecked_works.retain(|work| !(work.members.is_empty() && work.nodes.is_empty() && work.shells.is_empty()));
    for stair in stairs {
        by.listed(Node, "stairs", &mut stair.nodes);
        by.listed(Member, "stairs", &mut stair.members);
        by.listed(Shell, "stairs", &mut stair.shells);
    }
    for truss in trusses {
        by.listed(Node, "trusses", &mut truss.nodes);
        by.listed(Member, "trusses", &mut truss.members);
    }
    by.assigned(Node, "floors", floors, |floor| &mut floor.master);
    for floor in floors {
        by.listed(Node, "floors", &mut floor.nodes);
    }
}

/// The member with an end of a former one, whose data are named when there is none.
fn ending(by: &mut impl Moves, old: usize, end: usize, data: &'static str) -> Option<usize> {
    let new = by.end(old, end);
    if new.is_none() {
        by.lose(EntityKind::Member, old, data);
    }
    new
}

/// In place of a member that the model never had: what names it goes on naming none, for the check that refuses it.
const NONE: [Piece; 1] = [Piece { member: GONE, start: 0.0, end: 0.0 }];

/// Where the elements of a model go when some are deleted, cut or put after those of another.
pub(crate) struct Places {
    pub nodes: Vec<Option<usize>>,
    /// The pieces of each member, along it from its start; none when it is gone.
    pub members: Vec<Vec<Piece>>,
    pub shells: Vec<Option<usize>>,
}

impl Places {
    /// Each member whole, where the maps put it.
    pub(crate) fn of(model: &AnalysisModel, nodes: Vec<Option<usize>>, members: &[Option<usize>], shells: Vec<Option<usize>>) -> Self {
        let length = |index: usize| {
            let [start, end] =
                [model.members[index].start, model.members[index].end].map(|node| model.nodes.get(node).map_or(crate::V3::ZERO, |node| node.position));
            (end - start).len()
        };
        let whole = |(index, new): (usize, &Option<usize>)| new.iter().map(|new| Piece { member: *new, start: 0.0, end: length(index) }).collect();
        Self { nodes, members: members.iter().enumerate().map(whole).collect(), shells }
    }

    /// Every element where it is.
    pub(crate) fn as_they_are(model: &AnalysisModel) -> Self {
        let all = |count: usize| (0..count).map(Some).collect::<Vec<_>>();
        Self::of(model, all(model.nodes.len()), &all(model.members.len()), all(model.shells.len()))
    }

    fn pieces(&self, member: usize) -> &[Piece] {
        self.members.get(member).map_or(&NONE, Vec::as_slice)
    }

    fn length(line: &[Piece]) -> f64 {
        line.last().map_or(0.0, |piece| piece.end)
    }
}

/// The former member under one of its pieces.
fn under(line: &[Piece], piece: &Piece) -> Span {
    Span { old: [0.0, Places::length(line)], here: [piece.start, piece.end] }
}

impl Moves for Places {
    fn places(&self, entity: EntityKind, old: usize) -> Vec<usize> {
        let one = |map: &[Option<usize>]| map.get(old).copied().unwrap_or(Some(GONE)).into_iter().collect();
        match entity {
            EntityKind::Node => one(&self.nodes),
            EntityKind::Shell => one(&self.shells),
            _ => self.pieces(old).iter().map(|piece| piece.member).collect(),
        }
    }

    fn same(&self, member: usize) -> Option<usize> {
        if let [piece] = self.pieces(member) { Some(piece.member) } else { None }
    }

    fn at(&self, member: usize, station: f64) -> Option<(usize, f64)> {
        let line = self.pieces(member);
        if let [piece] = line {
            return Some((piece.member, station));
        }
        // A place off the member stays off it, for the check that refuses it.
        let nearest = if station < 0.0 { line.first() } else { line.last() };
        cut::at(line, station).or(nearest.map(|piece| (piece.member, station - piece.start)))
    }

    fn end(&self, member: usize, end: usize) -> Option<usize> {
        let line = self.pieces(member);
        if end == 0 { line.first() } else { line.last() }.map(|piece| piece.member)
    }

    fn distributed(&mut self, loads: &mut Vec<MemberLoad>) {
        for load in std::mem::take(loads) {
            let line = self.pieces(load.member);
            for piece in line {
                let on = cut::loads_on(&[(under(line, piece), 0, &load)], [piece.start, piece.end], piece.member).0;
                loads.extend(on.into_iter().map(|(_, load)| load));
            }
        }
    }

    fn bars(&mut self, bars: &mut BTreeMap<usize, MemberReinforcementData>) {
        for (old, bars_of_old) in std::mem::take(bars) {
            let line = self.pieces(old);
            bars.extend(line.iter().map(|piece| (piece.member, cut::bars_on(&bars_of_old, &[(under(line, piece), &bars_of_old)], [piece.start, piece.end]))));
        }
    }

    fn ribs(&mut self, ribs: &mut BTreeMap<usize, RibModel>) {
        for (old, data) in std::mem::take(ribs) {
            let line = self.pieces(old);
            let on = |piece: &Piece| cut::ribs_on(&[(under(line, piece), &data)], [piece.start, piece.end], [false; 2]).map(|ribs| (piece.member, ribs));
            match line.iter().map(on).collect::<Option<Vec<_>>>() {
                Some(cut) => ribs.extend(cut),
                // Data that do not make a model of ribs stay as they are, for the check that refuses them.
                None => ribs.extend(line.first().map(|piece| (piece.member, data))),
            }
        }
    }

    fn instance(&mut self, mut instance: BlockInstance) -> Option<BlockInstance> {
        self.listed(EntityKind::Node, "block_instances", &mut instance.nodes);
        self.listed(EntityKind::Member, "block_instances", &mut instance.members);
        self.listed(EntityKind::Shell, "block_instances", &mut instance.shells);
        Some(instance)
    }
}

/// Puts the elements of `source` and all that is on them after those of `model`; both have the same catalogues. The fields are
/// all named, with `_` for what is not of an element: the results of the checks and the settings of the analyses stay behind.
pub(crate) fn append(model: &mut AnalysisModel, mut source: AnalysisModel) {
    let after = |held: usize, more: usize| (held..held + more).map(Some).collect::<Vec<_>>();
    let nodes = after(model.nodes.len(), source.nodes.len());
    let members = after(model.members.len(), source.members.len());
    let shells = after(model.shells.len(), source.shells.len());
    let held = model.nodes.len();
    let mut places = Places::of(&source, nodes, &members, shells);
    carry(&mut source, &mut places);
    on_nodes(&mut source, |node| node + held);
    macro_rules! extend {
        ($of:expr; $($field:ident),*) => {
            $($of.$field.extend($field);)*
        };
    }
    let AnalysisModel {
        name: _,
        project,
        nodes,
        materials: _,
        sections: _,
        members,
        load_cases: _,
        exclusive_cases: _,
        combinations: _,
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
        shells,
        block_instances,
        surface_loads,
        shell_thermal_loads,
        shell_edge_loads,
        shell_supports,
        levels: _,
        node_levels,
        member_stiffness,
        member_stratigraphy,
        node_foundations,
        foundation_reinforcement,
        node_reinforcement,
        member_covers,
        element_section_offsets: _,
        member_reinforcement,
        member_verification,
        shell_covers,
    } = source;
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
        case_limit_states: _,
        combination_limit_states: _,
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
        uniaxial_materials: _,
        snow: _,
        snow_case: _,
        snow_roof_assignments,
        wind: _,
        wind_case: _,
        wind_assignments,
        profile_data: _,
        infill_types: _,
        local_mechanisms,
        global_stability: _,
        connector_types: _,
        foundation_types: _,
        blocks: _,
        verification_fingerprint: _,
        verification_summaries: _,
        groups,
        frames,
        work_planes,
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
        stairs,
        trusses,
        floors,
        wrapping_types: _,
        wall_reinforcement_types: _,
    } = project;
    extend!(model;
        nodes, members, node_loads, support_settlements, member_loads, member_point_loads, thermal_loads, prestrain_loads, rigid_links,
        links, connections, force_joints, shells, block_instances, surface_loads, shell_thermal_loads, shell_edge_loads, shell_supports,
        node_levels, member_stiffness, member_stratigraphy, node_foundations, foundation_reinforcement, node_reinforcement, member_covers,
        member_reinforcement, member_verification, shell_covers
    );
    extend!(model.project;
        shell_reinforcement, shell_base_reinforcement, shell_wall_base_reinforcement, snow_roof_assignments, wind_assignments,
        local_mechanisms, groups, frames, work_planes, member_ribs, member_plastic_hinges, member_further_hinges, member_section_hinges,
        member_wrappings, member_wall_reinforcements, shell_wall_reinforcements, shell_masonry_states, secondary_shells,
        shell_masonry_spandrels, stairs, trusses, floors
    );
    unchecked_works.into_iter().for_each(|work| crate::unread_reinforcement::add(&mut model.project.unchecked_works, work));
}

/// Whether every index of an element is of one that the model has.
pub(crate) fn within(model: &AnalysisModel) -> bool {
    let counts = [model.nodes.len(), model.members.len(), model.shells.len()];
    let mut check = Within { counts, missing: false };
    carry(&mut model.clone(), &mut check);
    let nodes = model.members.iter().flat_map(|member| [member.start, member.end]).chain(model.shells.iter().flat_map(|shell| shell.nodes.iter().copied()));
    !check.missing && nodes.into_iter().all(|node| node < counts[0])
}

struct Within {
    /// Of the nodes, of the members and of the shells.
    counts: [usize; 3],
    missing: bool,
}

impl Within {
    fn all(&mut self, entity: EntityKind, data: &'static str, of: impl Iterator<Item = usize>) {
        for index in of {
            if self.places(entity, index).is_empty() {
                self.lose(entity, index, data);
            }
        }
    }
}

impl Moves for Within {
    fn places(&self, entity: EntityKind, old: usize) -> Vec<usize> {
        let count = match entity {
            EntityKind::Node => self.counts[0],
            EntityKind::Shell => self.counts[2],
            _ => self.counts[1],
        };
        (old < count).then_some(old).into_iter().collect()
    }

    fn same(&self, member: usize) -> Option<usize> {
        self.end(member, 0)
    }

    fn at(&self, member: usize, station: f64) -> Option<(usize, f64)> {
        self.end(member, 0).map(|member| (member, station))
    }

    fn end(&self, member: usize, _end: usize) -> Option<usize> {
        (member < self.counts[1]).then_some(member)
    }

    fn distributed(&mut self, loads: &mut Vec<MemberLoad>) {
        self.all(EntityKind::Member, "member_loads", loads.iter().map(|load| load.member));
    }

    fn bars(&mut self, bars: &mut BTreeMap<usize, MemberReinforcementData>) {
        self.all(EntityKind::Member, "member_reinforcement", bars.keys().copied());
    }

    fn ribs(&mut self, ribs: &mut BTreeMap<usize, RibModel>) {
        self.all(EntityKind::Member, "member_ribs", ribs.keys().copied());
    }

    fn instance(&mut self, instance: BlockInstance) -> Option<BlockInstance> {
        Some(instance)
    }

    fn lose(&mut self, _entity: EntityKind, _old: usize, _data: &'static str) {
        self.missing = true;
    }

    fn lose_load(&mut self, entity: EntityKind, old: usize, data: &'static str) {
        self.lose(entity, old, data);
    }
}

/// The nodes of the members and of the shells under their new numbers.
pub(crate) fn on_nodes(model: &mut AnalysisModel, new: impl Fn(usize) -> usize) {
    let ends = model.members.iter_mut().flat_map(|member| [&mut member.start, &mut member.end]);
    ends.chain(model.shells.iter_mut().flat_map(|shell| &mut shell.nodes)).for_each(|node| *node = new(*node));
}
