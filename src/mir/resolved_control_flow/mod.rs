//! Control-only, pre-Builder products for canonical resolved-source lowering.
//!
//! See `README.md` before adding a producer or consumer connection.


mod cleanup;
pub(in crate::mir) use cleanup::NoDisplacedHomeV1;
mod function_control;
pub(crate) use function_control::ProcessResultKindV1;
#[cfg(test)]
pub(crate) use function_control::FunctionUnitOriginV1;

#[cfg(test)]
mod function_control_tests;

#[cfg(test)]
pub(crate) use function_control::SealedFunctionExitContractV1;
pub(crate) use function_control::{
    issue_new_fault_continuation_v1, issue_scoped_local_new_fault_continuation_v1, issue_result_new_fault_continuation_v1, issue_shared_new_fault_continuation_v1,
    issue_taken_new_fault_continuation_v1,
    issue_loop_expression_fault_continuation_v1, LoopExpressionFaultContinuationV1,
    verify_function_completion_v1,
    verify_function_completion_with_new_homes_and_argument_observations_v1,
    DeclaredFunctionResultContractV1, FunctionCompletionVerificationErrorV1,
    FunctionExitCoverageV1, NewFaultContinuationV1,
    SealedFunctionExitDispositionV1, VerifiedFunctionCompletionV1,
};

mod map_control;
pub(crate) use map_control::{
    map_argument_outward, map_contained_outward, map_entry_outward, map_return_outward,
    map_source_outward,
};
