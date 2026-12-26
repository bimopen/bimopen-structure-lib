// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Written by tests/interface.rs of structure-norm-api from the sources of that crate: not to be changed by hand.

use super::{To, wit};
use bimopen_structure_norm_api::*;

impl To<wit::ActionKind> for ActionKind {
    fn to(self) -> wit::ActionKind {
        match self {
            ActionKind::PermanentStructural => wit::ActionKind::PermanentStructural,
            ActionKind::PermanentNonStructural => wit::ActionKind::PermanentNonStructural,
            ActionKind::Prestress => wit::ActionKind::Prestress,
            ActionKind::Variable => wit::ActionKind::Variable,
            ActionKind::Seismic => wit::ActionKind::Seismic,
            ActionKind::Accidental => wit::ActionKind::Accidental,
        }
    }
}

impl To<ActionKind> for wit::ActionKind {
    fn to(self) -> ActionKind {
        match self {
            wit::ActionKind::PermanentStructural => ActionKind::PermanentStructural,
            wit::ActionKind::PermanentNonStructural => ActionKind::PermanentNonStructural,
            wit::ActionKind::Prestress => ActionKind::Prestress,
            wit::ActionKind::Variable => ActionKind::Variable,
            wit::ActionKind::Seismic => ActionKind::Seismic,
            wit::ActionKind::Accidental => ActionKind::Accidental,
        }
    }
}

impl To<wit::BeamDiagonals> for BeamDiagonals {
    fn to(self) -> wit::BeamDiagonals {
        wit::BeamDiagonals {
            threshold: self.threshold.to(),
            due: self.due.to(),
            capacity: self.capacity.to(),
        }
    }
}

impl To<BeamDiagonals> for wit::BeamDiagonals {
    fn to(self) -> BeamDiagonals {
        BeamDiagonals {
            threshold: self.threshold.to(),
            due: self.due.to(),
            capacity: self.capacity.to(),
        }
    }
}

impl To<wit::BilinearRule> for BilinearRule {
    fn to(self) -> wit::BilinearRule {
        wit::BilinearRule {
            secant_share: self.secant_share.to(),
            residual_strength: self.residual_strength.to(),
        }
    }
}

impl To<BilinearRule> for wit::BilinearRule {
    fn to(self) -> BilinearRule {
        BilinearRule {
            secant_share: self.secant_share.to(),
            residual_strength: self.residual_strength.to(),
        }
    }
}

impl To<wit::BraceSlenderness> for BraceSlenderness {
    fn to(self) -> wit::BraceSlenderness {
        wit::BraceSlenderness {
            least: self.least.to(),
            greatest: self.greatest.to(),
        }
    }
}

impl To<BraceSlenderness> for wit::BraceSlenderness {
    fn to(self) -> BraceSlenderness {
        BraceSlenderness {
            least: self.least.to(),
            greatest: self.greatest.to(),
        }
    }
}

impl To<wit::BraceTubes> for BraceTubes {
    fn to(self) -> wit::BraceTubes {
        wit::BraceTubes {
            round: self.round.to(),
            rectangular: self.rectangular.to(),
        }
    }
}

impl To<BraceTubes> for wit::BraceTubes {
    fn to(self) -> BraceTubes {
        BraceTubes {
            round: self.round.to(),
            rectangular: self.rectangular.to(),
        }
    }
}

impl To<wit::CapacityChecks> for CapacityChecks {
    fn to(self) -> wit::CapacityChecks {
        wit::CapacityChecks {
            concrete_hierarchy: self.concrete_hierarchy.to(),
            concrete_joints: self.concrete_joints.to(),
            wall_struts: self.wall_struts.to(),
            wall_sliding: self.wall_sliding.to(),
            wall_ductility: self.wall_ductility.to(),
            steel_hierarchy: self.steel_hierarchy.to(),
            steel_ductility: self.steel_ductility.to(),
            steel_bracing: self.steel_bracing.to(),
            steel_frames: self.steel_frames.to(),
            steel_links: self.steel_links.to(),
        }
    }
}

impl To<CapacityChecks> for wit::CapacityChecks {
    fn to(self) -> CapacityChecks {
        CapacityChecks {
            concrete_hierarchy: self.concrete_hierarchy.to(),
            concrete_joints: self.concrete_joints.to(),
            wall_struts: self.wall_struts.to(),
            wall_sliding: self.wall_sliding.to(),
            wall_ductility: self.wall_ductility.to(),
            steel_hierarchy: self.steel_hierarchy.to(),
            steel_ductility: self.steel_ductility.to(),
            steel_bracing: self.steel_bracing.to(),
            steel_frames: self.steel_frames.to(),
            steel_links: self.steel_links.to(),
        }
    }
}

impl To<wit::CapacityProtected> for CapacityProtected {
    fn to(self) -> wit::CapacityProtected {
        match self {
            CapacityProtected::ConcreteBeamShear => wit::CapacityProtected::ConcreteBeamShear,
            CapacityProtected::ConcreteColumnBending => wit::CapacityProtected::ConcreteColumnBending,
            CapacityProtected::ConcreteColumnShear => wit::CapacityProtected::ConcreteColumnShear,
            CapacityProtected::ConcreteJointShear => wit::CapacityProtected::ConcreteJointShear,
            CapacityProtected::ConcreteWallShear => wit::CapacityProtected::ConcreteWallShear,
            CapacityProtected::SteelColumnBending => wit::CapacityProtected::SteelColumnBending,
            CapacityProtected::MasonryWallShear => wit::CapacityProtected::MasonryWallShear,
        }
    }
}

impl To<CapacityProtected> for wit::CapacityProtected {
    fn to(self) -> CapacityProtected {
        match self {
            wit::CapacityProtected::ConcreteBeamShear => CapacityProtected::ConcreteBeamShear,
            wit::CapacityProtected::ConcreteColumnBending => CapacityProtected::ConcreteColumnBending,
            wit::CapacityProtected::ConcreteColumnShear => CapacityProtected::ConcreteColumnShear,
            wit::CapacityProtected::ConcreteJointShear => CapacityProtected::ConcreteJointShear,
            wit::CapacityProtected::ConcreteWallShear => CapacityProtected::ConcreteWallShear,
            wit::CapacityProtected::SteelColumnBending => CapacityProtected::SteelColumnBending,
            wit::CapacityProtected::MasonryWallShear => CapacityProtected::MasonryWallShear,
        }
    }
}

impl To<wit::Choice> for Choice {
    fn to(self) -> wit::Choice {
        wit::Choice {
            id: self.id.to(),
            name: self.name.to(),
        }
    }
}

impl To<Choice> for wit::Choice {
    fn to(self) -> Choice {
        Choice {
            id: self.id.to(),
            name: self.name.to(),
        }
    }
}

impl To<String> for ChoiceId {
    fn to(self) -> String {
        self.as_str().into()
    }
}

impl To<ChoiceId> for String {
    fn to(self) -> ChoiceId {
        self.as_str().into()
    }
}

impl To<wit::ChordRotations> for ChordRotations {
    fn to(self) -> wit::ChordRotations {
        wit::ChordRotations {
            yielding: self.yielding.to(),
            ultimate: self.ultimate.to(),
        }
    }
}

impl To<ChordRotations> for wit::ChordRotations {
    fn to(self) -> ChordRotations {
        ChordRotations {
            yielding: self.yielding.to(),
            ultimate: self.ultimate.to(),
        }
    }
}

impl To<wit::ChordSection> for ChordSection {
    fn to(self) -> wit::ChordSection {
        wit::ChordSection {
            shear_span: self.shear_span.to(),
            height: self.height.to(),
            concrete_area: self.concrete_area.to(),
            axial_compression: self.axial_compression.to(),
            concrete_strength: self.concrete_strength.to(),
            steel_strength: self.steel_strength.to(),
            stirrup_strength: self.stirrup_strength.to(),
            tension_area: self.tension_area.to(),
            compression_area: self.compression_area.to(),
            transverse_ratio: self.transverse_ratio.to(),
            confined_share: self.confined_share.to(),
            bar_diameter: self.bar_diameter.to(),
            yield_curvature: self.yield_curvature.to(),
            primary: self.primary.to(),
            seismic_details: self.seismic_details.to(),
            smooth_bars: self.smooth_bars.to(),
            lap: self.lap.to(),
        }
    }
}

impl To<ChordSection> for wit::ChordSection {
    fn to(self) -> ChordSection {
        ChordSection {
            shear_span: self.shear_span.to(),
            height: self.height.to(),
            concrete_area: self.concrete_area.to(),
            axial_compression: self.axial_compression.to(),
            concrete_strength: self.concrete_strength.to(),
            steel_strength: self.steel_strength.to(),
            stirrup_strength: self.stirrup_strength.to(),
            tension_area: self.tension_area.to(),
            compression_area: self.compression_area.to(),
            transverse_ratio: self.transverse_ratio.to(),
            confined_share: self.confined_share.to(),
            bar_diameter: self.bar_diameter.to(),
            yield_curvature: self.yield_curvature.to(),
            primary: self.primary.to(),
            seismic_details: self.seismic_details.to(),
            smooth_bars: self.smooth_bars.to(),
            lap: self.lap.to(),
        }
    }
}

impl To<wit::ClassStrength> for ClassStrength {
    fn to(self) -> wit::ClassStrength {
        match self {
            ClassStrength::Concrete { cylinder, mean_tensile } => wit::ClassStrength::Concrete(wit::ClassStrengthConcrete { cylinder: cylinder.to(), mean_tensile: mean_tensile.to() }),
            ClassStrength::Steel { yielding, ultimate } => wit::ClassStrength::Steel(wit::ClassStrengthSteel { yielding: yielding.to(), ultimate: ultimate.to() }),
            ClassStrength::Timber { product, bending, tension, compression, shear, elastic_modulus_05 } => wit::ClassStrength::Timber(wit::ClassStrengthTimber { product: product.to(), bending: bending.to(), tension: tension.to(), compression: compression.to(), shear: shear.to(), elastic_modulus05: elastic_modulus_05.to() }),
        }
    }
}

impl To<ClassStrength> for wit::ClassStrength {
    fn to(self) -> ClassStrength {
        match self {
            wit::ClassStrength::Concrete(value) => ClassStrength::Concrete { cylinder: value.cylinder.to(), mean_tensile: value.mean_tensile.to() },
            wit::ClassStrength::Steel(value) => ClassStrength::Steel { yielding: value.yielding.to(), ultimate: value.ultimate.to() },
            wit::ClassStrength::Timber(value) => ClassStrength::Timber { product: value.product.to(), bending: value.bending.to(), tension: value.tension.to(), compression: value.compression.to(), shear: value.shear.to(), elastic_modulus_05: value.elastic_modulus05.to() },
        }
    }
}

impl To<wit::Clause> for Clause {
    fn to(self) -> wit::Clause {
        wit::Clause {
            text: self.text.to(),
        }
    }
}

impl To<Clause> for wit::Clause {
    fn to(self) -> Clause {
        Clause {
            text: self.text.to(),
        }
    }
}

impl To<wit::CombinationAction> for CombinationAction {
    fn to(self) -> wit::CombinationAction {
        wit::CombinationAction {
            case: self.case.to(),
            kind: self.kind.to(),
            psi: self.psi.to(),
            gamma_unfavourable: self.gamma_unfavourable.to(),
            gamma_favourable: self.gamma_favourable.to(),
            favourable: self.favourable.to(),
            storey_factor: self.storey_factor.to(),
        }
    }
}

impl To<CombinationAction> for wit::CombinationAction {
    fn to(self) -> CombinationAction {
        CombinationAction {
            case: self.case.to(),
            kind: self.kind.to(),
            psi: self.psi.to(),
            gamma_unfavourable: self.gamma_unfavourable.to(),
            gamma_favourable: self.gamma_favourable.to(),
            favourable: self.favourable.to(),
            storey_factor: self.storey_factor.to(),
        }
    }
}

impl To<wit::CombinationRule> for CombinationRule {
    fn to(self) -> wit::CombinationRule {
        match self {
            CombinationRule::Fundamental => wit::CombinationRule::Fundamental,
            CombinationRule::Characteristic => wit::CombinationRule::Characteristic,
            CombinationRule::Frequent => wit::CombinationRule::Frequent,
            CombinationRule::QuasiPermanent => wit::CombinationRule::QuasiPermanent,
            CombinationRule::Seismic => wit::CombinationRule::Seismic,
            CombinationRule::Accidental => wit::CombinationRule::Accidental,
        }
    }
}

impl To<CombinationRule> for wit::CombinationRule {
    fn to(self) -> CombinationRule {
        match self {
            wit::CombinationRule::Fundamental => CombinationRule::Fundamental,
            wit::CombinationRule::Characteristic => CombinationRule::Characteristic,
            wit::CombinationRule::Frequent => CombinationRule::Frequent,
            wit::CombinationRule::QuasiPermanent => CombinationRule::QuasiPermanent,
            wit::CombinationRule::Seismic => CombinationRule::Seismic,
            wit::CombinationRule::Accidental => CombinationRule::Accidental,
        }
    }
}

impl To<wit::ComponentInput> for ComponentInput {
    fn to(self) -> wit::ComponentInput {
        wit::ComponentInput {
            ground_acceleration_ratio: self.ground_acceleration_ratio.to(),
            element_period: self.element_period.to(),
            building_period: self.building_period.to(),
            centre_height: self.centre_height.to(),
            building_height: self.building_height.to(),
        }
    }
}

impl To<ComponentInput> for wit::ComponentInput {
    fn to(self) -> ComponentInput {
        ComponentInput {
            ground_acceleration_ratio: self.ground_acceleration_ratio.to(),
            element_period: self.element_period.to(),
            building_period: self.building_period.to(),
            centre_height: self.centre_height.to(),
            building_height: self.building_height.to(),
        }
    }
}

impl To<wit::CompositeFactorLimits> for CompositeFactorLimits {
    fn to(self) -> wit::CompositeFactorLimits {
        wit::CompositeFactorLimits {
            environment: self.environment.to(),
            least_partial: self.least_partial.to(),
        }
    }
}

impl To<CompositeFactorLimits> for wit::CompositeFactorLimits {
    fn to(self) -> CompositeFactorLimits {
        CompositeFactorLimits {
            environment: self.environment.to(),
            least_partial: self.least_partial.to(),
        }
    }
}

impl To<wit::CompositeKind> for CompositeKind {
    fn to(self) -> wit::CompositeKind {
        match self {
            CompositeKind::Polymer => wit::CompositeKind::Polymer,
            CompositeKind::Mortar => wit::CompositeKind::Mortar,
        }
    }
}

impl To<CompositeKind> for wit::CompositeKind {
    fn to(self) -> CompositeKind {
        match self {
            wit::CompositeKind::Polymer => CompositeKind::Polymer,
            wit::CompositeKind::Mortar => CompositeKind::Mortar,
        }
    }
}

impl To<wit::CompositeTruss> for CompositeTruss {
    fn to(self) -> wit::CompositeTruss {
        wit::CompositeTruss {
            lever_arm: self.lever_arm.to(),
            model_factor: self.model_factor.to(),
        }
    }
}

impl To<CompositeTruss> for wit::CompositeTruss {
    fn to(self) -> CompositeTruss {
        CompositeTruss {
            lever_arm: self.lever_arm.to(),
            model_factor: self.model_factor.to(),
        }
    }
}

impl To<wit::ConcreteDesign> for ConcreteDesign {
    fn to(self) -> wit::ConcreteDesign {
        wit::ConcreteDesign {
            long_term_factor: self.long_term_factor.to(),
            tensile_fractile: self.tensile_fractile.to(),
            yield_strain: self.yield_strain.to(),
            ultimate_strain: self.ultimate_strain.to(),
            rebar_ultimate_strain: self.rebar_ultimate_strain.to(),
        }
    }
}

impl To<ConcreteDesign> for wit::ConcreteDesign {
    fn to(self) -> ConcreteDesign {
        ConcreteDesign {
            long_term_factor: self.long_term_factor.to(),
            tensile_fractile: self.tensile_fractile.to(),
            yield_strain: self.yield_strain.to(),
            ultimate_strain: self.ultimate_strain.to(),
            rebar_ultimate_strain: self.rebar_ultimate_strain.to(),
        }
    }
}

impl To<wit::ConcreteFactors> for ConcreteFactors {
    fn to(self) -> wit::ConcreteFactors {
        wit::ConcreteFactors {
            concrete: self.concrete.to(),
            rebar: self.rebar.to(),
        }
    }
}

impl To<ConcreteFactors> for wit::ConcreteFactors {
    fn to(self) -> ConcreteFactors {
        ConcreteFactors {
            concrete: self.concrete.to(),
            rebar: self.rebar.to(),
        }
    }
}

impl To<wit::ConcreteJacketRule> for ConcreteJacketRule {
    fn to(self) -> wit::ConcreteJacketRule {
        wit::ConcreteJacketRule {
            shear: self.shear.to(),
            bending: self.bending.to(),
            yield_rotation: self.yield_rotation.to(),
            ultimate_rotation: self.ultimate_rotation.to(),
            old_bars_factored_in_bending: self.old_bars_factored_in_bending.to(),
            permanent_on_existing: self.permanent_on_existing.to(),
        }
    }
}

impl To<ConcreteJacketRule> for wit::ConcreteJacketRule {
    fn to(self) -> ConcreteJacketRule {
        ConcreteJacketRule {
            shear: self.shear.to(),
            bending: self.bending.to(),
            yield_rotation: self.yield_rotation.to(),
            ultimate_rotation: self.ultimate_rotation.to(),
            old_bars_factored_in_bending: self.old_bars_factored_in_bending.to(),
            permanent_on_existing: self.permanent_on_existing.to(),
        }
    }
}

impl To<wit::ConfinedCompression> for ConfinedCompression {
    fn to(self) -> wit::ConfinedCompression {
        wit::ConfinedCompression {
            kind: self.kind.to(),
            material: self.material.to(),
            design_strength: self.design_strength.to(),
            density: self.density.to(),
            effective_pressure: self.effective_pressure.to(),
        }
    }
}

impl To<ConfinedCompression> for wit::ConfinedCompression {
    fn to(self) -> ConfinedCompression {
        ConfinedCompression {
            kind: self.kind.to(),
            material: self.material.to(),
            design_strength: self.design_strength.to(),
            density: self.density.to(),
            effective_pressure: self.effective_pressure.to(),
        }
    }
}

impl To<wit::ConfinedShape> for ConfinedShape {
    fn to(self) -> wit::ConfinedShape {
        match self {
            ConfinedShape::Round { diameter } => wit::ConfinedShape::Round(wit::ConfinedShapeRound { diameter: diameter.to() }),
            ConfinedShape::Rectangular { sides, corner_radius } => wit::ConfinedShape::Rectangular(wit::ConfinedShapeRectangular { sides: sides.to(), corner_radius: corner_radius.to() }),
        }
    }
}

impl To<ConfinedShape> for wit::ConfinedShape {
    fn to(self) -> ConfinedShape {
        match self {
            wit::ConfinedShape::Round(value) => ConfinedShape::Round { diameter: value.diameter.to() },
            wit::ConfinedShape::Rectangular(value) => ConfinedShape::Rectangular { sides: value.sides.to(), corner_radius: value.corner_radius.to() },
        }
    }
}

impl To<wit::ConfinedStrength> for ConfinedStrength {
    fn to(self) -> wit::ConfinedStrength {
        wit::ConfinedStrength {
            strength: self.strength.to(),
            model_factor: self.model_factor.to(),
            kernel_share: self.kernel_share.to(),
        }
    }
}

impl To<ConfinedStrength> for wit::ConfinedStrength {
    fn to(self) -> ConfinedStrength {
        ConfinedStrength {
            strength: self.strength.to(),
            model_factor: self.model_factor.to(),
            kernel_share: self.kernel_share.to(),
        }
    }
}

impl To<wit::ConfiningPressure> for ConfiningPressure {
    fn to(self) -> wit::ConfiningPressure {
        wit::ConfiningPressure {
            efficiency: self.efficiency.to(),
            radius: self.radius.to(),
        }
    }
}

impl To<ConfiningPressure> for wit::ConfiningPressure {
    fn to(self) -> ConfiningPressure {
        ConfiningPressure {
            efficiency: self.efficiency.to(),
            radius: self.radius.to(),
        }
    }
}

impl To<wit::ConstructionType> for ConstructionType {
    fn to(self) -> wit::ConstructionType {
        match self {
            ConstructionType::Temporary => wit::ConstructionType::Temporary,
            ConstructionType::Ordinary => wit::ConstructionType::Ordinary,
            ConstructionType::Grand => wit::ConstructionType::Grand,
        }
    }
}

impl To<ConstructionType> for wit::ConstructionType {
    fn to(self) -> ConstructionType {
        match self {
            wit::ConstructionType::Temporary => ConstructionType::Temporary,
            wit::ConstructionType::Ordinary => ConstructionType::Ordinary,
            wit::ConstructionType::Grand => ConstructionType::Grand,
        }
    }
}

impl To<wit::CyclicBeamShear> for CyclicBeamShear {
    fn to(self) -> wit::CyclicBeamShear {
        wit::CyclicBeamShear {
            shear_ratio: self.shear_ratio.to(),
            shear: self.shear.to(),
            tensile_strength: self.tensile_strength.to(),
            web_width: self.web_width.to(),
            effective_depth: self.effective_depth.to(),
            diagonal_area: self.diagonal_area.to(),
            bar_strength: self.bar_strength.to(),
        }
    }
}

impl To<CyclicBeamShear> for wit::CyclicBeamShear {
    fn to(self) -> CyclicBeamShear {
        CyclicBeamShear {
            shear_ratio: self.shear_ratio.to(),
            shear: self.shear.to(),
            tensile_strength: self.tensile_strength.to(),
            web_width: self.web_width.to(),
            effective_depth: self.effective_depth.to(),
            diagonal_area: self.diagonal_area.to(),
            bar_strength: self.bar_strength.to(),
        }
    }
}

impl To<wit::DissipativeSteelMember> for DissipativeSteelMember {
    fn to(self) -> wit::DissipativeSteelMember {
        match self {
            DissipativeSteelMember::Beam => wit::DissipativeSteelMember::Beam,
            DissipativeSteelMember::Column => wit::DissipativeSteelMember::Column,
            DissipativeSteelMember::Brace => wit::DissipativeSteelMember::Brace,
        }
    }
}

impl To<DissipativeSteelMember> for wit::DissipativeSteelMember {
    fn to(self) -> DissipativeSteelMember {
        match self {
            wit::DissipativeSteelMember::Beam => DissipativeSteelMember::Beam,
            wit::DissipativeSteelMember::Column => DissipativeSteelMember::Column,
            wit::DissipativeSteelMember::Brace => DissipativeSteelMember::Brace,
        }
    }
}

impl To<wit::DriftLimit> for DriftLimit {
    fn to(self) -> wit::DriftLimit {
        wit::DriftLimit {
            limit_state: self.limit_state.to(),
            ratio: self.ratio.to(),
        }
    }
}

impl To<DriftLimit> for wit::DriftLimit {
    fn to(self) -> DriftLimit {
        DriftLimit {
            limit_state: self.limit_state.to(),
            ratio: self.ratio.to(),
        }
    }
}

impl To<wit::DriftLimitKind> for DriftLimitKind {
    fn to(self) -> wit::DriftLimitKind {
        match self {
            DriftLimitKind::FragileRigid => wit::DriftLimitKind::FragileRigid,
            DriftLimitKind::DuctileRigid => wit::DriftLimitKind::DuctileRigid,
            DriftLimitKind::DamageTolerant => wit::DriftLimitKind::DamageTolerant,
            DriftLimitKind::OrdinaryMasonry => wit::DriftLimitKind::OrdinaryMasonry,
            DriftLimitKind::ReinforcedMasonry => wit::DriftLimitKind::ReinforcedMasonry,
            DriftLimitKind::ConfinedMasonry => wit::DriftLimitKind::ConfinedMasonry,
        }
    }
}

impl To<DriftLimitKind> for wit::DriftLimitKind {
    fn to(self) -> DriftLimitKind {
        match self {
            wit::DriftLimitKind::FragileRigid => DriftLimitKind::FragileRigid,
            wit::DriftLimitKind::DuctileRigid => DriftLimitKind::DuctileRigid,
            wit::DriftLimitKind::DamageTolerant => DriftLimitKind::DamageTolerant,
            wit::DriftLimitKind::OrdinaryMasonry => DriftLimitKind::OrdinaryMasonry,
            wit::DriftLimitKind::ReinforcedMasonry => DriftLimitKind::ReinforcedMasonry,
            wit::DriftLimitKind::ConfinedMasonry => DriftLimitKind::ConfinedMasonry,
        }
    }
}

