// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Walls modelled with shells that have wall reinforcement: each row of shells is a piece of wall, checked as the wall members are
//! with the resultants of the whole row. Shells that make no rectangular wall are left open one by one. Those of masonry are in
//! [`masonry`].

use crate::i18n::{tr, trf};
use crate::rc_wall_model::TOLERANCE;
use crate::shell_reinforcement::rotate_shell_tensor;
use crate::verification::{limit_state_for, verify_with};
use crate::{
    AnalysisError, AnalysisModel, MaterialKind, Member, MemberForces, MemberKind, MemberReinforcementData, MemberVerificationData, Node, RcShearReinforcement,
    RcWallCompressionInput, RebarLayerData, Section, ShellResult, ShellWallBaseReinforcementData, ShellWallReinforcementError, Support, UnverifiedCheck,
    UnverifiedReason, V3, VerificationCase, VerificationKind, VerificationLimitState, VerificationNote, VerificationReport,
};
use bimopen_structure_norm_api::{Answer, NormPlugin};
use std::collections::BTreeMap;
use std::ops::Range;

mod masonry;
mod openings;
pub(crate) use masonry::verify_masonry_walls;

const UP: V3 = V3::new(0.0, 0.0, 1.0);

/// A resultant of a whole row, whose sign a state of the response spectrum chooses.
#[derive(Clone, Copy, Debug)]
pub(crate) enum RowForce {
    Axial,
    Moment,
    Shear,
}

/// Reads a resultant, linear in those of the shells, out of the results of a case, of a combination or of a response spectrum.
pub(crate) type RowReader<'a> = dyn Fn(RowForce, &dyn Fn(&[ShellResult]) -> f64) -> f64 + 'a;

/// A rectangular shell in the plane of its wall. Of a spandrel the direction is the upright one, and its heights run along the wall.
#[derive(Clone, Copy)]
struct Tile {
    shell: usize,
    /// Distances along the wall from the origin of the model.
    along: [f64; 2],
    heights: [f64; 2],
    /// Those of its part between two levels.
    kept: [f64; 2],
    /// Turn from the first axis of the shell to the direction of the wall, and whether the second axis then points up.
    angle: f64,
    upwards: bool,
}

/// The shells side by side between two heights.
struct Row {
    tiles: Vec<Tile>,
}

struct ShellWall {
    /// Of the length of its sections, and of its axis.
    axes: [V3; 2],
    /// From the base up.
    rows: Vec<Row>,
}

/// Some rows of a wall that make one member, between two heights.
struct Piece {
    rows: Range<usize>,
    ends: [f64; 2],
}

/// The level direction of an upright shell, the same for all those in its plane.
pub(crate) fn wall_direction(model: &AnalysisModel, shell: usize) -> Option<V3> {
    let [_, _, normal] = axes(model, shell)?;
    let level = normal.cross(UP);
    let (length, turned) = (level.len(), level.x < -TOLERANCE || (level.x.abs() <= TOLERANCE && level.y < 0.0));
    (normal.z.abs() <= TOLERANCE && length > 0.0).then(|| level * (if turned { -1.0 } else { 1.0 } / length))
}

/// Turn from the first axis of a shell to a direction in its plane.
pub(crate) fn turn_to(model: &AnalysisModel, shell: usize, direction: V3) -> Option<f64> {
    let [x, y, _] = axes(model, shell)?;
    Some(direction.dot(y).atan2(direction.dot(x)))
}

fn axes(model: &AnalysisModel, shell: usize) -> Option<[V3; 3]> {
    let positions: Option<Vec<V3>> = model.shells.get(shell)?.nodes.iter().map(|node| model.nodes.get(*node).map(|node| node.position)).collect();
    crate::shell::axes(&positions?)
}

fn tile(model: &AnalysisModel, shell: usize, [direction, rise]: [V3; 2]) -> Option<Tile> {
    let nodes = &model.shells[shell].nodes;
    let corners: Vec<[f64; 2]> = nodes.iter().map(|node| model.nodes[*node].position).map(|point| [point.dot(direction), point.dot(rise)]).collect();
    let range = |axis: usize| corners.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], point| [low.min(point[axis]), high.max(point[axis])]);
    let (along, heights) = (range(0), range(1));
    let at = |x: f64, z: f64| corners.iter().any(|point| (point[0] - x).abs() <= TOLERANCE && (point[1] - z).abs() <= TOLERANCE);
    let rectangle = nodes.len() == 4 && along.into_iter().all(|x| heights.into_iter().all(|z| at(x, z)));
    let [_, _, normal] = axes(model, shell)?;
    let angle = turn_to(model, shell, direction)?;
    rectangle.then_some(Tile { shell, along, heights, kept: heights, angle, upwards: normal.cross(direction).dot(rise) > 0.0 })
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= TOLERANCE
}

