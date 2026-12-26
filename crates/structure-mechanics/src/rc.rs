// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ultimate N-M domain for rectangular reinforced-concrete sections in SI units.

use crate::InvalidSection;
use serde::{Deserialize, Serialize};

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RcMaterials {
    pub concrete_design_strength: f64,
    pub steel_design_strength: f64,
    pub steel_elastic_modulus: f64,
    pub concrete_yield_strain: f64,
    pub concrete_ultimate_strain: f64,
    /// Where the farthest bar stops the section; none when it stretches without end.
    pub steel_ultimate_strain: Option<f64>,
}

impl RcMaterials {
    pub fn is_valid(&self) -> bool {
        let numbers =
            [self.concrete_design_strength, self.steel_design_strength, self.steel_elastic_modulus, self.concrete_yield_strain, self.concrete_ultimate_strain];
        numbers.iter().chain(&self.steel_ultimate_strain).all(|value| value.is_finite() && *value > 0.0)
            && self.concrete_ultimate_strain >= self.concrete_yield_strain
    }

    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        Self {
            concrete_design_strength: 14.17e6,
            steel_design_strength: 391.3e6,
            steel_elastic_modulus: 200.0e9,
            concrete_yield_strain: 0.002,
            concrete_ultimate_strain: 0.0035,
            steel_ultimate_strain: Some(0.01),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RebarLayer {
    pub area: f64,
    pub depth: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RectangularRcSection {
    pub width: f64,
    pub height: f64,
    pub reinforcement: Vec<RebarLayer>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RcDemand {
    pub axial_compression: f64,
    pub moment: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcSectionCheck {
    pub utilization: f64,
    pub capacity_axial_compression: f64,
    pub capacity_moment: f64,
    pub satisfied: bool,
}

pub fn check_rectangular_rc(section: &RectangularRcSection, materials: &RcMaterials, demand: RcDemand) -> Result<RcSectionCheck, InvalidSection> {
    validate(section, materials, demand)?;
    if demand.axial_compression == 0.0 && demand.moment == 0.0 {
        return Ok(RcSectionCheck { utilization: 0.0, capacity_axial_compression: 0.0, capacity_moment: 0.0, satisfied: true });
    }
    let domain = full_failure_domain(section, materials);
    let utilization = ray_intersection(&domain, demand).unwrap_or(f64::INFINITY);
    let capacity_scale = if utilization.is_finite() && utilization > 0.0 { 1.0 / utilization } else { 0.0 };
    Ok(RcSectionCheck {
        utilization,
        capacity_axial_compression: capacity_scale * demand.axial_compression,
        capacity_moment: capacity_scale * demand.moment,
        satisfied: utilization <= 1.0 + 1.0e-9,
    })
}

pub(crate) fn validate(section: &RectangularRcSection, materials: &RcMaterials, demand: RcDemand) -> Result<(), InvalidSection> {
    let valid_section = section.width.is_finite()
        && section.height.is_finite()
        && section.width > 0.0
        && section.height > 0.0
        && !section.reinforcement.is_empty()
        && section
            .reinforcement
            .iter()
            .all(|layer| layer.area.is_finite() && layer.area >= 0.0 && layer.depth.is_finite() && layer.depth >= 0.0 && layer.depth <= section.height)
        && section.reinforcement.iter().any(|layer| layer.area > 0.0);
    if !materials.is_valid() || !valid_section || !demand.axial_compression.is_finite() || !demand.moment.is_finite() {
        return Err(InvalidSection);
    }
    Ok(())
}

pub fn rc_failure_domain(section: &RectangularRcSection, materials: &RcMaterials) -> Result<Vec<RcDemand>, InvalidSection> {
    validate(section, materials, RcDemand::default())?;
    Ok(failure_domain(section, materials))
}

fn full_failure_domain(section: &RectangularRcSection, materials: &RcMaterials) -> Vec<RcDemand> {
    let mut points = failure_domain(section, materials);
    let mirrored = RectangularRcSection {
        width: section.width,
        height: section.height,
        reinforcement: section.reinforcement.iter().map(|layer| RebarLayer { area: layer.area, depth: section.height - layer.depth }).collect(),
    };
    points.extend(failure_domain(&mirrored, materials).into_iter().map(|point| RcDemand { axial_compression: point.axial_compression, moment: -point.moment }));
    points.sort_by(|a, b| a.moment.atan2(a.axial_compression).total_cmp(&b.moment.atan2(b.axial_compression)));
    points
}

fn failure_domain(section: &RectangularRcSection, materials: &RcMaterials) -> Vec<RcDemand> {
    let depth = section.reinforcement.iter().map(|layer| layer.depth).fold(0.0_f64, f64::max).max(f64::MIN_POSITIVE);
    let eps_cu = materials.concrete_ultimate_strain;
    let mut points = Vec::new();
    // The pivot at the top fibre (eps_cu) holds up to x = h; beyond it the pivot C, where the plane of eps_cu at the top
    // and 0 at the bottom has the strain eps_c2 (3h/7 with 0.2 % and 0.35 %), governs, so deeper neutral axes with eps_cu at the top are not admissible.
    if let Some(eps_su) = materials.steel_ultimate_strain {
        let transition = depth * eps_cu / (eps_cu + eps_su);
        for step in 0..=160 {
            let x = transition * step as f64 / 160.0;
            let curvature = eps_su / (depth - x);
            points.push(capacity(section, materials, -eps_su * x / (depth - x), curvature));
        }
        for step in 1..=160 {
            let x = transition + (section.height - transition) * step as f64 / 160.0;
            points.push(capacity(section, materials, -eps_cu, eps_cu / x));
        }
    } else {
        // The neutral axis at the crushed edge leaves every bar plastic in tension.
        points.push(capacity(section, materials, 1.0, 0.0));
        for step in 1..=320 {
            points.push(capacity(section, materials, -eps_cu, eps_cu / (section.height * step as f64 / 320.0)));
        }
    }
    let pivot = section.height * (1.0e3 * (eps_cu - materials.concrete_yield_strain)) / (1.0e3 * eps_cu);
    for step in 1..=160 {
        let top = -eps_cu + (eps_cu - materials.concrete_yield_strain) * step as f64 / 160.0;
        points.push(capacity(section, materials, top, (-materials.concrete_yield_strain - top) / pivot));
    }
    points.sort_by(|a, b| a.moment.atan2(a.axial_compression).total_cmp(&b.moment.atan2(b.axial_compression)));
    points
}

pub(crate) fn capacity(section: &RectangularRcSection, materials: &RcMaterials, top_strain: f64, curvature: f64) -> RcDemand {
    let (concrete_force, concrete_moment) = concrete_resultant(section, materials, top_strain, curvature);
    let mut axial = concrete_force;
    let mut moment = concrete_moment;
    for layer in &section.reinforcement {
        let strain = top_strain + curvature * layer.depth;
        let stress = (materials.steel_elastic_modulus * strain).clamp(-materials.steel_design_strength, materials.steel_design_strength);
        let tension = stress * layer.area;
        axial -= tension;
        moment -= tension * (section.height * 0.5 - layer.depth);
    }
    RcDemand { axial_compression: axial, moment }
}

fn concrete_resultant(section: &RectangularRcSection, materials: &RcMaterials, top_strain: f64, curvature: f64) -> (f64, f64) {
    let mut limits = vec![0.0, section.height];
    if curvature.abs() > 0.0 {
        for strain in [0.0, -materials.concrete_yield_strain, -materials.concrete_ultimate_strain] {
            let y = (strain - top_strain) / curvature;
            if y > 0.0 && y < section.height {
                limits.push(y);
            }
        }
    }
    limits.sort_by(f64::total_cmp);
    limits.dedup();
    let mut force = 0.0;
    let mut moment = 0.0;
    for interval in limits.windows(2) {
        let (f, m) = integrate_interval(section, materials, top_strain, curvature, interval[0], interval[1]);
        force += f;
        moment += m;
    }
    (force, moment)
}

fn integrate_interval(section: &RectangularRcSection, materials: &RcMaterials, top_strain: f64, curvature: f64, start: f64, end: f64) -> (f64, f64) {
    const X: [f64; 4] = [-0.8611363115940526, -0.3399810435848563, 0.3399810435848563, 0.8611363115940526];
    const W: [f64; 4] = [0.3478548451374538, 0.6521451548625461, 0.6521451548625461, 0.3478548451374538];
    let center = (start + end) * 0.5;
    let half = (end - start) * 0.5;
    let mut force = 0.0;
    let mut moment = 0.0;
    for (x, weight) in X.into_iter().zip(W) {
        let y = center + half * x;
        let strain = top_strain + curvature * y;
        let compression = -strain;
        let stress = if compression <= 0.0 {
            0.0
        } else if compression < materials.concrete_yield_strain {
            let ratio = compression / materials.concrete_yield_strain;
            materials.concrete_design_strength * (2.0 * ratio - ratio * ratio)
        } else {
            materials.concrete_design_strength
        };
        let differential = stress * section.width * half * weight;
        force += differential;
        moment += differential * (section.height * 0.5 - y);
    }
    (force, moment)
}

pub(crate) fn ray_intersection(domain: &[RcDemand], demand: RcDemand) -> Option<f64> {
    // What is parallel is relative to the demand: a moment left by rounding has its small ratio, not an infinite one.
    let parallel = 1.0e-12 * demand.axial_compression.abs().max(demand.moment.abs()).min(1.0);
    let mut best: Option<f64> = None;
    for (index, a) in domain.iter().enumerate() {
        let b = &domain[(index + 1) % domain.len()];
        let edge = RcDemand { axial_compression: b.axial_compression - a.axial_compression, moment: b.moment - a.moment };
        let denominator = cross(edge, demand);
        if denominator.abs() <= parallel {
            continue;
        }
        let fraction = -cross(*a, demand) / denominator;
        if !(-1.0e-10..=1.0 + 1.0e-10).contains(&fraction) {
            continue;
        }
        let point = RcDemand { axial_compression: a.axial_compression + fraction * edge.axial_compression, moment: a.moment + fraction * edge.moment };
        let denominator = point.axial_compression * point.axial_compression + point.moment * point.moment;
        if denominator <= 0.0 {
            continue;
        }
        let scale = (demand.axial_compression * point.axial_compression + demand.moment * point.moment) / denominator;
        if scale > 0.0 && best.is_none_or(|current| scale < current) {
            best = Some(scale);
        }
    }
    best
}

fn cross(a: RcDemand, b: RcDemand) -> f64 {
    a.axial_compression * b.moment - a.moment * b.axial_compression
}

#[cfg(test)]
mod pivot_tests {
    use super::*;

    #[test]
    fn bars_without_a_limit_stretch_until_the_concrete_is_crushed() {
        // One bar pulls 0.0004·391.3 = 156.5 kN: x = 156.52/(17/21·0.30·14 170) = 45.5 mm, the bar at 0.35 %·(360 − 45.5)/45.5 = 2.4 %.
        let section = RectangularRcSection { width: 0.30, height: 0.40, reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.36 }] };
        let free = RcMaterials { steel_ultimate_strain: None, ..RcMaterials::sample() };
        let pull = 0.0004 * 391.3e6;
        let x = pull / (17.0 / 21.0 * 0.30 * 14.17e6);
        let moment = pull * (0.36 - 99.0 / 238.0 * x);
        let capacity = |materials: &RcMaterials| {
            check_rectangular_rc(&section, materials, RcDemand { axial_compression: 0.0, moment: 1.0 }).expect("valid").capacity_moment
        };
        assert!((capacity(&free) / moment - 1.0).abs() < 1.0e-4, "{} instead of {moment}", capacity(&free));
        // Stopped at 1 % the section resists less, and a limit beyond 2.4 % changes nothing.
        assert!(capacity(&RcMaterials::sample()) < 0.999 * moment);
        let far = RcMaterials { steel_ultimate_strain: Some(0.03), ..free };
        assert!((capacity(&far) / moment - 1.0).abs() < 1.0e-4);
        // Pulled alone, every bar is plastic.
        let pulled = check_rectangular_rc(&section, &free, RcDemand { axial_compression: -pull, moment: -pull * 0.16 }).expect("valid");
        assert!(pulled.utilization.is_finite());
    }

    #[test]
    fn the_utilization_goes_with_the_demand_down_to_the_rounding_of_the_solver() {
        let bars = [0.031, 0.169].map(|depth| RebarLayer { area: 452.4e-6, depth }).to_vec();
        let section = RectangularRcSection { width: 1.0, height: 0.20, reinforcement: bars };
        let materials =
            RcMaterials { concrete_design_strength: 14.17e6, steel_design_strength: 391.3e6, steel_elastic_modulus: 200.0e9, ..RcMaterials::sample() };
        let utilization = |moment| check_rectangular_rc(&section, &materials, RcDemand { axial_compression: 0.0, moment }).expect("checked").utilization;
        let whole = utilization(20.0e3);
        for scale in [1.0e-10, 1.0e-20, 1.0e-32] {
            assert!((utilization(20.0e3 * scale) / scale / whole - 1.0).abs() < 1.0e-9, "{scale}");
        }
    }

    #[test]
    fn top_pivot_field_stops_at_neutral_axis_equal_to_height() {
        // NTC 2018 §4.1.2.3.4.1: with eps_cu = 0.0035 at the top the neutral axis may reach x = h (bottom strain 0);
        // the state x = 4h/3 (eps_cu at the top and compression 0.000875 at the bottom) violates pivot C and
        // must not be in the domain, while the boundary x = h is.
        let section = RectangularRcSection {
            width: 0.30,
            height: 0.50,
            reinforcement: vec![RebarLayer { area: 0.0006, depth: 0.05 }, RebarLayer { area: 0.0006, depth: 0.45 }],
        };
        let materials = RcMaterials::sample();
        let eps_cu = materials.concrete_ultimate_strain;
        let points = failure_domain(&section, &materials);
        let near = |target: RcDemand| {
            points.iter().any(|point| {
                (point.axial_compression - target.axial_compression).abs() <= 1.0e-6 * target.axial_compression.abs().max(1.0)
                    && (point.moment - target.moment).abs() <= 1.0e-6 * target.moment.abs().max(1.0)
            })
        };
        assert!(near(capacity(&section, &materials, -eps_cu, eps_cu / section.height)));
        assert!(!near(capacity(&section, &materials, -eps_cu, eps_cu / (4.0 * section.height / 3.0))));
    }
}