impl To<wit::EquivalentDemand> for EquivalentDemand {
    fn to(self) -> wit::EquivalentDemand {
        wit::EquivalentDemand {
            elastic: self.elastic.to(),
            reduction: self.reduction.to(),
            period: self.period.to(),
            corner_period: self.corner_period.to(),
        }
    }
}

impl To<EquivalentDemand> for wit::EquivalentDemand {
    fn to(self) -> EquivalentDemand {
        EquivalentDemand {
            elastic: self.elastic.to(),
            reduction: self.reduction.to(),
            period: self.period.to(),
            corner_period: self.corner_period.to(),
        }
    }
}

impl To<wit::ExistingMasonry> for ExistingMasonry {
    fn to(self) -> wit::ExistingMasonry {
        wit::ExistingMasonry {
            masonry: self.masonry.to(),
            hollow_blocks: self.hollow_blocks.to(),
        }
    }
}

impl To<ExistingMasonry> for wit::ExistingMasonry {
    fn to(self) -> ExistingMasonry {
        ExistingMasonry {
            masonry: self.masonry.to(),
            hollow_blocks: self.hollow_blocks.to(),
        }
    }
}

impl To<wit::FibreExposure> for FibreExposure {
    fn to(self) -> wit::FibreExposure {
        match self {
            FibreExposure::Internal => wit::FibreExposure::Internal,
            FibreExposure::External => wit::FibreExposure::External,
            FibreExposure::Aggressive => wit::FibreExposure::Aggressive,
        }
    }
}

impl To<FibreExposure> for wit::FibreExposure {
    fn to(self) -> FibreExposure {
        match self {
            wit::FibreExposure::Internal => FibreExposure::Internal,
            wit::FibreExposure::External => FibreExposure::External,
            wit::FibreExposure::Aggressive => FibreExposure::Aggressive,
        }
    }
}

impl To<wit::FibreSystem> for FibreSystem {
    fn to(self) -> wit::FibreSystem {
        match self {
            FibreSystem::InSitu => wit::FibreSystem::InSitu,
            FibreSystem::Preformed => wit::FibreSystem::Preformed,
        }
    }
}

impl To<FibreSystem> for wit::FibreSystem {
    fn to(self) -> FibreSystem {
        match self {
            wit::FibreSystem::InSitu => FibreSystem::InSitu,
            wit::FibreSystem::Preformed => FibreSystem::Preformed,
        }
    }
}

impl To<wit::FibreType> for FibreType {
    fn to(self) -> wit::FibreType {
        match self {
            FibreType::GlassE => wit::FibreType::GlassE,
            FibreType::GlassS => wit::FibreType::GlassS,
            FibreType::CarbonHighModulus => wit::FibreType::CarbonHighModulus,
            FibreType::CarbonHighStrength => wit::FibreType::CarbonHighStrength,
            FibreType::Aramid => wit::FibreType::Aramid,
        }
    }
}

impl To<FibreType> for wit::FibreType {
    fn to(self) -> FibreType {
        match self {
            wit::FibreType::GlassE => FibreType::GlassE,
            wit::FibreType::GlassS => FibreType::GlassS,
            wit::FibreType::CarbonHighModulus => FibreType::CarbonHighModulus,
            wit::FibreType::CarbonHighStrength => FibreType::CarbonHighStrength,
            wit::FibreType::Aramid => FibreType::Aramid,
        }
    }
}

impl To<wit::FoundationBearingFactors> for FoundationBearingFactors {
    fn to(self) -> wit::FoundationBearingFactors {
        wit::FoundationBearingFactors {
            nq: self.nq.to(),
            nc: self.nc.to(),
            n_gamma: self.n_gamma.to(),
        }
    }
}

impl To<FoundationBearingFactors> for wit::FoundationBearingFactors {
    fn to(self) -> FoundationBearingFactors {
        FoundationBearingFactors {
            nq: self.nq.to(),
            nc: self.nc.to(),
            n_gamma: self.n_gamma.to(),
        }
    }
}

impl To<wit::FoundationResistanceFactors> for FoundationResistanceFactors {
    fn to(self) -> wit::FoundationResistanceFactors {
        wit::FoundationResistanceFactors {
            bearing: self.bearing.to(),
            sliding: self.sliding.to(),
            lateral_surfaces: self.lateral_surfaces.to(),
            passive_share: self.passive_share.to(),
            overturning: self.overturning.to(),
        }
    }
}

impl To<FoundationResistanceFactors> for wit::FoundationResistanceFactors {
    fn to(self) -> FoundationResistanceFactors {
        FoundationResistanceFactors {
            bearing: self.bearing.to(),
            sliding: self.sliding.to(),
            lateral_surfaces: self.lateral_surfaces.to(),
            passive_share: self.passive_share.to(),
            overturning: self.overturning.to(),
        }
    }
}

impl To<wit::FrcmConfinement> for FrcmConfinement {
    fn to(self) -> wit::FrcmConfinement {
        wit::FrcmConfinement {
            shape: self.shape.to(),
            layers: self.layers.to(),
            mortar_thickness: self.mortar_thickness.to(),
            mortar_strength: self.mortar_strength.to(),
        }
    }
}

impl To<FrcmConfinement> for wit::FrcmConfinement {
    fn to(self) -> FrcmConfinement {
        FrcmConfinement {
            shape: self.shape.to(),
            layers: self.layers.to(),
            mortar_thickness: self.mortar_thickness.to(),
            mortar_strength: self.mortar_strength.to(),
        }
    }
}

impl To<wit::FrcmCore> for FrcmCore {
    fn to(self) -> wit::FrcmCore {
        match self {
            FrcmCore::Masonry(value) => wit::FrcmCore::Masonry(value.to()),
            FrcmCore::Concrete(value) => wit::FrcmCore::Concrete(value.to()),
        }
    }
}

impl To<FrcmCore> for wit::FrcmCore {
    fn to(self) -> FrcmCore {
        match self {
            wit::FrcmCore::Masonry(value) => FrcmCore::Masonry(value.to()),
            wit::FrcmCore::Concrete(value) => FrcmCore::Concrete(value.to()),
        }
    }
}

impl To<wit::FrcmShearJacket> for FrcmShearJacket {
    fn to(self) -> wit::FrcmShearJacket {
        wit::FrcmShearJacket {
            effective_depth: self.effective_depth.to(),
            web_height: self.web_height.to(),
            fibre_angle: self.fibre_angle.to(),
            strut_angle: self.strut_angle.to(),
            covered: self.covered.to(),
        }
    }
}

impl To<FrcmShearJacket> for wit::FrcmShearJacket {
    fn to(self) -> FrcmShearJacket {
        FrcmShearJacket {
            effective_depth: self.effective_depth.to(),
            web_height: self.web_height.to(),
            fibre_angle: self.fibre_angle.to(),
            strut_angle: self.strut_angle.to(),
            covered: self.covered.to(),
        }
    }
}

impl To<wit::FrcmSystem> for FrcmSystem {
    fn to(self) -> wit::FrcmSystem {
        wit::FrcmSystem {
            elastic_modulus: self.elastic_modulus.to(),
            thickness: self.thickness.to(),
            conventional_stress: self.conventional_stress.to(),
            ultimate_stress: self.ultimate_stress.to(),
            fabric_strain: self.fabric_strain.to(),
            environment_factor: self.environment_factor.to(),
            partial_factor: self.partial_factor.to(),
        }
    }
}

impl To<FrcmSystem> for wit::FrcmSystem {
    fn to(self) -> FrcmSystem {
        FrcmSystem {
            elastic_modulus: self.elastic_modulus.to(),
            thickness: self.thickness.to(),
            conventional_stress: self.conventional_stress.to(),
            ultimate_stress: self.ultimate_stress.to(),
            fabric_strain: self.fabric_strain.to(),
            environment_factor: self.environment_factor.to(),
            partial_factor: self.partial_factor.to(),
        }
    }
}

impl To<wit::FrcmVaultRules> for FrcmVaultRules {
    fn to(self) -> wit::FrcmVaultRules {
        wit::FrcmVaultRules {
            transition_divisor: self.transition_divisor.to(),
            support_factor: self.support_factor.to(),
        }
    }
}

impl To<FrcmVaultRules> for wit::FrcmVaultRules {
    fn to(self) -> FrcmVaultRules {
        FrcmVaultRules {
            transition_divisor: self.transition_divisor.to(),
            support_factor: self.support_factor.to(),
        }
    }
}

impl To<wit::FrcmWallRules> for FrcmWallRules {
    fn to(self) -> wit::FrcmWallRules {
        wit::FrcmWallRules {
            shear_factor: self.shear_factor.to(),
            fibre_share: self.fibre_share.to(),
            one_face_share: self.one_face_share.to(),
            crushing_share: self.crushing_share.to(),
            out_of_plane_factor: self.out_of_plane_factor.to(),
            masonry_strain: self.masonry_strain.to(),
            block_share: self.block_share.to(),
            anchorage: self.anchorage.to(),
        }
    }
}

impl To<FrcmWallRules> for wit::FrcmWallRules {
    fn to(self) -> FrcmWallRules {
        FrcmWallRules {
            shear_factor: self.shear_factor.to(),
            fibre_share: self.fibre_share.to(),
            one_face_share: self.one_face_share.to(),
            crushing_share: self.crushing_share.to(),
            out_of_plane_factor: self.out_of_plane_factor.to(),
            masonry_strain: self.masonry_strain.to(),
            block_share: self.block_share.to(),
            anchorage: self.anchorage.to(),
        }
    }
}

impl To<wit::FrpBond> for FrpBond {
    fn to(self) -> wit::FrpBond {
        wit::FrpBond {
            shape_factor: self.shape_factor.to(),
            fracture_energy: self.fracture_energy.to(),
            bond_strength: self.bond_strength.to(),
            optimal_length: self.optimal_length.to(),
            end_stress: self.end_stress.to(),
            intermediate_stress: self.intermediate_stress.to(),
            joint_factor: self.joint_factor.to(),
            joints_assumed: self.joints_assumed.to(),
        }
    }
}

impl To<FrpBond> for wit::FrpBond {
    fn to(self) -> FrpBond {
        FrpBond {
            shape_factor: self.shape_factor.to(),
            fracture_energy: self.fracture_energy.to(),
            bond_strength: self.bond_strength.to(),
            optimal_length: self.optimal_length.to(),
            end_stress: self.end_stress.to(),
            intermediate_stress: self.intermediate_stress.to(),
            joint_factor: self.joint_factor.to(),
            joints_assumed: self.joints_assumed.to(),
        }
    }
}

impl To<wit::FrpConfinement> for FrpConfinement {
    fn to(self) -> wit::FrpConfinement {
        wit::FrpConfinement {
            shape: self.shape.to(),
            spacing: self.spacing.to(),
            fibre_angle: self.fibre_angle.to(),
        }
    }
}

impl To<FrpConfinement> for wit::FrpConfinement {
    fn to(self) -> FrpConfinement {
        FrpConfinement {
            shape: self.shape.to(),
            spacing: self.spacing.to(),
            fibre_angle: self.fibre_angle.to(),
        }
    }
}

impl To<wit::FrpPanelShear> for FrpPanelShear {
    fn to(self) -> wit::FrpPanelShear {
        wit::FrpPanelShear {
            lever_arm: self.lever_arm.to(),
            model_factor: self.model_factor.to(),
            crushing_share: self.crushing_share.to(),
            greatest_drift: self.greatest_drift.to(),
            moment_shift: self.moment_shift.to(),
        }
    }
}

impl To<FrpPanelShear> for wit::FrpPanelShear {
    fn to(self) -> FrpPanelShear {
        FrpPanelShear {
            lever_arm: self.lever_arm.to(),
            model_factor: self.model_factor.to(),
            crushing_share: self.crushing_share.to(),
            greatest_drift: self.greatest_drift.to(),
            moment_shift: self.moment_shift.to(),
        }
    }
}

impl To<wit::FrpShearStrips> for FrpShearStrips {
    fn to(self) -> wit::FrpShearStrips {
        wit::FrpShearStrips {
            wrap: self.wrap.to(),
            spacing: self.spacing.to(),
            fibre_angle: self.fibre_angle.to(),
            strut_angle: self.strut_angle.to(),
            web_width: self.web_width.to(),
            web_height: self.web_height.to(),
            effective_depth: self.effective_depth.to(),
        }
    }
}

impl To<FrpShearStrips> for wit::FrpShearStrips {
    fn to(self) -> FrpShearStrips {
        FrpShearStrips {
            wrap: self.wrap.to(),
            spacing: self.spacing.to(),
            fibre_angle: self.fibre_angle.to(),
            strut_angle: self.strut_angle.to(),
            web_width: self.web_width.to(),
            web_height: self.web_height.to(),
            effective_depth: self.effective_depth.to(),
        }
    }
}

impl To<wit::FrpSheet> for FrpSheet {
    fn to(self) -> wit::FrpSheet {
        wit::FrpSheet {
            elastic_modulus: self.elastic_modulus.to(),
            thickness: self.thickness.to(),
            width: self.width.to(),
            ultimate_strain: self.ultimate_strain.to(),
            environment_factor: self.environment_factor.to(),
            rupture_factor: self.rupture_factor.to(),
            debonding_factor: self.debonding_factor.to(),
        }
    }
}

impl To<FrpSheet> for wit::FrpSheet {
    fn to(self) -> FrpSheet {
        FrpSheet {
            elastic_modulus: self.elastic_modulus.to(),
            thickness: self.thickness.to(),
            width: self.width.to(),
            ultimate_strain: self.ultimate_strain.to(),
            environment_factor: self.environment_factor.to(),
            rupture_factor: self.rupture_factor.to(),
            debonding_factor: self.debonding_factor.to(),
        }
    }
}

impl To<wit::FrpSupport> for FrpSupport {
    fn to(self) -> wit::FrpSupport {
        wit::FrpSupport {
            kind: self.kind.to(),
            compression_strength: self.compression_strength.to(),
            tension_strength: self.tension_strength.to(),
            confidence_factor: self.confidence_factor.to(),
            width: self.width.to(),
            joint_spacing: self.joint_spacing.to(),
        }
    }
}

impl To<FrpSupport> for wit::FrpSupport {
    fn to(self) -> FrpSupport {
        FrpSupport {
            kind: self.kind.to(),
            compression_strength: self.compression_strength.to(),
            tension_strength: self.tension_strength.to(),
            confidence_factor: self.confidence_factor.to(),
            width: self.width.to(),
            joint_spacing: self.joint_spacing.to(),
        }
    }
}

impl To<wit::FrpSupportKind> for FrpSupportKind {
    fn to(self) -> wit::FrpSupportKind {
        match self {
            FrpSupportKind::Concrete => wit::FrpSupportKind::Concrete,
            FrpSupportKind::Brick => wit::FrpSupportKind::Brick,
            FrpSupportKind::Tuff => wit::FrpSupportKind::Tuff,
            FrpSupportKind::Calcarenite => wit::FrpSupportKind::Calcarenite,
        }
    }
}

impl To<FrpSupportKind> for wit::FrpSupportKind {
    fn to(self) -> FrpSupportKind {
        match self {
            wit::FrpSupportKind::Concrete => FrpSupportKind::Concrete,
            wit::FrpSupportKind::Brick => FrpSupportKind::Brick,
            wit::FrpSupportKind::Tuff => FrpSupportKind::Tuff,
            wit::FrpSupportKind::Calcarenite => FrpSupportKind::Calcarenite,
        }
    }
}

impl To<wit::FrpWallRules> for FrpWallRules {
    fn to(self) -> wit::FrpWallRules {
        wit::FrpWallRules {
            masonry_strain: self.masonry_strain.to(),
            block_share: self.block_share.to(),
            model_factor: self.model_factor.to(),
            strength_along_joints: self.strength_along_joints.to(),
            block_tension: self.block_tension.to(),
            top_strip: self.top_strip.to(),
        }
    }
}

impl To<FrpWallRules> for wit::FrpWallRules {
    fn to(self) -> FrpWallRules {
        FrpWallRules {
            masonry_strain: self.masonry_strain.to(),
            block_share: self.block_share.to(),
            model_factor: self.model_factor.to(),
            strength_along_joints: self.strength_along_joints.to(),
            block_tension: self.block_tension.to(),
            top_strip: self.top_strip.to(),
        }
    }
}

impl To<wit::FrpWrap> for FrpWrap {
    fn to(self) -> wit::FrpWrap {
        match self {
            FrpWrap::U => wit::FrpWrap::U,
            FrpWrap::Closed { corner_radius } => wit::FrpWrap::Closed(wit::FrpWrapClosed { corner_radius: corner_radius.to() }),
        }
    }
}

impl To<FrpWrap> for wit::FrpWrap {
    fn to(self) -> FrpWrap {
        match self {
            wit::FrpWrap::U => FrpWrap::U,
            wit::FrpWrap::Closed(value) => FrpWrap::Closed { corner_radius: value.corner_radius.to() },
        }
    }
}

impl To<wit::GeotechnicalFactors> for GeotechnicalFactors {
    fn to(self) -> wit::GeotechnicalFactors {
        wit::GeotechnicalFactors {
            soil: self.soil.to(),
            piles: self.piles.to(),
        }
    }
}

impl To<GeotechnicalFactors> for wit::GeotechnicalFactors {
    fn to(self) -> GeotechnicalFactors {
        GeotechnicalFactors {
            soil: self.soil.to(),
            piles: self.piles.to(),
        }
    }
}

impl To<wit::InclinedFootingLoad> for InclinedFootingLoad {
    fn to(self) -> wit::InclinedFootingLoad {
        wit::InclinedFootingLoad {
            vertical: self.vertical.to(),
            horizontal: self.horizontal.to(),
            sides: self.sides.to(),
            cohesion: self.cohesion.to(),
            friction_angle: self.friction_angle.to(),
            cohesion_factor: self.cohesion_factor.to(),
        }
    }
}

impl To<InclinedFootingLoad> for wit::InclinedFootingLoad {
    fn to(self) -> InclinedFootingLoad {
        InclinedFootingLoad {
            vertical: self.vertical.to(),
            horizontal: self.horizontal.to(),
            sides: self.sides.to(),
            cohesion: self.cohesion.to(),
            friction_angle: self.friction_angle.to(),
            cohesion_factor: self.cohesion_factor.to(),
        }
    }
}

impl To<wit::JacketedConcrete> for JacketedConcrete {
    fn to(self) -> wit::JacketedConcrete {
        wit::JacketedConcrete {
            strength: self.strength.to(),
            yield_strain: self.yield_strain.to(),
            ultimate_strain: self.ultimate_strain.to(),
            rebar_ultimate_strain: self.rebar_ultimate_strain.to(),
        }
    }
}

impl To<JacketedConcrete> for wit::JacketedConcrete {
    fn to(self) -> JacketedConcrete {
        JacketedConcrete {
            strength: self.strength.to(),
            yield_strain: self.yield_strain.to(),
            ultimate_strain: self.ultimate_strain.to(),
            rebar_ultimate_strain: self.rebar_ultimate_strain.to(),
        }
    }
}

impl To<wit::JointExposure> for JointExposure {
    fn to(self) -> wit::JointExposure {
        match self {
            JointExposure::Exposed => wit::JointExposure::Exposed,
            JointExposure::NotExposed => wit::JointExposure::NotExposed,
            JointExposure::WeatheringSteel => wit::JointExposure::WeatheringSteel,
        }
    }
}

impl To<JointExposure> for wit::JointExposure {
    fn to(self) -> JointExposure {
        match self {
            wit::JointExposure::Exposed => JointExposure::Exposed,
            wit::JointExposure::NotExposed => JointExposure::NotExposed,
            wit::JointExposure::WeatheringSteel => JointExposure::WeatheringSteel,
        }
    }
}

impl To<wit::JointStrut> for JointStrut {
    fn to(self) -> wit::JointStrut {
        wit::JointStrut {
            interior: self.interior.to(),
            characteristic_strength: self.characteristic_strength.to(),
            design_strength: self.design_strength.to(),
            column_width: self.column_width.to(),
            beam_width: self.beam_width.to(),
            column_depth: self.column_depth.to(),
            reinforcement_depth: self.reinforcement_depth.to(),
            axial_ratio: self.axial_ratio.to(),
        }
    }
}

impl To<JointStrut> for wit::JointStrut {
    fn to(self) -> JointStrut {
        JointStrut {
            interior: self.interior.to(),
            characteristic_strength: self.characteristic_strength.to(),
            design_strength: self.design_strength.to(),
            column_width: self.column_width.to(),
            beam_width: self.beam_width.to(),
            column_depth: self.column_depth.to(),
            reinforcement_depth: self.reinforcement_depth.to(),
            axial_ratio: self.axial_ratio.to(),
        }
    }
}

impl To<wit::JointStrutResistance> for JointStrutResistance {
    fn to(self) -> wit::JointStrutResistance {
        wit::JointStrutResistance {
            greatest_axial_ratio: self.greatest_axial_ratio.to(),
            effective_width: self.effective_width.to(),
            capacity: self.capacity.to(),
        }
    }
}

impl To<JointStrutResistance> for wit::JointStrutResistance {
    fn to(self) -> JointStrutResistance {
        JointStrutResistance {
            greatest_axial_ratio: self.greatest_axial_ratio.to(),
            effective_width: self.effective_width.to(),
            capacity: self.capacity.to(),
        }
    }
}

impl To<wit::KnowledgeLevel> for KnowledgeLevel {
    fn to(self) -> wit::KnowledgeLevel {
        match self {
            KnowledgeLevel::Lc1 => wit::KnowledgeLevel::Lc1,
            KnowledgeLevel::Lc2 => wit::KnowledgeLevel::Lc2,
            KnowledgeLevel::Lc3 => wit::KnowledgeLevel::Lc3,
        }
    }
}

impl To<KnowledgeLevel> for wit::KnowledgeLevel {
    fn to(self) -> KnowledgeLevel {
        match self {
            wit::KnowledgeLevel::Lc1 => KnowledgeLevel::Lc1,
            wit::KnowledgeLevel::Lc2 => KnowledgeLevel::Lc2,
            wit::KnowledgeLevel::Lc3 => KnowledgeLevel::Lc3,
        }
    }
}

impl To<wit::LimitStateSpectra> for LimitStateSpectra {
    fn to(self) -> wit::LimitStateSpectra {
        wit::LimitStateSpectra {
            kinds: self.kinds.to(),
            behaviour: self.behaviour.to(),
            damping_ratio: self.damping_ratio.to(),
        }
    }
}

impl To<LimitStateSpectra> for wit::LimitStateSpectra {
    fn to(self) -> LimitStateSpectra {
        LimitStateSpectra {
            kinds: self.kinds.to(),
            behaviour: self.behaviour.to(),
            damping_ratio: self.damping_ratio.to(),
        }
    }
}

impl To<wit::MasonryBearing> for MasonryBearing {
    fn to(self) -> wit::MasonryBearing {
        wit::MasonryBearing {
            wall_length: self.wall_length.to(),
            wall_height: self.wall_height.to(),
            thickness: self.thickness.to(),
            width: self.width.to(),
            depth: self.depth.to(),
            edge_distance: self.edge_distance.to(),
        }
    }
}

impl To<MasonryBearing> for wit::MasonryBearing {
    fn to(self) -> MasonryBearing {
        MasonryBearing {
            wall_length: self.wall_length.to(),
            wall_height: self.wall_height.to(),
            thickness: self.thickness.to(),
            width: self.width.to(),
            depth: self.depth.to(),
            edge_distance: self.edge_distance.to(),
        }
    }
}

impl To<wit::MasonryBearingEnhancement> for MasonryBearingEnhancement {
    fn to(self) -> wit::MasonryBearingEnhancement {
        wit::MasonryBearingEnhancement {
            spread_area: self.spread_area.to(),
            factor: self.factor.to(),
        }
    }
}

impl To<MasonryBearingEnhancement> for wit::MasonryBearingEnhancement {
    fn to(self) -> MasonryBearingEnhancement {
        MasonryBearingEnhancement {
            spread_area: self.spread_area.to(),
            factor: self.factor.to(),
        }
    }
}

