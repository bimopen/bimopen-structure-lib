// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Every place of a model that names a material, a section, a load case or another entry of a catalogue by its index. The maps
//! by load case are the exception: `load_case` has them.
//!
//! The fields are all named: a new one does not compile until it has its line here, with `_` when it holds no such index.

use std::collections::BTreeSet;

use crate::{AnalysisModel, ProjectData};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Catalogue {
    Material,
    Section,
    Level,
    Uniaxial,
    Stiffness,
    Stratigraphy,
    Case,
    Connector,
    Foundation,
    Wrapping,
    WallReinforcement,
    Infill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    /// By an element, or by a type assigned to one or no longer as in a new project.
    Set,
    /// By a type as in a new project that no element has.
    Born,
}

/// The types of each kind that an element has.
pub(crate) struct Assigned {
    foundations: BTreeSet<usize>,
}

impl Assigned {
    pub(crate) fn of(model: &AnalysisModel) -> Self {
        Self { foundations: model.node_foundations.values().map(|data| data.foundation).collect() }
    }
}

/// Each entry of a catalogue and how it holds what it names.
fn entries<'a, T: PartialEq>(catalogue: &'a mut [T], born: &'a [T], assigned: &'a BTreeSet<usize>) -> impl Iterator<Item = (Held, &'a mut T)> {
    let held = |index: usize, item: &T| if assigned.contains(&index) || !born.contains(item) { Held::Set } else { Held::Born };
    catalogue.iter_mut().enumerate().map(move |(index, item)| (held(index, item), item))
}

/// Passes every index of the model.
pub(crate) fn of_model(model: &mut AnalysisModel, visit: &mut impl FnMut(Catalogue, &mut usize, Held)) {
    use Catalogue::{Case, Connector, Foundation, Level, Material, Section, Stiffness, Stratigraphy, Uniaxial};
    let assigned = Assigned::of(model);
    let AnalysisModel {
        name: _,
        project,
        nodes: _,
        materials: _,
        sections: _,
        members,
        load_cases: _,
        exclusive_cases: _,
        combinations,
        node_loads,
        support_settlements,
        member_loads,
        member_point_loads,
        thermal_loads,
        prestrain_loads,
        rigid_links: _,
        links,
        connections,
        force_joints,
        shells,
        block_instances: _,
        surface_loads,
        shell_thermal_loads,
        shell_edge_loads,
        shell_supports: _,
        levels: _,
        node_levels,
        member_stiffness,
        member_stratigraphy,
        node_foundations,
        foundation_reinforcement,
        node_reinforcement,
        member_covers: _,
        element_section_offsets: _,
        member_reinforcement: _,
        member_verification: _,
        shell_covers: _,
    } = model;
    of_project(project, &assigned, visit);
    for member in members {
        visit(Material, &mut member.material, Held::Set);
        visit(Section, &mut member.section, Held::Set);
    }
    for shell in shells {
        visit(Material, &mut shell.material, Held::Set);
    }
    for data in node_reinforcement.values_mut() {
        visit(Material, &mut data.material, Held::Set);
    }
    for data in foundation_reinforcement.values_mut() {
        visit(Material, &mut data.material, Held::Set);
    }
    for joint in force_joints {
        visit(Material, &mut joint.plate_material, Held::Set);
        visit(Connector, &mut joint.connector, Held::Set);
    }
    for connection in connections {
        visit(Connector, &mut connection.connector, Held::Set);
    }
    for data in node_foundations.values_mut() {
        visit(Foundation, &mut data.foundation, Held::Set);
    }
    for law in links.iter_mut().flat_map(|link| link.materials.iter_mut().flatten()) {
        visit(Uniaxial, law, Held::Set);
    }
    let on_nodes = node_loads.iter_mut().map(|load| &mut load.case).chain(support_settlements.iter_mut().map(|load| &mut load.case));
    let on_members = member_loads.iter_mut().map(|load| &mut load.case).chain(member_point_loads.iter_mut().map(|load| &mut load.case));
    let strains = thermal_loads.iter_mut().map(|load| &mut load.case).chain(prestrain_loads.iter_mut().map(|load| &mut load.case));
    let on_shells = surface_loads.iter_mut().map(|load| &mut load.case).chain(shell_thermal_loads.iter_mut().map(|load| &mut load.case));
    let on_shells = on_shells.chain(shell_edge_loads.iter_mut().map(|load| &mut load.case));
    let terms = combinations.iter_mut().flat_map(|combination| &mut combination.terms).map(|term| &mut term.case);
    for case in on_nodes.chain(on_members).chain(strains).chain(on_shells).chain(terms) {
        visit(Case, case, Held::Set);
    }
    for (catalogue, maps) in [(Level, vec![node_levels]), (Stiffness, vec![member_stiffness]), (Stratigraphy, vec![member_stratigraphy])] {
        for index in maps.into_iter().flat_map(|map| map.values_mut()) {
            visit(catalogue, index, Held::Set);
        }
    }
}

