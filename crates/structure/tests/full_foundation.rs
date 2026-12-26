// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{
    AnalysisError,
    foundation::{full_contact_foundation_stiffness, full_contact_foundation_stiffness_with_faces},
};

const L: f64 = 2.0;
const B: f64 = 0.5;
const H: f64 = 0.4;
const KN: f64 = 2.0e6;
const KT: f64 = 1.0e6;

fn total(stiffness: &[[f64; 12]; 12], dof: usize) -> f64 {
    [dof, dof + 6].into_iter().flat_map(|row| [dof, dof + 6].map(move |column| (row, column))).map(|(row, column)| stiffness[row][column]).sum()
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() / expected.abs().max(1.0) < 1.0e-10, "actual={actual}, expected={expected}");
}

#[test]
fn six_face_translations_match_hand_integrated_areas() {
    let stiffness = full_contact_foundation_stiffness(L, B, H, KN, KT).expect("valid foundation");
    close(total(&stiffness, 0), KT * (2.0 * B * L + 2.0 * H * L) + KN * 2.0 * B * H);
    close(total(&stiffness, 1), KT * (2.0 * B * L + 2.0 * B * H) + KN * 2.0 * H * L);
    close(total(&stiffness, 2), KT * (2.0 * H * L + 2.0 * B * H) + KN * 2.0 * B * L);
}

#[test]
fn six_face_torsion_matches_hand_integrated_lever_arms() {
    let stiffness = full_contact_foundation_stiffness(L, B, H, KN, KT).expect("valid foundation");
    let top_bottom = 2.0 * (KT * H.powi(2) * B * L / 4.0 + KN * B.powi(2) * B * L / 12.0);
    let sides = 2.0 * (KN * H.powi(2) * H * L / 12.0 + KT * B.powi(2) * H * L / 4.0);
    let ends = 2.0 * KT * (H.powi(2) * B * H / 12.0 + B.powi(2) * B * H / 12.0);
    let normal = full_contact_foundation_stiffness(L, B, H, KN, 0.0).expect("normal modulus");
    close(total(&normal, 3), 2.0 * KN * B.powi(2) * B * L / 12.0 + 2.0 * KN * H.powi(2) * H * L / 12.0);
    let tangent = full_contact_foundation_stiffness(L, B, H, 0.0, KT).expect("tangent modulus");
    close(total(&tangent, 3), 2.0 * KT * H.powi(2) * B * L / 4.0 + 2.0 * KT * B.powi(2) * H * L / 4.0 + ends);
    close(total(&stiffness, 3), top_bottom + sides + ends);
}

#[test]
fn full_contact_geometry_is_validated() {
    assert!(matches!(full_contact_foundation_stiffness(0.0, B, H, KN, KT), Err(AnalysisError::InvalidProperties { .. })));
    assert!(matches!(full_contact_foundation_stiffness(L, B, -1.0, KN, KT), Err(AnalysisError::InvalidProperties { .. })));
    assert!(matches!(full_contact_foundation_stiffness(L, B, H, -1.0, KT), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn selected_contact_faces_remove_only_their_integrated_contributions() {
    let mut faces = [true; 6];
    faces[0] = false;
    faces[2] = false;
    faces[4] = false;
    let selected = full_contact_foundation_stiffness_with_faces(L, B, H, KN, KT, faces).expect("selected faces");
    let full = full_contact_foundation_stiffness(L, B, H, KN, KT).expect("all faces");
    let removed = full_contact_foundation_stiffness_with_faces(L, B, H, KN, KT, [true, false, true, false, true, false]).expect("removed faces");
    for row in 0..12 {
        for column in 0..12 {
            close(selected[row][column] + removed[row][column], full[row][column]);
        }
    }
    close(total(&selected, 2), KT * (H * L + B * H) + KN * B * L);
    assert_eq!(full_contact_foundation_stiffness_with_faces(L, B, H, KN, KT, [false; 6]).expect("empty selection"), [[0.0; 12]; 12]);
}