impl To<wit::MasonryBehaviour> for MasonryBehaviour {
    fn to(self) -> wit::MasonryBehaviour {
        wit::MasonryBehaviour {
            systems: self.systems.to(),
            existing: self.existing.to(),
            capacity_design: self.capacity_design.to(),
            regular_plan: self.regular_plan.to(),
            q0: self.q0.to(),
            overstrength_ratio: self.overstrength_ratio.to(),
        }
    }
}

impl To<MasonryBehaviour> for wit::MasonryBehaviour {
    fn to(self) -> MasonryBehaviour {
        MasonryBehaviour {
            systems: self.systems.to(),
            existing: self.existing.to(),
            capacity_design: self.capacity_design.to(),
            regular_plan: self.regular_plan.to(),
            q0: self.q0.to(),
            overstrength_ratio: self.overstrength_ratio.to(),
        }
    }
}

impl To<wit::MasonryBeside> for MasonryBeside {
    fn to(self) -> wit::MasonryBeside {
        wit::MasonryBeside {
            existing: self.existing.to(),
            above: self.above.to(),
            behaviour: self.behaviour.to(),
        }
    }
}

impl To<MasonryBeside> for wit::MasonryBeside {
    fn to(self) -> MasonryBeside {
        MasonryBeside {
            existing: self.existing.to(),
            above: self.above.to(),
            behaviour: self.behaviour.to(),
        }
    }
}

impl To<wit::MasonryChord> for MasonryChord {
    fn to(self) -> wit::MasonryChord {
        wit::MasonryChord {
            masonry: self.masonry.to(),
            hollow_blocks: self.hollow_blocks.to(),
            reinforced: self.reinforced.to(),
            stress_ratio: self.stress_ratio.to(),
            mechanism: self.mechanism.to(),
            spandrel: self.spandrel.to(),
            tied: self.tied.to(),
        }
    }
}

impl To<MasonryChord> for wit::MasonryChord {
    fn to(self) -> MasonryChord {
        MasonryChord {
            masonry: self.masonry.to(),
            hollow_blocks: self.hollow_blocks.to(),
            reinforced: self.reinforced.to(),
            stress_ratio: self.stress_ratio.to(),
            mechanism: self.mechanism.to(),
            spandrel: self.spandrel.to(),
            tied: self.tied.to(),
        }
    }
}

impl To<wit::MasonryCondition> for MasonryCondition {
    fn to(self) -> wit::MasonryCondition {
        wit::MasonryCondition {
            masonry: self.masonry.to(),
            thickness: self.thickness.to(),
            good_mortar: self.good_mortar.to(),
            mortar_strength: self.mortar_strength.to(),
            courses: self.courses.to(),
            connected: self.connected.to(),
            tied: self.tied.to(),
            works: self.works.to(),
        }
    }
}

impl To<MasonryCondition> for wit::MasonryCondition {
    fn to(self) -> MasonryCondition {
        MasonryCondition {
            masonry: self.masonry.to(),
            thickness: self.thickness.to(),
            good_mortar: self.good_mortar.to(),
            mortar_strength: self.mortar_strength.to(),
            courses: self.courses.to(),
            connected: self.connected.to(),
            tied: self.tied.to(),
            works: self.works.to(),
        }
    }
}

impl To<wit::MasonryCurve> for MasonryCurve {
    fn to(self) -> wit::MasonryCurve {
        wit::MasonryCurve {
            existing: self.existing.to(),
            limit_state: self.limit_state.to(),
            infill: self.infill.to(),
            reinforced: self.reinforced.to(),
            ultimate: self.ultimate.to(),
            elastic: self.elastic.to(),
            greatest: self.greatest.to(),
            piers: self.piers.to(),
        }
    }
}

impl To<MasonryCurve> for wit::MasonryCurve {
    fn to(self) -> MasonryCurve {
        MasonryCurve {
            existing: self.existing.to(),
            limit_state: self.limit_state.to(),
            infill: self.infill.to(),
            reinforced: self.reinforced.to(),
            ultimate: self.ultimate.to(),
            elastic: self.elastic.to(),
            greatest: self.greatest.to(),
            piers: self.piers.to(),
        }
    }
}

impl To<wit::MasonryCurveLimit> for MasonryCurveLimit {
    fn to(self) -> wit::MasonryCurveLimit {
        wit::MasonryCurveLimit {
            displacement: self.displacement.to(),
            reduction: self.reduction.to(),
            drift: self.drift.to(),
        }
    }
}

impl To<MasonryCurveLimit> for wit::MasonryCurveLimit {
    fn to(self) -> MasonryCurveLimit {
        MasonryCurveLimit {
            displacement: self.displacement.to(),
            reduction: self.reduction.to(),
            drift: self.drift.to(),
        }
    }
}

impl To<wit::MasonryCurveRule> for MasonryCurveRule {
    fn to(self) -> wit::MasonryCurveRule {
        wit::MasonryCurveRule {
            bilinear: self.bilinear.to(),
            piers_share: self.piers_share.to(),
        }
    }
}

impl To<MasonryCurveRule> for wit::MasonryCurveRule {
    fn to(self) -> MasonryCurveRule {
        MasonryCurveRule {
            bilinear: self.bilinear.to(),
            piers_share: self.piers_share.to(),
        }
    }
}

impl To<wit::MasonryDiagonal> for MasonryDiagonal {
    fn to(self) -> wit::MasonryDiagonal {
        wit::MasonryDiagonal {
            shear_strength: self.shear_strength.to(),
            length: self.length.to(),
            thickness: self.thickness.to(),
            height: self.height.to(),
            normal_stress: self.normal_stress.to(),
        }
    }
}

impl To<MasonryDiagonal> for wit::MasonryDiagonal {
    fn to(self) -> MasonryDiagonal {
        MasonryDiagonal {
            shear_strength: self.shear_strength.to(),
            length: self.length.to(),
            thickness: self.thickness.to(),
            height: self.height.to(),
            normal_stress: self.normal_stress.to(),
        }
    }
}

impl To<wit::MasonryEccentricities> for MasonryEccentricities {
    fn to(self) -> wit::MasonryEccentricities {
        wit::MasonryEccentricities {
            end: self.end.to(),
            middle: self.middle.to(),
            design: self.design.to(),
        }
    }
}

impl To<MasonryEccentricities> for wit::MasonryEccentricities {
    fn to(self) -> MasonryEccentricities {
        MasonryEccentricities {
            end: self.end.to(),
            middle: self.middle.to(),
            design: self.design.to(),
        }
    }
}

impl To<wit::MasonryImprovement> for MasonryImprovement {
    fn to(self) -> wit::MasonryImprovement {
        wit::MasonryImprovement {
            compression: self.compression.to(),
            diagonal_shear: self.diagonal_shear.to(),
            sliding_shear: self.sliding_shear.to(),
            moduli: self.moduli.to(),
            to_confirm: self.to_confirm.to(),
        }
    }
}

impl To<MasonryImprovement> for wit::MasonryImprovement {
    fn to(self) -> MasonryImprovement {
        MasonryImprovement {
            compression: self.compression.to(),
            diagonal_shear: self.diagonal_shear.to(),
            sliding_shear: self.sliding_shear.to(),
            moduli: self.moduli.to(),
            to_confirm: self.to_confirm.to(),
        }
    }
}

impl To<wit::MasonryInterlocking> for MasonryInterlocking {
    fn to(self) -> wit::MasonryInterlocking {
        wit::MasonryInterlocking {
            masonry: self.masonry.to(),
            block_strength: self.block_strength.to(),
            shear_strength: self.shear_strength.to(),
            ratio: self.ratio.to(),
            pier_stress: self.pier_stress.to(),
        }
    }
}

impl To<MasonryInterlocking> for wit::MasonryInterlocking {
    fn to(self) -> MasonryInterlocking {
        MasonryInterlocking {
            masonry: self.masonry.to(),
            block_strength: self.block_strength.to(),
            shear_strength: self.shear_strength.to(),
            ratio: self.ratio.to(),
            pier_stress: self.pier_stress.to(),
        }
    }
}

impl To<wit::MasonryLintel> for MasonryLintel {
    fn to(self) -> wit::MasonryLintel {
        match self {
            MasonryLintel::ConcreteOrSteel => wit::MasonryLintel::ConcreteOrSteel,
            MasonryLintel::Timber => wit::MasonryLintel::Timber,
            MasonryLintel::Arch => wit::MasonryLintel::Arch,
        }
    }
}

impl To<MasonryLintel> for wit::MasonryLintel {
    fn to(self) -> MasonryLintel {
        match self {
            wit::MasonryLintel::ConcreteOrSteel => MasonryLintel::ConcreteOrSteel,
            wit::MasonryLintel::Timber => MasonryLintel::Timber,
            wit::MasonryLintel::Arch => MasonryLintel::Arch,
        }
    }
}

impl To<wit::MasonryMechanism> for MasonryMechanism {
    fn to(self) -> wit::MasonryMechanism {
        match self {
            MasonryMechanism::Bending => wit::MasonryMechanism::Bending,
            MasonryMechanism::Sliding => wit::MasonryMechanism::Sliding,
            MasonryMechanism::DiagonalCracking => wit::MasonryMechanism::DiagonalCracking,
        }
    }
}

impl To<MasonryMechanism> for wit::MasonryMechanism {
    fn to(self) -> MasonryMechanism {
        match self {
            wit::MasonryMechanism::Bending => MasonryMechanism::Bending,
            wit::MasonryMechanism::Sliding => MasonryMechanism::Sliding,
            wit::MasonryMechanism::DiagonalCracking => MasonryMechanism::DiagonalCracking,
        }
    }
}

impl To<wit::MasonryReference> for MasonryReference {
    fn to(self) -> wit::MasonryReference {
        wit::MasonryReference {
            compression: self.compression.to(),
            diagonal_shear: self.diagonal_shear.to(),
            sliding_shear: self.sliding_shear.to(),
            elastic_modulus: self.elastic_modulus.to(),
            shear_modulus: self.shear_modulus.to(),
            unit_weight: self.unit_weight.to(),
        }
    }
}

impl To<MasonryReference> for wit::MasonryReference {
    fn to(self) -> MasonryReference {
        MasonryReference {
            compression: self.compression.to(),
            diagonal_shear: self.diagonal_shear.to(),
            sliding_shear: self.sliding_shear.to(),
            elastic_modulus: self.elastic_modulus.to(),
            shear_modulus: self.shear_modulus.to(),
            unit_weight: self.unit_weight.to(),
        }
    }
}

impl To<wit::MasonryReinforcedSection> for MasonryReinforcedSection {
    fn to(self) -> wit::MasonryReinforcedSection {
        wit::MasonryReinforcedSection {
            block_depth: self.block_depth.to(),
            masonry_strain: self.masonry_strain.to(),
            steel_strain: self.steel_strain.to(),
            steel_factor: self.steel_factor.to(),
        }
    }
}

impl To<MasonryReinforcedSection> for wit::MasonryReinforcedSection {
    fn to(self) -> MasonryReinforcedSection {
        MasonryReinforcedSection {
            block_depth: self.block_depth.to(),
            masonry_strain: self.masonry_strain.to(),
            steel_strain: self.steel_strain.to(),
            steel_factor: self.steel_factor.to(),
        }
    }
}

impl To<wit::MasonryReinforcedShear> for MasonryReinforcedShear {
    fn to(self) -> wit::MasonryReinforcedShear {
        wit::MasonryReinforcedShear {
            depth: self.depth.to(),
            thickness: self.thickness.to(),
            shear_strength: self.shear_strength.to(),
            compression_strength: self.compression_strength.to(),
            steel_area: self.steel_area.to(),
            spacing: self.spacing.to(),
            steel_strength: self.steel_strength.to(),
        }
    }
}

impl To<MasonryReinforcedShear> for wit::MasonryReinforcedShear {
    fn to(self) -> MasonryReinforcedShear {
        MasonryReinforcedShear {
            depth: self.depth.to(),
            thickness: self.thickness.to(),
            shear_strength: self.shear_strength.to(),
            compression_strength: self.compression_strength.to(),
            steel_area: self.steel_area.to(),
            spacing: self.spacing.to(),
            steel_strength: self.steel_strength.to(),
        }
    }
}

impl To<wit::MasonryResidual> for MasonryResidual {
    fn to(self) -> wit::MasonryResidual {
        wit::MasonryResidual {
            share: self.share.to(),
            rotation: self.rotation.to(),
        }
    }
}

impl To<MasonryResidual> for wit::MasonryResidual {
    fn to(self) -> MasonryResidual {
        MasonryResidual {
            share: self.share.to(),
            rotation: self.rotation.to(),
        }
    }
}

impl To<wit::MasonryShear> for MasonryShear {
    fn to(self) -> wit::MasonryShear {
        wit::MasonryShear {
            mean: self.mean.to(),
            shear_strength: self.shear_strength.to(),
            compression_strength: self.compression_strength.to(),
            block_strength: self.block_strength.to(),
            axial_compression: self.axial_compression.to(),
            area: self.area.to(),
        }
    }
}

impl To<MasonryShear> for wit::MasonryShear {
    fn to(self) -> MasonryShear {
        MasonryShear {
            mean: self.mean.to(),
            shear_strength: self.shear_strength.to(),
            compression_strength: self.compression_strength.to(),
            block_strength: self.block_strength.to(),
            axial_compression: self.axial_compression.to(),
            area: self.area.to(),
        }
    }
}

impl To<wit::MasonryStepped> for MasonryStepped {
    fn to(self) -> wit::MasonryStepped {
        wit::MasonryStepped {
            panel: self.panel.to(),
            block_strength: self.block_strength.to(),
            ratio: self.ratio.to(),
        }
    }
}

impl To<MasonryStepped> for wit::MasonryStepped {
    fn to(self) -> MasonryStepped {
        MasonryStepped {
            panel: self.panel.to(),
            block_strength: self.block_strength.to(),
            ratio: self.ratio.to(),
        }
    }
}

impl To<wit::MasonrySystem> for MasonrySystem {
    fn to(self) -> wit::MasonrySystem {
        match self {
            MasonrySystem::Ordinary => wit::MasonrySystem::Ordinary,
            MasonrySystem::Reinforced => wit::MasonrySystem::Reinforced,
            MasonrySystem::Confined => wit::MasonrySystem::Confined,
            MasonrySystem::Existing => wit::MasonrySystem::Existing,
        }
    }
}

impl To<MasonrySystem> for wit::MasonrySystem {
    fn to(self) -> MasonrySystem {
        match self {
            wit::MasonrySystem::Ordinary => MasonrySystem::Ordinary,
            wit::MasonrySystem::Reinforced => MasonrySystem::Reinforced,
            wit::MasonrySystem::Confined => MasonrySystem::Confined,
            wit::MasonrySystem::Existing => MasonrySystem::Existing,
        }
    }
}

impl To<wit::MasonryTension> for MasonryTension {
    fn to(self) -> wit::MasonryTension {
        wit::MasonryTension {
            strength: self.strength.to(),
            brittle: self.brittle.to(),
        }
    }
}

impl To<MasonryTension> for wit::MasonryTension {
    fn to(self) -> MasonryTension {
        MasonryTension {
            strength: self.strength.to(),
            brittle: self.brittle.to(),
        }
    }
}

impl To<wit::MasonryWallBars> for MasonryWallBars {
    fn to(self) -> wit::MasonryWallBars {
        wit::MasonryWallBars {
            length: self.length.to(),
            thickness: self.thickness.to(),
            edge_area: self.edge_area.to(),
            edge_distance: self.edge_distance.to(),
            shear_area: self.shear_area.to(),
            shear_spacing: self.shear_spacing.to(),
        }
    }
}

impl To<MasonryWallBars> for wit::MasonryWallBars {
    fn to(self) -> MasonryWallBars {
        MasonryWallBars {
            length: self.length.to(),
            thickness: self.thickness.to(),
            edge_area: self.edge_area.to(),
            edge_distance: self.edge_distance.to(),
            shear_area: self.shear_area.to(),
            shear_spacing: self.shear_spacing.to(),
        }
    }
}

impl To<wit::MasonryWallLimits> for MasonryWallLimits {
    fn to(self) -> wit::MasonryWallLimits {
        wit::MasonryWallLimits {
            slenderness: self.slenderness.to(),
            eccentricity: self.eccentricity.to(),
        }
    }
}

impl To<MasonryWallLimits> for wit::MasonryWallLimits {
    fn to(self) -> MasonryWallLimits {
        MasonryWallLimits {
            slenderness: self.slenderness.to(),
            eccentricity: self.eccentricity.to(),
        }
    }
}

impl To<wit::MasonryWork> for MasonryWork {
    fn to(self) -> wit::MasonryWork {
        wit::MasonryWork {
            kind: self.kind.to(),
            both_faces: self.both_faces.to(),
            coefficient: self.coefficient.to(),
        }
    }
}

impl To<MasonryWork> for wit::MasonryWork {
    fn to(self) -> MasonryWork {
        MasonryWork {
            kind: self.kind.to(),
            both_faces: self.both_faces.to(),
            coefficient: self.coefficient.to(),
        }
    }
}

impl To<wit::MasonryWorkKind> for MasonryWorkKind {
    fn to(self) -> wit::MasonryWorkKind {
        match self {
            MasonryWorkKind::Injections => wit::MasonryWorkKind::Injections,
            MasonryWorkKind::ReinforcedPlaster => wit::MasonryWorkKind::ReinforcedPlaster,
            MasonryWorkKind::ReinforcedRepointing => wit::MasonryWorkKind::ReinforcedRepointing,
            MasonryWorkKind::ShearConnectors => wit::MasonryWorkKind::ShearConnectors,
            MasonryWorkKind::TensionBars => wit::MasonryWorkKind::TensionBars,
        }
    }
}

impl To<MasonryWorkKind> for wit::MasonryWorkKind {
    fn to(self) -> MasonryWorkKind {
        match self {
            wit::MasonryWorkKind::Injections => MasonryWorkKind::Injections,
            wit::MasonryWorkKind::ReinforcedPlaster => MasonryWorkKind::ReinforcedPlaster,
            wit::MasonryWorkKind::ReinforcedRepointing => MasonryWorkKind::ReinforcedRepointing,
            wit::MasonryWorkKind::ShearConnectors => MasonryWorkKind::ShearConnectors,
            wit::MasonryWorkKind::TensionBars => MasonryWorkKind::TensionBars,
        }
    }
}

impl To<wit::MaterialClass> for MaterialClass {
    fn to(self) -> wit::MaterialClass {
        wit::MaterialClass {
            name: self.name.to(),
            elastic_modulus: self.elastic_modulus.to(),
            poisson: self.poisson.to(),
            density: self.density.to(),
            thermal_expansion: self.thermal_expansion.to(),
            strength: self.strength.to(),
        }
    }
}

impl To<MaterialClass> for wit::MaterialClass {
    fn to(self) -> MaterialClass {
        MaterialClass {
            name: self.name.to(),
            elastic_modulus: self.elastic_modulus.to(),
            poisson: self.poisson.to(),
            density: self.density.to(),
            thermal_expansion: self.thermal_expansion.to(),
            strength: self.strength.to(),
        }
    }
}

impl To<wit::ModalMass> for ModalMass {
    fn to(self) -> wit::ModalMass {
        wit::ModalMass {
            total: self.total.to(),
            mode: self.mode.to(),
        }
    }
}

impl To<ModalMass> for wit::ModalMass {
    fn to(self) -> ModalMass {
        ModalMass {
            total: self.total.to(),
            mode: self.mode.to(),
        }
    }
}

impl To<wit::NormDescriptor> for NormDescriptor {
    fn to(self) -> wit::NormDescriptor {
        wit::NormDescriptor {
            id: self.id.to(),
            name: self.name.to(),
            country: self.country.to(),
            version: self.version.to(),
            api_version: self.api_version.to(),
        }
    }
}

impl To<NormDescriptor> for wit::NormDescriptor {
    fn to(self) -> NormDescriptor {
        NormDescriptor {
            id: self.id.to(),
            name: self.name.to(),
            country: self.country.to(),
            version: self.version.to(),
            api_version: self.api_version.to(),
        }
    }
}

impl To<wit::OverstrengthChoice> for OverstrengthChoice {
    fn to(self) -> wit::OverstrengthChoice {
        wit::OverstrengthChoice {
            clause: self.clause.to(),
            class: self.class.to(),
        }
    }
}

impl To<OverstrengthChoice> for wit::OverstrengthChoice {
    fn to(self) -> OverstrengthChoice {
        OverstrengthChoice {
            clause: self.clause.to(),
            class: self.class.to(),
        }
    }
}

impl To<wit::PendulumLimits> for PendulumLimits {
    fn to(self) -> wit::PendulumLimits {
        wit::PendulumLimits {
            slenderness: self.slenderness.to(),
            second_order: self.second_order.to(),
        }
    }
}

impl To<PendulumLimits> for wit::PendulumLimits {
    fn to(self) -> PendulumLimits {
        PendulumLimits {
            slenderness: self.slenderness.to(),
            second_order: self.second_order.to(),
        }
    }
}

impl To<wit::PendulumShape> for PendulumShape {
    fn to(self) -> wit::PendulumShape {
        wit::PendulumShape {
            top_mass: self.top_mass.to(),
            feet_alone: self.feet_alone.to(),
            storeys: self.storeys.to(),
            columns: self.columns.to(),
            columns_in_plane: self.columns_in_plane.to(),
            tied: self.tied.to(),
            axial_ratio: self.axial_ratio.to(),
        }
    }
}

impl To<PendulumShape> for wit::PendulumShape {
    fn to(self) -> PendulumShape {
        PendulumShape {
            top_mass: self.top_mass.to(),
            feet_alone: self.feet_alone.to(),
            storeys: self.storeys.to(),
            columns: self.columns.to(),
            columns_in_plane: self.columns_in_plane.to(),
            tied: self.tied.to(),
            axial_ratio: self.axial_ratio.to(),
        }
    }
}

impl To<wit::PileCorrelationFactors> for PileCorrelationFactors {
    fn to(self) -> wit::PileCorrelationFactors {
        wit::PileCorrelationFactors {
            mean: self.mean.to(),
            least: self.least.to(),
        }
    }
}

impl To<PileCorrelationFactors> for wit::PileCorrelationFactors {
    fn to(self) -> PileCorrelationFactors {
        PileCorrelationFactors {
            mean: self.mean.to(),
            least: self.least.to(),
        }
    }
}

impl To<wit::PileFactorSet> for PileFactorSet {
    fn to(self) -> wit::PileFactorSet {
        wit::PileFactorSet {
            calculated: self.calculated.to(),
            total_in_compression: self.total_in_compression.to(),
        }
    }
}

impl To<PileFactorSet> for wit::PileFactorSet {
    fn to(self) -> PileFactorSet {
        PileFactorSet {
            calculated: self.calculated.to(),
            total_in_compression: self.total_in_compression.to(),
        }
    }
}

impl To<wit::PilePressure> for PilePressure {
    fn to(self) -> wit::PilePressure {
        wit::PilePressure {
            strength_factor: self.strength_factor.to(),
            unloaded_diameters: self.unloaded_diameters.to(),
        }
    }
}

impl To<PilePressure> for wit::PilePressure {
    fn to(self) -> PilePressure {
        PilePressure {
            strength_factor: self.strength_factor.to(),
            unloaded_diameters: self.unloaded_diameters.to(),
        }
    }
}

impl To<wit::PileResistanceFactors> for PileResistanceFactors {
    fn to(self) -> wit::PileResistanceFactors {
        wit::PileResistanceFactors {
            base: self.base.to(),
            shaft_in_compression: self.shaft_in_compression.to(),
            shaft_in_tension: self.shaft_in_tension.to(),
        }
    }
}

impl To<PileResistanceFactors> for wit::PileResistanceFactors {
    fn to(self) -> PileResistanceFactors {
        PileResistanceFactors {
            base: self.base.to(),
            shaft_in_compression: self.shaft_in_compression.to(),
            shaft_in_tension: self.shaft_in_tension.to(),
        }
    }
}

impl To<wit::PrincipalForces> for PrincipalForces {
    fn to(self) -> wit::PrincipalForces {
        match self {
            PrincipalForces::FundamentalMode => wit::PrincipalForces::FundamentalMode,
            PrincipalForces::StoreyForces => wit::PrincipalForces::StoreyForces,
            PrincipalForces::StaticForces => wit::PrincipalForces::StaticForces,
        }
    }
}

