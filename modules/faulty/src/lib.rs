// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A code of practice that fails in every way, for the tests of the host.

use bimopen_structure_norm_api::{
    ActionRules, Answer, CapacityDesignRules, CombinationRules, CompositeRules, ConcreteMemberRules, ConcreteRules, DeformationRules, DetailingRules,
    DurabilityRules, ExistingBuildingRules, FoundationRules, LateralForceRules, MasonryRules, MaterialRules, NonlinearRules, NormDescriptor, NormPlugin,
    SeismicRules, SlabRules, SteelDesignRules, SteelRules, TimberRules, WindRoofRules,
};

#[derive(Default)]
struct Faulty;

impl NormPlugin for Faulty {
    fn descriptor(&self) -> NormDescriptor {
        NormDescriptor::new("zz.faulty", "Faulty", "ZZ", "1")
    }
}

impl SteelDesignRules for Faulty {}
impl DeformationRules for Faulty {}

impl SteelRules for Faulty {
    /// Each strength asks for another way to fail.
    fn steel_weld_factor(&self, yield_strength: f64) -> Answer<f64> {
        match yield_strength as u32 {
            1 => panic!("broken"),
            2 => {
                let mut sum = 0.0_f64;
                loop {
                    sum = std::hint::black_box(sum + 1.0);
                }
            }
            3 => Ok(std::hint::black_box(vec![1.0_f64; 100 << 20]).len() as f64),
            4 => Ok(std::fs::read("/etc/hostname").map_or(-1.0, |text| text.len() as f64)),
            5 => Ok(std::time::SystemTime::now().elapsed().map_or(-1.0, |time| time.as_secs_f64())),
            6 => Ok(std::net::TcpStream::connect("127.0.0.1:22").map_or(-1.0, |_| 1.0)),
            7 => Ok(std::collections::HashMap::<u32, u32>::new().len() as f64),
            8 => Ok(std::env::vars().count() as f64),
            9 => Ok(deeper(1.0)),
            _ => Ok(0.8),
        }
    }
}

/// Never comes back.
#[allow(unconditional_recursion)]
fn deeper(value: f64) -> f64 {
    std::hint::black_box(deeper(std::hint::black_box(value + 1.0)) + 1.0)
}

impl ActionRules for Faulty {}
impl CapacityDesignRules for Faulty {}
impl CombinationRules for Faulty {}
impl CompositeRules for Faulty {}
impl SlabRules for Faulty {}
impl ConcreteRules for Faulty {}
impl ConcreteMemberRules for Faulty {}
impl DetailingRules for Faulty {}
impl DurabilityRules for Faulty {}
impl ExistingBuildingRules for Faulty {}
impl FoundationRules for Faulty {}
impl LateralForceRules for Faulty {}
impl MasonryRules for Faulty {}
impl MaterialRules for Faulty {}
impl NonlinearRules for Faulty {}
impl SeismicRules for Faulty {}
impl TimberRules for Faulty {}
impl WindRoofRules for Faulty {}

type Code = bimopen_structure_norm_module::Module<Faulty>;

bimopen_structure_norm_module::export_norm!(Code with_types_in bimopen_structure_norm_module);
