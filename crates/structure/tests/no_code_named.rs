// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The core names no code of practice and no clause: they are in the modules, or in `docs/behaviour/sources.md`.
use std::path::{Path, PathBuf};

/// The Italian for "circular", the label of a round plate.
const NOT_A_CODE: &str = "tr(\"Circolare\")";

fn sources(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("folder") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            sources(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

/// An equation in brackets, as "[1.2.3a]" or "[C1.2.3]": two points between digits, that no array of numbers has.
fn names_an_equation(line: &str) -> bool {
    line.split('[').skip(1).filter_map(|rest| rest.split_once(']')).any(|(inside, _)| {
        let number = inside.strip_prefix('C').unwrap_or(inside).trim_end_matches(|last: char| last.is_ascii_lowercase());
        let parts: Vec<&str> = number.split('.').collect();
        parts.len() >= 3 && parts.iter().all(|part| !part.is_empty() && part.chars().all(|digit| digit.is_ascii_digit()))
    })
}

fn names_a_code(line: &str) -> bool {
    let line = line.replace(NOT_A_CODE, "");
    ["NTC", "Circolare", "§", "EN 19", "CNR-DT"].iter().any(|name| line.contains(name)) || names_an_equation(&line)
}

#[test]
fn the_core_names_no_code() {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    assert!(files.len() > 100, "{} files read", files.len());
    let mut found = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).expect("source");
        found.extend(text.lines().enumerate().filter(|(_, line)| names_a_code(line)).map(|(index, line)| format!("{}:{}: {line}", file.display(), index + 1)));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn the_search_sees_what_it_is_for() {
    for named in ["/// NTC 2018", "// Circolare 2019", "// §7", "// EN 1993", "// CNR-DT 200", "// θ [7.3.3]", "// [C8.7.2.7a]"] {
        assert!(names_a_code(named), "{named}");
    }
    for plain in [r#"Circular => tr("Circolare"),"#, "let a = [0.0; 6];", "[0.1, 0.2]", "model[1]"] {
        assert!(!names_a_code(plain), "{plain}");
    }
}
