// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Walls of masonry modelled with shells: between two levels of the model those of one plane make one wall member, with its free height,
//! its state and its works, or as many as the openings and the changes of its data leave, with the spandrels between the openings.

use super::openings::{Cut, Part, Uncut, cut};
use super::{Piece, Row, RowForce, RowReader, ShellWall, Tile, UP, axes, edges_of, meets_walls, plane_of, tile, wall_direction};
use crate::i18n::{tr, trf};
use crate::rc_wall_model::TOLERANCE;
use crate::verification::limit_state_for;
use crate::{
    AnalysisModel, MasonrySpandrelData, MasonryStateData, MaterialKind, MemberReinforcementData, MemberVerificationData, RebarSectionData, ShellResult,
    UnverifiedCheck, UnverifiedReason, V3, VerificationCase, VerificationKind, VerificationLimitState, VerificationNote, VerificationReport,
};
use bimopen_structure_norm_api::NormPlugin;
use std::collections::BTreeMap;

/// What is the same all over a member: thickness, material, state and works.
type Make<'a> = (f64, usize, Option<&'a MasonryStateData>, Option<&'a usize>);

fn make(model: &AnalysisModel, shell: usize) -> Make<'_> {
    let owner = &model.shells[shell];
    let project = &model.project;
    (owner.thickness, owner.material, project.shell_masonry_states.get(&shell), project.shell_wall_reinforcements.get(&shell))
}

/// Something acts on a shell between its foot and its head: the forces of a level cut are not those that the shell has all over.
fn acted_between(model: &AnalysisModel, shell: usize) -> bool {
    let nodes = &model.shells[shell].nodes;
    let upright = |edge: usize| {
        let [a, b] = [edge, edge + 1].map(|corner| model.nodes[nodes[corner % nodes.len()]].position.z);
        (a - b).abs() > TOLERANCE
    };
    let pushed = |direction: Option<V3>| direction.is_some_and(|push| axes(model, shell).is_none_or(|[x, y, _]| push.dot(x).hypot(push.dot(y)) > 1.0e-9));
    model.surface_loads.iter().any(|load| load.shell == shell && pushed(load.direction))
        || model.shell_edge_loads.iter().any(|load| load.shell == shell && upright(load.edge))
        || model.shell_supports.iter().any(|support| support.shell == shell && support.edge.is_none_or(upright))
}

/// The checks of one case.
struct Checking<'a> {
    model: &'a AnalysisModel,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    shells: &'a [ShellResult],
    read: &'a RowReader<'a>,
    norm: &'a dyn NormPlugin,
}

/// Checks the walls that the shells of masonry make, at the limit states that ask a resistance.
pub(crate) fn verify_masonry_walls(
    model: &AnalysisModel,
    case: VerificationCase,
    shells: &[ShellResult],
    read: &RowReader,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) {
    let limit_state = limit_state_for(model, case);
    let masonry = |shell: usize| model.project.material_data.get(&model.shells[shell].material).is_some_and(|data| data.kind == MaterialKind::Masonry);
    if limit_state.is_service() || !(0..model.shells.len()).any(masonry) {
        return;
    }
    let checking = Checking { model, case, limit_state, shells, read, norm };
    let mut levels: Vec<f64> = model.levels.iter().map(|level| level.height).collect();
    levels.sort_by(f64::total_cmp);
    // The shells of each storey, by how many levels are not above their feet; one that a level cuts is of both.
    let mut storeys: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for shell in (0..model.shells.len()).filter(|shell| masonry(*shell)) {
        if wall_direction(model, shell).is_none() {
            checking.open(shell, tr("le verifiche dei gusci in muratura sono delle sole pareti verticali"), report);
            continue;
        }
        let heights = || model.shells[shell].nodes.iter().map(|node| model.nodes[*node].position.z);
        let (low, high) = heights().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), z| (low.min(z), high.max(z)));
        for storey in levels.partition_point(|level| *level <= low + TOLERANCE)..=levels.partition_point(|level| *level < high - TOLERANCE) {
            storeys.entry(storey).or_default().push(shell);
        }
    }
    let every_edge = edges_of(model, 0..model.shells.len());
    for (storey, mut left) in storeys {
        let limits = [storey.checked_sub(1).map_or(f64::NEG_INFINITY, |below| levels[below]), levels.get(storey).copied().unwrap_or(f64::INFINITY)];
        let edges = edges_of(model, left.iter().copied());
        while let Some(&first) = left.first() {
            let plane = plane_of(model, first, &edges);
            left.retain(|shell| !plane.contains(shell));
            if let Err(why) = checking.wall(&plane, limits, meets_walls(model, &plane, &every_edge), report) {
                plane.iter().for_each(|shell| checking.open(*shell, &why, report));
            }
        }
    }
}

