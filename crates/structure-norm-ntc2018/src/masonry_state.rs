// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Circolare 7/2019 §C8.5.3.1: the types of existing masonry, tab. C8.5.I, and what betters them, tab. C8.5.II.

use bimopen_structure_norm_api::{
    Answer, Choice, ChoiceId, Clause, MasonryCondition, MasonryImprovement, MasonryReference, MasonryWork, MasonryWorkKind as Work, Refusal,
};

const CLAUSE: &str = "Circolare 7/2019 tab. C8.5.II";
/// A thick wall asks for less than the table, which does not say how much.
const THICK: f64 = 0.70;
/// A mortar of bricks is good above it.
const GOOD_BRICK_MORTAR: f64 = 2.0e6;

struct Type {
    id: &'static str,
    name: &'static str,
    /// f, τ0, fv0, E, G in N/mm² and w in kN/m³.
    reference: ([f64; 2], [f64; 2], Option<[f64; 2]>, [f64; 2], [f64; 2], [f64; 2]),
    /// Good mortar, courses, connection.
    state: [Option<f64>; 3],
    /// Injections, reinforced plaster, reinforced repointing.
    works: [Option<f64>; 3],
    greatest: f64,
}

const BRICKS: &str = "SolidBricks";
const HOLLOW: &str = "HollowBricks";

const TYPES: [Type; 8] = [
    Type {
        id: "Rubble",
        name: "Pietrame disordinato",
        reference: ([1.0, 2.0], [0.018, 0.032], None, [690.0, 1050.0], [230.0, 350.0], [19.0, 19.0]),
        state: [Some(1.5), Some(1.3), Some(1.5)],
        works: [Some(2.0), Some(2.5), Some(1.6)],
        greatest: 3.5,
    },
    Type {
        id: "RoughHewn",
        name: "Conci sbozzati, paramenti disomogenei",
        reference: ([2.0, 2.0], [0.035, 0.051], None, [1020.0, 1440.0], [340.0, 480.0], [20.0, 20.0]),
        state: [Some(1.4), Some(1.2), Some(1.5)],
        works: [Some(1.7), Some(2.0), Some(1.5)],
        greatest: 3.0,
    },
    Type {
        id: "SplitStone",
        name: "Pietre a spacco ben tessute",
        reference: ([2.6, 3.8], [0.056, 0.074], None, [1500.0, 1980.0], [500.0, 660.0], [21.0, 21.0]),
        state: [Some(1.3), Some(1.1), Some(1.3)],
        works: [Some(1.5), Some(1.5), Some(1.4)],
        greatest: 2.4,
    },
    Type {
        id: "IrregularSoftStone",
        name: "Pietra tenera irregolare",
        reference: ([1.4, 2.2], [0.028, 0.042], None, [900.0, 1260.0], [300.0, 420.0], [13.0, 16.0]),
        state: [Some(1.5), Some(1.2), Some(1.3)],
        works: [Some(1.4), Some(1.7), Some(1.1)],
        greatest: 2.0,
    },
    Type {
        id: "RegularSoftStone",
        name: "Conci regolari di pietra tenera",
        reference: ([2.0, 3.2], [0.04, 0.08], Some([0.10, 0.19]), [1200.0, 1620.0], [400.0, 500.0], [13.0, 16.0]),
        state: [Some(1.6), None, Some(1.2)],
        works: [Some(1.2), Some(1.5), Some(1.2)],
        greatest: 1.8,
    },
    Type {
        id: "SquaredStone",
        name: "Blocchi lapidei squadrati",
        reference: ([5.8, 8.2], [0.09, 0.12], Some([0.18, 0.28]), [2400.0, 3300.0], [800.0, 1100.0], [22.0, 22.0]),
        state: [Some(1.2), None, Some(1.2)],
        works: [Some(1.2), Some(1.2), None],
        greatest: 1.4,
    },
    Type {
        id: BRICKS,
        name: "Mattoni pieni e malta di calce",
        reference: ([2.6, 4.3], [0.05, 0.13], Some([0.13, 0.27]), [1200.0, 1800.0], [400.0, 600.0], [18.0, 18.0]),
        // The first goes by the strength of the mortar.
        state: [None, None, Some(1.3)],
        works: [Some(1.2), Some(1.5), Some(1.2)],
        greatest: 1.8,
    },
    Type {
        id: HOLLOW,
        name: "Mattoni semipieni e malta cementizia",
        reference: ([5.0, 8.0], [0.08, 0.17], Some([0.20, 0.36]), [3500.0, 5600.0], [875.0, 1400.0], [15.0, 15.0]),
        state: [Some(1.2), None, None],
        works: [None, Some(1.3), None],
        greatest: 1.3,
    },
];