/// The tiles by rows, from the base up, one on the other without gaps; None when they are not in rows.
fn rows_of(mut tiles: Vec<Tile>) -> Option<Vec<Row>> {
    tiles.sort_by(|a, b| a.kept[0].total_cmp(&b.kept[0]));
    let mut rows: Vec<Row> = Vec::new();
    for tile in tiles {
        match rows.last_mut().filter(|row| same(row.tiles[0].kept[0], tile.kept[0])) {
            Some(row) => row.tiles.push(tile),
            None => rows.push(Row { tiles: vec![tile] }),
        }
    }
    for row in &mut rows {
        row.tiles.sort_by(|a, b| a.along[0].total_cmp(&b.along[0]));
    }
    let level = |row: &Row| {
        row.tiles.iter().all(|tile| same(tile.kept[1], row.kept()[1])) && row.tiles.windows(2).all(|pair| pair[1].along[0] >= pair[0].along[1] - TOLERANCE)
    };
    (rows.iter().all(level) && rows.windows(2).all(|pair| same(pair[0].kept()[1], pair[1].kept()[0]))).then_some(rows)
}

/// The shells in one plane that `first` reaches through common edges.
fn plane_of(model: &AnalysisModel, first: usize, edges: &BTreeMap<[usize; 2], Vec<usize>>) -> Vec<usize> {
    let normal = |shell: usize| axes(model, shell).map(|[_, _, normal]| normal);
    let mut found = vec![first];
    let mut next = 0;
    while let Some(&shell) = found.get(next) {
        next += 1;
        for other in shell_edges(model, shell).filter_map(|edge| edges.get(&edge)).flatten() {
            let coplanar = normal(shell).zip(normal(*other)).is_some_and(|(a, b)| a.dot(b).abs() > 1.0 - 1.0e-6);
            if coplanar && !found.contains(other) {
                found.push(*other);
            }
        }
    }
    found.sort_unstable();
    found
}

/// The shells on each edge.
fn edges_of(model: &AnalysisModel, shells: impl Iterator<Item = usize>) -> BTreeMap<[usize; 2], Vec<usize>> {
    let mut edges: BTreeMap<[usize; 2], Vec<usize>> = BTreeMap::new();
    for shell in shells {
        shell_edges(model, shell).for_each(|edge| edges.entry(edge).or_default().push(shell));
    }
    edges
}

/// Whether other upright shells share an edge with those of a plane.
fn meets_walls(model: &AnalysisModel, plane: &[usize], edges: &BTreeMap<[usize; 2], Vec<usize>>) -> bool {
    let upright = |shell: &usize| !plane.contains(shell) && wall_direction(model, *shell).is_some();
    plane.iter().flat_map(|shell| shell_edges(model, *shell)).filter_map(|edge| edges.get(&edge)).flatten().any(upright)
}

fn shell_edges(model: &AnalysisModel, shell: usize) -> impl Iterator<Item = [usize; 2]> + '_ {
    let nodes = &model.shells[shell].nodes;
    (0..nodes.len()).map(|index| {
        let (a, b) = (nodes[index], nodes[(index + 1) % nodes.len()]);
        [a.min(b), a.max(b)]
    })
}

impl ShellWall {
    /// The wall that all the shells in one plane make, or why they make none.
    fn of(model: &AnalysisModel, shells: &[usize], not_full: &str, norm: &dyn NormPlugin) -> Result<Self, String> {
        let not_full = || not_full.to_owned();
        let direction = wall_direction(model, shells[0]).ok_or_else(not_full)?;
        let tiles = shells.iter().map(|shell| tile(model, *shell, [direction, UP])).collect::<Option<Vec<_>>>().ok_or_else(not_full)?;
        let wall = Self::full(tiles, [direction, UP]).ok_or_else(not_full)?;
        let alike = |row: &Row| {
            let data = |shell: usize| {
                let owner = &model.shells[shell];
                (owner.thickness, owner.material, model.shell_cover(shell, norm))
            };
            row.tiles.iter().all(|tile| data(tile.shell) == data(row.shell()))
        };
        if !wall.rows.iter().all(alike) {
            return Err(tr("spessore, materiale o copriferro cambiano lungo la stessa fila di gusci").into());
        }
        Ok(wall)
    }

