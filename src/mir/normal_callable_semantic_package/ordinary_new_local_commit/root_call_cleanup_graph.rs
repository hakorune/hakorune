//! Compare two recorded Call cleanup ingresses against the same ordered Homes.
//! Coordinates are physical observations, not a new continuation authority.

use super::*;
use crate::mir::instruction::InvokeCallResultKind;
use crate::mir::ValueId;

/// Called with existing FinishedBindings projections after contraction.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn ingress(
    geometry: &FunctionVerificationGeometry<'_>,
    bindings: &Bindings,
    invoke: &(BasicBlockId, MirInstruction),
    projection: &(BasicBlockId, MirInstruction),
    expected_kind: InvokeCallResultKind,
    fault_path: &ordered_paths::BodyFaultPath<'_>,
) -> Result<(BasicBlockId, BasicBlockId, ValueId, ValueId), String> {
    let (fault_frame, normal_landing, fault_landing) =
        check_invoke_result(&invoke.1, expected_kind).ok_or_else(|| fault("call-ingress"))?;
    let MirInstruction::InvokeNormalResult {
        dst,
        invoke_block: origin,
    } = &projection.1
    else {
        return Err(fault("call-projection"));
    };
    let certified_fault = fault_path.crosses_fault_edge(invoke.0, 1, fault_landing);
    let nodes: BTreeSet<_> = bindings.iter().map(|(id, _)| *id)
        .filter(|id| !fault_path.covers_fault_block(*id)).collect();
    if *origin != invoke.0
        || projection.0 != normal_landing
        || normal_landing == fault_landing
        || nodes.contains(&invoke.0)
        || !nodes.contains(&normal_landing)
        || !certified_fault && !nodes.contains(&fault_landing)
        || nodes.contains(&geometry.entry_block)
        || geometry
            .blocks
            .get(&invoke.0)
            .and_then(|b| b.terminator.as_ref())
            != Some(&invoke.1)
    {
        return Err(fault("call-ingress"));
    }
    let mut incoming = BTreeSet::new();
    for &target in &nodes {
        for (source, slot, _, edge) in geometry.actual_incoming_edges(target) {
            if nodes.contains(&source) {
                continue;
            }
            if source != invoke.0
                || edge.args.is_some()
                || !matches!((slot, target), (0, target) if target == normal_landing)
                    && !matches!((slot, target), (1, target) if target == fault_landing)
            {
                return Err(fault("call-foreign-incoming"));
            }
            incoming.insert(slot);
        }
    }
    if incoming != (if certified_fault { BTreeSet::from([0]) } else { BTreeSet::from([0, 1]) }) {
        return Err(fault("call-missing-incoming"));
    }
    Ok((normal_landing, fault_landing, fault_frame, *dst))
}

/// Validate the same physical result on both topology and cleanup-path checks.
pub(super) fn check_invoke_result(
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
