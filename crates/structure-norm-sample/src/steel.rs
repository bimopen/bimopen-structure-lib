// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Steel of the sample code: some of its joints, all invented.

use crate::SampleCode;
use bimopen_structure_norm_api::{
    Answer, ChoiceId, Refusal, SteelBlockTearing, SteelBlockTearingResistance, SteelBoltResistance, SteelConstants, SteelDesignRules, SteelFlangeShear,
    SteelFlatStiffeners, SteelPlate, SteelReference, SteelRules, SteelTStub, SteelTStubResistance, SteelWebBuckling, SteelWebPanel, SteelWebReduction,
};

impl SteelRules for SampleCode {
    fn steel_reference(&self) -> Answer<SteelReference> {
        Ok(SteelReference { yield_strength: 400.0e6, plate_slenderness: 25.0 })
    }

    /// Internal plates only under uniform compression.
    fn steel_plate_limits(&self, plate: SteelPlate) -> Answer<[f64; 3]> {
        match plate {
            SteelPlate::Outstand => Ok([10.0, 20.0, 30.0]),
            SteelPlate::RoundTube => Ok([40.0, 60.0, 80.0]),
            SteelPlate::Internal { stress_ratio: 1.0, .. } => Ok([20.0, 30.0, 40.0]),
            SteelPlate::Internal { .. } => Err(Refusal::not_covered("classes of steel sections")),
        }
    }

    fn steel_plate_buckling_coefficient(&self, _: SteelPlate) -> Answer<f64> {
        Ok(1.0)
    }

    fn steel_web_flange_outstand(&self) -> Answer<f64> {
        Ok(10.0)
    }

    /// kτ, the same for every panel.
    fn steel_web_shear_coefficient(&self, _: SteelWebPanel) -> Answer<f64> {
        Ok(7.0)
    }

    /// The shear takes nothing from the moment.
    fn steel_moment_left_by_shear(&self, _: f64) -> Answer<f64> {
        Ok(1.0)
    }

    fn steel_moment_left_by_axial(&self, axial: f64, weak_axis: bool, _: Option<f64>) -> Answer<f64> {
        Ok((1.0 - axial.abs().powi(if weak_axis { 3 } else { 2 })).max(0.0))
    }

    fn steel_plastic_interaction(&self, axial: f64, [about_y, about_z]: [f64; 2]) -> Answer<f64> {
        Ok(axial + about_y + about_z)
    }

    fn steel_web_slenderness_limit(&self, _: f64, _: Option<f64>) -> Answer<f64> {
        Ok(50.0)
    }

    /// Half of the web, twice between rigid posts, however slender.
    fn steel_web_reduction(&self, web: SteelWebBuckling) -> Answer<SteelWebReduction> {
        Ok(SteelWebReduction { slenderness: 1.0, reduction: if web.rigid_end_posts { 2.0 } else { 0.5 } })
    }

    /// The flanges carry no shear.
    fn steel_flange_shear(&self, _: f64, _: f64) -> Answer<SteelFlangeShear> {
        Ok(SteelFlangeShear { hinge_distance: 1.0, share: 0.0 })
    }

    fn steel_bolt_tension(&self, _: &ChoiceId, ultimate_strength: f64, stressed_area: f64, partial_factor: f64) -> Answer<SteelBoltResistance> {
        Ok(SteelBoltResistance { factor: 0.5, resistance: 0.5 * ultimate_strength * stressed_area / partial_factor })
    }

    fn steel_punching_diameter(&self, across_flats: f64) -> Answer<f64> {
        Ok(across_flats)
    }

    fn steel_plate_punching(&self, diameter: f64, thickness: f64, ultimate_strength: f64, partial_factor: f64) -> Answer<f64> {
        Ok(diameter * thickness * ultimate_strength / partial_factor)
    }

    fn steel_net_tension(&self, net_area: f64, ultimate_strength: f64, partial_factor: f64) -> Answer<f64> {
        Ok(0.8 * net_area * ultimate_strength / partial_factor)
    }

    fn steel_net_shear(&self, net_area: f64, ultimate_strength: f64, partial_factor: f64) -> Answer<f64> {
        Ok(0.4 * net_area * ultimate_strength / partial_factor)
    }

    fn steel_plate_tension(&self, area: f64, yield_strength: f64, partial_factor: f64) -> Answer<f64> {
        Ok(0.9 * area * yield_strength / partial_factor)
    }

    fn steel_plate_shear(&self, area: f64, yield_strength: f64, partial_factor: f64) -> Answer<f64> {
        Ok(0.5 * area * yield_strength / partial_factor)
    }

    /// A quarter of what stands out, whatever the pressure and the steel.
    fn steel_base_plate_thickness(&self, cantilever: f64, _: f64, _: f64, _: f64) -> Answer<f64> {
        Ok(0.25 * cantilever)
    }

    fn steel_full_penetration_factor(&self) -> Answer<f64> {
        Ok(0.8)
    }

    /// Gross areas, one plane in shear, 300 and 100 MPa whatever the steel.
    fn steel_block_tearing(&self, block: SteelBlockTearing) -> Answer<SteelBlockTearingResistance> {
        let [along, across] = block.gauges;
        let (tension_area, shear_area) = (across * block.thickness, (block.edge + along) * block.thickness);
        Ok(SteelBlockTearingResistance { tension_area, shear_area, resistance: 300.0e6 * tension_area + 100.0e6 * shear_area })
    }

    /// The arm goes to the axis of the web, and only the bolts can fail.
    fn steel_t_stub(&self, stub: SteelTStub) -> Answer<SteelTStubResistance> {
        Ok(SteelTStubResistance {
            lever_arm: stub.gauge / 2.0,
            edge_distance: stub.edge_distance,
            plastic_moments: [0.0; 2],
            modes: [f64::MAX, f64::MAX, stub.bolts],
        })
    }
}

impl SteelDesignRules for SampleCode {
    /// About the axis of each flat.
    fn steel_stiffeners_inertia(&self, stiffeners: SteelFlatStiffeners) -> Answer<f64> {
        Ok(f64::from(stiffeners.count) * stiffeners.thickness * stiffeners.width.powi(3) / 12.0)
    }

    fn steel_constants(&self) -> Answer<SteelConstants> {
        Ok(SteelConstants { elastic_modulus: 190.0e9, poisson: 0.25 })
    }

    fn steel_joint_text(&self) -> Answer<String> {
        Ok("Sample 8".into())
    }

    fn steel_critical_moment_factor(&self) -> Answer<f64> {
        Ok(1.5)
    }
}