    /// The tiles of a full rectangle.
    fn full(tiles: Vec<Tile>, axes: [V3; 2]) -> Option<Self> {
        let rows = rows_of(tiles)?;
        let full = |row: &Row| {
            row.tiles.windows(2).all(|pair| same(pair[0].along[1], pair[1].along[0])) && (0..2).all(|end| same(row.along()[end], rows[0].along()[end]))
        };
        rows.iter().all(full).then_some(())?;
        Some(Self { axes, rows })
    }
}

impl Row {
    /// The shell its checks are reported on.
    fn shell(&self) -> usize {
        self.tiles[0].shell
    }

    fn heights(&self) -> [f64; 2] {
        self.tiles[0].heights
    }

    fn kept(&self) -> [f64; 2] {
        self.tiles[0].kept
    }

    fn along(&self) -> [f64; 2] {
        [self.tiles[0].along[0], self.tiles[self.tiles.len() - 1].along[1]]
    }

    fn length(&self) -> f64 {
        self.along()[1] - self.along()[0]
    }

    /// The membrane forces of a shell along the wall and upwards, and their shear.
    fn membrane(tile: &Tile, shells: &[ShellResult]) -> [f64; 3] {
        let (sin, cos) = tile.angle.sin_cos();
        let [along, upright, shear] = rotate_shell_tensor(shells[tile.shell].membrane_forces, sin, cos);
        [along, upright, if tile.upwards { shear } else { -shear }]
    }

    fn axial(&self, shells: &[ShellResult]) -> f64 {
        self.tiles.iter().map(|tile| Self::membrane(tile, shells)[1] * (tile.along[1] - tile.along[0])).sum()
    }

    fn shear(&self, shells: &[ShellResult]) -> f64 {
        self.tiles.iter().map(|tile| Self::membrane(tile, shells)[2] * (tile.along[1] - tile.along[0])).sum()
    }

    /// The moment `above` the middle of the row, positive when it pulls the start of the wall. It balances the loads over the row
    /// whatever the mesh, but for the small stiffness of the shells about their normal: it is their work when what stands over them turns.
    fn moment(&self, shells: &[ShellResult], above: f64) -> f64 {
        let middle = (self.along()[0] + self.along()[1]) / 2.0;
        let of_tile = |tile: &Tile| {
            let (sin, cos) = tile.angle.sin_cos();
            let [first, second] = shells[tile.shell].membrane_moments.map(|moments| rotate_shell_tensor(moments, sin, cos));
            let along = cos * first[1] + sin * second[1];
            // The second axis and the shear turn over together.
            let upwards = cos * second[2] - sin * first[2];
            let centre = (tile.along[0] + tile.along[1]) / 2.0 - middle;
            (Self::membrane(tile, shells)[1] * centre + along + upwards) * (tile.along[1] - tile.along[0])
        };
        -self.tiles.iter().map(of_tile).sum::<f64>() - self.shear(shells) * above
    }

    /// The greatest moment and shear per metre across the thickness, taken all along the row.
    fn across(&self, shells: &[ShellResult]) -> [f64; 2] {
        let greatest = |value: &dyn Fn(&Tile) -> f64| self.tiles.iter().map(value).fold(0.0, f64::max) * self.length();
        [
            greatest(&|tile| {
                let (sin, cos) = tile.angle.sin_cos();
                let [_, upright, twist] = rotate_shell_tensor(shells[tile.shell].plate_moments, sin, cos);
                upright.abs() + twist.abs()
            }),
            greatest(&|tile| {
                let (sin, cos) = tile.angle.sin_cos();
                let [first, second] = shells[tile.shell].transverse_shear;
                (second * cos - first * sin).abs()
            }),
        ]
    }

