// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Capacity curve of a building, its equivalent bilinear system and the displacement demand of a spectrum.
//!
//! Metres, newtons, kilograms, seconds.

use crate::{AnalysisError, EntityKind, ResponseSpectrum};
use bimopen_structure_norm_api::{BilinearRule, EquivalentDemand, NormPlugin};

/// Base shear Fb and displacement dc of the control point beyond that of the vertical loads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapacityPoint {
    pub displacement: f64,
    pub shear: f64,
}

/// Elastic, perfectly plastic system of one degree of freedom equivalent to the building.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EquivalentBilinear {
    /// Γ.
    pub participation: f64,
    /// m* = φᵀMτ.
    pub mass: f64,
    /// k*, through the point of the curve at the share of F*bu that the code gives.
    pub stiffness: f64,
    /// F*y, from equal areas up to d*u.
    pub yield_force: f64,
    /// d*u, where the curve ends or has lost the strength that the code allows.
    pub ultimate: f64,
    /// T*.
    pub period: f64,
}

/// The demand of a spectrum on the equivalent system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplacementDemand {
    /// q* = Se(T*)·m*/F*y.
    pub reduction: f64,
    /// d*max.
    pub equivalent: f64,
    /// dc = Γ·d*max.
    pub control: f64,
}

impl EquivalentBilinear {
    pub fn new(curve: &[CapacityPoint], participation: f64, mass: f64, rule: BilinearRule) -> Result<Self, AnalysisError> {
        let invalid = AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 };
        let greatest = curve.iter().map(|point| point.shear).fold(0.0, f64::max);
        let ordered = curve.first().is_some_and(|point| point.displacement == 0.0) && curve.windows(2).all(|pair| pair[1].displacement >= pair[0].displacement);
        if !ordered || !(greatest > 0.0 && participation > 0.0 && mass > 0.0) || !(participation * mass * greatest).is_finite() {
            return Err(invalid);
        }
        let peak = curve.iter().position(|point| point.shear == greatest).unwrap_or(0);
        let crossing = |pair: &[CapacityPoint], shear: f64| {
            let share = (shear - pair[0].shear) / (pair[1].shear - pair[0].shear);
            pair[0].displacement + share * (pair[1].displacement - pair[0].displacement)
        };
        let rising = curve.windows(2).find(|pair| pair[1].shear >= rule.secant_share * greatest).ok_or(invalid.clone())?;
        let stiffness = rule.secant_share * greatest / crossing(rising, rule.secant_share * greatest);
        let residual = rule.residual_strength * greatest;
        let falling = curve[peak..].windows(2).find(|pair| pair[1].shear < residual);
        let last = falling.map_or(curve[curve.len() - 1].displacement, |pair| crossing(pair, residual));
        let mut area = 0.0;
        // A fall of the shear at the same displacement has no area.
        for pair in curve.windows(2).filter(|pair| pair[0].displacement < last && pair[1].displacement > pair[0].displacement) {
            let end = pair[1].displacement.min(last);
            let share = (end - pair[0].displacement) / (pair[1].displacement - pair[0].displacement);
            let shear = pair[0].shear + share * (pair[1].shear - pair[0].shear);
            area += (pair[0].shear + shear) / 2.0 * (end - pair[0].displacement);
        }
        // Fy·(du − dy/2) = E with dy = Fy/k. A curve below its secant would ask for more than the elastic line gives.
        let yield_force = stiffness * (last - (last * last - 2.0 * area / stiffness).max(0.0).sqrt());
        if !(stiffness > 0.0 && stiffness.is_finite() && yield_force > 0.0) {
            return Err(invalid);
        }
        // F* = Fb/Γ and d* = dc/Γ leave the stiffness as it is.
        let period = 2.0 * std::f64::consts::PI * (mass / stiffness).sqrt();
        Ok(Self { participation, mass, stiffness, yield_force: yield_force / participation, ultimate: last / participation, period })
    }

    /// The demand of an elastic spectrum whose constant acceleration ends at `corner_period`, TC.
    pub fn demand(&self, elastic: &ResponseSpectrum, corner_period: f64, norm: &dyn NormPlugin) -> Result<DisplacementDemand, AnalysisError> {
        let acceleration = elastic.evaluate(self.period)?;
        let linear = acceleration * (self.period / (2.0 * std::f64::consts::PI)).powi(2);
        let reduction = acceleration * self.mass / self.yield_force;
        let equivalent = norm.inelastic_displacement(&EquivalentDemand { elastic: linear, reduction, period: self.period, corner_period })?;
        Ok(DisplacementDemand { reduction, equivalent, control: self.participation * equivalent })
    }
}