impl To<PrincipalForces> for wit::PrincipalForces {
    fn to(self) -> PrincipalForces {
        match self {
            wit::PrincipalForces::FundamentalMode => PrincipalForces::FundamentalMode,
            wit::PrincipalForces::StoreyForces => PrincipalForces::StoreyForces,
            wit::PrincipalForces::StaticForces => PrincipalForces::StaticForces,
        }
    }
}

impl To<wit::PsiFactors> for PsiFactors {
    fn to(self) -> wit::PsiFactors {
        wit::PsiFactors {
            psi0: self.psi0.to(),
            psi1: self.psi1.to(),
            psi2: self.psi2.to(),
        }
    }
}

impl To<PsiFactors> for wit::PsiFactors {
    fn to(self) -> PsiFactors {
        PsiFactors {
            psi0: self.psi0.to(),
            psi1: self.psi1.to(),
            psi2: self.psi2.to(),
        }
    }
}

impl To<wit::PushoverBuilding> for PushoverBuilding {
    fn to(self) -> wit::PushoverBuilding {
        match self {
            PushoverBuilding::NewMasonry => wit::PushoverBuilding::NewMasonry,
            PushoverBuilding::ExistingMasonry => wit::PushoverBuilding::ExistingMasonry,
            PushoverBuilding::Other => wit::PushoverBuilding::Other,
        }
    }
}

impl To<PushoverBuilding> for wit::PushoverBuilding {
    fn to(self) -> PushoverBuilding {
        match self {
            wit::PushoverBuilding::NewMasonry => PushoverBuilding::NewMasonry,
            wit::PushoverBuilding::ExistingMasonry => PushoverBuilding::ExistingMasonry,
            wit::PushoverBuilding::Other => PushoverBuilding::Other,
        }
    }
}

impl To<wit::PushoverMode> for PushoverMode {
    fn to(self) -> wit::PushoverMode {
        wit::PushoverMode {
            building: self.building.to(),
            mass: self.mass.to(),
            period: self.period.to(),
            corner_period: self.corner_period.to(),
        }
    }
}

impl To<PushoverMode> for wit::PushoverMode {
    fn to(self) -> PushoverMode {
        PushoverMode {
            building: self.building.to(),
            mass: self.mass.to(),
            period: self.period.to(),
            corner_period: self.corner_period.to(),
        }
    }
}

impl To<wit::RcAnchorage> for RcAnchorage {
    fn to(self) -> wit::RcAnchorage {
        wit::RcAnchorage {
            bond_stress: self.bond_stress.to(),
            basic: self.basic.to(),
            straight: self.straight.to(),
            bent: self.bent.to(),
            bend_end: self.bend_end.to(),
            lap: self.lap.to(),
        }
    }
}

impl To<RcAnchorage> for wit::RcAnchorage {
    fn to(self) -> RcAnchorage {
        RcAnchorage {
            bond_stress: self.bond_stress.to(),
            basic: self.basic.to(),
            straight: self.straight.to(),
            bent: self.bent.to(),
            bend_end: self.bend_end.to(),
            lap: self.lap.to(),
        }
    }
}

impl To<wit::RcAnchoredBar> for RcAnchoredBar {
    fn to(self) -> wit::RcAnchoredBar {
        wit::RcAnchoredBar {
            diameter: self.diameter.to(),
            well_bonded: self.well_bonded.to(),
            concrete_mean_tensile_strength: self.concrete_mean_tensile_strength.to(),
            concrete_safety_factor: self.concrete_safety_factor.to(),
            steel_design_strength: self.steel_design_strength.to(),
        }
    }
}

impl To<RcAnchoredBar> for wit::RcAnchoredBar {
    fn to(self) -> RcAnchoredBar {
        RcAnchoredBar {
            diameter: self.diameter.to(),
            well_bonded: self.well_bonded.to(),
            concrete_mean_tensile_strength: self.concrete_mean_tensile_strength.to(),
            concrete_safety_factor: self.concrete_safety_factor.to(),
            steel_design_strength: self.steel_design_strength.to(),
        }
    }
}

impl To<wit::RcBarPlace> for RcBarPlace {
    fn to(self) -> wit::RcBarPlace {
        wit::RcBarPlace {
            height: self.height.to(),
            from_top: self.from_top.to(),
            slope: self.slope.to(),
        }
    }
}

impl To<RcBarPlace> for wit::RcBarPlace {
    fn to(self) -> RcBarPlace {
        RcBarPlace {
            height: self.height.to(),
            from_top: self.from_top.to(),
            slope: self.slope.to(),
        }
    }
}

impl To<wit::RcBars> for RcBars {
    fn to(self) -> wit::RcBars {
        wit::RcBars {
            count: self.count.to(),
            diameter: self.diameter.to(),
        }
    }
}

impl To<RcBars> for wit::RcBars {
    fn to(self) -> RcBars {
        RcBars {
            count: self.count.to(),
            diameter: self.diameter.to(),
        }
    }
}

impl To<wit::RcBeamDetailingInput> for RcBeamDetailingInput {
    fn to(self) -> wit::RcBeamDetailingInput {
        wit::RcBeamDetailingInput {
            width: self.width.to(),
            height: self.height.to(),
            tension_width: self.tension_width.to(),
            effective_depth: self.effective_depth.to(),
            concrete_area: self.concrete_area.to(),
            concrete_tensile_strength: self.concrete_tensile_strength.to(),
            steel_yield_strength: self.steel_yield_strength.to(),
            top: self.top.to(),
            bottom: self.bottom.to(),
            top_in_tension: self.top_in_tension.to(),
            compression_bars_counted: self.compression_bars_counted.to(),
            stirrups: self.stirrups.to(),
            seismic: self.seismic.to(),
            steel_design_strength: self.steel_design_strength.to(),
            flat: self.flat.to(),
            joint: self.joint.to(),
            first_stirrup: self.first_stirrup.to(),
        }
    }
}

impl To<RcBeamDetailingInput> for wit::RcBeamDetailingInput {
    fn to(self) -> RcBeamDetailingInput {
        RcBeamDetailingInput {
            width: self.width.to(),
            height: self.height.to(),
            tension_width: self.tension_width.to(),
            effective_depth: self.effective_depth.to(),
            concrete_area: self.concrete_area.to(),
            concrete_tensile_strength: self.concrete_tensile_strength.to(),
            steel_yield_strength: self.steel_yield_strength.to(),
            top: self.top.to(),
            bottom: self.bottom.to(),
            top_in_tension: self.top_in_tension.to(),
            compression_bars_counted: self.compression_bars_counted.to(),
            stirrups: self.stirrups.to(),
            seismic: self.seismic.to(),
            steel_design_strength: self.steel_design_strength.to(),
            flat: self.flat.to(),
            joint: self.joint.to(),
            first_stirrup: self.first_stirrup.to(),
        }
    }
}

impl To<wit::RcBeamJoint> for RcBeamJoint {
    fn to(self) -> wit::RcBeamJoint {
        wit::RcBeamJoint {
            column_width: self.column_width.to(),
            column_depth: self.column_depth.to(),
            normalized_axial: self.normalized_axial.to(),
            interior: self.interior.to(),
        }
    }
}

impl To<RcBeamJoint> for wit::RcBeamJoint {
    fn to(self) -> RcBeamJoint {
        RcBeamJoint {
            column_width: self.column_width.to(),
            column_depth: self.column_depth.to(),
            normalized_axial: self.normalized_axial.to(),
            interior: self.interior.to(),
        }
    }
}

impl To<wit::RcBondType> for RcBondType {
    fn to(self) -> wit::RcBondType {
        match self {
            RcBondType::HighBond => wit::RcBondType::HighBond,
            RcBondType::Plain => wit::RcBondType::Plain,
        }
    }
}

impl To<RcBondType> for wit::RcBondType {
    fn to(self) -> RcBondType {
        match self {
            wit::RcBondType::HighBond => RcBondType::HighBond,
            wit::RcBondType::Plain => RcBondType::Plain,
        }
    }
}

impl To<wit::RcColumnDetailingInput> for RcColumnDetailingInput {
    fn to(self) -> wit::RcColumnDetailingInput {
        wit::RcColumnDetailingInput {
            least_side: self.least_side.to(),
            concrete_area: self.concrete_area.to(),
            axial_compression: self.axial_compression.to(),
            longitudinal_design_strength: self.longitudinal_design_strength.to(),
            stirrup_design_strength: self.stirrup_design_strength.to(),
            bars: self.bars.to(),
            bar_spacing: self.bar_spacing.to(),
            tied_bar_spacing: self.tied_bar_spacing.to(),
            confinement_ratio: self.confinement_ratio.to(),
            stirrups: self.stirrups.to(),
            seismic: self.seismic.to(),
            primary: self.primary.to(),
            base_zone: self.base_zone.to(),
        }
    }
}

impl To<RcColumnDetailingInput> for wit::RcColumnDetailingInput {
    fn to(self) -> RcColumnDetailingInput {
        RcColumnDetailingInput {
            least_side: self.least_side.to(),
            concrete_area: self.concrete_area.to(),
            axial_compression: self.axial_compression.to(),
            longitudinal_design_strength: self.longitudinal_design_strength.to(),
            stirrup_design_strength: self.stirrup_design_strength.to(),
            bars: self.bars.to(),
            bar_spacing: self.bar_spacing.to(),
            tied_bar_spacing: self.tied_bar_spacing.to(),
            confinement_ratio: self.confinement_ratio.to(),
            stirrups: self.stirrups.to(),
            seismic: self.seismic.to(),
            primary: self.primary.to(),
            base_zone: self.base_zone.to(),
        }
    }
}

impl To<wit::RcCrackCombination> for RcCrackCombination {
    fn to(self) -> wit::RcCrackCombination {
        match self {
            RcCrackCombination::Frequent => wit::RcCrackCombination::Frequent,
            RcCrackCombination::QuasiPermanent => wit::RcCrackCombination::QuasiPermanent,
        }
    }
}

impl To<RcCrackCombination> for wit::RcCrackCombination {
    fn to(self) -> RcCrackCombination {
        match self {
            wit::RcCrackCombination::Frequent => RcCrackCombination::Frequent,
            wit::RcCrackCombination::QuasiPermanent => RcCrackCombination::QuasiPermanent,
        }
    }
}

impl To<wit::RcCrackDemand> for RcCrackDemand {
    fn to(self) -> wit::RcCrackDemand {
        wit::RcCrackDemand {
            width: self.width.to(),
            concrete_tensile_stress: self.concrete_tensile_stress.to(),
            concrete_mean_tensile_strength: self.concrete_mean_tensile_strength.to(),
            environment: self.environment.to(),
            sensitivity: self.sensitivity.to(),
            combination: self.combination.to(),
        }
    }
}

impl To<RcCrackDemand> for wit::RcCrackDemand {
    fn to(self) -> RcCrackDemand {
        RcCrackDemand {
            width: self.width.to(),
            concrete_tensile_stress: self.concrete_tensile_stress.to(),
            concrete_mean_tensile_strength: self.concrete_mean_tensile_strength.to(),
            environment: self.environment.to(),
            sensitivity: self.sensitivity.to(),
            combination: self.combination.to(),
        }
    }
}

impl To<wit::RcCrackLimit> for RcCrackLimit {
    fn to(self) -> wit::RcCrackLimit {
        match self {
            RcCrackLimit::Width(value) => wit::RcCrackLimit::Width(value.to()),
            RcCrackLimit::Decompression => wit::RcCrackLimit::Decompression,
            RcCrackLimit::CrackFormation => wit::RcCrackLimit::CrackFormation,
        }
    }
}

impl To<RcCrackLimit> for wit::RcCrackLimit {
    fn to(self) -> RcCrackLimit {
        match self {
            wit::RcCrackLimit::Width(value) => RcCrackLimit::Width(value.to()),
            wit::RcCrackLimit::Decompression => RcCrackLimit::Decompression,
            wit::RcCrackLimit::CrackFormation => RcCrackLimit::CrackFormation,
        }
    }
}

impl To<wit::RcCrackVerdict> for RcCrackVerdict {
    fn to(self) -> wit::RcCrackVerdict {
        wit::RcCrackVerdict {
            limit: self.limit.to(),
            utilization: self.utilization.to(),
            satisfied: self.satisfied.to(),
        }
    }
}

impl To<RcCrackVerdict> for wit::RcCrackVerdict {
    fn to(self) -> RcCrackVerdict {
        RcCrackVerdict {
            limit: self.limit.to(),
            utilization: self.utilization.to(),
            satisfied: self.satisfied.to(),
        }
    }
}

impl To<wit::RcCrackWidth> for RcCrackWidth {
    fn to(self) -> wit::RcCrackWidth {
        wit::RcCrackWidth {
            maximum_spacing: self.maximum_spacing.to(),
            strain_difference: self.strain_difference.to(),
            width: self.width.to(),
        }
    }
}

impl To<RcCrackWidth> for wit::RcCrackWidth {
    fn to(self) -> RcCrackWidth {
        RcCrackWidth {
            maximum_spacing: self.maximum_spacing.to(),
            strain_difference: self.strain_difference.to(),
            width: self.width.to(),
        }
    }
}

impl To<wit::RcCrackedTie> for RcCrackedTie {
    fn to(self) -> wit::RcCrackedTie {
        wit::RcCrackedTie {
            cover: self.cover.to(),
            bar_diameter: self.bar_diameter.to(),
            effective_ratio: self.effective_ratio.to(),
            steel_stress: self.steel_stress.to(),
            steel_elastic_modulus: self.steel_elastic_modulus.to(),
            concrete_mean_tensile_strength: self.concrete_mean_tensile_strength.to(),
            modular_ratio: self.modular_ratio.to(),
            bond: self.bond.to(),
            distribution: self.distribution.to(),
        }
    }
}

impl To<RcCrackedTie> for wit::RcCrackedTie {
    fn to(self) -> RcCrackedTie {
        RcCrackedTie {
            cover: self.cover.to(),
            bar_diameter: self.bar_diameter.to(),
            effective_ratio: self.effective_ratio.to(),
            steel_stress: self.steel_stress.to(),
            steel_elastic_modulus: self.steel_elastic_modulus.to(),
            concrete_mean_tensile_strength: self.concrete_mean_tensile_strength.to(),
            modular_ratio: self.modular_ratio.to(),
            bond: self.bond.to(),
            distribution: self.distribution.to(),
        }
    }
}

impl To<wit::RcCyclicShear> for RcCyclicShear {
    fn to(self) -> wit::RcCyclicShear {
        wit::RcCyclicShear {
            height: self.height.to(),
            area: self.area.to(),
            neutral_axis_depth: self.neutral_axis_depth.to(),
            shear_span: self.shear_span.to(),
            longitudinal_ratio: self.longitudinal_ratio.to(),
            concrete_strength: self.concrete_strength.to(),
            axial_compression: self.axial_compression.to(),
            plastic_ductility: self.plastic_ductility.to(),
            transverse_capacity: self.transverse_capacity.to(),
            primary: self.primary.to(),
        }
    }
}

impl To<RcCyclicShear> for wit::RcCyclicShear {
    fn to(self) -> RcCyclicShear {
        RcCyclicShear {
            height: self.height.to(),
            area: self.area.to(),
            neutral_axis_depth: self.neutral_axis_depth.to(),
            shear_span: self.shear_span.to(),
            longitudinal_ratio: self.longitudinal_ratio.to(),
            concrete_strength: self.concrete_strength.to(),
            axial_compression: self.axial_compression.to(),
            plastic_ductility: self.plastic_ductility.to(),
            transverse_capacity: self.transverse_capacity.to(),
            primary: self.primary.to(),
        }
    }
}

impl To<wit::RcCyclicShearResistance> for RcCyclicShearResistance {
    fn to(self) -> wit::RcCyclicShearResistance {
        wit::RcCyclicShearResistance {
            axial: self.axial.to(),
            concrete: self.concrete.to(),
            ductility_factor: self.ductility_factor.to(),
            safety_factor: self.safety_factor.to(),
            capacity: self.capacity.to(),
            other_reading: self.other_reading.to(),
        }
    }
}

impl To<RcCyclicShearResistance> for wit::RcCyclicShearResistance {
    fn to(self) -> RcCyclicShearResistance {
        RcCyclicShearResistance {
            axial: self.axial.to(),
            concrete: self.concrete.to(),
            ductility_factor: self.ductility_factor.to(),
            safety_factor: self.safety_factor.to(),
            capacity: self.capacity.to(),
            other_reading: self.other_reading.to(),
        }
    }
}

impl To<wit::RcDetailCheck> for RcDetailCheck {
    fn to(self) -> wit::RcDetailCheck {
        wit::RcDetailCheck {
            rule: self.rule.to(),
            clause: self.clause.to(),
            provided: self.provided.to(),
            limit: self.limit.to(),
            utilization: self.utilization.to(),
            satisfied: self.satisfied.to(),
        }
    }
}

impl To<RcDetailCheck> for wit::RcDetailCheck {
    fn to(self) -> RcDetailCheck {
        RcDetailCheck {
            rule: self.rule.to(),
            clause: self.clause.to(),
            provided: self.provided.to(),
            limit: self.limit.to(),
            utilization: self.utilization.to(),
            satisfied: self.satisfied.to(),
        }
    }
}

impl To<wit::RcDetailRule> for RcDetailRule {
    fn to(self) -> wit::RcDetailRule {
        match self {
            RcDetailRule::BeamTensionMinimum => wit::RcDetailRule::BeamTensionMinimum,
            RcDetailRule::BeamTensionMaximum => wit::RcDetailRule::BeamTensionMaximum,
            RcDetailRule::BeamCompressionMaximum => wit::RcDetailRule::BeamCompressionMaximum,
            RcDetailRule::BeamStirrupArea => wit::RcDetailRule::BeamStirrupArea,
            RcDetailRule::BeamStirrupSpacing => wit::RcDetailRule::BeamStirrupSpacing,
            RcDetailRule::BeamCompressedBarTies => wit::RcDetailRule::BeamCompressedBarTies,
            RcDetailRule::ColumnBarDiameter => wit::RcDetailRule::ColumnBarDiameter,
            RcDetailRule::ColumnBarSpacing => wit::RcDetailRule::ColumnBarSpacing,
            RcDetailRule::ColumnMinimum => wit::RcDetailRule::ColumnMinimum,
            RcDetailRule::ColumnMaximum => wit::RcDetailRule::ColumnMaximum,
            RcDetailRule::ColumnStirrupSpacing => wit::RcDetailRule::ColumnStirrupSpacing,
            RcDetailRule::ColumnStirrupDiameter => wit::RcDetailRule::ColumnStirrupDiameter,
            RcDetailRule::SeismicBeamWidth => wit::RcDetailRule::SeismicBeamWidth,
            RcDetailRule::SeismicBeamWidthRatio => wit::RcDetailRule::SeismicBeamWidthRatio,
            RcDetailRule::SeismicBeamTopBars => wit::RcDetailRule::SeismicBeamTopBars,
            RcDetailRule::SeismicBeamBottomBars => wit::RcDetailRule::SeismicBeamBottomBars,
            RcDetailRule::SeismicBeamTensionMinimum => wit::RcDetailRule::SeismicBeamTensionMinimum,
            RcDetailRule::SeismicBeamTensionMaximum => wit::RcDetailRule::SeismicBeamTensionMaximum,
            RcDetailRule::SeismicBeamCompressionMinimum => wit::RcDetailRule::SeismicBeamCompressionMinimum,
            RcDetailRule::SeismicBeamStirrupSpacing => wit::RcDetailRule::SeismicBeamStirrupSpacing,
            RcDetailRule::SeismicBeamStirrupDiameter => wit::RcDetailRule::SeismicBeamStirrupDiameter,
            RcDetailRule::SeismicBeamFirstStirrup => wit::RcDetailRule::SeismicBeamFirstStirrup,
            RcDetailRule::SeismicFlatBeamWidth => wit::RcDetailRule::SeismicFlatBeamWidth,
            RcDetailRule::SeismicBeamJointBars => wit::RcDetailRule::SeismicBeamJointBars,
            RcDetailRule::SeismicColumnSide => wit::RcDetailRule::SeismicColumnSide,
            RcDetailRule::SeismicColumnBarSpacing => wit::RcDetailRule::SeismicColumnBarSpacing,
            RcDetailRule::SeismicColumnMinimum => wit::RcDetailRule::SeismicColumnMinimum,
            RcDetailRule::SeismicColumnMaximum => wit::RcDetailRule::SeismicColumnMaximum,
            RcDetailRule::SeismicColumnTiedBarSpacing => wit::RcDetailRule::SeismicColumnTiedBarSpacing,
            RcDetailRule::SeismicColumnStirrupDiameter => wit::RcDetailRule::SeismicColumnStirrupDiameter,
            RcDetailRule::SeismicColumnStirrupSpacing => wit::RcDetailRule::SeismicColumnStirrupSpacing,
            RcDetailRule::SeismicColumnConfinement => wit::RcDetailRule::SeismicColumnConfinement,
            RcDetailRule::SeismicColumnDuctility => wit::RcDetailRule::SeismicColumnDuctility,
            RcDetailRule::SeismicWallThickness => wit::RcDetailRule::SeismicWallThickness,
            RcDetailRule::SeismicWallVerticalMinimum => wit::RcDetailRule::SeismicWallVerticalMinimum,
            RcDetailRule::SeismicWallHorizontalMinimum => wit::RcDetailRule::SeismicWallHorizontalMinimum,
            RcDetailRule::SeismicWallBarDiameter => wit::RcDetailRule::SeismicWallBarDiameter,
            RcDetailRule::SeismicWallBarSpacing => wit::RcDetailRule::SeismicWallBarSpacing,
            RcDetailRule::SeismicWallFaces => wit::RcDetailRule::SeismicWallFaces,
            RcDetailRule::SeismicWallTies => wit::RcDetailRule::SeismicWallTies,
            RcDetailRule::SeismicWallDuctility => wit::RcDetailRule::SeismicWallDuctility,
            RcDetailRule::ConcreteJacketThickness => wit::RcDetailRule::ConcreteJacketThickness,
            RcDetailRule::MasonryHorizontalMinimum => wit::RcDetailRule::MasonryHorizontalMinimum,
            RcDetailRule::MasonryHorizontalMaximum => wit::RcDetailRule::MasonryHorizontalMaximum,
            RcDetailRule::MasonryHorizontalSpacing => wit::RcDetailRule::MasonryHorizontalSpacing,
            RcDetailRule::MasonryVerticalMinimum => wit::RcDetailRule::MasonryVerticalMinimum,
            RcDetailRule::MasonryVerticalMaximum => wit::RcDetailRule::MasonryVerticalMaximum,
            RcDetailRule::MasonryVerticalSpacing => wit::RcDetailRule::MasonryVerticalSpacing,
            RcDetailRule::MasonryEdgeBars => wit::RcDetailRule::MasonryEdgeBars,
        }
    }
}