    /// The bars of the row as those of a wall member, whose depths run along the wall: the upright ones where each shell has them, the
    /// level ones the thinnest and the farthest apart.
    fn reinforcement(&self, model: &AnalysisModel, cover: f64) -> MemberReinforcementData {
        let data = |tile: &Tile| &model.project.shell_wall_base_reinforcement[&tile.shell];
        let upright = |tile: &Tile| (data(tile).vertical_diameter, data(tile).vertical_spacing);
        let [start, end] = self.along();
        let mut longitudinal = Vec::new();
        for run in self.tiles.chunk_by(|a, b| upright(a) == upright(b)) {
            let ((diameter, spacing), last) = (upright(&run[0]), &run[run.len() - 1]);
            // Where other bars go on, half a spacing takes the place of the cover.
            let margin = |outer: bool| if outer { cover } else { spacing / 2.0 };
            let low = run[0].along[0] - start + margin(run[0].along[0] == start);
            let high = last.along[1] - start - margin(last.along[1] == end);
            let places = crate::rebar_detail::mesh_places([low, high], 0.0, spacing);
            longitudinal.extend(places.map(|depth| RebarLayerData { position: 0.0, depth, diameter, count: 2 }));
        }
        let diameter = self.level(model, |bars| bars.horizontal_diameter).fold(f64::INFINITY, f64::min);
        MemberReinforcementData {
            longitudinal,
            shear: RcShearReinforcement {
                area: 2.0 * std::f64::consts::PI * diameter.powi(2) / 4.0,
                spacing: self.level(model, |bars| bars.horizontal_spacing).fold(0.0, f64::max),
                stirrup_diameter: diameter,
                stirrup_legs_x: 2,
                // The ties between the two meshes are a datum of their own.
                stirrup_legs_y: 0,
                ..Default::default()
            },
            stirrup_blocks: Vec::new(),
            longitudinal_sections: Vec::new(),
        }
    }

    /// A value of the level bars of each of its shells.
    fn level(&self, model: &AnalysisModel, value: fn(&ShellWallBaseReinforcementData) -> f64) -> impl Iterator<Item = f64> {
        self.tiles.iter().map(move |tile| value(&model.project.shell_wall_base_reinforcement[&tile.shell]))
    }

    /// The fewest ties of its shells; None when one of them does not say.
    fn ties(&self, model: &AnalysisModel) -> Option<f64> {
        let of = |tile: &Tile| model.project.shell_wall_base_reinforcement[&tile.shell].ties_per_square_metre;
        self.tiles.iter().map(of).try_fold(f64::INFINITY, |least, ties| Some(least.min(ties?)))
    }
}

