// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reinforcement of reinforced-concrete beams laid out from the envelope of their forces.
//!
//! For every beam the bending moments and shears of all the combinations (of the load cases
//! when there are none) are read at stations along it. The moment envelope is shifted along the
//! axis by a1 = z·cot θ/2 (vertical stirrups), and the steel each face needs is As = M/(z·fyd):
//! the lever arm z is that of the code, θ that of the struts of the beam or, where it gives
//! none, of the code. The bars already given
//! (the code minimum) run over the whole beam; where they are not enough, additional bars of
//! the same diameter cover the stretch, top over the supports and bottom in the span; the
//! detailing then carries each one past the end of its stretch by its anchorage length.
//! Stirrups follow the shear: s = z·cot θ·Asw·fyd/VEd, never more than the spacing
//! already given (the code minimum and the critical zones), rounded down to 2.5 cm. A beam whose
//! struts, at the same angle, do not carry the shear keeps what it had and says so.
//! Lengths are metres, forces newtons.

use crate::{
    AnalysisError, AnalysisModel, MaterialData, MaterialKind, MemberKind, RcShearDesignError, RcShearReinforcement, RebarLayer, RebarLayerData,
    RebarSectionData, RectangularRcSection, Results, SectionShape, StirrupBlock, UnverifiedReason, check_rc_shear, member_forces_at, member_forces_at_combined,
};
use bimopen_structure_norm_api::NormPlugin;

/// Stations read along each beam.
const STATIONS: usize = 40;

