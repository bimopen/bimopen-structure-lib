// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The bars a zone adds to the mesh of a shell, as the checks of the shell read them.

use crate::i18n::tr;
use crate::rebar_detail::{anchorage, bond_of};
use crate::{AnalysisModel, MaterialData, PunchingColumn, ShellAdditionalBars, ShellBaseReinforcementData, ShellFace, ShellReinforcementZone, V3};
use bimopen_structure_norm_api::{NormPlugin, RcBarPlace, Refusal, SlabPunchedMesh};

/// Two directions closer than this are the same.
const PARALLEL: f64 = 1.0e-6;

/// Why the checks do not count the bars of a zone.
pub(crate) enum NotCounted {
    Face,
    Direction,
    Anchorage,
    Refused(String),
}

impl NotCounted {
    pub fn message(self) -> String {
        match self {
            Self::Face => tr("manca la faccia su cui stanno").into(),
            Self::Direction => tr("oblique alla rete").into(),
            Self::Anchorage => tr("ancoraggio insufficiente oltre il punto verificato").into(),
            Self::Refused(message) => message,
        }
    }
}

/// Which of the two directions of the mesh the bars of a zone along X and along Y take; None when they are oblique to it.
fn mesh_directions(model: &AnalysisModel, shell: usize, angle: f64) -> Option<[usize; 2]> {
    let nodes = &model.shells.get(shell)?.nodes;
    let point = |index: usize| nodes.get(index).and_then(|node| model.nodes.get(*node)).map(|node| node.position);
    let (origin, next, last) = (point(0)?, point(1)?, point(2)?);
    let first = (next - origin).normalized();
    let normal = first.cross(last - origin).normalized();
    let (sin, cos) = angle.sin_cos();
    let one = first * cos + normal.cross(first) * sin;
    let mesh = [one, normal.cross(one)];
    let along = |axis: V3| mesh.iter().position(|direction| direction.dot(axis).abs() > 1.0 - PARALLEL);
    Some([along(V3::new(1.0, 0.0, 0.0))?, along(V3::new(0.0, 1.0, 0.0))?])
}

/// The bars of the zones over the centre of a shell, where its resultants are, and the zones over it whose bars do not count.
pub(crate) fn additional_bars(
    model: &AnalysisModel,
    shell: usize,
    base: &ShellBaseReinforcementData,
    data: &MaterialData,
    norm: &dyn NormPlugin,
) -> (ShellAdditionalBars, Vec<(usize, NotCounted)>) {
    let nodes = &model.shells[shell].nodes;
    let centre = nodes.iter().fold(V3::ZERO, |sum, node| sum + model.nodes[*node].position) * (1.0 / nodes.len() as f64);
    let (mut bars, mut left_out) = (ShellAdditionalBars::default(), Vec::new());
    for (index, zone) in model.project.shell_reinforcement.get(&shell).into_iter().flatten().enumerate() {
        let offset = [(zone.center_x - centre.x).abs(), (zone.center_y - centre.y).abs()];
        if zone.is_empty() || offset[0] > zone.width / 2.0 || offset[1] > zone.height / 2.0 {
            continue;
        }
        match zone_bars(model, shell, base, data, zone, offset, norm) {
            Ok(added) => bars = bars.with(&added),
            Err(why) => left_out.push((index, why)),
        }
    }
    (bars, left_out)
}

/// The bars a zone adds over the column it carries at its centre, spread on the width of slab that the code counts.
pub(crate) fn punched_bars(
    model: &AnalysisModel,
    shell: usize,
    base: &ShellBaseReinforcementData,
    data: &MaterialData,
    zone: &ShellReinforcementZone,
    column: &PunchingColumn,
    norm: &dyn NormPlugin,
) -> Result<ShellAdditionalBars, NotCounted> {
    if zone.is_empty() {
        return Ok(ShellAdditionalBars::default());
    }
    let mut bars = zone_bars(model, shell, base, data, zone, [0.0; 2], norm)?;
    let refused = |refusal: Refusal| NotCounted::Refused(refusal.to_string());
    let mesh = SlabPunchedMesh {
        thickness: model.shells[shell].thickness,
        cover: model.shell_cover(shell, norm).map_err(refused)?,
        diameter: zone.diameter,
        area: [0.0; 2],
    };
    let depth = norm.slab_punched_depth(&mesh).map_err(refused)?.effective_depth;
    let along = mesh_directions(model, shell, base.angle).ok_or(NotCounted::Direction)?;
    for (axis, (across, side)) in [(zone.height, column.sides[1]), (zone.width, column.sides[0])].into_iter().enumerate() {
        let share = (across / norm.slab_punched_width(side, depth).map_err(refused)?).min(1.0);
        for face in 0..2 {
            bars.area[face][along[axis]] *= share;
            bars.perimeter[face][along[axis]] *= share;
        }
    }
    Ok(bars)
}

fn zone_bars(
    model: &AnalysisModel,
    shell: usize,
    base: &ShellBaseReinforcementData,
    data: &MaterialData,
    zone: &ShellReinforcementZone,
    offset: [f64; 2],
    norm: &dyn NormPlugin,
) -> Result<ShellAdditionalBars, NotCounted> {
    let face = zone.face.ok_or(NotCounted::Face)?;
    let along = mesh_directions(model, shell, base.angle).ok_or(NotCounted::Direction)?;
    let layout = zone.layout().map_err(|error| NotCounted::Refused(error.message()))?;
    let height = model.shells[shell].thickness;
    let depth = model.shell_cover(shell, norm).map_err(|refusal| NotCounted::Refused(refusal.to_string()))? + zone.diameter / 2.0;
    let from_top = if face == ShellFace::Top { depth } else { height - depth };
    let bond = bond_of(&RcBarPlace { height, from_top, slope: 0.0 }, norm).map_err(|refusal| NotCounted::Refused(refusal.to_string()))?;
    let needed = anchorage(data, zone.diameter, bond, norm).map_err(|error| NotCounted::Refused(error.message()))?.straight;
    let mut bars = ShellAdditionalBars::default();
    for (axis, across) in [zone.height, zone.width].into_iter().enumerate().filter(|(axis, _)| layout.bar_count[*axis] > 0) {
        if layout.bar_length[axis] / 2.0 - offset[axis] < needed {
            return Err(NotCounted::Anchorage);
        }
        let perimeter = layout.bar_count[axis] as f64 * std::f64::consts::PI * zone.diameter / across;
        bars.perimeter[face as usize][along[axis]] = perimeter;
        bars.area[face as usize][along[axis]] = perimeter * zone.diameter / 4.0;
    }
    Ok(bars)
}
