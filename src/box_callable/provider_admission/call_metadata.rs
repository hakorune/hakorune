//! Typed transport projection for the selected Dynamic V2 AOT call sites.
//!
//! These transport rows are serialized by the MIR JSON emitter.

#[cfg(test)]
use hakorune_runtime::abi::text_scan_aot_export_facts::{
    TextScanAotEntryIdV1, TextScanCallAbiFactV1, TextScanCallOutParameterV1,
    TextScanCallParameterTypeV1, TextScanCallTransportReturnV1, TextScanLeaseCapabilityV1,
    TextScanValueLaneV1, TEXT_SCAN_CALL_ABI_REVISION_V1, TEXT_SCAN_CALL_OUT_WIRE_REVISION_V2,
    TEXT_SCAN_SYMBOL_INDEX_OF_V1, TEXT_SCAN_SYMBOL_SUBSTRING_V1,
};
use crate::mir::a_prime_i64_formal_representation::APrimeI64FormalPhysicalRepresentationProjectionV1;
use crate::mir::a_prime_i64_physical_receipt::APrimeI64LaneV1;
use crate::mir::checked_callout::{
    CheckedCallOutEndCensusV1, CheckedCallOutNormalShapeV1, CheckedCallOutSiteIdV1,
};
use crate::mir::compile_target_capability::APrimeI64TargetStorageLayoutV1;
use crate::mir::module_invocation_identity::ModuleInvocationBrandV1;
use crate::mir::policies::a_prime_i64_callable_storage_layout::APrimeI64CallableStorageLayoutV1;
use crate::mir::{BasicBlockId, EffectMask, ValueId};
use super::aot_admission::TextScanEntryContractV1;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum DynamicV2AotCallRoleV1 {
    Substring,
    IndexOf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DynamicV2AotFormalRoleV1 {
    Src,
    Pos,
    End,
    PredChars,
}

impl DynamicV2AotFormalRoleV1 {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Src => "src",
            Self::Pos => "pos",
            Self::End => "end",
            Self::PredChars => "pred_chars",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DynamicV2AotFormalProjectionV1 {
    role: DynamicV2AotFormalRoleV1,
    value_id: ValueId,
    lane: APrimeI64LaneV1,
}

impl DynamicV2AotFormalProjectionV1 {
    #[cfg(test)]
    pub(crate) const fn new(
        role: DynamicV2AotFormalRoleV1,
        value_id: ValueId,
        lane: APrimeI64LaneV1,
    ) -> Self {
        Self {
            role,
            value_id,
            lane,
        }
    }

    pub(crate) const fn role(self) -> DynamicV2AotFormalRoleV1 {
        self.role
    }

    pub(crate) const fn value_id(self) -> ValueId {
        self.value_id
    }

    pub(crate) const fn lane(self) -> APrimeI64LaneV1 {
        self.lane
    }
}

impl DynamicV2AotCallRoleV1 {
    pub(crate) const fn as_str(&self) -> &'static str {
        match self {
            Self::Substring => "substring",
            Self::IndexOf => "index_of",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct DynamicV2AotCallSiteProjectionV1 {
    role: DynamicV2AotCallRoleV1,
    site_id: CheckedCallOutSiteIdV1,
    entry: TextScanEntryContractV1,
    normal_shape: CheckedCallOutNormalShapeV1,
    outcome_slot: crate::mir::checked_callout::CheckedCallOutOutcomeSlotIdV1,
    normal_result_dst: ValueId,
    effects: EffectMask,
    source_block: BasicBlockId,
    receiver: ValueId,
    arguments: Box<[ValueId]>,
    normal_landing: BasicBlockId,
    fault_landing: BasicBlockId,
    fault_terminal_block: Option<BasicBlockId>,
    normal_result_block: BasicBlockId,
    normal_result_index: usize,
}

impl DynamicV2AotCallSiteProjectionV1 {
    pub(crate) fn role(&self) -> &DynamicV2AotCallRoleV1 {
        &self.role
    }

    pub(crate) const fn site_id(&self) -> CheckedCallOutSiteIdV1 {
        self.site_id
    }

    pub(crate) const fn entry(&self) -> TextScanEntryContractV1 {
        self.entry
    }

    pub(crate) const fn normal_shape(&self) -> CheckedCallOutNormalShapeV1 {
        self.normal_shape
    }

    pub(crate) const fn outcome_slot(
        &self,
    ) -> crate::mir::checked_callout::CheckedCallOutOutcomeSlotIdV1 {
        self.outcome_slot
    }

    pub(crate) const fn normal_result_dst(&self) -> ValueId {
        self.normal_result_dst
    }

    pub(crate) const fn effects(&self) -> EffectMask {
        self.effects
    }

    pub(crate) const fn source_block(&self) -> BasicBlockId {
        self.source_block
    }
    pub(crate) const fn receiver(&self) -> ValueId {
        self.receiver
    }
    pub(crate) fn arguments(&self) -> &[ValueId] {
        &self.arguments
    }
    pub(crate) const fn normal_landing(&self) -> BasicBlockId {
        self.normal_landing
    }
    pub(crate) const fn fault_landing(&self) -> BasicBlockId {
        self.fault_landing
    }
    pub(crate) const fn fault_terminal_block(&self) -> Option<BasicBlockId> {
        self.fault_terminal_block
    }
    pub(crate) const fn normal_result_block(&self) -> BasicBlockId {
        self.normal_result_block
    }
    pub(crate) const fn normal_result_index(&self) -> usize {
        self.normal_result_index
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct DynamicV2AotCallMetadataProjectionV1 {
    schema_version: u32,
    contract_id: &'static str,
    profile: u32,
    abi_revision: u32,
    wire_revision: u32,
    registry_generation: u64,
    plan_stamp: ModuleInvocationBrandV1,
    formal_parameters: [DynamicV2AotFormalProjectionV1; 4],
    formal_physical_representation: APrimeI64FormalPhysicalRepresentationProjectionV1,
    callable_storage_layout: APrimeI64CallableStorageLayoutV1,
    target_storage_layout: APrimeI64TargetStorageLayoutV1,
    return_lane: APrimeI64LaneV1,
    function_effects: EffectMask,
    calls: [DynamicV2AotCallSiteProjectionV1; 2],
    end_facts: Box<[CheckedCallOutEndCensusV1]>,
}

impl DynamicV2AotCallMetadataProjectionV1 {
    pub(crate) const fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub(crate) const fn contract_id(&self) -> &'static str {
        self.contract_id
    }

    pub(crate) const fn profile(&self) -> u32 {
        self.profile
    }

    pub(crate) const fn abi_revision(&self) -> u32 {
        self.abi_revision
    }

    pub(crate) const fn wire_revision(&self) -> u32 {
        self.wire_revision
    }

    pub(crate) const fn registry_generation(&self) -> u64 {
        self.registry_generation
    }

    pub(crate) const fn plan_stamp(&self) -> ModuleInvocationBrandV1 {
        self.plan_stamp
    }

    pub(crate) fn calls(&self) -> &[DynamicV2AotCallSiteProjectionV1; 2] {
        &self.calls
    }

    pub(crate) fn end_facts(&self) -> &[CheckedCallOutEndCensusV1] {
        &self.end_facts
    }

    pub(crate) const fn formal_parameters(&self) -> &[DynamicV2AotFormalProjectionV1; 4] {
        &self.formal_parameters
    }

    pub(crate) const fn return_lane(&self) -> APrimeI64LaneV1 {
        self.return_lane
    }

    pub(crate) const fn callable_storage_layout(&self) -> APrimeI64CallableStorageLayoutV1 {
        self.callable_storage_layout
    }

    pub(crate) const fn target_storage_layout(&self) -> APrimeI64TargetStorageLayoutV1 {
        self.target_storage_layout
    }

    pub(crate) const fn function_effects(&self) -> EffectMask {
        self.function_effects
    }

    #[cfg(test)]
    pub(crate) fn for_test() -> Self {
        let substring_abi = TextScanCallAbiFactV1 {
            entry: TextScanAotEntryIdV1::Substring,
            logical_arity: 2,
            abi_revision: TEXT_SCAN_CALL_ABI_REVISION_V1,
            out_wire_revision: TEXT_SCAN_CALL_OUT_WIRE_REVISION_V2,
            transport_return: TextScanCallTransportReturnV1::U32,
            out_parameter: TextScanCallOutParameterV1::Required,
            parameter_types: &[
                TextScanCallParameterTypeV1::U64,
                TextScanCallParameterTypeV1::I64,
                TextScanCallParameterTypeV1::I64,
                TextScanCallParameterTypeV1::OutPointer,
            ],
        };
        let index_of_abi = TextScanCallAbiFactV1 {
            entry: TextScanAotEntryIdV1::IndexOf,
            logical_arity: 1,
            abi_revision: TEXT_SCAN_CALL_ABI_REVISION_V1,
            out_wire_revision: TEXT_SCAN_CALL_OUT_WIRE_REVISION_V2,
            transport_return: TextScanCallTransportReturnV1::U32,
            out_parameter: TextScanCallOutParameterV1::Required,
            parameter_types: &[
                TextScanCallParameterTypeV1::U64,
                TextScanCallParameterTypeV1::U64,
                TextScanCallParameterTypeV1::OutPointer,
            ],
        };
        let substring = TextScanEntryContractV1::from_fact(
            TextScanAotEntryIdV1::Substring,
            TEXT_SCAN_SYMBOL_SUBSTRING_V1,
            2,
            TextScanValueLaneV1::HostHandle,
            &[
                TextScanValueLaneV1::ImmediateI64,
                TextScanValueLaneV1::ImmediateI64,
            ],
            TextScanValueLaneV1::HostHandle,
            TextScanLeaseCapabilityV1::EndAuthorized,
            substring_abi,
        );
        let index_of = TextScanEntryContractV1::from_fact(
            TextScanAotEntryIdV1::IndexOf,
            TEXT_SCAN_SYMBOL_INDEX_OF_V1,
            1,
            TextScanValueLaneV1::HostHandle,
            &[TextScanValueLaneV1::HostHandle],
            TextScanValueLaneV1::ImmediateI64,
            TextScanLeaseCapabilityV1::None,
            index_of_abi,
        );
        Self {
            schema_version: 2,
            contract_id: "hako.text.scan@1",
            profile: 1,
            abi_revision: 1,
            wire_revision: TEXT_SCAN_CALL_OUT_WIRE_REVISION_V2,
            registry_generation: 7,
            plan_stamp: ModuleInvocationBrandV1::test_with_ordinal(7),
            formal_parameters: [
                DynamicV2AotFormalProjectionV1::new(
                    DynamicV2AotFormalRoleV1::Src,
                    ValueId::new(0),
                    APrimeI64LaneV1::OpaqueHandle,
                ),
                DynamicV2AotFormalProjectionV1::new(
                    DynamicV2AotFormalRoleV1::Pos,
                    ValueId::new(1),
                    APrimeI64LaneV1::ImmediateI64,
                ),
                DynamicV2AotFormalProjectionV1::new(
                    DynamicV2AotFormalRoleV1::End,
                    ValueId::new(2),
                    APrimeI64LaneV1::ImmediateI64,
                ),
                DynamicV2AotFormalProjectionV1::new(
                    DynamicV2AotFormalRoleV1::PredChars,
                    ValueId::new(3),
                    APrimeI64LaneV1::OpaqueHandle,
                ),
            ],
            formal_physical_representation:
                crate::mir::a_prime_i64_formal_representation::
                    APrimeI64FormalPhysicalRepresentationProjectionV1::for_test(),
            callable_storage_layout: APrimeI64CallableStorageLayoutV1::NonAddressableSsaI64,
            target_storage_layout: APrimeI64TargetStorageLayoutV1::for_test(),
            return_lane: APrimeI64LaneV1::ImmediateI64,
            function_effects: EffectMask::READ,
            calls: [
                DynamicV2AotCallSiteProjectionV1 {
                    role: DynamicV2AotCallRoleV1::Substring,
                    site_id: CheckedCallOutSiteIdV1::from_test(0),
                    entry: substring,
                    normal_shape: CheckedCallOutNormalShapeV1::EndAuthorizedHandle {
                        lease_slot:
                            crate::mir::checked_callout::CheckedCallOutLeaseSlotIdV1::from_test(0),
                    },
                    outcome_slot:
                        crate::mir::checked_callout::CheckedCallOutOutcomeSlotIdV1::from_test(0),
                    normal_result_dst: ValueId::new(20),
                    effects: EffectMask::READ,
                    source_block: BasicBlockId::new(0),
                    receiver: ValueId::new(0),
                    arguments: Box::new([ValueId::new(1), ValueId::new(2)]),
                    normal_landing: BasicBlockId::new(1),
                    fault_landing: BasicBlockId::new(2),
                    fault_terminal_block: Some(BasicBlockId::new(2)),
                    normal_result_block: BasicBlockId::new(1),
                    normal_result_index: 0,
                },
                DynamicV2AotCallSiteProjectionV1 {
                    role: DynamicV2AotCallRoleV1::IndexOf,
                    site_id: CheckedCallOutSiteIdV1::from_test(1),
                    entry: index_of,
                    normal_shape: CheckedCallOutNormalShapeV1::ImmediateI64,
                    outcome_slot:
                        crate::mir::checked_callout::CheckedCallOutOutcomeSlotIdV1::from_test(1),
                    normal_result_dst: ValueId::new(21),
                    effects: EffectMask::READ,
                    source_block: BasicBlockId::new(3),
                    receiver: ValueId::new(3),
                    arguments: Box::new([ValueId::new(0)]),
                    normal_landing: BasicBlockId::new(4),
                    fault_landing: BasicBlockId::new(5),
                    fault_terminal_block: Some(BasicBlockId::new(5)),
                    normal_result_block: BasicBlockId::new(4),
                    normal_result_index: 0,
                },
            ],
            end_facts: Box::new([
                CheckedCallOutEndCensusV1::from_test(
                    CheckedCallOutSiteIdV1::from_test(0),
                    crate::mir::checked_callout::CheckedCallOutLeaseSlotIdV1::from_test(0),
                    BasicBlockId::new(2),
                    0,
                ),
                CheckedCallOutEndCensusV1::from_test(
                    CheckedCallOutSiteIdV1::from_test(0),
                    crate::mir::checked_callout::CheckedCallOutLeaseSlotIdV1::from_test(0),
                    BasicBlockId::new(4),
                    0,
                ),
                CheckedCallOutEndCensusV1::from_test(
                    CheckedCallOutSiteIdV1::from_test(0),
                    crate::mir::checked_callout::CheckedCallOutLeaseSlotIdV1::from_test(0),
                    BasicBlockId::new(5),
                    0,
                ),
            ]),
        }
    }
}