impl To<RcDetailRule> for wit::RcDetailRule {
    fn to(self) -> RcDetailRule {
        match self {
            wit::RcDetailRule::BeamTensionMinimum => RcDetailRule::BeamTensionMinimum,
            wit::RcDetailRule::BeamTensionMaximum => RcDetailRule::BeamTensionMaximum,
            wit::RcDetailRule::BeamCompressionMaximum => RcDetailRule::BeamCompressionMaximum,
            wit::RcDetailRule::BeamStirrupArea => RcDetailRule::BeamStirrupArea,
            wit::RcDetailRule::BeamStirrupSpacing => RcDetailRule::BeamStirrupSpacing,
            wit::RcDetailRule::BeamCompressedBarTies => RcDetailRule::BeamCompressedBarTies,
            wit::RcDetailRule::ColumnBarDiameter => RcDetailRule::ColumnBarDiameter,
            wit::RcDetailRule::ColumnBarSpacing => RcDetailRule::ColumnBarSpacing,
            wit::RcDetailRule::ColumnMinimum => RcDetailRule::ColumnMinimum,
            wit::RcDetailRule::ColumnMaximum => RcDetailRule::ColumnMaximum,
            wit::RcDetailRule::ColumnStirrupSpacing => RcDetailRule::ColumnStirrupSpacing,
            wit::RcDetailRule::ColumnStirrupDiameter => RcDetailRule::ColumnStirrupDiameter,
            wit::RcDetailRule::SeismicBeamWidth => RcDetailRule::SeismicBeamWidth,
            wit::RcDetailRule::SeismicBeamWidthRatio => RcDetailRule::SeismicBeamWidthRatio,
            wit::RcDetailRule::SeismicBeamTopBars => RcDetailRule::SeismicBeamTopBars,
            wit::RcDetailRule::SeismicBeamBottomBars => RcDetailRule::SeismicBeamBottomBars,
            wit::RcDetailRule::SeismicBeamTensionMinimum => RcDetailRule::SeismicBeamTensionMinimum,
            wit::RcDetailRule::SeismicBeamTensionMaximum => RcDetailRule::SeismicBeamTensionMaximum,
            wit::RcDetailRule::SeismicBeamCompressionMinimum => RcDetailRule::SeismicBeamCompressionMinimum,
            wit::RcDetailRule::SeismicBeamStirrupSpacing => RcDetailRule::SeismicBeamStirrupSpacing,
            wit::RcDetailRule::SeismicBeamStirrupDiameter => RcDetailRule::SeismicBeamStirrupDiameter,
            wit::RcDetailRule::SeismicBeamFirstStirrup => RcDetailRule::SeismicBeamFirstStirrup,
            wit::RcDetailRule::SeismicFlatBeamWidth => RcDetailRule::SeismicFlatBeamWidth,
            wit::RcDetailRule::SeismicBeamJointBars => RcDetailRule::SeismicBeamJointBars,
            wit::RcDetailRule::SeismicColumnSide => RcDetailRule::SeismicColumnSide,
            wit::RcDetailRule::SeismicColumnBarSpacing => RcDetailRule::SeismicColumnBarSpacing,
            wit::RcDetailRule::SeismicColumnMinimum => RcDetailRule::SeismicColumnMinimum,
            wit::RcDetailRule::SeismicColumnMaximum => RcDetailRule::SeismicColumnMaximum,
            wit::RcDetailRule::SeismicColumnTiedBarSpacing => RcDetailRule::SeismicColumnTiedBarSpacing,
            wit::RcDetailRule::SeismicColumnStirrupDiameter => RcDetailRule::SeismicColumnStirrupDiameter,
            wit::RcDetailRule::SeismicColumnStirrupSpacing => RcDetailRule::SeismicColumnStirrupSpacing,
            wit::RcDetailRule::SeismicColumnConfinement => RcDetailRule::SeismicColumnConfinement,
            wit::RcDetailRule::SeismicColumnDuctility => RcDetailRule::SeismicColumnDuctility,
            wit::RcDetailRule::SeismicWallThickness => RcDetailRule::SeismicWallThickness,
            wit::RcDetailRule::SeismicWallVerticalMinimum => RcDetailRule::SeismicWallVerticalMinimum,
            wit::RcDetailRule::SeismicWallHorizontalMinimum => RcDetailRule::SeismicWallHorizontalMinimum,
            wit::RcDetailRule::SeismicWallBarDiameter => RcDetailRule::SeismicWallBarDiameter,
            wit::RcDetailRule::SeismicWallBarSpacing => RcDetailRule::SeismicWallBarSpacing,
            wit::RcDetailRule::SeismicWallFaces => RcDetailRule::SeismicWallFaces,
            wit::RcDetailRule::SeismicWallTies => RcDetailRule::SeismicWallTies,
            wit::RcDetailRule::SeismicWallDuctility => RcDetailRule::SeismicWallDuctility,
            wit::RcDetailRule::ConcreteJacketThickness => RcDetailRule::ConcreteJacketThickness,
            wit::RcDetailRule::MasonryHorizontalMinimum => RcDetailRule::MasonryHorizontalMinimum,
            wit::RcDetailRule::MasonryHorizontalMaximum => RcDetailRule::MasonryHorizontalMaximum,
            wit::RcDetailRule::MasonryHorizontalSpacing => RcDetailRule::MasonryHorizontalSpacing,
            wit::RcDetailRule::MasonryVerticalMinimum => RcDetailRule::MasonryVerticalMinimum,
            wit::RcDetailRule::MasonryVerticalMaximum => RcDetailRule::MasonryVerticalMaximum,
            wit::RcDetailRule::MasonryVerticalSpacing => RcDetailRule::MasonryVerticalSpacing,
            wit::RcDetailRule::MasonryEdgeBars => RcDetailRule::MasonryEdgeBars,
        }
    }
}

impl To<wit::RcExistingJoint> for RcExistingJoint {
    fn to(self) -> wit::RcExistingJoint {
        wit::RcExistingJoint {
            concrete_tensile_strength: self.concrete_tensile_strength.to(),
            concrete_strength: self.concrete_strength.to(),
            normalized_axial: self.normalized_axial.to(),
            normal_stress: self.normal_stress.to(),
        }
    }
}

impl To<RcExistingJoint> for wit::RcExistingJoint {
    fn to(self) -> RcExistingJoint {
        RcExistingJoint {
            concrete_tensile_strength: self.concrete_tensile_strength.to(),
            concrete_strength: self.concrete_strength.to(),
            normalized_axial: self.normalized_axial.to(),
            normal_stress: self.normal_stress.to(),
        }
    }
}

impl To<wit::RcOtherReading> for RcOtherReading {
    fn to(self) -> wit::RcOtherReading {
        wit::RcOtherReading {
            clause: self.clause.to(),
            capacity: self.capacity.to(),
        }
    }
}

impl To<RcOtherReading> for wit::RcOtherReading {
    fn to(self) -> RcOtherReading {
        RcOtherReading {
            clause: self.clause.to(),
            capacity: self.capacity.to(),
        }
    }
}

impl To<wit::RcPunchingBars> for RcPunchingBars {
    fn to(self) -> wit::RcPunchingBars {
        wit::RcPunchingBars {
            concrete_share: self.concrete_share.to(),
            row_factor: self.row_factor.to(),
            steel_strength: self.steel_strength.to(),
        }
    }
}

impl To<RcPunchingBars> for wit::RcPunchingBars {
    fn to(self) -> RcPunchingBars {
        RcPunchingBars {
            concrete_share: self.concrete_share.to(),
            row_factor: self.row_factor.to(),
            steel_strength: self.steel_strength.to(),
        }
    }
}

impl To<wit::RcPunchingFaceResistance> for RcPunchingFaceResistance {
    fn to(self) -> wit::RcPunchingFaceResistance {
        wit::RcPunchingFaceResistance {
            perimeter: self.perimeter.to(),
            capacity: self.capacity.to(),
            eccentricity_factor: self.eccentricity_factor.to(),
        }
    }
}

impl To<RcPunchingFaceResistance> for wit::RcPunchingFaceResistance {
    fn to(self) -> RcPunchingFaceResistance {
        RcPunchingFaceResistance {
            perimeter: self.perimeter.to(),
            capacity: self.capacity.to(),
            eccentricity_factor: self.eccentricity_factor.to(),
        }
    }
}

impl To<wit::RcPunchingResistance> for RcPunchingResistance {
    fn to(self) -> wit::RcPunchingResistance {
        wit::RcPunchingResistance {
            perimeter: self.perimeter.to(),
            size_factor: self.size_factor.to(),
            reinforcement_ratio: self.reinforcement_ratio.to(),
            capacity: self.capacity.to(),
            minimum_capacity: self.minimum_capacity.to(),
            eccentricity_factor: self.eccentricity_factor.to(),
        }
    }
}

impl To<RcPunchingResistance> for wit::RcPunchingResistance {
    fn to(self) -> RcPunchingResistance {
        RcPunchingResistance {
            perimeter: self.perimeter.to(),
            size_factor: self.size_factor.to(),
            reinforcement_ratio: self.reinforcement_ratio.to(),
            capacity: self.capacity.to(),
            minimum_capacity: self.minimum_capacity.to(),
            eccentricity_factor: self.eccentricity_factor.to(),
        }
    }
}

impl To<wit::RcPunchingSection> for RcPunchingSection {
    fn to(self) -> wit::RcPunchingSection {
        wit::RcPunchingSection {
            column: self.column.to(),
            effective_depth: self.effective_depth.to(),
            reinforcement_ratios: self.reinforcement_ratios.to(),
            average_compression: self.average_compression.to(),
            concrete_characteristic_strength: self.concrete_characteristic_strength.to(),
            concrete_design_strength: self.concrete_design_strength.to(),
            concrete_safety_factor: self.concrete_safety_factor.to(),
        }
    }
}

impl To<RcPunchingSection> for wit::RcPunchingSection {
    fn to(self) -> RcPunchingSection {
        RcPunchingSection {
            column: self.column.to(),
            effective_depth: self.effective_depth.to(),
            reinforcement_ratios: self.reinforcement_ratios.to(),
            average_compression: self.average_compression.to(),
            concrete_characteristic_strength: self.concrete_characteristic_strength.to(),
            concrete_design_strength: self.concrete_design_strength.to(),
            concrete_safety_factor: self.concrete_safety_factor.to(),
        }
    }
}

impl To<wit::RcRedistributionLimits> for RcRedistributionLimits {
    fn to(self) -> wit::RcRedistributionLimits {
        wit::RcRedistributionLimits {
            walls: self.walls.to(),
            coupling_beams: self.coupling_beams.to(),
        }
    }
}

impl To<RcRedistributionLimits> for wit::RcRedistributionLimits {
    fn to(self) -> RcRedistributionLimits {
        RcRedistributionLimits {
            walls: self.walls.to(),
            coupling_beams: self.coupling_beams.to(),
        }
    }
}

impl To<wit::RcReinforcementSensitivity> for RcReinforcementSensitivity {
    fn to(self) -> wit::RcReinforcementSensitivity {
        match self {
            RcReinforcementSensitivity::Sensitive => wit::RcReinforcementSensitivity::Sensitive,
            RcReinforcementSensitivity::LessSensitive => wit::RcReinforcementSensitivity::LessSensitive,
        }
    }
}

impl To<RcReinforcementSensitivity> for wit::RcReinforcementSensitivity {
    fn to(self) -> RcReinforcementSensitivity {
        match self {
            wit::RcReinforcementSensitivity::Sensitive => RcReinforcementSensitivity::Sensitive,
            wit::RcReinforcementSensitivity::LessSensitive => RcReinforcementSensitivity::LessSensitive,
        }
    }
}

impl To<wit::RcSecondOrder> for RcSecondOrder {
    fn to(self) -> wit::RcSecondOrder {
        wit::RcSecondOrder {
            slenderness_limit: self.slenderness_limit.to(),
            required: self.required.to(),
            axial_factor: self.axial_factor.to(),
            creep_factor: self.creep_factor.to(),
            curvature: self.curvature.to(),
            equivalent_first_order_moment: self.equivalent_first_order_moment.to(),
            imperfection_moment: self.imperfection_moment.to(),
            second_order_moment: self.second_order_moment.to(),
            design_moment: self.design_moment.to(),
        }
    }
}

impl To<RcSecondOrder> for wit::RcSecondOrder {
    fn to(self) -> RcSecondOrder {
        RcSecondOrder {
            slenderness_limit: self.slenderness_limit.to(),
            required: self.required.to(),
            axial_factor: self.axial_factor.to(),
            creep_factor: self.creep_factor.to(),
            curvature: self.curvature.to(),
            equivalent_first_order_moment: self.equivalent_first_order_moment.to(),
            imperfection_moment: self.imperfection_moment.to(),
            second_order_moment: self.second_order_moment.to(),
            design_moment: self.design_moment.to(),
        }
    }
}

impl To<wit::RcSeismicZone> for RcSeismicZone {
    fn to(self) -> wit::RcSeismicZone {
        wit::RcSeismicZone {
            ductility_class: self.ductility_class.to(),
            dissipative_zone: self.dissipative_zone.to(),
        }
    }
}

impl To<RcSeismicZone> for wit::RcSeismicZone {
    fn to(self) -> RcSeismicZone {
        RcSeismicZone {
            ductility_class: self.ductility_class.to(),
            dissipative_zone: self.dissipative_zone.to(),
        }
    }
}

impl To<wit::RcServiceCombination> for RcServiceCombination {
    fn to(self) -> wit::RcServiceCombination {
        match self {
            RcServiceCombination::Characteristic => wit::RcServiceCombination::Characteristic,
            RcServiceCombination::QuasiPermanent => wit::RcServiceCombination::QuasiPermanent,
        }
    }
}

impl To<RcServiceCombination> for wit::RcServiceCombination {
    fn to(self) -> RcServiceCombination {
        match self {
            wit::RcServiceCombination::Characteristic => RcServiceCombination::Characteristic,
            wit::RcServiceCombination::QuasiPermanent => RcServiceCombination::QuasiPermanent,
        }
    }
}

impl To<wit::RcServiceStressLimits> for RcServiceStressLimits {
    fn to(self) -> wit::RcServiceStressLimits {
        wit::RcServiceStressLimits {
            concrete: self.concrete.to(),
            steel: self.steel.to(),
        }
    }
}

impl To<RcServiceStressLimits> for wit::RcServiceStressLimits {
    fn to(self) -> RcServiceStressLimits {
        RcServiceStressLimits {
            concrete: self.concrete.to(),
            steel: self.steel.to(),
        }
    }
}

impl To<wit::RcShearWithoutBars> for RcShearWithoutBars {
    fn to(self) -> wit::RcShearWithoutBars {
        wit::RcShearWithoutBars {
            width: self.width.to(),
            height: self.height.to(),
            effective_depth: self.effective_depth.to(),
            reinforcement_area: self.reinforcement_area.to(),
            concrete_characteristic_strength: self.concrete_characteristic_strength.to(),
            concrete_design_strength: self.concrete_design_strength.to(),
            concrete_design_tensile_strength: self.concrete_design_tensile_strength.to(),
            concrete_safety_factor: self.concrete_safety_factor.to(),
            axial_compression: self.axial_compression.to(),
        }
    }
}

impl To<RcShearWithoutBars> for wit::RcShearWithoutBars {
    fn to(self) -> RcShearWithoutBars {
        RcShearWithoutBars {
            width: self.width.to(),
            height: self.height.to(),
            effective_depth: self.effective_depth.to(),
            reinforcement_area: self.reinforcement_area.to(),
            concrete_characteristic_strength: self.concrete_characteristic_strength.to(),
            concrete_design_strength: self.concrete_design_strength.to(),
            concrete_design_tensile_strength: self.concrete_design_tensile_strength.to(),
            concrete_safety_factor: self.concrete_safety_factor.to(),
            axial_compression: self.axial_compression.to(),
        }
    }
}

impl To<wit::RcShearWithoutBarsResistance> for RcShearWithoutBarsResistance {
    fn to(self) -> wit::RcShearWithoutBarsResistance {
        wit::RcShearWithoutBarsResistance {
            size_factor: self.size_factor.to(),
            reinforcement_ratio: self.reinforcement_ratio.to(),
            compression_stress: self.compression_stress.to(),
            capacity: self.capacity.to(),
            minimum_capacity: self.minimum_capacity.to(),
        }
    }
}

impl To<RcShearWithoutBarsResistance> for wit::RcShearWithoutBarsResistance {
    fn to(self) -> RcShearWithoutBarsResistance {
        RcShearWithoutBarsResistance {
            size_factor: self.size_factor.to(),
            reinforcement_ratio: self.reinforcement_ratio.to(),
            compression_stress: self.compression_stress.to(),
            capacity: self.capacity.to(),
            minimum_capacity: self.minimum_capacity.to(),
        }
    }
}

impl To<wit::RcSlenderColumn> for RcSlenderColumn {
    fn to(self) -> wit::RcSlenderColumn {
        wit::RcSlenderColumn {
            effective_length: self.effective_length.to(),
            slenderness: self.slenderness.to(),
            height: self.height.to(),
            effective_depth: self.effective_depth.to(),
            axial_compression: self.axial_compression.to(),
            normalized_axial: self.normalized_axial.to(),
            mechanical_ratio: self.mechanical_ratio.to(),
            steel_yield_strain: self.steel_yield_strain.to(),
            concrete_characteristic_strength: self.concrete_characteristic_strength.to(),
            effective_creep_ratio: self.effective_creep_ratio.to(),
            end_moments: self.end_moments.to(),
        }
    }
}

impl To<RcSlenderColumn> for wit::RcSlenderColumn {
    fn to(self) -> RcSlenderColumn {
        RcSlenderColumn {
            effective_length: self.effective_length.to(),
            slenderness: self.slenderness.to(),
            height: self.height.to(),
            effective_depth: self.effective_depth.to(),
            axial_compression: self.axial_compression.to(),
            normalized_axial: self.normalized_axial.to(),
            mechanical_ratio: self.mechanical_ratio.to(),
            steel_yield_strain: self.steel_yield_strain.to(),
            concrete_characteristic_strength: self.concrete_characteristic_strength.to(),
            effective_creep_ratio: self.effective_creep_ratio.to(),
            end_moments: self.end_moments.to(),
        }
    }
}

impl To<wit::RcStartingBars> for RcStartingBars {
    fn to(self) -> wit::RcStartingBars {
        wit::RcStartingBars {
            beam_bar: self.beam_bar.to(),
            column_bar: self.column_bar.to(),
            least_bars: self.least_bars.to(),
            stirrup: self.stirrup.to(),
            stirrup_legs: self.stirrup_legs.to(),
            spacing_steps: self.spacing_steps.to(),
        }
    }
}

impl To<RcStartingBars> for wit::RcStartingBars {
    fn to(self) -> RcStartingBars {
        RcStartingBars {
            beam_bar: self.beam_bar.to(),
            column_bar: self.column_bar.to(),
            least_bars: self.least_bars.to(),
            stirrup: self.stirrup.to(),
            stirrup_legs: self.stirrup_legs.to(),
            spacing_steps: self.spacing_steps.to(),
        }
    }
}

impl To<wit::RcStirrupLayout> for RcStirrupLayout {
    fn to(self) -> wit::RcStirrupLayout {
        wit::RcStirrupLayout {
            hook_diameters: self.hook_diameters.to(),
            first: self.first.to(),
        }
    }
}

impl To<RcStirrupLayout> for wit::RcStirrupLayout {
    fn to(self) -> RcStirrupLayout {
        RcStirrupLayout {
            hook_diameters: self.hook_diameters.to(),
            first: self.first.to(),
        }
    }
}

impl To<wit::RcStirrups> for RcStirrups {
    fn to(self) -> wit::RcStirrups {
        wit::RcStirrups {
            area: self.area.to(),
            spacing: self.spacing.to(),
            diameter: self.diameter.to(),
        }
    }
}

impl To<RcStirrups> for wit::RcStirrups {
    fn to(self) -> RcStirrups {
        RcStirrups {
            area: self.area.to(),
            spacing: self.spacing.to(),
            diameter: self.diameter.to(),
        }
    }
}

impl To<wit::RcStrainDistribution> for RcStrainDistribution {
    fn to(self) -> wit::RcStrainDistribution {
        match self {
            RcStrainDistribution::Bending => wit::RcStrainDistribution::Bending,
            RcStrainDistribution::PureTension => wit::RcStrainDistribution::PureTension,
        }
    }
}

impl To<RcStrainDistribution> for wit::RcStrainDistribution {
    fn to(self) -> RcStrainDistribution {
        match self {
            wit::RcStrainDistribution::Bending => RcStrainDistribution::Bending,
            wit::RcStrainDistribution::PureTension => RcStrainDistribution::PureTension,
        }
    }
}

impl To<wit::RcTruss> for RcTruss {
    fn to(self) -> wit::RcTruss {
        wit::RcTruss {
            lever_arm: self.lever_arm.to(),
            cot_theta: self.cot_theta.to(),
            proposed_cot_theta: self.proposed_cot_theta.to(),
            strut_strength_factor: self.strut_strength_factor.to(),
            bent_bar_share: self.bent_bar_share.to(),
            round_lever_arm: self.round_lever_arm.to(),
        }
    }
}

impl To<RcTruss> for wit::RcTruss {
    fn to(self) -> RcTruss {
        RcTruss {
            lever_arm: self.lever_arm.to(),
            cot_theta: self.cot_theta.to(),
            proposed_cot_theta: self.proposed_cot_theta.to(),
            strut_strength_factor: self.strut_strength_factor.to(),
            bent_bar_share: self.bent_bar_share.to(),
            round_lever_arm: self.round_lever_arm.to(),
        }
    }
}

impl To<wit::RcWallDetailingInput> for RcWallDetailingInput {
    fn to(self) -> wit::RcWallDetailingInput {
        wit::RcWallDetailingInput {
            thickness: self.thickness.to(),
            storey_clear_height: self.storey_clear_height.to(),
            inclined_coupling_bars: self.inclined_coupling_bars.to(),
            compressed_beyond_two_per_mille: self.compressed_beyond_two_per_mille.to(),
            vertical_diameter: self.vertical_diameter.to(),
            vertical_spacing: self.vertical_spacing.to(),
            horizontal_diameter: self.horizontal_diameter.to(),
            horizontal_spacing: self.horizontal_spacing.to(),
            faces: self.faces.to(),
            ties_per_square_metre: self.ties_per_square_metre.to(),
        }
    }
}

impl To<RcWallDetailingInput> for wit::RcWallDetailingInput {
    fn to(self) -> RcWallDetailingInput {
        RcWallDetailingInput {
            thickness: self.thickness.to(),
            storey_clear_height: self.storey_clear_height.to(),
            inclined_coupling_bars: self.inclined_coupling_bars.to(),
            compressed_beyond_two_per_mille: self.compressed_beyond_two_per_mille.to(),
            vertical_diameter: self.vertical_diameter.to(),
            vertical_spacing: self.vertical_spacing.to(),
            horizontal_diameter: self.horizontal_diameter.to(),
            horizontal_spacing: self.horizontal_spacing.to(),
            faces: self.faces.to(),
            ties_per_square_metre: self.ties_per_square_metre.to(),
        }
    }
}

impl To<wit::RebarSteel> for RebarSteel {
    fn to(self) -> wit::RebarSteel {
        wit::RebarSteel {
            yielding: self.yielding.to(),
            ultimate: self.ultimate.to(),
            elastic_modulus: self.elastic_modulus.to(),
        }
    }
}

impl To<RebarSteel> for wit::RebarSteel {
    fn to(self) -> RebarSteel {
        RebarSteel {
            yielding: self.yielding.to(),
            ultimate: self.ultimate.to(),
            elastic_modulus: self.elastic_modulus.to(),
        }
    }
}

impl To<wit::Refusal> for Refusal {
    fn to(self) -> wit::Refusal {
        match self {
            Refusal::NotCovered { subject } => wit::Refusal::NotCovered(wit::RefusalNotCovered { subject: subject.to() }),
            Refusal::NotAdmitted { clause, why } => wit::Refusal::NotAdmitted(wit::RefusalNotAdmitted { clause: clause.to(), why: why.to() }),
            Refusal::MissingDatum { name } => wit::Refusal::MissingDatum(wit::RefusalMissingDatum { name: name.to() }),
            Refusal::InvalidDatum { name } => wit::Refusal::InvalidDatum(wit::RefusalInvalidDatum { name: name.to() }),
            Refusal::OutOfRange { name, value, limits, clause } => wit::Refusal::OutOfRange(wit::RefusalOutOfRange { name: name.to(), value: value.to(), limits: limits.to(), clause: clause.to() }),
            Refusal::Failed { module, why } => wit::Refusal::Failed(wit::RefusalFailed { module: module.to(), why: why.to() }),
        }
    }
}

impl To<Refusal> for wit::Refusal {
    fn to(self) -> Refusal {
        match self {
            wit::Refusal::NotCovered(value) => Refusal::NotCovered { subject: value.subject.to() },
            wit::Refusal::NotAdmitted(value) => Refusal::NotAdmitted { clause: value.clause.to(), why: value.why.to() },
            wit::Refusal::MissingDatum(value) => Refusal::MissingDatum { name: value.name.to() },
            wit::Refusal::InvalidDatum(value) => Refusal::InvalidDatum { name: value.name.to() },
            wit::Refusal::OutOfRange(value) => Refusal::OutOfRange { name: value.name.to(), value: value.value.to(), limits: value.limits.to(), clause: value.clause.to() },
            wit::Refusal::Failed(value) => Refusal::Failed { module: value.module.to(), why: value.why.to() },
        }
    }
}

