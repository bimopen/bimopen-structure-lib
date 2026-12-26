// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The behaviour factors of tab. 7.3.II for the structures that are not of masonry.

use bimopen_structure_norm_api::{
    Answer, Refusal, SeismicLayout as Layout, SeismicStructure, SeismicSystem as System, SteelBracing, StructureBehaviour, StructureBehaviourReading,
};

const TABLE: &str = "NTC 2018 tab. 7.3.II";

/// A row of the table: the greatest q0 and whether αu/α1 multiplies it; without it q0 is all there is.
struct Row {
    greatest: f64,
    multiplied: bool,
    /// αu/α1 of a regular plan without a nonlinear analysis.
    ratio: f64,
    open: bool,
}

pub fn structure(behaviour: &StructureBehaviour) -> Answer<StructureBehaviourReading> {
    let StructureBehaviour { q0, overstrength_ratio, wall_factor, .. } = *behaviour;
    let high = crate::capacity::is_high(&behaviour.ductility)?;
    let Row { greatest, multiplied, ratio, open } = match behaviour.structure {
        SeismicStructure::Concrete => concrete(behaviour, high),
        SeismicStructure::Steel | SeismicStructure::Composite => steel(behaviour, high)?,
        SeismicStructure::Timber => {
            // The rows go by the joints, that the data do not tell: no q0 is over that of the nailed panels with nailed floors.
            Row { greatest: if high { 5.0 } else { 3.0 }, multiplied: false, ratio: 1.0, open: true }
        }
    };
    if !(1.0..=greatest).contains(&q0) {
        return Err(Refusal::out_of_range("q0", q0, [1.0, greatest], TABLE));
    }
    if !(overstrength_ratio >= 1.0 && overstrength_ratio.is_finite()) {
        return Err(Refusal::invalid("αu/α1"));
    }
    if !multiplied && overstrength_ratio > 1.0 {
        return Err(Refusal::out_of_range("αu/α1", overstrength_ratio, [1.0, 1.0], TABLE));
    }
    let kw = greatest_wall_factor(behaviour)?;
    if !(wall_factor > 0.0 && wall_factor <= kw + 1.0e-9) {
        return Err(Refusal::out_of_range("kw", wall_factor, [0.0, kw], "NTC 2018 §7.3.1"));
    }
    // §7.3.1: half way to 1 in a plan that is not regular.
    let ratio = if behaviour.regular_plan { ratio } else { (1.0 + ratio) / 2.0 };
    Ok(StructureBehaviourReading { overstrength_ratio: ratio, open })
}

/// Circolare 7/2019 §C8.5.5.2, of q with the regularity.
pub fn existing(structure: SeismicStructure) -> Answer<f64> {
    match structure {
        SeismicStructure::Concrete | SeismicStructure::Steel => Ok(3.0),
        SeismicStructure::Composite | SeismicStructure::Timber => {
            Err(Refusal::not_covered("q of an existing structure of timber or composite, for which Circolare 7/2019 §C8.5.5 gives none"))
        }
    }
}

/// kw of §7.3.1: (1 + α0)/3 between 0.5 and 1 where the walls govern or the structure is torsionally deformable.
fn greatest_wall_factor(behaviour: &StructureBehaviour) -> Answer<f64> {
    if !behaviour.walls && !matches!(behaviour.system, System::UncoupledWalls | System::TorsionallyDeformable) {
        return Ok(1.0);
    }
    if !(behaviour.wall_slenderness.is_finite() && behaviour.wall_slenderness > 0.0) {
        return Err(Refusal::invalid("height over length of the walls"));
    }
    Ok(((1.0 + behaviour.wall_slenderness) / 3.0).clamp(0.5, 1.0))
}

/// αu/α1 of §7.4.3.2.
fn concrete(behaviour: &StructureBehaviour, high: bool) -> Row {
    let [a, b] = match behaviour.system {
        System::Frames => [(4.5, true), (3.0, true)],
        System::UncoupledWalls => [(4.0, true), (3.0, false)],
        System::TorsionallyDeformable => [(3.0, false), (2.0, false)],
        System::InvertedPendulum => [(2.0, false), (1.5, false)],
        System::FramedPendulum => [(3.5, false), (2.5, false)],
    };
    let (greatest, multiplied) = if high { a } else { b };
    let ratio = match behaviour.layout {
        Layout::OneStoreyFrame | Layout::UncoupledWalls => 1.1,
        Layout::OneBayFrame | Layout::CoupledWalls => 1.2,
        Layout::Frame => 1.3,
        Layout::TwoUncoupledWalls => 1.0,
    };
    Row { greatest, multiplied, ratio, open: false }
}