/// Of blocks with more than 15 % of holes.
pub fn is_hollow(masonry: &ChoiceId) -> bool {
    masonry.as_str() == HOLLOW
}

pub fn types() -> Vec<Choice> {
    TYPES.iter().map(|row| Choice::new(row.id, row.name)).collect()
}

fn type_of(masonry: &ChoiceId) -> Answer<&'static Type> {
    TYPES.iter().find(|row| row.id == masonry.as_str()).ok_or_else(|| Refusal::invalid(format!("type of masonry {masonry}")))
}

pub fn reference(masonry: &ChoiceId) -> Answer<MasonryReference> {
    let (compression, diagonal, sliding, elastic, shear, weight) = type_of(masonry)?.reference;
    let times = |factor: f64| move |range: [f64; 2]| range.map(|value| factor * value);
    let stress = times(1.0e6);
    Ok(MasonryReference {
        compression: stress(compression),
        diagonal_shear: stress(diagonal),
        sliding_shear: sliding.map(stress),
        elastic_modulus: stress(elastic),
        shear_modulus: stress(shear),
        unit_weight: times(1.0e3)(weight),
    })
}

fn not_admitted(why: &str) -> Refusal {
    Refusal::NotAdmitted { clause: Clause::new(CLAUSE), why: why.into() }
}

fn given(coefficient: Option<f64>, what: &str) -> Answer<f64> {
    coefficient.ok_or_else(|| not_admitted(&format!("no coefficient for {what} of this masonry")))
}

/// The greatest coefficient of a work, or the one that the engineer gives within it.
fn of_work(work: &MasonryWork, table: Option<f64>, what: &str, lesser: bool) -> Answer<f64> {
    let greatest = given(table, what)?;
    match work.coefficient {
        Some(own) if (1.0..=greatest).contains(&own) => Ok(own),
        Some(own) => Err(Refusal::out_of_range(format!("coefficient for {what}"), own, [1.0, greatest], CLAUSE)),
        None if lesser => Err(Refusal::missing(format!("coefficient for {what} on a thick wall or on one face"))),
        None => Ok(greatest),
    }
}