impl To<wit::RoofShape> for RoofShape {
    fn to(self) -> wit::RoofShape {
        match self {
            RoofShape::Flat => wit::RoofShape::Flat,
            RoofShape::SingleSlope => wit::RoofShape::SingleSlope,
            RoofShape::DoubleSlope => wit::RoofShape::DoubleSlope,
        }
    }
}

impl To<RoofShape> for wit::RoofShape {
    fn to(self) -> RoofShape {
        match self {
            wit::RoofShape::Flat => RoofShape::Flat,
            wit::RoofShape::SingleSlope => RoofShape::SingleSlope,
            wit::RoofShape::DoubleSlope => RoofShape::DoubleSlope,
        }
    }
}

impl To<wit::SecondOrder> for SecondOrder {
    fn to(self) -> wit::SecondOrder {
        wit::SecondOrder {
            level: self.level.to(),
            amplification: self.amplification.to(),
        }
    }
}

impl To<SecondOrder> for wit::SecondOrder {
    fn to(self) -> SecondOrder {
        SecondOrder {
            level: self.level.to(),
            amplification: self.amplification.to(),
        }
    }
}

impl To<wit::SecondOrderLevel> for SecondOrderLevel {
    fn to(self) -> wit::SecondOrderLevel {
        match self {
            SecondOrderLevel::Neglected => wit::SecondOrderLevel::Neglected,
            SecondOrderLevel::Amplified => wit::SecondOrderLevel::Amplified,
            SecondOrderLevel::Nonlinear => wit::SecondOrderLevel::Nonlinear,
            SecondOrderLevel::NotAdmitted => wit::SecondOrderLevel::NotAdmitted,
        }
    }
}

impl To<SecondOrderLevel> for wit::SecondOrderLevel {
    fn to(self) -> SecondOrderLevel {
        match self {
            wit::SecondOrderLevel::Neglected => SecondOrderLevel::Neglected,
            wit::SecondOrderLevel::Amplified => SecondOrderLevel::Amplified,
            wit::SecondOrderLevel::Nonlinear => SecondOrderLevel::Nonlinear,
            wit::SecondOrderLevel::NotAdmitted => SecondOrderLevel::NotAdmitted,
        }
    }
}

impl To<wit::SecondaryMembers> for SecondaryMembers {
    fn to(self) -> wit::SecondaryMembers {
        wit::SecondaryMembers {
            greatest_share: self.greatest_share.to(),
            displacement_ratio: self.displacement_ratio.to(),
        }
    }
}

impl To<SecondaryMembers> for wit::SecondaryMembers {
    fn to(self) -> SecondaryMembers {
        SecondaryMembers {
            greatest_share: self.greatest_share.to(),
            displacement_ratio: self.displacement_ratio.to(),
        }
    }
}

impl To<wit::SeismicLayout> for SeismicLayout {
    fn to(self) -> wit::SeismicLayout {
        match self {
            SeismicLayout::OneStoreyFrame => wit::SeismicLayout::OneStoreyFrame,
            SeismicLayout::OneBayFrame => wit::SeismicLayout::OneBayFrame,
            SeismicLayout::Frame => wit::SeismicLayout::Frame,
            SeismicLayout::TwoUncoupledWalls => wit::SeismicLayout::TwoUncoupledWalls,
            SeismicLayout::UncoupledWalls => wit::SeismicLayout::UncoupledWalls,
            SeismicLayout::CoupledWalls => wit::SeismicLayout::CoupledWalls,
        }
    }
}

impl To<SeismicLayout> for wit::SeismicLayout {
    fn to(self) -> SeismicLayout {
        match self {
            wit::SeismicLayout::OneStoreyFrame => SeismicLayout::OneStoreyFrame,
            wit::SeismicLayout::OneBayFrame => SeismicLayout::OneBayFrame,
            wit::SeismicLayout::Frame => SeismicLayout::Frame,
            wit::SeismicLayout::TwoUncoupledWalls => SeismicLayout::TwoUncoupledWalls,
            wit::SeismicLayout::UncoupledWalls => SeismicLayout::UncoupledWalls,
            wit::SeismicLayout::CoupledWalls => SeismicLayout::CoupledWalls,
        }
    }
}

impl To<wit::SeismicLimitState> for SeismicLimitState {
    fn to(self) -> wit::SeismicLimitState {
        match self {
            SeismicLimitState::Operational => wit::SeismicLimitState::Operational,
            SeismicLimitState::Damage => wit::SeismicLimitState::Damage,
            SeismicLimitState::LifeSafety => wit::SeismicLimitState::LifeSafety,
            SeismicLimitState::Collapse => wit::SeismicLimitState::Collapse,
        }
    }
}

impl To<SeismicLimitState> for wit::SeismicLimitState {
    fn to(self) -> SeismicLimitState {
        match self {
            wit::SeismicLimitState::Operational => SeismicLimitState::Operational,
            wit::SeismicLimitState::Damage => SeismicLimitState::Damage,
            wit::SeismicLimitState::LifeSafety => SeismicLimitState::LifeSafety,
            wit::SeismicLimitState::Collapse => SeismicLimitState::Collapse,
        }
    }
}

impl To<wit::SeismicStructure> for SeismicStructure {
    fn to(self) -> wit::SeismicStructure {
        match self {
            SeismicStructure::Concrete => wit::SeismicStructure::Concrete,
            SeismicStructure::Steel => wit::SeismicStructure::Steel,
            SeismicStructure::Composite => wit::SeismicStructure::Composite,
            SeismicStructure::Timber => wit::SeismicStructure::Timber,
        }
    }
}

impl To<SeismicStructure> for wit::SeismicStructure {
    fn to(self) -> SeismicStructure {
        match self {
            wit::SeismicStructure::Concrete => SeismicStructure::Concrete,
            wit::SeismicStructure::Steel => SeismicStructure::Steel,
            wit::SeismicStructure::Composite => SeismicStructure::Composite,
            wit::SeismicStructure::Timber => SeismicStructure::Timber,
        }
    }
}

impl To<wit::SeismicSystem> for SeismicSystem {
    fn to(self) -> wit::SeismicSystem {
        match self {
            SeismicSystem::Frames => wit::SeismicSystem::Frames,
            SeismicSystem::UncoupledWalls => wit::SeismicSystem::UncoupledWalls,
            SeismicSystem::TorsionallyDeformable => wit::SeismicSystem::TorsionallyDeformable,
            SeismicSystem::InvertedPendulum => wit::SeismicSystem::InvertedPendulum,
            SeismicSystem::FramedPendulum => wit::SeismicSystem::FramedPendulum,
        }
    }
}

impl To<SeismicSystem> for wit::SeismicSystem {
    fn to(self) -> SeismicSystem {
        match self {
            wit::SeismicSystem::Frames => SeismicSystem::Frames,
            wit::SeismicSystem::UncoupledWalls => SeismicSystem::UncoupledWalls,
            wit::SeismicSystem::TorsionallyDeformable => SeismicSystem::TorsionallyDeformable,
            wit::SeismicSystem::InvertedPendulum => SeismicSystem::InvertedPendulum,
            wit::SeismicSystem::FramedPendulum => SeismicSystem::FramedPendulum,
        }
    }
}

impl To<wit::SiteHazard> for SiteHazard {
    fn to(self) -> wit::SiteHazard {
        wit::SiteHazard {
            ag: self.ag.to(),
            f0: self.f0.to(),
            tc_star: self.tc_star.to(),
        }
    }
}

impl To<SiteHazard> for wit::SiteHazard {
    fn to(self) -> SiteHazard {
        SiteHazard {
            ag: self.ag.to(),
            f0: self.f0.to(),
            tc_star: self.tc_star.to(),
        }
    }
}

impl To<wit::SlabMoments> for SlabMoments {
    fn to(self) -> wit::SlabMoments {
        wit::SlabMoments {
            bottom: self.bottom.to(),
            top: self.top.to(),
        }
    }
}

impl To<SlabMoments> for wit::SlabMoments {
    fn to(self) -> SlabMoments {
        SlabMoments {
            bottom: self.bottom.to(),
            top: self.top.to(),
        }
    }
}

impl To<wit::SlabPlainSection> for SlabPlainSection {
    fn to(self) -> wit::SlabPlainSection {
        wit::SlabPlainSection {
            thickness: self.thickness.to(),
            concrete_design_strength: self.concrete_design_strength.to(),
            axial_compression: self.axial_compression.to(),
        }
    }
}

impl To<SlabPlainSection> for wit::SlabPlainSection {
    fn to(self) -> SlabPlainSection {
        SlabPlainSection {
            thickness: self.thickness.to(),
            concrete_design_strength: self.concrete_design_strength.to(),
            axial_compression: self.axial_compression.to(),
        }
    }
}

impl To<wit::SlabPunchedDepth> for SlabPunchedDepth {
    fn to(self) -> wit::SlabPunchedDepth {
        wit::SlabPunchedDepth {
            effective_depth: self.effective_depth.to(),
            reinforcement_ratios: self.reinforcement_ratios.to(),
        }
    }
}

impl To<SlabPunchedDepth> for wit::SlabPunchedDepth {
    fn to(self) -> SlabPunchedDepth {
        SlabPunchedDepth {
            effective_depth: self.effective_depth.to(),
            reinforcement_ratios: self.reinforcement_ratios.to(),
        }
    }
}

impl To<wit::SlabPunchedMesh> for SlabPunchedMesh {
    fn to(self) -> wit::SlabPunchedMesh {
        wit::SlabPunchedMesh {
            thickness: self.thickness.to(),
            cover: self.cover.to(),
            diameter: self.diameter.to(),
            area: self.area.to(),
        }
    }
}

impl To<SlabPunchedMesh> for wit::SlabPunchedMesh {
    fn to(self) -> SlabPunchedMesh {
        SlabPunchedMesh {
            thickness: self.thickness.to(),
            cover: self.cover.to(),
            diameter: self.diameter.to(),
            area: self.area.to(),
        }
    }
}

impl To<wit::SnowExposure> for SnowExposure {
    fn to(self) -> wit::SnowExposure {
        match self {
            SnowExposure::Windswept => wit::SnowExposure::Windswept,
            SnowExposure::Normal => wit::SnowExposure::Normal,
            SnowExposure::Sheltered => wit::SnowExposure::Sheltered,
        }
    }
}

impl To<SnowExposure> for wit::SnowExposure {
    fn to(self) -> SnowExposure {
        match self {
            wit::SnowExposure::Windswept => SnowExposure::Windswept,
            wit::SnowExposure::Normal => SnowExposure::Normal,
            wit::SnowExposure::Sheltered => SnowExposure::Sheltered,
        }
    }
}

impl To<wit::SnowInput> for SnowInput {
    fn to(self) -> wit::SnowInput {
        wit::SnowInput {
            zone: self.zone.to(),
            altitude: self.altitude.to(),
            exposure: self.exposure.to(),
            shape: self.shape.to(),
            slope_degrees: self.slope_degrees.to(),
            thermal_coefficient: self.thermal_coefficient.to(),
            prevent_sliding: self.prevent_sliding.to(),
        }
    }
}

impl To<SnowInput> for wit::SnowInput {
    fn to(self) -> SnowInput {
        SnowInput {
            zone: self.zone.to(),
            altitude: self.altitude.to(),
            exposure: self.exposure.to(),
            shape: self.shape.to(),
            slope_degrees: self.slope_degrees.to(),
            thermal_coefficient: self.thermal_coefficient.to(),
            prevent_sliding: self.prevent_sliding.to(),
        }
    }
}

impl To<wit::SoilFactorSet> for SoilFactorSet {
    fn to(self) -> wit::SoilFactorSet {
        wit::SoilFactorSet {
            friction: self.friction.to(),
            cohesion: self.cohesion.to(),
            variable_actions: self.variable_actions.to(),
        }
    }
}

impl To<SoilFactorSet> for wit::SoilFactorSet {
    fn to(self) -> SoilFactorSet {
        SoilFactorSet {
            friction: self.friction.to(),
            cohesion: self.cohesion.to(),
            variable_actions: self.variable_actions.to(),
        }
    }
}

impl To<wit::SpectrumKind> for SpectrumKind {
    fn to(self) -> wit::SpectrumKind {
        match self {
            SpectrumKind::Elastic { damping_ratio } => wit::SpectrumKind::Elastic(wit::SpectrumKindElastic { damping_ratio: damping_ratio.to() }),
            SpectrumKind::Design { q } => wit::SpectrumKind::Design(wit::SpectrumKindDesign { q: q.to() }),
        }
    }
}

impl To<SpectrumKind> for wit::SpectrumKind {
    fn to(self) -> SpectrumKind {
        match self {
            wit::SpectrumKind::Elastic(value) => SpectrumKind::Elastic { damping_ratio: value.damping_ratio.to() },
            wit::SpectrumKind::Design(value) => SpectrumKind::Design { q: value.q.to() },
        }
    }
}

impl To<wit::SpectrumShape> for SpectrumShape {
    fn to(self) -> wit::SpectrumShape {
        wit::SpectrumShape {
            soil_factor: self.soil_factor.to(),
            tb: self.tb.to(),
            tc: self.tc.to(),
            td: self.td.to(),
            plateau: self.plateau.to(),
            longest_period: self.longest_period.to(),
        }
    }
}

impl To<SpectrumShape> for wit::SpectrumShape {
    fn to(self) -> SpectrumShape {
        SpectrumShape {
            soil_factor: self.soil_factor.to(),
            tb: self.tb.to(),
            tc: self.tc.to(),
            td: self.td.to(),
            plateau: self.plateau.to(),
            longest_period: self.longest_period.to(),
        }
    }
}

impl To<wit::SteelAngleLimits> for SteelAngleLimits {
    fn to(self) -> wit::SteelAngleLimits {
        wit::SteelAngleLimits {
            leg: self.leg.to(),
            mean: self.mean.to(),
        }
    }
}

impl To<SteelAngleLimits> for wit::SteelAngleLimits {
    fn to(self) -> SteelAngleLimits {
        SteelAngleLimits {
            leg: self.leg.to(),
            mean: self.mean.to(),
        }
    }
}

impl To<wit::SteelBeamColumnInteraction> for SteelBeamColumnInteraction {
    fn to(self) -> wit::SteelBeamColumnInteraction {
        wit::SteelBeamColumnInteraction {
            axial_term: self.axial_term.to(),
            moment_terms: self.moment_terms.to(),
            utilization: self.utilization.to(),
        }
    }
}

impl To<SteelBeamColumnInteraction> for wit::SteelBeamColumnInteraction {
    fn to(self) -> SteelBeamColumnInteraction {
        SteelBeamColumnInteraction {
            axial_term: self.axial_term.to(),
            moment_terms: self.moment_terms.to(),
            utilization: self.utilization.to(),
        }
    }
}

impl To<wit::SteelBeamColumnRatios> for SteelBeamColumnRatios {
    fn to(self) -> wit::SteelBeamColumnRatios {
        wit::SteelBeamColumnRatios {
            axial: self.axial.to(),
            bending: self.bending.to(),
            bending_resistances: self.bending_resistances.to(),
            critical: self.critical.to(),
        }
    }
}

impl To<SteelBeamColumnRatios> for wit::SteelBeamColumnRatios {
    fn to(self) -> SteelBeamColumnRatios {
        SteelBeamColumnRatios {
            axial: self.axial.to(),
            bending: self.bending.to(),
            bending_resistances: self.bending_resistances.to(),
            critical: self.critical.to(),
        }
    }
}

impl To<wit::SteelBearing> for SteelBearing {
    fn to(self) -> wit::SteelBearing {
        wit::SteelBearing {
            edges: self.edges.to(),
            spacings: self.spacings.to(),
            hole: self.hole.to(),
            diameter: self.diameter.to(),
            thickness: self.thickness.to(),
            bolt_strength: self.bolt_strength.to(),
            plate_strength: self.plate_strength.to(),
            partial_factor: self.partial_factor.to(),
        }
    }
}

impl To<SteelBearing> for wit::SteelBearing {
    fn to(self) -> SteelBearing {
        SteelBearing {
            edges: self.edges.to(),
            spacings: self.spacings.to(),
            hole: self.hole.to(),
            diameter: self.diameter.to(),
            thickness: self.thickness.to(),
            bolt_strength: self.bolt_strength.to(),
            plate_strength: self.plate_strength.to(),
            partial_factor: self.partial_factor.to(),
        }
    }
}

impl To<wit::SteelBearingResistance> for SteelBearingResistance {
    fn to(self) -> wit::SteelBearingResistance {
        wit::SteelBearingResistance {
            along: self.along.to(),
            across: self.across.to(),
            resistance: self.resistance.to(),
        }
    }
}

impl To<SteelBearingResistance> for wit::SteelBearingResistance {
    fn to(self) -> SteelBearingResistance {
        SteelBearingResistance {
            along: self.along.to(),
            across: self.across.to(),
            resistance: self.resistance.to(),
        }
    }
}

impl To<wit::SteelBlockTearing> for SteelBlockTearing {
    fn to(self) -> wit::SteelBlockTearing {
        wit::SteelBlockTearing {
            gauges: self.gauges.to(),
            stations: self.stations.to(),
            edge: self.edge.to(),
            hole: self.hole.to(),
            thickness: self.thickness.to(),
            ultimate_strength: self.ultimate_strength.to(),
            yield_strength: self.yield_strength.to(),
            partial_factors: self.partial_factors.to(),
        }
    }
}

impl To<SteelBlockTearing> for wit::SteelBlockTearing {
    fn to(self) -> SteelBlockTearing {
        SteelBlockTearing {
            gauges: self.gauges.to(),
            stations: self.stations.to(),
            edge: self.edge.to(),
            hole: self.hole.to(),
            thickness: self.thickness.to(),
            ultimate_strength: self.ultimate_strength.to(),
            yield_strength: self.yield_strength.to(),
            partial_factors: self.partial_factors.to(),
        }
    }
}

impl To<wit::SteelBlockTearingResistance> for SteelBlockTearingResistance {
    fn to(self) -> wit::SteelBlockTearingResistance {
        wit::SteelBlockTearingResistance {
            tension_area: self.tension_area.to(),
            shear_area: self.shear_area.to(),
            resistance: self.resistance.to(),
        }
    }
}

impl To<SteelBlockTearingResistance> for wit::SteelBlockTearingResistance {
    fn to(self) -> SteelBlockTearingResistance {
        SteelBlockTearingResistance {
            tension_area: self.tension_area.to(),
            shear_area: self.shear_area.to(),
            resistance: self.resistance.to(),
        }
    }
}

impl To<wit::SteelBoltInteraction> for SteelBoltInteraction {
    fn to(self) -> wit::SteelBoltInteraction {
        wit::SteelBoltInteraction {
            tension_ratio: self.tension_ratio.to(),
            utilization: self.utilization.to(),
        }
    }
}

impl To<SteelBoltInteraction> for wit::SteelBoltInteraction {
    fn to(self) -> SteelBoltInteraction {
        SteelBoltInteraction {
            tension_ratio: self.tension_ratio.to(),
            utilization: self.utilization.to(),
        }
    }
}

impl To<wit::SteelBoltResistance> for SteelBoltResistance {
    fn to(self) -> wit::SteelBoltResistance {
        wit::SteelBoltResistance {
            factor: self.factor.to(),
            resistance: self.resistance.to(),
        }
    }
}

impl To<SteelBoltResistance> for wit::SteelBoltResistance {
    fn to(self) -> SteelBoltResistance {
        SteelBoltResistance {
            factor: self.factor.to(),
            resistance: self.resistance.to(),
        }
    }
}

impl To<wit::SteelBoltShear> for SteelBoltShear {
    fn to(self) -> wit::SteelBoltShear {
        wit::SteelBoltShear {
            ultimate_strength: self.ultimate_strength.to(),
            stressed_area: self.stressed_area.to(),
            shank_area: self.shank_area.to(),
            threads_in_plane: self.threads_in_plane.to(),
            partial_factor: self.partial_factor.to(),
        }
    }
}

impl To<SteelBoltShear> for wit::SteelBoltShear {
    fn to(self) -> SteelBoltShear {
        SteelBoltShear {
            ultimate_strength: self.ultimate_strength.to(),
            stressed_area: self.stressed_area.to(),
            shank_area: self.shank_area.to(),
            threads_in_plane: self.threads_in_plane.to(),
            partial_factor: self.partial_factor.to(),
        }
    }
}

impl To<wit::SteelBracing> for SteelBracing {
    fn to(self) -> wit::SteelBracing {
        match self {
            SteelBracing::Crossed => wit::SteelBracing::Crossed,
            SteelBracing::Chevron => wit::SteelBracing::Chevron,
            SteelBracing::Single => wit::SteelBracing::Single,
        }
    }
}

impl To<SteelBracing> for wit::SteelBracing {
    fn to(self) -> SteelBracing {
        match self {
            wit::SteelBracing::Crossed => SteelBracing::Crossed,
            wit::SteelBracing::Chevron => SteelBracing::Chevron,
            wit::SteelBracing::Single => SteelBracing::Single,
        }
    }
}

impl To<wit::SteelConstants> for SteelConstants {
    fn to(self) -> wit::SteelConstants {
        wit::SteelConstants {
            elastic_modulus: self.elastic_modulus.to(),
            poisson: self.poisson.to(),
        }
    }
}

impl To<SteelConstants> for wit::SteelConstants {
    fn to(self) -> SteelConstants {
        SteelConstants {
            elastic_modulus: self.elastic_modulus.to(),
            poisson: self.poisson.to(),
        }
    }
}

impl To<wit::SteelFactors> for SteelFactors {
    fn to(self) -> wit::SteelFactors {
        wit::SteelFactors {
            section: self.section.to(),
            stability: self.stability.to(),
            fracture: self.fracture.to(),
        }
    }
}

impl To<SteelFactors> for wit::SteelFactors {
    fn to(self) -> SteelFactors {
        SteelFactors {
            section: self.section.to(),
            stability: self.stability.to(),
            fracture: self.fracture.to(),
        }
    }
}

impl To<wit::SteelFlangeShear> for SteelFlangeShear {
    fn to(self) -> wit::SteelFlangeShear {
        wit::SteelFlangeShear {
            hinge_distance: self.hinge_distance.to(),
            share: self.share.to(),
        }
    }
}

impl To<SteelFlangeShear> for wit::SteelFlangeShear {
    fn to(self) -> SteelFlangeShear {
        SteelFlangeShear {
            hinge_distance: self.hinge_distance.to(),
            share: self.share.to(),
        }
    }
}

impl To<wit::SteelFlatStiffeners> for SteelFlatStiffeners {
    fn to(self) -> wit::SteelFlatStiffeners {
        wit::SteelFlatStiffeners {
            count: self.count.to(),
            width: self.width.to(),
            thickness: self.thickness.to(),
        }
    }
}

impl To<SteelFlatStiffeners> for wit::SteelFlatStiffeners {
    fn to(self) -> SteelFlatStiffeners {
        SteelFlatStiffeners {
            count: self.count.to(),
            width: self.width.to(),
            thickness: self.thickness.to(),
        }
    }
}

impl To<wit::SteelHingeModulus> for SteelHingeModulus {
    fn to(self) -> wit::SteelHingeModulus {
        match self {
            SteelHingeModulus::Plastic => wit::SteelHingeModulus::Plastic,
            SteelHingeModulus::Elastic => wit::SteelHingeModulus::Elastic,
        }
    }
}

impl To<SteelHingeModulus> for wit::SteelHingeModulus {
    fn to(self) -> SteelHingeModulus {
        match self {
            wit::SteelHingeModulus::Plastic => SteelHingeModulus::Plastic,
            wit::SteelHingeModulus::Elastic => SteelHingeModulus::Elastic,
        }
    }
}

impl To<wit::SteelHoleDistances> for SteelHoleDistances {
    fn to(self) -> wit::SteelHoleDistances {
        wit::SteelHoleDistances {
            least_edge: self.least_edge.to(),
            least_spacing: self.least_spacing.to(),
            staggered: self.staggered.to(),
            greatest_edge: self.greatest_edge.to(),
            greatest_spacing: self.greatest_spacing.to(),
            greatest_inner_spacing: self.greatest_inner_spacing.to(),
        }
    }
}

