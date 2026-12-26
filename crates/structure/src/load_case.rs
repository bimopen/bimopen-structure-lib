// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Load cases put in another order, or taken away.

use std::collections::BTreeMap;

use crate::element_loads::ElementLoads;
use crate::rebind::GONE;
use crate::references::{self, Catalogue, Held};
use crate::{AnalysisError, AnalysisModel, EntityKind, Unplaced};

/// Leaves the load cases of `order`, in that order: whoever names one names the same one after. The loads of a case taken away,
/// its terms in the combinations and its action in the seismic analysis go with it; the snow, the wind, the floors and the
/// nonlinear analyses that had it are left without a case, and are refused when used. Returns what the cases taken away had; a wrong order changes
/// nothing.
pub fn arrange_load_cases(model: &mut AnalysisModel, loads: &mut ElementLoads, order: &[usize]) -> Result<Vec<Unplaced>, AnalysisError> {
    let mut place = vec![GONE; model.load_cases.len()];
    for (new, case) in order.iter().enumerate() {
        match place.get_mut(*case) {
            Some(place) if *place == GONE => *place = new,
            _ => return Err(AnalysisError::InvalidLoadCase { case: *case }),
        }
    }
    let names: Vec<String> = model.load_cases.iter().map(|case| case.name.clone()).collect();
    let mut gone: Vec<Unplaced> = Vec::new();
    let mut stays = |case: usize, data: &'static str| {
        let stays = place.get(case).is_none_or(|place| *place != GONE);
        if !stays {
            let lost = Unplaced { entity: EntityKind::LoadCase, name: names[case].clone(), data };
            if !gone.contains(&lost) {
                gone.push(lost);
            }
        }
        stays
    };
    macro_rules! keep {
        ($($field:ident),*) => {
            $(model.$field.retain(|load| stays(load.case, stringify!($field)));)*
        };
    }
    keep!(node_loads, support_settlements, member_loads, member_point_loads, thermal_loads, prestrain_loads);
    keep!(surface_loads, shell_thermal_loads, shell_edge_loads);
    for combination in &mut model.combinations {
        combination.terms.retain(|term| stays(term.case, "combinations"));
    }
    if let Some(analysis) = &mut model.project.seismic_analysis {
        analysis.actions.retain(|action| stays(action.case, "seismic_analysis"));
    }
    loads.point_loads.retain(|load| stays(load.case, "point_loads"));
    loads.floor_loads.retain(|load| stays(load.case, "floor_loads"));
    by_case(&mut model.exclusive_cases, &place, |case| stays(case, "exclusive_cases"));
    by_case(&mut model.project.case_limit_states, &place, |case| stays(case, "case_limit_states"));
    for floor in &model.project.floors {
        stays(floor.load_case, "floors");
    }

    let to = |case: usize| place.get(case).copied().unwrap_or(case);
    let before = single_cases(model);
    references::of_model(model, &mut |of, case, held| {
        if of == Catalogue::Case {
            // What is as in a new project names the first case, whichever it is.
            *case = if held == Held::Born && to(*case) == GONE { 0 } else { to(*case) };
        }
    });
    for ((old, data), (new, _)) in before.into_iter().zip(single_cases(model)) {
        if new == GONE {
            stays(old, data);
        }
    }
    loads.point_loads.iter_mut().for_each(|load| load.case = to(load.case));
    loads.floor_loads.iter_mut().for_each(|load| load.case = to(load.case));
    model.load_cases = order.iter().map(|case| model.load_cases[*case].clone()).collect();
    Ok(gone)
}

/// The fields of the project that name one load case.
fn single_cases(model: &AnalysisModel) -> [(usize, &'static str); 5] {
    let project = &model.project;
    [
        (project.snow_case, "snow_case"),
        (project.wind_case, "wind_case"),
        (project.p_delta.solver.load_case, "p_delta"),
        (project.nonlinear_links.solver.load_case, "nonlinear_links"),
        (project.nonlinear_foundations.solver.load_case, "nonlinear_foundations"),
    ]
}

fn by_case<V>(map: &mut BTreeMap<usize, V>, place: &[usize], mut stays: impl FnMut(usize) -> bool) {
    let kept = std::mem::take(map).into_iter().filter(|(case, _)| stays(*case));
    *map = kept.map(|(case, value)| (place.get(case).copied().unwrap_or(case), value)).collect();
}