pub fn improvement(condition: &MasonryCondition) -> Answer<MasonryImprovement> {
    let row = type_of(&condition.masonry)?;
    if !(condition.thickness.is_finite() && condition.thickness > 0.0) {
        return Err(Refusal::invalid("thickness of the wall"));
    }
    let done = |kind: Work| condition.works.iter().find(|work| work.kind == kind);
    let (plaster, repointing) = (done(Work::ReinforcedPlaster), done(Work::ReinforcedRepointing));
    if plaster.is_some() && repointing.is_some() {
        return Err(not_admitted("reinforced plaster together with reinforced repointing"));
    }
    let (stiff, bars) = (done(Work::ShearConnectors), done(Work::TensionBars));
    if (plaster.is_some() || repointing.is_some()) && !(condition.connected || condition.tied || stiff.is_some() || bars.is_some()) {
        return Err(Refusal::missing("connections across the wall, that the plaster and the repointing need"));
    }
    // Each as compression, diagonal, sliding, moduli.
    let mut state = Vec::new();
    if condition.good_mortar {
        let mortar = if row.id == BRICKS { brick_mortar(condition.mortar_strength)? } else { given(row.state[0], "a good mortar")? };
        state.push((mortar, [mortar; 4]));
    }
    if condition.courses {
        let courses = given(row.state[1], "the courses")?;
        state.push((courses, [courses, courses, 1.0, 1.0]));
    }
    if condition.connected && plaster.is_none() {
        let connection = given(row.state[2], "the connection")?;
        state.push((connection, [connection, connection, connection, 1.0]));
    }
    // At most the two greatest of the state.
    state.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut factors = state.into_iter().take(2).map(|(_, factors)| factors).collect::<Vec<_>>();
    if let Some(work) = done(Work::Injections) {
        factors.push([of_work(work, row.works[0], "the injections", false)?; 4]);
    }
    let thick = condition.thickness > THICK;
    if let Some(work) = plaster {
        factors.push([of_work(work, row.works[1], "the reinforced plaster", thick || !work.both_faces)?; 4]);
    }
    if let Some(work) = repointing {
        let coefficient = of_work(work, row.works[2], "the reinforced repointing", thick)?;
        // Half of it on the moduli.
        factors.push([coefficient, coefficient, coefficient, 1.0 + (coefficient - 1.0) / 2.0]);
    }
    // The ties are already in the plaster, in the repointing and in a wall that was connected.
    if !condition.connected && plaster.is_none() && repointing.is_none() {
        if let Some(work) = stiff {
            let connection = of_work(work, row.state[2], "the connection", false)?;
            factors.push([connection, connection, connection, 1.0]);
        } else if let Some(work) = bars {
            factors.push([of_work(work, row.state[2], "the connection", false)?, 1.0, 1.0, 1.0]);
        }
    }
    let [compression, diagonal_shear, sliding_shear, moduli] =
        std::array::from_fn(|index| factors.iter().map(|factors| factors[index]).product::<f64>().min(row.greatest));
    Ok(MasonryImprovement { compression, diagonal_shear, sliding_shear, moduli, to_confirm: done(Work::Injections).is_some() })
}