impl To<SteelHoleDistances> for wit::SteelHoleDistances {
    fn to(self) -> SteelHoleDistances {
        SteelHoleDistances {
            least_edge: self.least_edge.to(),
            least_spacing: self.least_spacing.to(),
            staggered: self.staggered.to(),
            greatest_edge: self.greatest_edge.to(),
            greatest_spacing: self.greatest_spacing.to(),
            greatest_inner_spacing: self.greatest_inner_spacing.to(),
        }
    }
}

impl To<wit::SteelJacket> for SteelJacket {
    fn to(self) -> wit::SteelJacket {
        wit::SteelJacket {
            sides: self.sides.to(),
            thickness: self.thickness.to(),
            band_height: self.band_height.to(),
            spacing: self.spacing.to(),
            corner_radius: self.corner_radius.to(),
            angle: self.angle.to(),
            yield_strength: self.yield_strength.to(),
        }
    }
}

impl To<SteelJacket> for wit::SteelJacket {
    fn to(self) -> SteelJacket {
        SteelJacket {
            sides: self.sides.to(),
            thickness: self.thickness.to(),
            band_height: self.band_height.to(),
            spacing: self.spacing.to(),
            corner_radius: self.corner_radius.to(),
            angle: self.angle.to(),
            yield_strength: self.yield_strength.to(),
        }
    }
}

impl To<wit::SteelJacketLap> for SteelJacketLap {
    fn to(self) -> wit::SteelJacketLap {
        wit::SteelJacketLap {
            lap: self.lap.to(),
            jacket_length: self.jacket_length.to(),
            bolt_rows: self.bolt_rows.to(),
            column_base: self.column_base.to(),
        }
    }
}

impl To<SteelJacketLap> for wit::SteelJacketLap {
    fn to(self) -> SteelJacketLap {
        SteelJacketLap {
            lap: self.lap.to(),
            jacket_length: self.jacket_length.to(),
            bolt_rows: self.bolt_rows.to(),
            column_base: self.column_base.to(),
        }
    }
}

impl To<wit::SteelLateralBuckling> for SteelLateralBuckling {
    fn to(self) -> wit::SteelLateralBuckling {
        wit::SteelLateralBuckling {
            slenderness: self.slenderness.to(),
            i_or_h_profile: self.i_or_h_profile.to(),
            moment_shape: self.moment_shape.to(),
        }
    }
}

impl To<SteelLateralBuckling> for wit::SteelLateralBuckling {
    fn to(self) -> SteelLateralBuckling {
        SteelLateralBuckling {
            slenderness: self.slenderness.to(),
            i_or_h_profile: self.i_or_h_profile.to(),
            moment_shape: self.moment_shape.to(),
        }
    }
}

impl To<wit::SteelLateralReduction> for SteelLateralReduction {
    fn to(self) -> wit::SteelLateralReduction {
        wit::SteelLateralReduction {
            moment_factor: self.moment_factor.to(),
            reduction: self.reduction.to(),
            due: self.due.to(),
        }
    }
}

impl To<SteelLateralReduction> for wit::SteelLateralReduction {
    fn to(self) -> SteelLateralReduction {
        SteelLateralReduction {
            moment_factor: self.moment_factor.to(),
            reduction: self.reduction.to(),
            due: self.due.to(),
        }
    }
}

impl To<wit::SteelLinkLimits> for SteelLinkLimits {
    fn to(self) -> wit::SteelLinkLimits {
        wit::SteelLinkLimits {
            short_length: self.short_length.to(),
            long_length: self.long_length.to(),
            rotation: self.rotation.to(),
        }
    }
}

impl To<SteelLinkLimits> for wit::SteelLinkLimits {
    fn to(self) -> SteelLinkLimits {
        SteelLinkLimits {
            short_length: self.short_length.to(),
            long_length: self.long_length.to(),
            rotation: self.rotation.to(),
        }
    }
}

impl To<wit::SteelLinkMiddleStiffening> for SteelLinkMiddleStiffening {
    fn to(self) -> wit::SteelLinkMiddleStiffening {
        wit::SteelLinkMiddleStiffening {
            thickness: self.thickness.to(),
            width: self.width.to(),
            height_share: self.height_share.to(),
            both_sides: self.both_sides.to(),
            greatest_spacing: self.greatest_spacing.to(),
        }
    }
}

impl To<SteelLinkMiddleStiffening> for wit::SteelLinkMiddleStiffening {
    fn to(self) -> SteelLinkMiddleStiffening {
        SteelLinkMiddleStiffening {
            thickness: self.thickness.to(),
            width: self.width.to(),
            height_share: self.height_share.to(),
            both_sides: self.both_sides.to(),
            greatest_spacing: self.greatest_spacing.to(),
        }
    }
}

impl To<wit::SteelLinkPlates> for SteelLinkPlates {
    fn to(self) -> wit::SteelLinkPlates {
        wit::SteelLinkPlates {
            class: self.class.to(),
            dissipative_class: self.dissipative_class.to(),
        }
    }
}

impl To<SteelLinkPlates> for wit::SteelLinkPlates {
    fn to(self) -> SteelLinkPlates {
        SteelLinkPlates {
            class: self.class.to(),
            dissipative_class: self.dissipative_class.to(),
        }
    }
}

impl To<wit::SteelLinkResistance> for SteelLinkResistance {
    fn to(self) -> wit::SteelLinkResistance {
        wit::SteelLinkResistance {
            moment: self.moment.to(),
            shear: self.shear.to(),
        }
    }
}

impl To<SteelLinkResistance> for wit::SteelLinkResistance {
    fn to(self) -> SteelLinkResistance {
        SteelLinkResistance {
            moment: self.moment.to(),
            shear: self.shear.to(),
        }
    }
}

impl To<wit::SteelLinkSection> for SteelLinkSection {
    fn to(self) -> wit::SteelLinkSection {
        wit::SteelLinkSection {
            height: self.height.to(),
            width: self.width.to(),
            flange: self.flange.to(),
            web: self.web.to(),
            strength: self.strength.to(),
        }
    }
}

impl To<SteelLinkSection> for wit::SteelLinkSection {
    fn to(self) -> SteelLinkSection {
        SteelLinkSection {
            height: self.height.to(),
            width: self.width.to(),
            flange: self.flange.to(),
            web: self.web.to(),
            strength: self.strength.to(),
        }
    }
}

impl To<wit::SteelLinkStiffening> for SteelLinkStiffening {
    fn to(self) -> wit::SteelLinkStiffening {
        wit::SteelLinkStiffening {
            thickness: self.thickness.to(),
            width: self.width.to(),
            height_share: self.height_share.to(),
            both_sides: self.both_sides.to(),
            greatest_distance: self.greatest_distance.to(),
            weld_shares: self.weld_shares.to(),
        }
    }
}

impl To<SteelLinkStiffening> for wit::SteelLinkStiffening {
    fn to(self) -> SteelLinkStiffening {
        SteelLinkStiffening {
            thickness: self.thickness.to(),
            width: self.width.to(),
            height_share: self.height_share.to(),
            both_sides: self.both_sides.to(),
            greatest_distance: self.greatest_distance.to(),
            weld_shares: self.weld_shares.to(),
        }
    }
}

impl To<wit::SteelLongitudinalStiffeners> for SteelLongitudinalStiffeners {
    fn to(self) -> wit::SteelLongitudinalStiffeners {
        wit::SteelLongitudinalStiffeners {
            count: self.count.to(),
            web_thickness: self.web_thickness.to(),
            inertia: self.inertia.to(),
        }
    }
}

impl To<SteelLongitudinalStiffeners> for wit::SteelLongitudinalStiffeners {
    fn to(self) -> SteelLongitudinalStiffeners {
        SteelLongitudinalStiffeners {
            count: self.count.to(),
            web_thickness: self.web_thickness.to(),
            inertia: self.inertia.to(),
        }
    }
}

impl To<wit::SteelPanelPlates> for SteelPanelPlates {
    fn to(self) -> wit::SteelPanelPlates {
        wit::SteelPanelPlates {
            web: self.web.to(),
            thickness: self.thickness.to(),
            width: self.width.to(),
            both_sides: self.both_sides.to(),
        }
    }
}

impl To<SteelPanelPlates> for wit::SteelPanelPlates {
    fn to(self) -> SteelPanelPlates {
        SteelPanelPlates {
            web: self.web.to(),
            thickness: self.thickness.to(),
            width: self.width.to(),
            both_sides: self.both_sides.to(),
        }
    }
}

impl To<wit::SteelPlate> for SteelPlate {
    fn to(self) -> wit::SteelPlate {
        match self {
            SteelPlate::Outstand => wit::SteelPlate::Outstand,
            SteelPlate::Internal { compressed, stress_ratio } => wit::SteelPlate::Internal(wit::SteelPlateInternal { compressed: compressed.to(), stress_ratio: stress_ratio.to() }),
            SteelPlate::RoundTube => wit::SteelPlate::RoundTube,
        }
    }
}

impl To<SteelPlate> for wit::SteelPlate {
    fn to(self) -> SteelPlate {
        match self {
            wit::SteelPlate::Outstand => SteelPlate::Outstand,
            wit::SteelPlate::Internal(value) => SteelPlate::Internal { compressed: value.compressed.to(), stress_ratio: value.stress_ratio.to() },
            wit::SteelPlate::RoundTube => SteelPlate::RoundTube,
        }
    }
}

impl To<wit::SteelReference> for SteelReference {
    fn to(self) -> wit::SteelReference {
        wit::SteelReference {
            yield_strength: self.yield_strength.to(),
            plate_slenderness: self.plate_slenderness.to(),
        }
    }
}

impl To<SteelReference> for wit::SteelReference {
    fn to(self) -> SteelReference {
        SteelReference {
            yield_strength: self.yield_strength.to(),
            plate_slenderness: self.plate_slenderness.to(),
        }
    }
}

impl To<wit::SteelShearSection> for SteelShearSection {
    fn to(self) -> wit::SteelShearSection {
        wit::SteelShearSection {
            shape: self.shape.to(),
            area: self.area.to(),
            height: self.height.to(),
            width: self.width.to(),
            flange: self.flange.to(),
            web: self.web.to(),
        }
    }
}

impl To<SteelShearSection> for wit::SteelShearSection {
    fn to(self) -> SteelShearSection {
        SteelShearSection {
            shape: self.shape.to(),
            area: self.area.to(),
            height: self.height.to(),
            width: self.width.to(),
            flange: self.flange.to(),
            web: self.web.to(),
        }
    }
}

impl To<wit::SteelShearShape> for SteelShearShape {
    fn to(self) -> wit::SteelShearShape {
        match self {
            SteelShearShape::Solid => wit::SteelShearShape::Solid,
            SteelShearShape::I => wit::SteelShearShape::I,
            SteelShearShape::Channel => wit::SteelShearShape::Channel,
            SteelShearShape::Tee => wit::SteelShearShape::Tee,
            SteelShearShape::RectangularTube => wit::SteelShearShape::RectangularTube,
            SteelShearShape::RoundTube => wit::SteelShearShape::RoundTube,
            SteelShearShape::Angle => wit::SteelShearShape::Angle,
        }
    }
}

impl To<SteelShearShape> for wit::SteelShearShape {
    fn to(self) -> SteelShearShape {
        match self {
            wit::SteelShearShape::Solid => SteelShearShape::Solid,
            wit::SteelShearShape::I => SteelShearShape::I,
            wit::SteelShearShape::Channel => SteelShearShape::Channel,
            wit::SteelShearShape::Tee => SteelShearShape::Tee,
            wit::SteelShearShape::RectangularTube => SteelShearShape::RectangularTube,
            wit::SteelShearShape::RoundTube => SteelShearShape::RoundTube,
            wit::SteelShearShape::Angle => SteelShearShape::Angle,
        }
    }
}

impl To<wit::SteelTStub> for SteelTStub {
    fn to(self) -> wit::SteelTStub {
        wit::SteelTStub {
            gauge: self.gauge.to(),
            web_thickness: self.web_thickness.to(),
            edge_distance: self.edge_distance.to(),
            flange_thickness: self.flange_thickness.to(),
            effective_lengths: self.effective_lengths.to(),
            yield_strength: self.yield_strength.to(),
            partial_factor: self.partial_factor.to(),
            bolts: self.bolts.to(),
        }
    }
}

impl To<SteelTStub> for wit::SteelTStub {
    fn to(self) -> SteelTStub {
        SteelTStub {
            gauge: self.gauge.to(),
            web_thickness: self.web_thickness.to(),
            edge_distance: self.edge_distance.to(),
            flange_thickness: self.flange_thickness.to(),
            effective_lengths: self.effective_lengths.to(),
            yield_strength: self.yield_strength.to(),
            partial_factor: self.partial_factor.to(),
            bolts: self.bolts.to(),
        }
    }
}

impl To<wit::SteelTStubResistance> for SteelTStubResistance {
    fn to(self) -> wit::SteelTStubResistance {
        wit::SteelTStubResistance {
            lever_arm: self.lever_arm.to(),
            edge_distance: self.edge_distance.to(),
            plastic_moments: self.plastic_moments.to(),
            modes: self.modes.to(),
        }
    }
}

impl To<SteelTStubResistance> for wit::SteelTStubResistance {
    fn to(self) -> SteelTStubResistance {
        SteelTStubResistance {
            lever_arm: self.lever_arm.to(),
            edge_distance: self.edge_distance.to(),
            plastic_moments: self.plastic_moments.to(),
            modes: self.modes.to(),
        }
    }
}

impl To<wit::SteelWebBuckling> for SteelWebBuckling {
    fn to(self) -> wit::SteelWebBuckling {
        wit::SteelWebBuckling {
            strength_ratio: self.strength_ratio.to(),
            hardening: self.hardening.to(),
            rigid_end_posts: self.rigid_end_posts.to(),
        }
    }
}

impl To<SteelWebBuckling> for wit::SteelWebBuckling {
    fn to(self) -> SteelWebBuckling {
        SteelWebBuckling {
            strength_ratio: self.strength_ratio.to(),
            hardening: self.hardening.to(),
            rigid_end_posts: self.rigid_end_posts.to(),
        }
    }
}

impl To<wit::SteelWebPanel> for SteelWebPanel {
    fn to(self) -> wit::SteelWebPanel {
        wit::SteelWebPanel {
            height: self.height.to(),
            length: self.length.to(),
            longitudinal: self.longitudinal.to(),
        }
    }
}

impl To<SteelWebPanel> for wit::SteelWebPanel {
    fn to(self) -> SteelWebPanel {
        SteelWebPanel {
            height: self.height.to(),
            length: self.length.to(),
            longitudinal: self.longitudinal.to(),
        }
    }
}

impl To<wit::SteelWebReduction> for SteelWebReduction {
    fn to(self) -> wit::SteelWebReduction {
        wit::SteelWebReduction {
            slenderness: self.slenderness.to(),
            reduction: self.reduction.to(),
        }
    }
}

impl To<SteelWebReduction> for wit::SteelWebReduction {
    fn to(self) -> SteelWebReduction {
        SteelWebReduction {
            slenderness: self.slenderness.to(),
            reduction: self.reduction.to(),
        }
    }
}

impl To<wit::StrengthenedMaterial> for StrengthenedMaterial {
    fn to(self) -> wit::StrengthenedMaterial {
        match self {
            StrengthenedMaterial::Concrete => wit::StrengthenedMaterial::Concrete,
            StrengthenedMaterial::Masonry => wit::StrengthenedMaterial::Masonry,
        }
    }
}

impl To<StrengthenedMaterial> for wit::StrengthenedMaterial {
    fn to(self) -> StrengthenedMaterial {
        match self {
            wit::StrengthenedMaterial::Concrete => StrengthenedMaterial::Concrete,
            wit::StrengthenedMaterial::Masonry => StrengthenedMaterial::Masonry,
        }
    }
}

impl To<wit::StructureBehaviour> for StructureBehaviour {
    fn to(self) -> wit::StructureBehaviour {
        wit::StructureBehaviour {
            structure: self.structure.to(),
            system: self.system.to(),
            layout: self.layout.to(),
            ductility: self.ductility.to(),
            bracings: self.bracings.to(),
            eccentric: self.eccentric.to(),
            regular_plan: self.regular_plan.to(),
            q0: self.q0.to(),
            overstrength_ratio: self.overstrength_ratio.to(),
            wall_factor: self.wall_factor.to(),
            walls: self.walls.to(),
            wall_slenderness: self.wall_slenderness.to(),
        }
    }
}

impl To<StructureBehaviour> for wit::StructureBehaviour {
    fn to(self) -> StructureBehaviour {
        StructureBehaviour {
            structure: self.structure.to(),
            system: self.system.to(),
            layout: self.layout.to(),
            ductility: self.ductility.to(),
            bracings: self.bracings.to(),
            eccentric: self.eccentric.to(),
            regular_plan: self.regular_plan.to(),
            q0: self.q0.to(),
            overstrength_ratio: self.overstrength_ratio.to(),
            wall_factor: self.wall_factor.to(),
            walls: self.walls.to(),
            wall_slenderness: self.wall_slenderness.to(),
        }
    }
}

impl To<wit::StructureBehaviourReading> for StructureBehaviourReading {
    fn to(self) -> wit::StructureBehaviourReading {
        wit::StructureBehaviourReading {
            overstrength_ratio: self.overstrength_ratio.to(),
            open: self.open.to(),
        }
    }
}

impl To<StructureBehaviourReading> for wit::StructureBehaviourReading {
    fn to(self) -> StructureBehaviourReading {
        StructureBehaviourReading {
            overstrength_ratio: self.overstrength_ratio.to(),
            open: self.open.to(),
        }
    }
}

impl To<wit::TimberBeamScheme> for TimberBeamScheme {
    fn to(self) -> wit::TimberBeamScheme {
        match self {
            TimberBeamScheme::SimplySupported => wit::TimberBeamScheme::SimplySupported,
            TimberBeamScheme::Cantilever => wit::TimberBeamScheme::Cantilever,
        }
    }
}

impl To<TimberBeamScheme> for wit::TimberBeamScheme {
    fn to(self) -> TimberBeamScheme {
        match self {
            wit::TimberBeamScheme::SimplySupported => TimberBeamScheme::SimplySupported,
            wit::TimberBeamScheme::Cantilever => TimberBeamScheme::Cantilever,
        }
    }
}

impl To<wit::TimberBracingParameters> for TimberBracingParameters {
    fn to(self) -> wit::TimberBracingParameters {
        wit::TimberBracingParameters {
            ks: self.ks.to(),
            kf1: self.kf1.to(),
            kf2: self.kf2.to(),
            kf3: self.kf3.to(),
            reference_span: self.reference_span.to(),
            deflection_ratio: self.deflection_ratio.to(),
        }
    }
}

impl To<TimberBracingParameters> for wit::TimberBracingParameters {
    fn to(self) -> TimberBracingParameters {
        TimberBracingParameters {
            ks: self.ks.to(),
            kf1: self.kf1.to(),
            kf2: self.kf2.to(),
            kf3: self.kf3.to(),
            reference_span: self.reference_span.to(),
            deflection_ratio: self.deflection_ratio.to(),
        }
    }
}

impl To<wit::TimberColumnType> for TimberColumnType {
    fn to(self) -> wit::TimberColumnType {
        match self {
            TimberColumnType::Solid => wit::TimberColumnType::Solid,
            TimberColumnType::Glulam => wit::TimberColumnType::Glulam,
        }
    }
}

impl To<TimberColumnType> for wit::TimberColumnType {
    fn to(self) -> TimberColumnType {
        match self {
            wit::TimberColumnType::Solid => TimberColumnType::Solid,
            wit::TimberColumnType::Glulam => TimberColumnType::Glulam,
        }
    }
}

impl To<wit::TimberInteraction> for TimberInteraction {
    fn to(self) -> wit::TimberInteraction {
        wit::TimberInteraction {
            bending_factor: self.bending_factor.to(),
            axial_term: self.axial_term.to(),
            expressions: self.expressions.to(),
        }
    }
}

impl To<TimberInteraction> for wit::TimberInteraction {
    fn to(self) -> TimberInteraction {
        TimberInteraction {
            bending_factor: self.bending_factor.to(),
            axial_term: self.axial_term.to(),
            expressions: self.expressions.to(),
        }
    }
}

impl To<wit::TimberLoadPattern> for TimberLoadPattern {
    fn to(self) -> wit::TimberLoadPattern {
        match self {
            TimberLoadPattern::ConstantMoment => wit::TimberLoadPattern::ConstantMoment,
            TimberLoadPattern::UniformLoad => wit::TimberLoadPattern::UniformLoad,
            TimberLoadPattern::MidspanPointLoad => wit::TimberLoadPattern::MidspanPointLoad,
            TimberLoadPattern::FreeEndPointLoad => wit::TimberLoadPattern::FreeEndPointLoad,
        }
    }
}

impl To<TimberLoadPattern> for wit::TimberLoadPattern {
    fn to(self) -> TimberLoadPattern {
        match self {
            wit::TimberLoadPattern::ConstantMoment => TimberLoadPattern::ConstantMoment,
            wit::TimberLoadPattern::UniformLoad => TimberLoadPattern::UniformLoad,
            wit::TimberLoadPattern::MidspanPointLoad => TimberLoadPattern::MidspanPointLoad,
            wit::TimberLoadPattern::FreeEndPointLoad => TimberLoadPattern::FreeEndPointLoad,
        }
    }
}

impl To<wit::TimberLoadPosition> for TimberLoadPosition {
    fn to(self) -> wit::TimberLoadPosition {
        match self {
            TimberLoadPosition::Centroid => wit::TimberLoadPosition::Centroid,
            TimberLoadPosition::CompressionEdge => wit::TimberLoadPosition::CompressionEdge,
            TimberLoadPosition::TensionEdge => wit::TimberLoadPosition::TensionEdge,
        }
    }
}

impl To<TimberLoadPosition> for wit::TimberLoadPosition {
    fn to(self) -> TimberLoadPosition {
        match self {
            wit::TimberLoadPosition::Centroid => TimberLoadPosition::Centroid,
            wit::TimberLoadPosition::CompressionEdge => TimberLoadPosition::CompressionEdge,
            wit::TimberLoadPosition::TensionEdge => TimberLoadPosition::TensionEdge,
        }
    }
}

impl To<wit::TimberProduct> for TimberProduct {
    fn to(self) -> wit::TimberProduct {
        match self {
            TimberProduct::Solid => wit::TimberProduct::Solid,
            TimberProduct::GluedLaminated => wit::TimberProduct::GluedLaminated,
        }
    }
}

impl To<TimberProduct> for wit::TimberProduct {
    fn to(self) -> TimberProduct {
        match self {
            wit::TimberProduct::Solid => TimberProduct::Solid,
            wit::TimberProduct::GluedLaminated => TimberProduct::GluedLaminated,
        }
    }
}

impl To<wit::TimberReduction> for TimberReduction {
    fn to(self) -> wit::TimberReduction {
        wit::TimberReduction {
            factor: self.factor.to(),
            required: self.required.to(),
        }
    }
}

impl To<TimberReduction> for wit::TimberReduction {
    fn to(self) -> TimberReduction {
        TimberReduction {
            factor: self.factor.to(),
            required: self.required.to(),
        }
    }
}

impl To<wit::TimberSectionShape> for TimberSectionShape {
    fn to(self) -> wit::TimberSectionShape {
        match self {
            TimberSectionShape::Rectangular => wit::TimberSectionShape::Rectangular,
            TimberSectionShape::Circular => wit::TimberSectionShape::Circular,
            TimberSectionShape::Other => wit::TimberSectionShape::Other,
        }
    }
}

impl To<TimberSectionShape> for wit::TimberSectionShape {
    fn to(self) -> TimberSectionShape {
        match self {
            wit::TimberSectionShape::Rectangular => TimberSectionShape::Rectangular,
            wit::TimberSectionShape::Circular => TimberSectionShape::Circular,
            wit::TimberSectionShape::Other => TimberSectionShape::Other,
        }
    }
}

impl To<wit::TimberStressRatios> for TimberStressRatios {
    fn to(self) -> wit::TimberStressRatios {
        wit::TimberStressRatios {
            axial: self.axial.to(),
            bending: self.bending.to(),
        }
    }
}

impl To<TimberStressRatios> for wit::TimberStressRatios {
    fn to(self) -> TimberStressRatios {
        TimberStressRatios {
            axial: self.axial.to(),
            bending: self.bending.to(),
        }
    }
}

