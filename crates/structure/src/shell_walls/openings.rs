// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The one way a wall of shells is cut by its openings, and where its data change: upright stretches, and spandrels above and below the
//! openings. Every level cut of the wall is made of its stretches, and nothing is left out.

use super::{Row, Tile, rows_of, same};
use crate::rc_wall_model::TOLERANCE;
use std::ops::Range;

/// Some rows of the wall between two distances along it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Part {
    pub rows: Range<usize>,
    pub along: [f64; 2],
}

pub(super) struct Cut {
    pub rows: Vec<Row>,
    /// From the base up: the piers, and the solid bands over the whole length.
    pub stretches: Vec<Part>,
    /// With whether the openings leave their span defined.
    pub spandrels: Vec<(Part, bool)>,
}

#[derive(Debug, PartialEq)]
pub(super) enum Uncut {
    /// No rectangle with rectangular openings.
    Outline,
    /// The data change along a line that turns within the wall.
    Change,
}

/// Tiles side by side, as intervals.
fn spans(tiles: &[Tile], together: impl Fn(&Tile, &Tile) -> bool) -> Vec<[f64; 2]> {
    let chunks = tiles.chunk_by(|a, b| same(a.along[1], b.along[0]) && together(a, b));
    chunks.map(|chunk| [chunk[0].along[0], chunk[chunk.len() - 1].along[1]]).collect()
}

fn alike(a: [f64; 2], b: [f64; 2]) -> bool {
    same(a[0], b[0]) && same(a[1], b[1])
}

fn overlap(a: [f64; 2], b: [f64; 2]) -> bool {
    a[0] < b[1] - TOLERANCE && b[0] < a[1] - TOLERANCE
}

/// The rectangular openings of rows that all go from one end of the wall to the other.
fn openings(rows: &[Row]) -> Option<Vec<Part>> {
    let mut found: Vec<Part> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if !alike(row.along(), rows[0].along()) {
            return None;
        }
        for pair in spans(&row.tiles, |_, _| true).windows(2) {
            let gap = [pair[0][1], pair[1][0]];
            match found.iter_mut().find(|opening| opening.rows.end == index && overlap(opening.along, gap)) {
                Some(opening) if alike(opening.along, gap) => opening.rows.end += 1,
                Some(_) => return None,
                None => found.push(Part { rows: index..index + 1, along: gap }),
            }
        }
    }
    Some(found)
}

/// Cuts a wall whose tiles have some `data`.
pub(super) fn cut<T: PartialEq>(tiles: Vec<Tile>, data: impl Fn(&Tile) -> T) -> Result<Cut, Uncut> {
    let rows = rows_of(tiles).ok_or(Uncut::Outline)?;
    let openings = openings(&rows).ok_or(Uncut::Outline)?;
    if rows.windows(2).any(|pair| turns(&pair[0], &pair[1], &data)) {
        return Err(Uncut::Change);
    }
    let mut stretches: Vec<Part> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        for along in spans(&row.tiles, |a, b| data(a) == data(b)) {
            let goes_on = |part: &&mut Part| {
                part.rows.end == index
                    && alike(part.along, along)
                    && within(&rows[index - 1], along).zip(within(row, along)).is_some_and(|(below, above)| data(below) == data(above))
            };
            match stretches.iter_mut().find(goes_on) {
                Some(part) => part.rows.end += 1,
                None => stretches.push(Part { rows: index..index + 1, along }),
            }
        }
    }
    let mut spandrels: Vec<(Part, bool)> = Vec::new();
    for opening in &openings {
        let others = || openings.iter().filter(|other| *other != opening && overlap(other.along, opening.along));
        let above = others().filter(|other| other.rows.start >= opening.rows.end).min_by_key(|other| other.rows.start);
        let below = others().filter(|other| other.rows.end <= opening.rows.start).max_by_key(|other| other.rows.end);
        let clear = |other: Option<&Part>| other.is_none_or(|other| alike(other.along, opening.along));
        for (rows, defined) in [
            (below.map_or(0, |other| other.rows.end)..opening.rows.start, clear(below)),
            (opening.rows.end..above.map_or(rows.len(), |other| other.rows.start), clear(above)),
        ] {
            let part = Part { rows, along: opening.along };
            if !part.rows.is_empty() && !spandrels.iter().any(|(known, _)| *known == part) {
                spandrels.push((part, defined));
            }
        }
    }
    Ok(Cut { rows, stretches, spandrels })
}