/// Checks the walls that the shells with wall reinforcement make.
pub(crate) fn verify_shell_walls(
    model: &AnalysisModel,
    case: VerificationCase,
    shells: &[ShellResult],
    read: &RowReader,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) {
    let concrete =
        |shell: usize| model.project.material_data.get(&model.shells[shell].material).is_some_and(|data| data.kind == MaterialKind::ReinforcedConcrete);
    let mut left: Vec<usize> = (0..model.shells.len())
        .filter(|shell| {
            model.project.shell_wall_base_reinforcement.contains_key(shell) && !model.project.shell_base_reinforcement.contains_key(shell) && concrete(*shell)
        })
        .collect();
    if left.is_empty() {
        return;
    }
    let edges = edges_of(model, 0..model.shells.len());
    let limit_state = limit_state_for(model, case);
    let kind = crate::verification::resistance_kind(Some(MaterialKind::ReinforcedConcrete), limit_state);
    while let Some(&first) = left.first() {
        let plane = plane_of(model, first, &edges);
        let (own, others): (Vec<usize>, Vec<usize>) = left.into_iter().partition(|shell| plane.contains(shell));
        left = others;
        let mut open = |shell: usize, kind: VerificationKind, reason: UnverifiedReason| {
            report.not_verified.push(UnverifiedCheck { member: None, node: None, case, limit_state, kind, reason, shell: Some(shell) });
        };
        let named = |shell: usize, why: &str| UnverifiedReason::Refused { message: format!("{}: {why}", model.shells[shell].name) };
        let bare = own.iter().any(|shell| !model.project.shell_wall_base_reinforcement[shell].is_valid());
        let not_full = tr("la parete non è un rettangolo pieno di gusci a quattro nodi con armatura da parete");
        let wall = if bare {
            Err(ShellWallReinforcementError::InvalidData.message())
        } else if own.len() != plane.len() {
            // A shell of the plane without wall reinforcement leaves a hole.
            Err(not_full.to_owned())
        } else {
            ShellWall::of(model, &plane, not_full, norm)
        };
        let wall = match wall {
            Ok(wall) => wall,
            Err(why) => {
                own.iter().for_each(|shell| open(*shell, kind, named(*shell, &why)));
                continue;
            }
        };
        let base = wall.rows[0].shell();
        if limit_state == VerificationLimitState::Seismic && !model.project.non_dissipative {
            open(base, VerificationKind::RcWallConfinement, named(base, tr("confinamento, duttilità e scorrimento non verificati per le pareti di gusci")));
        }
        for row in &wall.rows {
            if row.tiles.iter().any(|tile| model.project.shell_wall_base_reinforcement[&tile.shell].zones.is_some()) {
                open(row.shell(), kind, named(row.shell(), tr("barre delle zone rinforzate non contate")));
            }
        }
        match wall.verify(model, case, shells, read, norm) {
            Ok(checked) => report.extend_with(checked),
            Err(error) => {
                open(base, kind, UnverifiedReason::refused(&model.shells[base].name, &error));
                continue;
            }
        }
        let mut lines = vec![tr("la compressione è quella a metà altezza di ogni fila di gusci")];
        if meets_walls(model, &plane, &edges) {
            lines.push(tr("le ali delle pareti che la incontrano non sono contate"));
        }
        for line in lines {
            let message = format!("{}: {line}", model.shells[base].name);
            report.note(VerificationNote { member: None, shell: Some(base), case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
        }
    }
}

impl ShellWall {
    /// The wall as members, one for each row, through the checks of the members; what they find goes back to the shells.
    fn verify(
        &self,
        model: &AnalysisModel,
        case: VerificationCase,
        shells: &[ShellResult],
        read: &RowReader,
        norm: &dyn NormPlugin,
    ) -> Result<VerificationReport, AnalysisError> {
        let pieces: Vec<Piece> = self.rows.iter().enumerate().map(|(row, own)| Piece { rows: row..row + 1, ends: own.heights() }).collect();
        let members = self.members(model, &pieces, norm)?;
        let mut report = self.verify_members(&members, &pieces, case, shells, read, norm)?;
        let mut untied: Vec<UnverifiedCheck> = Vec::new();
        report.entries.retain(|entry| {
            // Only the ties can be none at all.
            let ties = self.rows[entry.member].ties(model).is_none()
                && entry.kind == VerificationKind::RcDetailing
                && !entry.satisfied
                && entry.values.first().is_some_and(|provided| provided.value == 0.0);
            let known = untied.iter().any(|check| check.member == Some(entry.member));
            if ties && !known {
                let name = &members.members[entry.member].name;
                let message = trf("{element}: mancano le legature tra le due reti", &[("element", name)]);
                let (case, limit_state, kind) = (entry.case, entry.limit_state, entry.kind);
                let reason = UnverifiedReason::Refused { message };
                untied.push(UnverifiedCheck { member: Some(entry.member), node: None, case, limit_state, kind, reason, shell: None });
            }
            !ties
        });
        report.not_verified.append(&mut untied);
        self.give_back(&members, &pieces, &mut report);
        Ok(report)
    }

    /// The checks of members that stand for the `pieces` of the wall, each some rows.
    fn verify_members(
        &self,
        members: &AnalysisModel,
        pieces: &[Piece],
        case: VerificationCase,
        shells: &[ShellResult],
        read: &RowReader,
        norm: &dyn NormPlugin,
    ) -> Result<VerificationReport, AnalysisError> {
        let forces = |member: usize, station: f64| {
            let rows = &self.rows[pieces[member].rows.clone()];
            let base = pieces[member].ends[0];
            let [foot, head] = [rows[0].kept()[0] - base, rows[rows.len() - 1].kept()[1] - base];
            // A member that goes on beyond its rows has there the forces of the nearest one.
            let station = if station < foot - TOLERANCE {
                foot
            } else if station > head + TOLERANCE {
                head
            } else {
                station
            };
            let row = rows.iter().find(|row| station <= row.kept()[1] - base + TOLERANCE).unwrap_or(&rows[rows.len() - 1]);
            let [low, high] = row.heights();
            let above = station - (low - base) - (high - low) / 2.0;
            let [moment_z, shear_y] = row.across(shells);
            Ok(MemberForces {
                axial: read(RowForce::Axial, &|shells| row.axial(shells)),
                shear_z: read(RowForce::Shear, &|shells| row.shear(shells)),
                moment_y: read(RowForce::Moment, &|shells| row.moment(shells, above)),
                shear_y,
                moment_z,
                torsion: 0.0,
            })
        };
        let still = vec![[0.0; 6]; members.nodes.len()];
        let mut report = verify_with(members, case, &still, &still, None, None, forces, norm)?;
        // The drift is of the storeys, not of the rows.
        report.entries.retain(|entry| entry.kind != VerificationKind::GlobalDrift);
        report.not_verified.retain(|check| check.kind != VerificationKind::GlobalDrift);
        Ok(report)
    }

    /// What is said of a piece goes to its first shell.
    fn give_back(&self, members: &AnalysisModel, pieces: &[Piece], report: &mut VerificationReport) {
        let owner = |member: usize| self.rows[pieces[member].rows.start].shell();
        for entry in &mut report.entries {
            entry.shell = Some(owner(entry.member));
            entry.member = usize::MAX;
        }
        for check in &mut report.not_verified {
            check.shell = check.member.take().map(owner);
        }
        report.notes.retain_mut(|note| {
            let Some(member) = note.member.take() else { return true };
            note.shell = Some(owner(member));
            if note.not_asked.is_empty() {
                return true;
            }
            // Nothing of a shell asks for these: the wall leaves them not verified.
            note.not_asked.retain(|kind| !matches!(kind, VerificationKind::RcSliding | VerificationKind::RcWallConfinement));
            note.message = crate::due_checks::unasked(&members.members[member].name, &note.not_asked);
            note.not_asked.first().is_some_and(|first| {
                note.kind = *first;
                true
            })
        });
    }

    /// Each of the `pieces` as a member, with the materials of the project and nothing of what it gives to its own members.
    fn frame(&self, model: &AnalysisModel, pieces: &[Piece]) -> AnalysisModel {
        let mut walls = AnalysisModel { project: model.project.clone(), levels: model.levels.clone(), ..AnalysisModel::default() };
        walls.materials.clone_from(&model.materials);
        let project = &mut walls.project;
        for given in [&mut project.member_wall_reinforcements, &mut project.member_wrappings] {
            given.clear();
        }
        project.unchecked_works.clear();
        let first = model.nodes[model.shells[self.rows[0].shell()].nodes[0]].position;
        let middle = (self.rows[0].along()[0] + self.rows[0].along()[1]) / 2.0;
        let [direction, rise] = self.axes;
        let centre = first + direction * (middle - first.dot(direction));
        let at = |height: f64| centre - rise * centre.dot(rise) + rise * height;
        let node = |height: f64| Node { name: String::new(), position: at(height), support: Support::FREE, springs: [0.0; 6], mass: [0.0; 6] };
        walls.nodes = vec![node(pieces[0].ends[0])];
        for (index, piece) in pieces.iter().enumerate() {
            let row = &self.rows[piece.rows.start];
            let owner = &model.shells[row.shell()];
            walls.nodes.push(node(piece.ends[1]));
            walls.sections.push(Section::rectangular("", owner.thickness, row.length()));
            walls.members.push(Member {
                name: owner.name.clone(),
                start: index,
                end: index + 1,
                material: owner.material,
                section: index,
                kind: if rise == UP { MemberKind::Wall } else { MemberKind::Beam },
                releases: [[false; 3]; 2],
                foundation: None,
                source_element: None,
                // The depth of the section runs along the wall.
                angle: if rise == UP { (-direction.x).atan2(direction.y) } else { 0.0 },
            });
        }
        walls
    }

    fn members(&self, model: &AnalysisModel, pieces: &[Piece], norm: &dyn NormPlugin) -> Answer<AnalysisModel> {
        let mut walls = self.frame(model, pieces);
        for (index, row) in self.rows.iter().enumerate() {
            let owner = &model.shells[row.shell()];
            // Each value of it is that of the wall itself.
            let compression = RcWallCompressionInput {
                wall_length: row.length(),
                wall_thickness: owner.thickness,
                axial_compression: 0.0,
                shear_demand: 0.0,
                critical_region: false,
            };
            walls.member_verification.insert(
                index,
                MemberVerificationData {
                    rc_wall_compression: Some(compression),
                    rc_wall_ties: row.ties(model),
                    rc_wall_thickest_level_bar: Some(row.level(model, |bars| bars.horizontal_diameter).fold(0.0, f64::max)),
                    ..Default::default()
                },
            );
            let cover = model.shell_cover(row.shell(), norm)?;
            walls.member_covers.insert(index, cover);
            walls.member_reinforcement.insert(index, row.reinforcement(model, cover));
        }
        Ok(walls)
    }
}