/// Passes every index of the project.
pub(crate) fn of_project(project: &mut ProjectData, assigned: &Assigned, visit: &mut impl FnMut(Catalogue, &mut usize, Held)) {
    use Catalogue::{Case, Infill, Material, Section, Stratigraphy, Uniaxial, WallReinforcement, Wrapping};
    let born = ProjectData::default();
    let ProjectData {
        norm_id: _,
        spectrum_norm_id: _,
        site_hazards: _,
        seismic_analysis,
        seismic: _,
        usage: _,
        ductility: _,
        existing_building: _,
        p_delta,
        frame_pushover: _,
        nonlinear_links,
        cyclic_links: _,
        nonlinear_foundations,
        non_dissipative: _,
        structural_behaviour: _,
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
        shell_reinforcement: _,
        shell_base_reinforcement,
        shell_service: _,
        shell_wall_base_reinforcement,
        cover_defaults: _,
        durability: _,
        stiffness_factors: _,
        stratigraphies: _,
        uniaxial_materials: _,
        snow,
        snow_case,
        snow_roof_assignments,
        wind,
        wind_case,
        wind_assignments,
        profile_data: _,
        infill_types: _,
        local_mechanisms,
        global_stability: _,
        connector_types: _,
        foundation_types,
        blocks: _,
        verification_fingerprint: _,
        verification_summaries: _,
        groups: _,
        frames: _,
        work_planes: _,
        custom_sections: _,
        member_ribs: _,
        member_plastic_hinges,
        member_further_hinges,
        member_section_hinges: _,
        masonry_piers_left_out: _,
        masonry_capacity_design: _,
        member_wall_reinforcements,
        member_wrappings,
        shell_wall_reinforcements,
        unchecked_works: _,
        shell_masonry_states: _,
        secondary_shells: _,
        shell_masonry_spandrels: _,
        stairs,
        trusses,
        floors,
        wall_reinforcement_types,
        wrapping_types,
    } = project;
    for (held, foundation) in entries(foundation_types, &born.foundation_types, &assigned.foundations) {
        visit(Material, &mut foundation.material, held);
        visit(Stratigraphy, &mut foundation.stratigraphy, held);
    }
    for mechanism in local_mechanisms {
        visit(Infill, &mut mechanism.infill, Held::Set);
    }
    for kind in member_wrappings.values_mut() {
        visit(Wrapping, kind, Held::Set);
    }
    for kind in member_wall_reinforcements.values_mut().chain(shell_wall_reinforcements.values_mut()) {
        visit(WallReinforcement, kind, Held::Set);
    }
    for kind in wrapping_types {
        visit(Material, &mut kind.material, Held::Set);
    }
    for composite in wall_reinforcement_types.iter_mut().filter_map(|kind| kind.composite.as_mut()) {
        visit(Material, composite.material(), Held::Set);
    }
    for reinforcement in shell_base_reinforcement.values_mut() {
        visit(Material, &mut reinforcement.material, Held::Set);
    }
    for reinforcement in shell_wall_base_reinforcement.values_mut() {
        visit(Material, &mut reinforcement.material, Held::Set);
    }
    for hinge in member_plastic_hinges.values_mut().chain(member_further_hinges.values_mut().flatten()) {
        visit(Uniaxial, &mut hinge.material, Held::Set);
    }
    for action in seismic_analysis.iter_mut().flat_map(|analysis| &mut analysis.actions) {
        visit(Case, &mut action.case, Held::Set);
    }
    for floor in floors {
        visit(Case, &mut floor.load_case, Held::Set);
    }
    let held = |set: bool| if set { Held::Set } else { Held::Born };
    let set = *snow != born.snow || *snow_case != born.snow_case || !snow_roof_assignments.is_empty();
    visit(Case, snow_case, held(set));
    let set = *p_delta != born.p_delta;
    visit(Case, &mut p_delta.solver.load_case, held(set));
    let set = *nonlinear_links != born.nonlinear_links;
    visit(Case, &mut nonlinear_links.solver.load_case, held(set));
    let set = *nonlinear_foundations != born.nonlinear_foundations;
    visit(Case, &mut nonlinear_foundations.solver.load_case, held(set));
    let set = *wind != born.wind || *wind_case != born.wind_case || !wind_assignments.is_empty();
    visit(Case, wind_case, held(set));
    for stair in stairs {
        visit(Section, &mut stair.data.section, Held::Set);
    }
    for section in trusses.iter_mut().flat_map(|truss| &mut truss.data.sections) {
        visit(Section, section, Held::Set);
    }
}