fn within(row: &Row, along: [f64; 2]) -> Option<&Tile> {
    row.tiles.iter().find(|tile| overlap(tile.along, along))
}

/// Whether a line where the data change turns between two rows, with masonry all round: three quarters are alike, or the opposite ones.
fn turns<T: PartialEq>(below: &Row, above: &Row, data: &impl Fn(&Tile) -> T) -> bool {
    let near = 4.0 * TOLERANCE;
    below.tiles.iter().chain(&above.tiles).map(|tile| tile.along[0]).any(|x| {
        let round = [(below, [x - near, x]), (below, [x, x + near]), (above, [x, x + near]), (above, [x - near, x])];
        let round: Option<Vec<T>> = round.into_iter().map(|(row, along)| within(row, along).map(data)).collect();
        round.is_some_and(|round| {
            let changes: Vec<usize> = (0..4).filter(|side| round[*side] != round[(side + 1) % 4]).collect();
            matches!(changes[..], [first, second] if second - first != 2) || changes.len() == 4 && (round[0] == round[2] || round[1] == round[3])
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One tile of a metre for each letter, the first line at the top; a dot is an opening.
    fn drawn(lines: &[&str]) -> Result<Cut, Uncut> {
        let mut tiles = Vec::new();
        let mut letters = Vec::new();
        for (row, line) in lines.iter().rev().enumerate() {
            for (column, letter) in line.chars().enumerate().filter(|(_, letter)| *letter != '.') {
                let [along, heights] = [column, row].map(|start| [start as f64, start as f64 + 1.0]);
                tiles.push(Tile { shell: letters.len(), along, heights, kept: heights, angle: 0.0, upwards: true });
                letters.push(letter);
            }
        }
        cut(tiles, |tile| letters[tile.shell])
    }

    fn part(rows: Range<usize>, along: [f64; 2]) -> Part {
        Part { rows, along }
    }

    #[test]
    fn a_window_and_a_door_leave_piers_and_spandrels() {
        let cut = drawn(&["aaaaa", "a.a.a", "aaa.a"]).unwrap_or_else(|why| panic!("{why:?}"));
        let piers = [part(0..1, [0.0, 3.0]), part(0..2, [4.0, 5.0]), part(1..2, [0.0, 1.0]), part(1..2, [2.0, 3.0]), part(2..3, [0.0, 5.0])];
        assert_eq!(cut.stretches, piers);
        assert_eq!(cut.spandrels, [(part(2..3, [3.0, 4.0]), true), (part(0..1, [1.0, 2.0]), true), (part(2..3, [1.0, 2.0]), true)]);
    }

    #[test]
    fn openings_out_of_line_leave_the_spandrel_between_them_undefined() {
        let cut = drawn(&["aaaaa", "aa..a", "aaaaa", "a..aa", "aaaaa"]).unwrap_or_else(|why| panic!("{why:?}"));
        let undefined: Vec<_> = cut.spandrels.iter().filter(|(_, defined)| !defined).map(|(part, _)| part.rows.clone()).collect();
        assert_eq!(undefined, [2..3, 2..3]);
        assert_eq!(drawn(&["aaaa", "a..a", "aa.a", "aaaa"]).err(), Some(Uncut::Outline));
        assert_eq!(drawn(&["aaaa", ".aaa", "aaaa"]).err(), Some(Uncut::Outline));
    }

    #[test]
    fn straight_changes_make_parts_and_a_turning_one_none() {
        let upright = drawn(&["aab", "aab"]).unwrap_or_else(|why| panic!("{why:?}"));
        assert_eq!(upright.stretches, [part(0..2, [0.0, 2.0]), part(0..2, [2.0, 3.0])]);
        let level = drawn(&["aaa", "bbb"]).unwrap_or_else(|why| panic!("{why:?}"));
        assert_eq!(level.stretches, [part(0..1, [0.0, 3.0]), part(1..2, [0.0, 3.0])]);
        // A thinner wall under a window turns only at its corners.
        assert_eq!(drawn(&["aaa", "a.a", "aba"]).unwrap_or_else(|why| panic!("{why:?}")).stretches.len(), 4);
        for turning in [["aab", "aaa"], ["abb", "aab"]] {
            assert!(drawn(&turning).is_err(), "{turning:?}");
        }
        assert_eq!(drawn(&["ab", "ba"]).err(), Some(Uncut::Change));
    }
}