/// What the envelope gave for one beam: the numbers a hand check needs.
#[derive(Clone, Debug, PartialEq)]
pub struct BeamDesign {
    pub member: usize,
    pub length: f64,
    pub effective_depth: f64,
    /// Largest sagging and hogging moments of the envelope (N·m, both positive).
    pub sagging: f64,
    pub hogging: f64,
    /// Steel they need (m²): bottom for sagging, top for hogging.
    pub bottom_area: f64,
    pub top_area: f64,
    /// Bars of each face: continuous and the most at any station.
    pub bottom_bars: (u32, u32),
    pub top_bars: (u32, u32),
    pub bar_diameter: f64,
    /// Largest shear (N) and the closest stirrup spacing it needs (m).
    pub shear: f64,
    pub closest_spacing: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnvelopeDesign {
    pub beams: Vec<BeamDesign>,
    /// Beams left with the reinforcement they had, and why: no stirrups make up for struts that are too weak.
    pub left: Vec<(usize, String)>,
}

/// Lays out the reinforcement of every reinforced-concrete beam that already has some (the code
/// minimum) from the envelope of its forces.
pub fn design_beams_from_envelope(model: &mut AnalysisModel, solved: &[(usize, Results)], norm: &dyn NormPlugin) -> Result<EnvelopeDesign, AnalysisError> {
    let mut design = EnvelopeDesign::default();
    for member in 0..model.members.len() {
        design_beam(model, solved, None, member, norm, &mut design)?;
    }
    Ok(design)
}

/// The same with the seismic demand added to the combinations; the model of the demand gets the reinforcement too.
pub fn design_beams_with_seismic(
    model: &mut AnalysisModel,
    solved: &[(usize, Results)],
    demand: &mut crate::SeismicDemand,
    norm: &dyn NormPlugin,
) -> Result<EnvelopeDesign, AnalysisError> {
    let mut design = EnvelopeDesign::default();
    for member in 0..model.members.len() {
        design_beam(model, solved, Some(demand), member, norm, &mut design)?;
    }
    demand.model.member_reinforcement = model.member_reinforcement.clone();
    Ok(design)
}

fn design_beam(
    model: &mut AnalysisModel,
    solved: &[(usize, Results)],
    seismic: Option<&crate::SeismicDemand>,
    member: usize,
    norm: &dyn NormPlugin,
    design: &mut EnvelopeDesign,
) -> Result<(), AnalysisError> {
    let data = &model.members[member];
    let Some(material) = model.project.material_data.get(&data.material).filter(|data| data.kind == MaterialKind::ReinforcedConcrete).copied() else {
        return Ok(());
    };
    let (a, b) = (model.nodes[data.start].position, model.nodes[data.end].position);
    let length = (b - a).len();
    let vertical = length > 0.0 && ((b - a).z / length).abs() > 0.95;
    if data.kind == MemberKind::Column || vertical || length.is_nan() || length <= 0.0 {
        return Ok(());
    }
    let Some(given) = model.member_reinforcement.get(&member).cloned() else { return Ok(()) };
    // The two faces of the given reinforcement: the shallowest layer is the top, the deepest the bottom.
    let layers = &given.longitudinal;
    let (Some(top), Some(bottom)) =
        (layers.iter().min_by(|x, y| x.depth.total_cmp(&y.depth)).copied(), layers.iter().max_by(|x, y| x.depth.total_cmp(&y.depth)).copied())
    else {
        return Ok(());
    };
    if top.depth >= bottom.depth || top.diameter <= 0.0 || bottom.diameter <= 0.0 {
        return Ok(());
    }
    let effective = bottom.depth;
    if let Some(datum) = crate::verification::missing_factor(model, &material) {
        return Err(crate::verification::missing(data, datum));
    }
    let fyd = material.yield_strength / material.gamma_rebar;
    let truss = norm.concrete_truss()?;
    let lever = truss.lever_arm * effective;
    let [cot_theta, _] = crate::rc_shear::struts(given.shear.cot_theta, given.shear.strut_strength_factor, &truss);

    // The envelope: largest sagging and hogging moment and largest shear at each station.
    let stations: Vec<f64> = (0..=STATIONS).map(|step| length * step as f64 / STATIONS as f64).collect();
    let mut sagging = vec![0.0_f64; stations.len()];
    let mut hogging = vec![0.0_f64; stations.len()];
    let mut shear = vec![0.0_f64; stations.len()];
    let mut compression = [f64::INFINITY, f64::NEG_INFINITY];
    let mut read = |forces: crate::MemberForces, index: usize| {
        compression = [compression[0].min(-forces.axial), compression[1].max(-forces.axial)];
        let moment = forces.moment_y;
        sagging[index] = sagging[index].max(moment);
        hogging[index] = hogging[index].max(-moment);
        shear[index] = shear[index].max(forces.shear_z.abs().max(forces.shear_y.abs()));
    };
    if model.combinations.is_empty() {
        for (_, results) in solved {
            for (index, station) in stations.iter().enumerate() {
                read(member_forces_at(model, results, member, *station)?, index);
            }
        }
    } else {
        for combination in &model.combinations {
            for (index, station) in stations.iter().enumerate() {
                read(member_forces_at_combined(model, combination, solved, member, *station)?, index);
            }
        }
    }
    if let Some(demand) = seismic {
        for (index, station) in demand.strength_forces(member, &stations)?.into_iter().enumerate() {
            station.into_iter().for_each(|forces| read(forces, index));
        }
    }

    // Shifted either way by half of the length a strut covers.
    let shift = lever * cot_theta / 2.0;
    let shifted = |values: &[f64]| -> Vec<f64> {
        stations
            .iter()
            .map(|x| stations.iter().zip(values).filter(|(s, _)| (**s - *x).abs() <= shift + 1.0e-9).map(|(_, value)| *value).fold(0.0_f64, f64::max))
            .collect()
    };
    let (sagging_shifted, hogging_shifted) = (shifted(&sagging), shifted(&hogging));

    // Bars of each face at each station: the given ones, plus the additional bars the moment needs.
    let bar = |diameter: f64| std::f64::consts::PI * diameter * diameter / 4.0;
    let count = |moment: f64, base: RebarLayerData| -> u32 {
        let needed = moment / (lever * fyd);
        let base_area = f64::from(base.count) * bar(base.diameter);
        if needed <= base_area { base.count } else { base.count + ((needed - base_area) / bar(base.diameter) - 1.0e-9).ceil() as u32 }
    };
    let bottom_counts: Vec<u32> = sagging_shifted.iter().map(|moment| count(*moment, bottom)).collect();
    let top_counts: Vec<u32> = hogging_shifted.iter().map(|moment| count(*moment, top)).collect();

    // Stretches of constant bars: a new section wherever a face changes, from the midpoint
    // between stations so that each stretch covers its stations.
    let mut sections: Vec<RebarSectionData> = Vec::new();
    for index in 0..stations.len() {
        let layers = vec![RebarLayerData { count: top_counts[index], ..top }, RebarLayerData { count: bottom_counts[index], ..bottom }];
        if sections.last().is_some_and(|last| last.layers == layers) {
            continue;
        }
        let start = if index == 0 { 0.0 } else { (stations[index - 1] + stations[index]) / 2.0 / length };
        sections.push(RebarSectionData { start, layers });
    }

    // Stirrups from the shear, never wider than the given spacing at that point.
    let given_blocks = given.blocks();
    let given_at = |fraction: f64| given_blocks.iter().rfind(|block| block.start <= fraction + 1.0e-9).map_or(given.shear.spacing, |block| block.spacing);
    let spacings: Vec<f64> = stations
        .iter()
        .zip(&shear)
        .map(|(station, value)| {
            let needed = if *value > 0.0 { lever * cot_theta * given.shear.area * fyd / value } else { f64::INFINITY };
            let spacing = needed.min(given_at(station / length));
            ((spacing / 0.025 + 1.0e-9).floor() * 0.025).max(0.025)
        })
        .collect();
    let mut blocks: Vec<StirrupBlock> = Vec::new();
    for index in 0..stations.len() {
        if blocks.last().is_some_and(|last| (last.spacing - spacings[index]).abs() < 1.0e-9) {
            continue;
        }
        let start = if index == 0 { 0.0 } else { (stations[index - 1] + stations[index]) / 2.0 / length };
        blocks.push(StirrupBlock { start, spacing: spacings[index] });
    }

    let struts = strut_capacity(model, member, &material, &given.shear, effective, compression, norm);
    let most_shear = shear.iter().copied().fold(0.0, f64::max);
    let weak = |capacity: f64| (most_shear > capacity).then(|| format!("{}: {}", data.name, RcShearDesignError::ConcreteGoverning.message()));
    if let Some(reason) = struts.map_or_else(Some, weak) {
        design.left.push((member, reason));
        return Ok(());
    }

    let mut reinforcement = given.clone();
    reinforcement.longitudinal = vec![top, bottom];
    reinforcement.longitudinal_sections = sections;
    reinforcement.stirrup_blocks = blocks;
    reinforcement.shear.spacing = spacings.iter().copied().fold(0.0_f64, f64::max);
    model.member_reinforcement.insert(member, reinforcement);

    let most = |counts: &[u32]| counts.iter().copied().max().unwrap_or(0);
    design.beams.push(BeamDesign {
        member,
        length,
        effective_depth: effective,
        sagging: sagging.iter().copied().fold(0.0, f64::max),
        hogging: hogging.iter().copied().fold(0.0, f64::max),
        bottom_area: sagging.iter().copied().fold(0.0, f64::max) / (lever * fyd),
        top_area: hogging.iter().copied().fold(0.0, f64::max) / (lever * fyd),
        bottom_bars: (bottom.count, most(&bottom_counts)),
        top_bars: (top.count, most(&top_counts)),
        bar_diameter: bottom.diameter,
        shear: most_shear,
        closest_spacing: spacings.iter().copied().fold(f64::INFINITY, f64::min),
    });
    Ok(())
}

/// Least resistance of the struts of a beam between two axial compressions, or why it is not known.
fn strut_capacity(
    model: &AnalysisModel,
    member: usize,
    material: &MaterialData,
    stirrups: &RcShearReinforcement,
    depth: f64,
    compression: [f64; 2],
    norm: &dyn NormPlugin,
) -> Result<f64, String> {
    let data = &model.members[member];
    let named = |reason: UnverifiedReason| format!("{}: {}", data.name, reason.message());
    let shape = SectionShape::of(model, data.section).ok_or_else(|| named(UnverifiedReason::UnknownShape))?;
    let width = shape.web_width().ok_or_else(|| named(UnverifiedReason::ShapeNotCovered))?;
    let section = RectangularRcSection { width, height: shape.height, reinforcement: vec![RebarLayer { area: 0.0, depth }] };
    let refused = |error: AnalysisError| UnverifiedReason::refused(&data.name, &error).message();
    let materials = crate::verification::rc_materials(model, material, norm).map_err(|refusal| refused(refusal.into()))?;
    let capacity = |compression: f64| check_rc_shear(&section, &materials, stirrups, compression, 0.0, norm).map(|check| check.concrete_capacity);
    Ok(capacity(compression[0]).map_err(refused)?.min(capacity(compression[1]).map_err(refused)?))
}
