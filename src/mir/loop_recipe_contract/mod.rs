//! Neutral selfhost-portable recursive Loop recipe contract.

mod error;
mod ids;
mod bool_region;
mod schema;
mod schema_v2;
pub(crate) use bool_region::{
    LoopBoolCompareDomainV1, LoopBoolCompareV1, LoopBoolNodeV1, LoopBoolRegionV1,
};
mod source_loop_execution;
mod source_loop_schedule;
mod source_loop_v2;
pub(crate) use source_loop_schedule::{
    SourceLoopBranchPhiV2, SourceLoopDynamicBranchPhiV2, SourceLoopScheduledStepV2, SourceLoopTextBranchPhiV2,
};
pub(crate) use source_loop_v2::{produce_source_loop_recipe_v2, VerifiedSourceLoopRecipeProductV2};
mod source_loop_bool;
pub(crate) use source_loop_bool::{project_source_loop_bool_v1, CheckedLoopBoolExpressionV1};
mod read_only_inputs;
mod retained_source_loop;
pub(crate) use retained_source_loop::RetainedSourceLoopProductV1;
mod typed_schema_v2;
mod typed_schema_v2_structure;

#[cfg(test)]
#[path = "producer_id_migration_tests.rs"]
mod producer_id_migration_tests;

#[cfg(test)]
#[path = "typed_schema_v2_text_tests.rs"]
mod typed_schema_v2_text_tests;

#[cfg(test)]
mod typed_schema_v2_read_only_inputs_tests;

#[cfg(test)]
#[path = "typed_schema_v2_tests.rs"]
mod typed_schema_v2_tests;

#[cfg(test)]
#[path = "typed_schema_v2_dynamic_operation_tests.rs"]
mod typed_schema_v2_dynamic_operation_tests;

#[cfg(test)]
#[path = "typed_schema_v2_structure_tests.rs"]
mod typed_schema_v2_structure_tests;

// Keep one stable facade for the caller-zero common-V2 parent; the products
// remain source-only and do not open the physical session.
pub(crate) use ids::{
    LoopBindingKeyV1, LoopBlockKeyV1, LoopCarrierKeyV1, LoopExitKeyV1, LoopItemKeyV1,
    LoopNodeKeyV1, LoopValueKeyV1,
};
#[cfg(test)]
pub(crate) use producer_id_migration_tests::LoopRecipeProducerIdV1;
#[cfg(test)]
pub(crate) use schema::{
    LoopNodeSourceBindingV1,
    LoopRecipeProvenanceV1, LoopRecipeSourceBindingV1, LoopRecipeSourceOwnerV1, LoopSourcePathStepV1,
    LoopSourcePathV1,
};
pub(crate) use schema_v2::{
    LoopBinaryI64OpV2, LoopCompareI64OpV2, LoopConditionV2, LoopExitKindV2, LoopNodeV2,
    LoopOperationExecutionClassV2, LoopOperationFaultFamilyV2, LoopOperationV2,
    LoopRecipeBindingV2, LoopRecipeBlockV2, LoopRecipeCarrierV2, LoopRecipeExitV2,
    LoopRecipeItemRowV2, LoopRecipeItemV2, LoopRecipeV2, LoopRecipeValueV2, LoopValueClassV2,
    LOOP_RECIPE_SCHEMA_VERSION_V2,
};
pub(crate) use typed_schema_v2::{
    LoopRecipeV2RejectReason, LoopRecipeVerifierV2, VerifiedLoopRecipeV2,
};