impl Checking<'_> {
    fn open_as(&self, shell: usize, kind: VerificationKind, why: &str, report: &mut VerificationReport) {
        let reason = UnverifiedReason::Refused { message: format!("{}: {why}", self.model.shells[shell].name) };
        let check = UnverifiedCheck { member: None, node: None, case: self.case, limit_state: self.limit_state, kind, reason, shell: Some(shell) };
        // A shell between two storeys may be open for the same reason in both.
        if !report.not_verified.contains(&check) {
            report.not_verified.push(check);
        }
    }

    fn open(&self, shell: usize, why: &str, report: &mut VerificationReport) {
        self.open_as(shell, VerificationKind::MasonryResistance, why, report);
    }

    fn say(&self, shell: usize, kind: VerificationKind, line: &str, report: &mut VerificationReport) {
        let message = format!("{}: {line}", self.model.shells[shell].name);
        let (case, limit_state) = (self.case, self.limit_state);
        report.note(VerificationNote { member: None, shell: Some(shell), case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
    }

    /// Checks the shells of one plane between two levels, or says why they make no wall.
    fn wall(&self, plane: &[usize], limits: [f64; 2], meets: bool, report: &mut VerificationReport) -> Result<(), String> {
        let model = self.model;
        let not_full = || tr("la parete in muratura non è, tra due livelli, un rettangolo di gusci a quattro nodi con aperture rettangolari").to_owned();
        let direction = wall_direction(model, plane[0]).ok_or_else(not_full)?;
        let mut tiles = plane.iter().map(|shell| tile(model, *shell, [direction, UP])).collect::<Option<Vec<_>>>().ok_or_else(not_full)?;
        for tile in &mut tiles {
            let kept = [tile.heights[0].max(limits[0]), tile.heights[1].min(limits[1])];
            let split = [0, 1].map(|end| (kept[end] - tile.heights[end]).abs() > TOLERANCE);
            if split.contains(&true) {
                if acted_between(model, tile.shell) {
                    return Err(tr("un livello taglia un guscio con carichi o vincoli tra il piede e la testa").into());
                }
                tile.kept = [0, 1].map(|end| if split[end] { kept[end] } else { tile.heights[end] });
            }
        }
        let cut = cut(tiles, |tile| make(model, tile.shell)).map_err(|why| match why {
            Uncut::Outline => not_full(),
            Uncut::Change => tr("spessore, materiale, stato o interventi cambiano nella stessa parete in muratura lungo una linea spezzata").into(),
        })?;
        let rows = &cut.rows;
        let ends = [rows[0].kept()[0], rows[rows.len() - 1].kept()[1]];
        let (first, kind) = (rows[0].shell(), VerificationKind::MasonryResistance);
        for part in &cut.stretches {
            self.stretch(rows, part, ends, report);
        }
        for (part, defined) in &cut.spandrels {
            self.spandrel(&cut, part, *defined, direction, report);
        }
        let of_a_spandrel = |shell: usize| cut.spandrels.iter().any(|(part, _)| own_tiles(rows, part).any(|tile| tile.shell == shell));
        for shell in plane.iter().filter(|shell| model.project.shell_masonry_spandrels.contains_key(shell) && !of_a_spandrel(**shell)) {
            self.say(*shell, VerificationKind::MasonryCoupling, tr("i dati della fascia non contano: il guscio non è tra due aperture né sopra una"), report);
        }
        self.say(first, kind, tr("la compressione è quella a metà altezza di ogni fila di gusci"), report);
        if meets {
            self.say(first, kind, tr("le ali delle pareti che la incontrano non sono contate"), report);
        }
        Ok(())
    }

    /// A pier, or a solid band: as slender as the whole storey, and checked over its own height.
    fn stretch(&self, rows: &[Row], part: &Part, ends: [f64; 2], report: &mut VerificationReport) {
        let tiles = part.rows.clone().flat_map(|row| tiles_in(&rows[row], part.along)).copied().collect();
        let Some(wall) = wall_direction(self.model, rows[0].shell()).and_then(|direction| ShellWall::full(tiles, [direction, UP])) else { return };
        let base = wall.rows[0].shell();
        let [low, high] = [wall.rows[0].kept()[0], wall.rows[wall.rows.len() - 1].kept()[1]];
        let whole = part.rows == (0..rows.len());
        let works = make(self.model, base).3;
        let counted = whole || !self.glued(works) || self.anchored(rows, part, works, high - low);
        let kind = VerificationKind::MasonryResistance;
        if !counted {
            self.open(base, tr("rinforzo composito non contato: non prosegue uguale fino ai due livelli, o il tratto è più basso che lungo"), report);
        }
        if !self.verify(&wall, ends, None, counted, report) {
            return;
        }
        let count = part.rows.clone().map(|row| tiles_in(&rows[row], part.along).count()).sum::<usize>();
        let height = format!("{:.2}", ends[1] - ends[0]);
        let line = if whole {
            trf("parete in muratura di {count} gusci, altezza libera {height} m", &[("count", &count), ("height", &height)])
        } else {
            let [low, high] = [low, high].map(|z| format!("{z:.2}"));
            let values: [(&str, &dyn std::fmt::Display); 4] = [("count", &count), ("low", &low), ("high", &high), ("height", &height)];
            trf("tratto di parete in muratura di {count} gusci tra le quote {low} e {high} m, altezza libera {height} m", &values)
        };
        self.say(base, kind, &line, report);
    }

    fn glued(&self, works: Option<&usize>) -> bool {
        works.and_then(|works| self.model.project.wall_reinforcement_types.get(*works)).is_some_and(|works| works.composite.is_some())
    }

    /// Whether a mesh goes on to both levels, over a stretch where the checks of a whole wall read the same of it.
    fn anchored(&self, rows: &[Row], part: &Part, works: Option<&usize>, height: f64) -> bool {
        let mesh = works.and_then(|works| self.model.project.wall_reinforcement_types.get(*works)).is_some_and(|works| works.mesh().is_some());
        let goes_on = |row: &Row| tiles_in(row, part.along).all(|tile| make(self.model, tile.shell).3 == works) && covers(row, part.along);
        mesh && height >= part.along[1] - part.along[0] - TOLERANCE && rows.iter().all(goes_on)
    }

    /// The masonry above or below an opening, bent between its two piers.
    fn spandrel(&self, cut: &Cut, part: &Part, defined: bool, direction: V3, report: &mut VerificationReport) {
        let rows = &cut.rows;
        let kind = VerificationKind::MasonryCoupling;
        let own: Vec<Tile> = own_tiles(rows, part).copied().collect();
        let first = own[0].shell;
        if part.rows.start == 0 && tiles_in(&rows[0], part.along).all(|tile| self.stands(tile)) {
            self.say(first, kind, tr("muratura sotto un'apertura che poggia a terra: non è una fascia"), report);
            return;
        }
        if !defined {
            self.open_as(first, kind, tr("fascia tra aperture sfalsate: la sua luce non è definita"), report);
            return;
        }
        // A level through its shells leaves the moment of each side unknown.
        let turned = |own: &Tile| (own.kept == own.heights).then(|| tile(self.model, own.shell, [UP, direction])).flatten();
        let wall = own.iter().map(turned).collect::<Option<Vec<_>>>().and_then(|tiles| ShellWall::full(tiles, [UP, direction]));
        let Some(wall) = wall else {
            self.open_as(first, kind, tr("fascia tagliata da un livello, o senza una mesh regolare"), report);
            return;
        };
        let held = |shell: usize| self.model.project.shell_masonry_spandrels.get(&shell);
        if own.iter().any(|tile| make(self.model, tile.shell) != make(self.model, first) || held(tile.shell) != held(first)) {
            self.open_as(first, kind, tr("spessore, materiale, stato o interventi cambiano nella stessa fascia"), report);
            return;
        }
        let ends = [wall.rows[0].heights()[0], wall.rows[wall.rows.len() - 1].heights()[1]];
        let mut design = held(first).copied();
        if let Some(stress) = self.pier_stress(cut, part, direction, first) {
            design = Some(MasonrySpandrelData { pier_stress: Some(stress), ..design.unwrap_or_default() });
            let stress = format!("{:.3}", stress / 1.0e6);
            let line = trf("la tensione verticale dei maschi accanto alla fascia è letta dai gusci, la minore dei due: {stress} MPa", &[("stress", &stress)]);
            self.say(wall.rows[0].shell(), kind, &line, report);
        }
        if self.verify(&wall, ends, Some(design), true, report) {
            let [height, span] = [wall.rows[0].length(), ends[1] - ends[0]].map(|size| format!("{size:.2}"));
            let sizes: [(&str, &dyn std::fmt::Display); 2] = [("height", &height), ("span", &span)];
            let line = if held(first).is_some_and(|spandrel| spandrel.is_carried()) {
                trf("fascia in muratura alta {height} m, luce {span} m, sorretta da un cordolo o da un architrave ammorsato alle estremità", &sizes)
            } else {
                trf("fascia in muratura alta {height} m, luce {span} m: conta solo se la sorregge un cordolo o un architrave ammorsato alle estremità", &sizes)
            };
            self.say(wall.rows[0].shell(), kind, &line, report);
        }
    }

    /// The least of the mean stresses at mid-height of the piers beside the openings over and under a spandrel; none where the spandrel
    /// has it given, or does not ask for it.
    fn pier_stress(&self, cut: &Cut, part: &Part, direction: V3, first: usize) -> Option<f64> {
        let (_, _, state, works) = make(self.model, first);
        let given = self.model.project.shell_masonry_spandrels.get(&first);
        let told = given.is_some_and(|spandrel| spandrel.pier_stress.is_some() || spandrel.tie().is_some());
        if told || self.glued(works) || state.is_none_or(|state| state.interlocking.is_none()) {
            return None;
        }
        let stress = |pier: &Part| {
            let tiles = pier.rows.clone().flat_map(|row| tiles_in(&cut.rows[row], pier.along)).copied().collect();
            let pier = ShellWall::full(tiles, [direction, UP])?;
            let middle = (pier.rows[0].kept()[0] + pier.rows[pier.rows.len() - 1].kept()[1]) / 2.0;
            let row = pier.rows.iter().find(|row| row.kept()[1] >= middle - TOLERANCE)?;
            let compression = -(self.read)(RowForce::Axial, &|shells| row.axial(shells));
            Some((compression / (row.length() * self.model.shells[row.shell()].thickness)).max(0.0))
        };
        // The openings are in the rows next to those of the spandrel.
        let beside = part.rows.start.checked_sub(1).into_iter().chain((part.rows.end < cut.rows.len()).then_some(part.rows.end));
        let piers = beside.flat_map(|row| {
            let touches = move |pier: &&Part| {
                pier.rows.contains(&row) && ((pier.along[1] - part.along[0]).abs() <= TOLERANCE || (pier.along[0] - part.along[1]).abs() <= TOLERANCE)
            };
            cut.stretches.iter().filter(touches)
        });
        piers.map(stress).collect::<Option<Vec<_>>>()?.into_iter().reduce(f64::min)
    }

    /// The foot of a tile is on the ground.
    fn stands(&self, tile: &Tile) -> bool {
        let shell = &self.model.shells[tile.shell];
        let at_foot = |corner: &usize| (self.model.nodes[shell.nodes[*corner]].position.z - tile.heights[0]).abs() <= TOLERANCE;
        let feet: Vec<usize> = (0..shell.nodes.len()).filter(at_foot).collect();
        let held = |support: &crate::ShellSupport| {
            let on_foot = |edge: usize| [edge, (edge + 1) % shell.nodes.len()].iter().all(|corner| feet.contains(corner));
            support.shell == tile.shell && support.support.uz && support.edge.is_none_or(on_foot)
        };
        let grounded = |corner: &usize| crate::rc_detailing_report::grounded(self.model, shell.nodes[*corner]);
        feet.iter().all(grounded) || self.model.shell_supports.iter().any(held)
    }

    /// The checks of a wall as one member between `ends`, those outside its rows left out; false when they stop at once. A spandrel is
    /// told by what holds it, if anything does.
    fn verify(&self, wall: &ShellWall, ends: [f64; 2], spandrel: Option<Option<MasonrySpandrelData>>, works: bool, report: &mut VerificationReport) -> bool {
        let piece = [Piece { rows: 0..wall.rows.len(), ends }];
        let members = wall.masonry(self.model, &piece, spandrel, works);
        let [low, high] = [wall.rows[0].kept()[0] - ends[0], wall.rows[wall.rows.len() - 1].kept()[1] - ends[0]];
        match wall.verify_members(&members, &piece, self.case, self.shells, self.read, self.norm) {
            Ok(mut checked) => {
                checked.entries.retain(|entry| (low - TOLERANCE..=high + TOLERANCE).contains(&entry.station));
                wall.give_back(&members, &piece, &mut checked);
                report.extend_with(checked);
                true
            }
            Err(error) => {
                let shell = wall.rows[0].shell();
                let (kind, reason) = (VerificationKind::MasonryResistance, UnverifiedReason::refused(&self.model.shells[shell].name, &error));
                let (case, limit_state) = (self.case, self.limit_state);
                report.not_verified.push(UnverifiedCheck { member: None, node: None, case, limit_state, kind, reason, shell: Some(shell) });
                false
            }
        }
    }
}

fn tiles_in(row: &Row, along: [f64; 2]) -> impl Iterator<Item = &Tile> {
    row.tiles.iter().filter(move |tile| tile.along[0] >= along[0] - TOLERANCE && tile.along[1] <= along[1] + TOLERANCE)
}

fn own_tiles<'a>(rows: &'a [Row], part: &Part) -> impl Iterator<Item = &'a Tile> + use<'a> {
    let along = part.along;
    rows[part.rows.clone()].iter().flat_map(move |row| tiles_in(row, along))
}