impl To<wit::UsageClass> for UsageClass {
    fn to(self) -> wit::UsageClass {
        match self {
            UsageClass::I => wit::UsageClass::I,
            UsageClass::II => wit::UsageClass::Ii,
            UsageClass::III => wit::UsageClass::Iii,
            UsageClass::IV => wit::UsageClass::Iv,
        }
    }
}

impl To<UsageClass> for wit::UsageClass {
    fn to(self) -> UsageClass {
        match self {
            wit::UsageClass::I => UsageClass::I,
            wit::UsageClass::Ii => UsageClass::II,
            wit::UsageClass::Iii => UsageClass::III,
            wit::UsageClass::Iv => UsageClass::IV,
        }
    }
}

impl To<wit::UseCategory> for UseCategory {
    fn to(self) -> wit::UseCategory {
        match self {
            UseCategory::A => wit::UseCategory::A,
            UseCategory::B => wit::UseCategory::B,
            UseCategory::C => wit::UseCategory::C,
            UseCategory::D => wit::UseCategory::D,
            UseCategory::E => wit::UseCategory::E,
            UseCategory::F => wit::UseCategory::F,
            UseCategory::G => wit::UseCategory::G,
            UseCategory::H => wit::UseCategory::H,
            UseCategory::Wind => wit::UseCategory::Wind,
            UseCategory::SnowLow => wit::UseCategory::SnowLow,
            UseCategory::SnowHigh => wit::UseCategory::SnowHigh,
            UseCategory::Thermal => wit::UseCategory::Thermal,
        }
    }
}

impl To<UseCategory> for wit::UseCategory {
    fn to(self) -> UseCategory {
        match self {
            wit::UseCategory::A => UseCategory::A,
            wit::UseCategory::B => UseCategory::B,
            wit::UseCategory::C => UseCategory::C,
            wit::UseCategory::D => UseCategory::D,
            wit::UseCategory::E => UseCategory::E,
            wit::UseCategory::F => UseCategory::F,
            wit::UseCategory::G => UseCategory::G,
            wit::UseCategory::H => UseCategory::H,
            wit::UseCategory::Wind => UseCategory::Wind,
            wit::UseCategory::SnowLow => UseCategory::SnowLow,
            wit::UseCategory::SnowHigh => UseCategory::SnowHigh,
            wit::UseCategory::Thermal => UseCategory::Thermal,
        }
    }
}

impl To<wit::VerticalComponentLimits> for VerticalComponentLimits {
    fn to(self) -> wit::VerticalComponentLimits {
        wit::VerticalComponentLimits {
            ground_acceleration: self.ground_acceleration.to(),
            span: self.span.to(),
            cantilever: self.cantilever.to(),
        }
    }
}

impl To<VerticalComponentLimits> for wit::VerticalComponentLimits {
    fn to(self) -> VerticalComponentLimits {
        VerticalComponentLimits {
            ground_acceleration: self.ground_acceleration.to(),
            span: self.span.to(),
            cantilever: self.cantilever.to(),
        }
    }
}

impl To<wit::WallShearGrowth> for WallShearGrowth {
    fn to(self) -> wit::WallShearGrowth {
        wit::WallShearGrowth {
            slender: self.slender.to(),
            behaviour_factor: self.behaviour_factor.to(),
            overstrength: self.overstrength.to(),
            moment_ratio: self.moment_ratio.to(),
            spectrum_ratio: self.spectrum_ratio.to(),
        }
    }
}

impl To<WallShearGrowth> for wit::WallShearGrowth {
    fn to(self) -> WallShearGrowth {
        WallShearGrowth {
            slender: self.slender.to(),
            behaviour_factor: self.behaviour_factor.to(),
            overstrength: self.overstrength.to(),
            moment_ratio: self.moment_ratio.to(),
            spectrum_ratio: self.spectrum_ratio.to(),
        }
    }
}

impl To<wit::WallSliding> for WallSliding {
    fn to(self) -> wit::WallSliding {
        wit::WallSliding {
            height: self.height.to(),
            vertical_area: self.vertical_area.to(),
            inclined_area: self.inclined_area.to(),
            inclined_angle: self.inclined_angle.to(),
            length: self.length.to(),
            thickness: self.thickness.to(),
            neutral_axis_ratio: self.neutral_axis_ratio.to(),
            axial_compression: self.axial_compression.to(),
            moment: self.moment.to(),
            characteristic_strength: self.characteristic_strength.to(),
            design_strength: self.design_strength.to(),
            bar_strength: self.bar_strength.to(),
        }
    }
}

impl To<WallSliding> for wit::WallSliding {
    fn to(self) -> WallSliding {
        WallSliding {
            height: self.height.to(),
            vertical_area: self.vertical_area.to(),
            inclined_area: self.inclined_area.to(),
            inclined_angle: self.inclined_angle.to(),
            length: self.length.to(),
            thickness: self.thickness.to(),
            neutral_axis_ratio: self.neutral_axis_ratio.to(),
            axial_compression: self.axial_compression.to(),
            moment: self.moment.to(),
            characteristic_strength: self.characteristic_strength.to(),
            design_strength: self.design_strength.to(),
            bar_strength: self.bar_strength.to(),
        }
    }
}

impl To<wit::WallSlidingResistance> for WallSlidingResistance {
    fn to(self) -> wit::WallSlidingResistance {
        wit::WallSlidingResistance {
            dowels: self.dowels.to(),
            inclined: self.inclined.to(),
            friction: self.friction.to(),
            inclined_share: self.inclined_share.to(),
            inclined_due: self.inclined_due.to(),
        }
    }
}

impl To<WallSlidingResistance> for wit::WallSlidingResistance {
    fn to(self) -> WallSlidingResistance {
        WallSlidingResistance {
            dowels: self.dowels.to(),
            inclined: self.inclined.to(),
            friction: self.friction.to(),
            inclined_share: self.inclined_share.to(),
            inclined_due: self.inclined_due.to(),
        }
    }
}

impl To<wit::WallWeb> for WallWeb {
    fn to(self) -> wit::WallWeb {
        wit::WallWeb {
            shear_ratio: self.shear_ratio.to(),
            length: self.length.to(),
            thickness: self.thickness.to(),
            horizontal_ratio: self.horizontal_ratio.to(),
            vertical_ratio: self.vertical_ratio.to(),
            bar_strength: self.bar_strength.to(),
            axial_compression: self.axial_compression.to(),
            dissipative: self.dissipative.to(),
        }
    }
}

impl To<WallWeb> for wit::WallWeb {
    fn to(self) -> WallWeb {
        WallWeb {
            shear_ratio: self.shear_ratio.to(),
            length: self.length.to(),
            thickness: self.thickness.to(),
            horizontal_ratio: self.horizontal_ratio.to(),
            vertical_ratio: self.vertical_ratio.to(),
            bar_strength: self.bar_strength.to(),
            axial_compression: self.axial_compression.to(),
            dissipative: self.dissipative.to(),
        }
    }
}

impl To<wit::WallWebResistance> for WallWebResistance {
    fn to(self) -> wit::WallWebResistance {
        wit::WallWebResistance {
            truss: self.truss.to(),
            concrete_counts: self.concrete_counts.to(),
            horizontal_bars: self.horizontal_bars.to(),
            vertical_demand: self.vertical_demand.to(),
            vertical_capacity: self.vertical_capacity.to(),
        }
    }
}

impl To<WallWebResistance> for wit::WallWebResistance {
    fn to(self) -> WallWebResistance {
        WallWebResistance {
            truss: self.truss.to(),
            concrete_counts: self.concrete_counts.to(),
            horizontal_bars: self.horizontal_bars.to(),
            vertical_demand: self.vertical_demand.to(),
            vertical_capacity: self.vertical_capacity.to(),
        }
    }
}

impl To<wit::WallWebRows> for WallWebRows {
    fn to(self) -> wit::WallWebRows {
        wit::WallWebRows {
            greatest_spacing: self.greatest_spacing.to(),
            greatest_diameter: self.greatest_diameter.to(),
        }
    }
}

impl To<WallWebRows> for wit::WallWebRows {
    fn to(self) -> WallWebRows {
        WallWebRows {
            greatest_spacing: self.greatest_spacing.to(),
            greatest_diameter: self.greatest_diameter.to(),
        }
    }
}

impl To<wit::WebWrap> for WebWrap {
    fn to(self) -> wit::WebWrap {
        wit::WebWrap {
            kind: self.kind.to(),
            closed: self.closed.to(),
            beam: self.beam.to(),
            compressed_below: self.compressed_below.to(),
            anchored: self.anchored.to(),
        }
    }
}

impl To<WebWrap> for wit::WebWrap {
    fn to(self) -> WebWrap {
        WebWrap {
            kind: self.kind.to(),
            closed: self.closed.to(),
            beam: self.beam.to(),
            compressed_below: self.compressed_below.to(),
            anchored: self.anchored.to(),
        }
    }
}

impl To<wit::WindCanopy> for WindCanopy {
    fn to(self) -> wit::WindCanopy {
        wit::WindCanopy {
            zone: self.zone.to(),
            degrees: self.degrees.to(),
            place: self.place.to(),
        }
    }
}

impl To<WindCanopy> for wit::WindCanopy {
    fn to(self) -> WindCanopy {
        WindCanopy {
            zone: self.zone.to(),
            degrees: self.degrees.to(),
            place: self.place.to(),
        }
    }
}

impl To<wit::WindCanopyPitches> for WindCanopyPitches {
    fn to(self) -> wit::WindCanopyPitches {
        match self {
            WindCanopyPitches::Both => wit::WindCanopyPitches::Both,
            WindCanopyPitches::Windward => wit::WindCanopyPitches::Windward,
            WindCanopyPitches::Leeward => wit::WindCanopyPitches::Leeward,
        }
    }
}

impl To<WindCanopyPitches> for wit::WindCanopyPitches {
    fn to(self) -> WindCanopyPitches {
        match self {
            wit::WindCanopyPitches::Both => WindCanopyPitches::Both,
            wit::WindCanopyPitches::Windward => WindCanopyPitches::Windward,
            wit::WindCanopyPitches::Leeward => WindCanopyPitches::Leeward,
        }
    }
}

impl To<wit::WindCanopyZone> for WindCanopyZone {
    fn to(self) -> wit::WindCanopyZone {
        match self {
            WindCanopyZone::SingleWindwardHalf => wit::WindCanopyZone::SingleWindwardHalf,
            WindCanopyZone::SingleLeewardHalf => wit::WindCanopyZone::SingleLeewardHalf,
            WindCanopyZone::DoubleWindward => wit::WindCanopyZone::DoubleWindward,
            WindCanopyZone::DoubleLeeward => wit::WindCanopyZone::DoubleLeeward,
        }
    }
}

impl To<WindCanopyZone> for wit::WindCanopyZone {
    fn to(self) -> WindCanopyZone {
        match self {
            wit::WindCanopyZone::SingleWindwardHalf => WindCanopyZone::SingleWindwardHalf,
            wit::WindCanopyZone::SingleLeewardHalf => WindCanopyZone::SingleLeewardHalf,
            wit::WindCanopyZone::DoubleWindward => WindCanopyZone::DoubleWindward,
            wit::WindCanopyZone::DoubleLeeward => WindCanopyZone::DoubleLeeward,
        }
    }
}

impl To<wit::WindDirection> for WindDirection {
    fn to(self) -> wit::WindDirection {
        match self {
            WindDirection::PositiveX => wit::WindDirection::PositiveX,
            WindDirection::NegativeX => wit::WindDirection::NegativeX,
            WindDirection::PositiveY => wit::WindDirection::PositiveY,
            WindDirection::NegativeY => wit::WindDirection::NegativeY,
        }
    }
}

impl To<WindDirection> for wit::WindDirection {
    fn to(self) -> WindDirection {
        match self {
            wit::WindDirection::PositiveX => WindDirection::PositiveX,
            wit::WindDirection::NegativeX => WindDirection::NegativeX,
            wit::WindDirection::PositiveY => WindDirection::PositiveY,
            wit::WindDirection::NegativeY => WindDirection::NegativeY,
        }
    }
}

impl To<wit::WindDome> for WindDome {
    fn to(self) -> wit::WindDome {
        wit::WindDome {
            place: self.place.to(),
            rise: self.rise.to(),
            diameter: self.diameter.to(),
        }
    }
}

impl To<WindDome> for wit::WindDome {
    fn to(self) -> WindDome {
        WindDome {
            place: self.place.to(),
            rise: self.rise.to(),
            diameter: self.diameter.to(),
        }
    }
}

impl To<wit::WindFace> for WindFace {
    fn to(self) -> wit::WindFace {
        wit::WindFace {
            area: self.area.to(),
            openings: self.openings.to(),
        }
    }
}

impl To<WindFace> for wit::WindFace {
    fn to(self) -> WindFace {
        WindFace {
            area: self.area.to(),
            openings: self.openings.to(),
        }
    }
}

impl To<wit::WindInput> for WindInput {
    fn to(self) -> wit::WindInput {
        wit::WindInput {
            zone: self.zone.to(),
            altitude: self.altitude.to(),
            exposure: self.exposure.to(),
            height: self.height.to(),
            width: self.width.to(),
            depth: self.depth.to(),
            topographic_coefficient: self.topographic_coefficient.to(),
            return_period: self.return_period.to(),
            dynamic_coefficient: self.dynamic_coefficient.to(),
            windward_pressure_coefficient: self.windward_pressure_coefficient.to(),
            leeward_pressure_coefficient: self.leeward_pressure_coefficient.to(),
            side_pressure_coefficient: self.side_pressure_coefficient.to(),
            roof_pressure: self.roof_pressure.to(),
            openings: self.openings.to(),
            internal_pressure_coefficient: self.internal_pressure_coefficient.to(),
            canopy_blockage: self.canopy_blockage.to(),
            canopy_pitches: self.canopy_pitches.to(),
            friction_coefficient: self.friction_coefficient.to(),
            direction: self.direction.to(),
        }
    }
}

impl To<WindInput> for wit::WindInput {
    fn to(self) -> WindInput {
        WindInput {
            zone: self.zone.to(),
            altitude: self.altitude.to(),
            exposure: self.exposure.to(),
            height: self.height.to(),
            width: self.width.to(),
            depth: self.depth.to(),
            topographic_coefficient: self.topographic_coefficient.to(),
            return_period: self.return_period.to(),
            dynamic_coefficient: self.dynamic_coefficient.to(),
            windward_pressure_coefficient: self.windward_pressure_coefficient.to(),
            leeward_pressure_coefficient: self.leeward_pressure_coefficient.to(),
            side_pressure_coefficient: self.side_pressure_coefficient.to(),
            roof_pressure: self.roof_pressure.to(),
            openings: self.openings.to(),
            internal_pressure_coefficient: self.internal_pressure_coefficient.to(),
            canopy_blockage: self.canopy_blockage.to(),
            canopy_pitches: self.canopy_pitches.to(),
            friction_coefficient: self.friction_coefficient.to(),
            direction: self.direction.to(),
        }
    }
}

impl To<wit::WindOpenings> for WindOpenings {
    fn to(self) -> wit::WindOpenings {
        wit::WindOpenings {
            negative_x: self.negative_x.to(),
            positive_x: self.positive_x.to(),
            negative_y: self.negative_y.to(),
            positive_y: self.positive_y.to(),
            roof: self.roof.to(),
        }
    }
}

impl To<WindOpenings> for wit::WindOpenings {
    fn to(self) -> WindOpenings {
        WindOpenings {
            negative_x: self.negative_x.to(),
            positive_x: self.positive_x.to(),
            negative_y: self.negative_y.to(),
            positive_y: self.positive_y.to(),
            roof: self.roof.to(),
        }
    }
}

impl To<wit::WindPitch> for WindPitch {
    fn to(self) -> wit::WindPitch {
        wit::WindPitch {
            zone: self.zone.to(),
            degrees: self.degrees.to(),
            row: self.row.to(),
        }
    }
}

impl To<WindPitch> for wit::WindPitch {
    fn to(self) -> WindPitch {
        WindPitch {
            zone: self.zone.to(),
            degrees: self.degrees.to(),
            row: self.row.to(),
        }
    }
}

impl To<wit::WindPitchRow> for WindPitchRow {
    fn to(self) -> wit::WindPitchRow {
        match self {
            WindPitchRow::Alone => wit::WindPitchRow::Alone,
            WindPitchRow::Sawtooth(value) => wit::WindPitchRow::Sawtooth(value.to()),
            WindPitchRow::Gables(value) => wit::WindPitchRow::Gables(value.to()),
            WindPitchRow::Valleys(value) => wit::WindPitchRow::Valleys(value.to()),
        }
    }
}

impl To<WindPitchRow> for wit::WindPitchRow {
    fn to(self) -> WindPitchRow {
        match self {
            wit::WindPitchRow::Alone => WindPitchRow::Alone,
            wit::WindPitchRow::Sawtooth(value) => WindPitchRow::Sawtooth(value.to()),
            wit::WindPitchRow::Gables(value) => WindPitchRow::Gables(value.to()),
            wit::WindPitchRow::Valleys(value) => WindPitchRow::Valleys(value.to()),
        }
    }
}

impl To<wit::WindPitchZone> for WindPitchZone {
    fn to(self) -> wit::WindPitchZone {
        match self {
            WindPitchZone::Windward => wit::WindPitchZone::Windward,
            WindPitchZone::Leeward => wit::WindPitchZone::Leeward,
            WindPitchZone::SingleStrip => wit::WindPitchZone::SingleStrip,
            WindPitchZone::SingleRest => wit::WindPitchZone::SingleRest,
            WindPitchZone::DoubleStrip => wit::WindPitchZone::DoubleStrip,
            WindPitchZone::DoubleRest => wit::WindPitchZone::DoubleRest,
            WindPitchZone::HipSide => wit::WindPitchZone::HipSide,
        }
    }
}

impl To<WindPitchZone> for wit::WindPitchZone {
    fn to(self) -> WindPitchZone {
        match self {
            wit::WindPitchZone::Windward => WindPitchZone::Windward,
            wit::WindPitchZone::Leeward => WindPitchZone::Leeward,
            wit::WindPitchZone::SingleStrip => WindPitchZone::SingleStrip,
            wit::WindPitchZone::SingleRest => WindPitchZone::SingleRest,
            wit::WindPitchZone::DoubleStrip => WindPitchZone::DoubleStrip,
            wit::WindPitchZone::DoubleRest => WindPitchZone::DoubleRest,
            wit::WindPitchZone::HipSide => WindPitchZone::HipSide,
        }
    }
}

impl To<wit::WindRoofPressure> for WindRoofPressure {
    fn to(self) -> wit::WindRoofPressure {
        match self {
            WindRoofPressure::Suction => wit::WindRoofPressure::Suction,
            WindRoofPressure::Pressure => wit::WindRoofPressure::Pressure,
        }
    }
}

impl To<WindRoofPressure> for wit::WindRoofPressure {
    fn to(self) -> WindRoofPressure {
        match self {
            wit::WindRoofPressure::Suction => WindRoofPressure::Suction,
            wit::WindRoofPressure::Pressure => WindRoofPressure::Pressure,
        }
    }
}

impl To<wit::WindRoofRule> for WindRoofRule {
    fn to(self) -> wit::WindRoofRule {
        wit::WindRoofRule {
            flat_slope: self.flat_slope.to(),
            steepest_pitch: self.steepest_pitch.to(),
            by_windward_slope: self.by_windward_slope.to(),
            windward_strip: self.windward_strip.to(),
            steepest_canopy: self.steepest_canopy.to(),
            canopy_along_as_flat: self.canopy_along_as_flat.to(),
            canopy_leeward_half_bare: self.canopy_leeward_half_bare.to(),
            flattest_vault: self.flattest_vault.to(),
            vault_zones: self.vault_zones.to(),
            vault_along_as_flat: self.vault_along_as_flat.to(),
            round_lower_zone: self.round_lower_zone.to(),
        }
    }
}

impl To<WindRoofRule> for wit::WindRoofRule {
    fn to(self) -> WindRoofRule {
        WindRoofRule {
            flat_slope: self.flat_slope.to(),
            steepest_pitch: self.steepest_pitch.to(),
            by_windward_slope: self.by_windward_slope.to(),
            windward_strip: self.windward_strip.to(),
            steepest_canopy: self.steepest_canopy.to(),
            canopy_along_as_flat: self.canopy_along_as_flat.to(),
            canopy_leeward_half_bare: self.canopy_leeward_half_bare.to(),
            flattest_vault: self.flattest_vault.to(),
            vault_zones: self.vault_zones.to(),
            vault_along_as_flat: self.vault_along_as_flat.to(),
            round_lower_zone: self.round_lower_zone.to(),
        }
    }
}

impl To<wit::WindRound> for WindRound {
    fn to(self) -> wit::WindRound {
        wit::WindRound {
            degrees: self.degrees.to(),
            diameter: self.diameter.to(),
            lower: self.lower.to(),
        }
    }
}

impl To<WindRound> for wit::WindRound {
    fn to(self) -> WindRound {
        WindRound {
            degrees: self.degrees.to(),
            diameter: self.diameter.to(),
            lower: self.lower.to(),
        }
    }
}

impl To<wit::WindSide> for WindSide {
    fn to(self) -> wit::WindSide {
        match self {
            WindSide::None => wit::WindSide::None,
            WindSide::Windward => wit::WindSide::Windward,
            WindSide::Leeward => wit::WindSide::Leeward,
            WindSide::Parallel => wit::WindSide::Parallel,
            WindSide::RoofWindward => wit::WindSide::RoofWindward,
            WindSide::Roof => wit::WindSide::Roof,
            WindSide::Pitch(value) => wit::WindSide::Pitch(value.to()),
            WindSide::Canopy(value) => wit::WindSide::Canopy(value.to()),
            WindSide::Vault(value) => wit::WindSide::Vault(value.to()),
            WindSide::Dome(value) => wit::WindSide::Dome(value.to()),
            WindSide::Round(value) => wit::WindSide::Round(value.to()),
        }
    }
}

impl To<WindSide> for wit::WindSide {
    fn to(self) -> WindSide {
        match self {
            wit::WindSide::None => WindSide::None,
            wit::WindSide::Windward => WindSide::Windward,
            wit::WindSide::Leeward => WindSide::Leeward,
            wit::WindSide::Parallel => WindSide::Parallel,
            wit::WindSide::RoofWindward => WindSide::RoofWindward,
            wit::WindSide::Roof => WindSide::Roof,
            wit::WindSide::Pitch(value) => WindSide::Pitch(value.to()),
            wit::WindSide::Canopy(value) => WindSide::Canopy(value.to()),
            wit::WindSide::Vault(value) => WindSide::Vault(value.to()),
            wit::WindSide::Dome(value) => WindSide::Dome(value.to()),
            wit::WindSide::Round(value) => WindSide::Round(value.to()),
        }
    }
}

impl To<wit::WindVault> for WindVault {
    fn to(self) -> wit::WindVault {
        wit::WindVault {
            zone: self.zone.to(),
            rise: self.rise.to(),
            span: self.span.to(),
        }
    }
}

impl To<WindVault> for wit::WindVault {
    fn to(self) -> WindVault {
        WindVault {
            zone: self.zone.to(),
            rise: self.rise.to(),
            span: self.span.to(),
        }
    }
}

impl To<wit::WindVaultZone> for WindVaultZone {
    fn to(self) -> wit::WindVaultZone {
        match self {
            WindVaultZone::Windward => wit::WindVaultZone::Windward,
            WindVaultZone::Middle => wit::WindVaultZone::Middle,
            WindVaultZone::Leeward => wit::WindVaultZone::Leeward,
        }
    }
}

impl To<WindVaultZone> for wit::WindVaultZone {
    fn to(self) -> WindVaultZone {
        match self {
            wit::WindVaultZone::Windward => WindVaultZone::Windward,
            wit::WindVaultZone::Middle => WindVaultZone::Middle,
            wit::WindVaultZone::Leeward => WindVaultZone::Leeward,
        }
    }
}

impl To<wit::RuledF64> for Ruled<f64> {
    fn to(self) -> wit::RuledF64 {
        wit::RuledF64 { value: self.value.to(), clause: self.clause.to() }
    }
}

impl To<Ruled<f64>> for wit::RuledF64 {
    fn to(self) -> Ruled<f64> {
        Ruled { value: self.value.to(), clause: self.clause.to() }
    }
}