/// αu/α1 of §7.5.2.2, for the composite structures too by §7.6.2.2. A V has the least q0 of the bracings; other concentric ones have αu/α1 only together
/// with frames, that the data do not tell.
fn steel(behaviour: &StructureBehaviour, high: bool) -> Answer<Row> {
    let by_layout = match behaviour.layout {
        Layout::OneStoreyFrame => 1.1,
        Layout::OneBayFrame => 1.2,
        Layout::Frame if behaviour.eccentric => 1.2,
        Layout::Frame => 1.3,
        _ => 1.0,
    };
    let row = |[a, b]: [f64; 2], multiplied: bool, ratio: f64, open: bool| {
        let multiplied = multiplied && high;
        Row { greatest: if high { a } else { b }, multiplied, ratio: if multiplied { ratio } else { 1.0 }, open }
    };
    let braced = behaviour.bracings.iter().any(|bracing| *bracing != SteelBracing::Chevron);
    Ok(match behaviour.system {
        System::InvertedPendulum => row([2.0, 2.0], true, 1.0, false),
        System::Frames if behaviour.bracings.contains(&SteelBracing::Chevron) => row([2.5, 2.0], false, 1.0, false),
        System::Frames if braced => row([4.0, 4.0], true, by_layout, high && behaviour.overstrength_ratio > 1.0),
        System::Frames => row([5.0, 4.0], true, by_layout, false),
        System::UncoupledWalls | System::TorsionallyDeformable | System::FramedPendulum => {
            return Err(Refusal::not_covered("q0 of a structure of steel of this type, which NTC 2018 tab. 7.3.II does not have"));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declared(structure: SeismicStructure, system: System, ductility: &str, q0: f64) -> StructureBehaviour {
        StructureBehaviour {
            structure,
            system,
            layout: Layout::Frame,
            ductility: ductility.into(),
            bracings: Vec::new(),
            eccentric: false,
            regular_plan: true,
            q0,
            overstrength_ratio: 1.0,
            wall_factor: 0.5,
            walls: false,
            wall_slenderness: 1.0,
        }
    }

    fn beyond(answer: Answer<StructureBehaviourReading>, value: f64, greatest: f64) -> bool {
        matches!(answer, Err(Refusal::OutOfRange { value: found, limits, .. }) if found == value && (limits[1] - greatest).abs() < 1.0e-12)
    }

    /// The greatest q0 passes and a hundredth more does not; whether αu/α1 can be over 1.
    fn row(structure: SeismicStructure, system: System, ductility: &str, greatest: f64, multiplied: bool) {
        assert!(super::structure(&declared(structure, system, ductility, greatest)).is_ok(), "{system:?} {ductility}");
        assert!(beyond(super::structure(&declared(structure, system, ductility, greatest + 0.01)), greatest + 0.01, greatest), "{system:?} {ductility}");
        let over = super::structure(&StructureBehaviour { overstrength_ratio: 1.05, ..declared(structure, system, ductility, greatest) });
        assert!(if multiplied { over.is_ok() } else { beyond(over, 1.05, 1.0) }, "{system:?} {ductility}");
    }

    #[test]
    fn the_rows_of_concrete() {
        for (system, [a, b], multiplied) in [
            (System::Frames, [4.5, 3.0], [true, true]),
            (System::UncoupledWalls, [4.0, 3.0], [true, false]),
            (System::TorsionallyDeformable, [3.0, 2.0], [false, false]),
            (System::InvertedPendulum, [2.0, 1.5], [false, false]),
            (System::FramedPendulum, [3.5, 2.5], [false, false]),
        ] {
            row(SeismicStructure::Concrete, system, "High", a, multiplied[0]);
            row(SeismicStructure::Concrete, system, "Medium", b, multiplied[1]);
        }
        let frame = |layout, regular_plan| StructureBehaviour { layout, regular_plan, ..declared(SeismicStructure::Concrete, System::Frames, "High", 4.5) };
        for (layout, ratio) in [
            (Layout::OneStoreyFrame, 1.1),
            (Layout::OneBayFrame, 1.2),
            (Layout::Frame, 1.3),
            (Layout::TwoUncoupledWalls, 1.0),
            (Layout::UncoupledWalls, 1.1),
            (Layout::CoupledWalls, 1.2),
        ] {
            assert_eq!(structure(&frame(layout, true)).expect("frame").overstrength_ratio, ratio);
        }
        // (1 + 1.3)/2.
        assert!((structure(&frame(Layout::Frame, false)).expect("frame").overstrength_ratio - 1.15).abs() < 1.0e-12);
    }

    #[test]
    fn the_rows_of_steel() {
        let steel = SeismicStructure::Steel;
        for structure in [steel, SeismicStructure::Composite] {
            row(structure, System::Frames, "High", 5.0, true);
            row(structure, System::Frames, "Medium", 4.0, false);
            row(structure, System::InvertedPendulum, "High", 2.0, true);
            row(structure, System::InvertedPendulum, "Medium", 2.0, false);
        }
        let braced = |bracings: &[SteelBracing], ductility, q0, overstrength_ratio| {
            structure(&StructureBehaviour { bracings: bracings.to_vec(), overstrength_ratio, ..declared(steel, System::Frames, ductility, q0) })
        };
        let both = [SteelBracing::Crossed, SteelBracing::Chevron];
        for (ductility, greatest) in [("High", 2.5), ("Medium", 2.0)] {
            assert!(braced(&both, ductility, greatest, 1.0).is_ok_and(|reading| !reading.open));
            assert!(beyond(braced(&both, ductility, greatest + 0.01, 1.0), greatest + 0.01, greatest));
            assert!(beyond(braced(&both, ductility, greatest, 1.1), 1.1, 1.0));
            assert!(beyond(braced(&both[..1], ductility, 4.01, 1.0), 4.01, 4.0));
        }
        assert!(braced(&both[..1], "High", 4.0, 1.0).is_ok_and(|reading| !reading.open));
        assert!(braced(&both[..1], "High", 4.0, 1.3).is_ok_and(|reading| reading.open));
        let ratio = |layout, eccentric| {
            structure(&StructureBehaviour { layout, eccentric, ..declared(steel, System::Frames, "High", 5.0) }).expect("frame").overstrength_ratio
        };
        assert_eq!(
            [ratio(Layout::OneStoreyFrame, true), ratio(Layout::OneBayFrame, false), ratio(Layout::Frame, false), ratio(Layout::Frame, true)],
            [1.1, 1.2, 1.3, 1.2]
        );
        assert!(matches!(structure(&declared(steel, System::UncoupledWalls, "High", 1.0)), Err(Refusal::NotCovered { .. })));
    }

    #[test]
    fn an_existing_structure_has_a_q_of_its_own() {
        assert_eq!([SeismicStructure::Concrete, SeismicStructure::Steel].map(existing), [Ok(3.0), Ok(3.0)]);
        assert!([SeismicStructure::Composite, SeismicStructure::Timber].map(existing).iter().all(Result::is_err));
    }

    #[test]
    fn the_greatest_row_of_timber() {
        row(SeismicStructure::Timber, System::Frames, "High", 5.0, false);
        row(SeismicStructure::Timber, System::Frames, "Medium", 3.0, false);
        assert!(structure(&declared(SeismicStructure::Timber, System::Frames, "High", 1.0)).is_ok_and(|reading| reading.open));
    }

    /// (1 + 1.4)/3 = 0.8; not under 0.5, not over 1; 1 where the frames govern.
    #[test]
    fn the_walls_reduce_the_behaviour_factor() {
        let walls = |wall_slenderness, wall_factor| {
            structure(&StructureBehaviour { walls: true, wall_slenderness, wall_factor, ..declared(SeismicStructure::Concrete, System::Frames, "High", 4.5) })
        };
        for (slenderness, greatest) in [(1.4, 0.8), (0.2, 0.5), (4.0, 1.0)] {
            assert!(walls(slenderness, greatest).is_ok());
            assert!(beyond(walls(slenderness, greatest + 0.01), greatest + 0.01, greatest));
        }
        let of = |system, wall_factor| structure(&StructureBehaviour { wall_factor, ..declared(SeismicStructure::Concrete, system, "High", 3.0) });
        assert!(of(System::Frames, 1.0).is_ok());
        assert!(beyond(of(System::TorsionallyDeformable, 1.0), 1.0, 2.0 / 3.0) && beyond(of(System::UncoupledWalls, 1.0), 1.0, 2.0 / 3.0));
    }
}