/// fm^0.35, fm in N/mm².
fn brick_mortar(strength: Option<f64>) -> Answer<f64> {
    let strength = strength.ok_or_else(|| Refusal::missing("mean compressive strength of the mortar"))?;
    if !(strength.is_finite() && strength > GOOD_BRICK_MORTAR) {
        return Err(Refusal::out_of_range("strength of a good mortar", strength, [GOOD_BRICK_MORTAR, f64::INFINITY], CLAUSE));
    }
    Ok((strength / 1.0e6).powf(0.35))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn condition(masonry: &str, works: &[Work]) -> MasonryCondition {
        MasonryCondition {
            masonry: masonry.into(),
            thickness: 0.50,
            good_mortar: false,
            mortar_strength: None,
            courses: false,
            connected: false,
            tied: false,
            works: works.iter().map(|kind| MasonryWork { kind: *kind, both_faces: true, coefficient: None }).collect(),
        }
    }

    #[track_caller]
    fn is(condition: &MasonryCondition, expected: [f64; 4]) {
        let found = improvement(condition).expect("improvement");
        for (found, expected) in [found.compression, found.diagonal_shear, found.sliding_shear, found.moduli].into_iter().zip(expected) {
            assert!((found - expected).abs() < 1.0e-9, "{found} {expected}");
        }
    }

    /// Of 1.5, 1.3 and 1.5 only the two greatest: 2.25, and 1.5 on the moduli. Alone, 1.3 on f and τ0 and not on fv0.
    #[test]
    fn at_most_two_effects_of_the_state_count() {
        let whole = MasonryCondition { good_mortar: true, courses: true, connected: true, ..condition("Rubble", &[]) };
        is(&whole, [2.25, 2.25, 2.25, 1.5]);
        is(&MasonryCondition { courses: true, ..condition("Rubble", &[]) }, [1.3, 1.3, 1.0, 1.0]);
        is(&condition("Rubble", &[]), [1.0; 4]);
    }

    /// 2.25·2 is over 3.5; 1.5·2 = 3 on the moduli.
    #[test]
    fn the_whole_is_within_the_greatest_coefficient() {
        is(&MasonryCondition { good_mortar: true, connected: true, ..condition("Rubble", &[Work::Injections]) }, [3.5, 3.5, 3.5, 3.0]);
        is(&condition("SplitStone", &[Work::Injections, Work::ShearConnectors]), [1.95, 1.95, 1.95, 1.5]);
    }

    /// A connected wall under the plaster: 1.5 and not 1.3·1.5.
    #[test]
    fn the_plaster_has_the_connection_in_it() {
        is(&MasonryCondition { connected: true, ..condition("SplitStone", &[Work::ReinforcedPlaster]) }, [1.5; 4]);
        is(&condition("SplitStone", &[Work::ReinforcedPlaster, Work::ShearConnectors]), [1.5; 4]);
        assert!(matches!(improvement(&condition("SplitStone", &[Work::ReinforcedPlaster])), Err(Refusal::MissingDatum { .. })));
        let both = MasonryCondition { tied: true, ..condition("SplitStone", &[Work::ReinforcedPlaster, Work::ReinforcedRepointing]) };
        assert!(matches!(improvement(&both), Err(Refusal::NotAdmitted { .. })));
    }

    /// 1.6, and half of the increase on the moduli; bars in tension only better f.
    #[test]
    fn the_repointing_and_the_bars_have_less() {
        is(&MasonryCondition { tied: true, ..condition("Rubble", &[Work::ReinforcedRepointing]) }, [1.6, 1.6, 1.6, 1.3]);
        is(&condition("Rubble", &[Work::TensionBars]), [1.5, 1.0, 1.0, 1.0]);
    }

    /// 4^0.35 = 1.6245.
    #[test]
    fn the_mortar_of_bricks_goes_by_its_strength() {
        let bricks = |mortar_strength| MasonryCondition { good_mortar: true, mortar_strength, ..condition(BRICKS, &[]) };
        is(&bricks(Some(4.0e6)), [1.624_504_792_712_471; 4]);
        assert!(matches!(improvement(&bricks(None)), Err(Refusal::MissingDatum { .. })));
        assert!(matches!(improvement(&bricks(Some(2.0e6))), Err(Refusal::OutOfRange { .. })));
    }

    #[test]
    fn what_the_table_leaves_open_is_asked_for() {
        let plaster = |thickness, both_faces, coefficient| MasonryCondition {
            thickness,
            tied: true,
            works: vec![MasonryWork { kind: Work::ReinforcedPlaster, both_faces, coefficient }],
            ..condition("Rubble", &[])
        };
        for open in [plaster(0.80, true, None), plaster(0.50, false, None)] {
            assert!(matches!(improvement(&open), Err(Refusal::MissingDatum { .. })));
        }
        is(&plaster(0.80, true, Some(1.8)), [1.8; 4]);
        assert!(matches!(improvement(&plaster(0.50, true, Some(2.6))), Err(Refusal::OutOfRange { .. })));
        for none in [condition("HollowBricks", &[Work::Injections]), MasonryCondition { courses: true, ..condition(BRICKS, &[]) }] {
            assert!(matches!(improvement(&none), Err(Refusal::NotAdmitted { .. })));
        }
        assert!(improvement(&condition("Unknown", &[])).is_err());
    }

    #[test]
    fn each_type_has_its_values() {
        assert_eq!(types().len(), 8);
        for choice in types() {
            let values = reference(&choice.id).expect("values");
            let ordered = |range: [f64; 2]| range[0] > 0.0 && range[0] <= range[1];
            assert!([values.compression, values.diagonal_shear, values.elastic_modulus, values.shear_modulus, values.unit_weight].into_iter().all(ordered));
            assert!(values.sliding_shear.is_none_or(|range| ordered(range) && range[0] > values.diagonal_shear[0]));
        }
        assert_eq!(reference(&BRICKS.into()).expect("bricks").compression, [2.6e6, 4.3e6]);
    }
}