/// No opening in the row over that length.
fn covers(row: &Row, along: [f64; 2]) -> bool {
    let masonry: f64 = row.tiles.iter().map(|tile| (tile.along[1].min(along[1]) - tile.along[0].max(along[0])).max(0.0)).sum();
    masonry >= along[1] - along[0] - TOLERANCE
}

impl ShellWall {
    /// The whole wall as one member of masonry, with its works or without.
    fn masonry(&self, model: &AnalysisModel, piece: &[Piece], spandrel: Option<Option<MasonrySpandrelData>>, counted: bool) -> AnalysisModel {
        let (_, _, state, works) = make(model, self.rows[0].shell());
        let mut wall = self.frame(model, piece);
        let (masonry_coupling, masonry_spandrel) = (spandrel.is_some(), spandrel.flatten());
        let design = MemberVerificationData { masonry_state: state.cloned(), masonry_coupling, masonry_spandrel, ..Default::default() };
        wall.member_verification.insert(0, design);
        if let Some(works) = works.filter(|_| counted) {
            wall.project.member_wall_reinforcements.insert(0, *works);
        }
        // No bars: the foot and the head of every row are among the stations of the checks.
        let [base, top] = piece[0].ends;
        let heights = std::iter::once(self.rows[0].kept()[0]).filter(|foot| *foot > base + TOLERANCE).chain(self.rows.iter().map(|row| row.kept()[1]));
        let stations = heights.map(|height| RebarSectionData { start: (height - base) / (top - base), layers: Vec::new() });
        let stations = MemberReinforcementData {
            longitudinal: Vec::new(),
            shear: Default::default(),
            stirrup_blocks: Vec::new(),
            longitudinal_sections: stations.collect(),
        };
        wall.member_reinforcement.insert(0, stations);
        wall
    }
}
