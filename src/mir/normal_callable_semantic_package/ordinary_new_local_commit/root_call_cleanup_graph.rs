//! Compare two recorded Call cleanup ingresses against the same ordered Homes.
//! Coordinates are physical observations, not a new continuation authority.

use super::*;
use crate::mir::instruction::InvokeCallResultKind;
use crate::mir::ValueId;

/// Validate the recorded producer and its result before walking Normal cleanup.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn ingress(
    function: &MirFunction,
    invoke: &(BasicBlockId, MirInstruction),
    projection: &(BasicBlockId, MirInstruction),
    expected_kind: InvokeCallResultKind,
) -> Result<(BasicBlockId, FaultEdge), String> {
    let (_, normal, fault_landing) =
        check_invoke_result(&invoke.1, expected_kind).ok_or_else(|| fault("call-ingress"))?;
    if !matches!(projection.1, MirInstruction::InvokeNormalResult { invoke_block, .. }
        if invoke_block == invoke.0)
        || projection.0 != normal
        || normal == fault_landing
        || function.blocks.get(&invoke.0).and_then(|b| b.terminator.as_ref()) != Some(&invoke.1)
        || function.blocks.get(&normal).is_none_or(|b| !b.instructions.contains(&projection.1))
    {
        return Err(fault("call-ingress"));
    }
    Ok((normal, (invoke.0, 1, fault_landing)))
}

/// Validate the same physical result on both topology and cleanup-path checks.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn check_invoke_result(
    invoke: &MirInstruction,
    expected_kind: InvokeCallResultKind,
) -> Option<(ValueId, BasicBlockId, BasicBlockId)> {
    let MirInstruction::Invoke { operation, fault_frame, normal_landing, fault_landing } = invoke else {
        return None;
    };
    use crate::mir::instruction::{BorrowedResultAccessV1, BorrowedResultSupportV1, MapInvokeOperation};
    let matches = match operation {
        InvokeOperation::Call { call, result } => call.dst.is_none() && *result == expected_kind,
        InvokeOperation::Map(MapInvokeOperation::CheckedGetI64 { .. }) | InvokeOperation::FieldGet { .. } =>
            expected_kind == InvokeCallResultKind::I64,
        InvokeOperation::Map(MapInvokeOperation::FieldGetIndexed { field, object, .. }) =>
            matches!(expected_kind, InvokeCallResultKind::BorrowedNullableHandle {
                access: BorrowedResultAccessV1::LegacyUnqualified,
                support: BorrowedResultSupportV1::ReceiverFieldSlot { field: original, object: payload, .. }
            } if original == *field && payload == *object),
        _ => false,
    };
    matches.then_some((*fault_frame, *normal_landing, *fault_landing))
}

#[cfg(test)]
#[path = "root_call_cleanup_graph_tests.rs"]
mod tests;
