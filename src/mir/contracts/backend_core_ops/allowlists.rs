use crate::mir::{Callee, MirInstruction};

/// Reject codes for legacy call-site shapes that must not cross backend boundaries.
///
/// RCL-3 contract:
/// - `Call { callee: None }` is rejected.
/// NCL-0 contract:
/// - `Call { callee: Some(Callee::Closure{..}), dst=Some(_), args=[] }` is rejected as
///   `call-closure-not-canonical` (must be canonicalized to `NewClosure` first).
/// NCL-2 contract:
/// - other closure-call shapes are rejected with shape-specific reason codes.
pub fn legacy_callsite_reject_code(inst: &MirInstruction) -> Option<&'static str> {
    match inst {
        MirInstruction::LegacyCallV0 { callee: None, .. } => Some("call-missing-callee"),
        MirInstruction::LegacyCallV0 {
            dst,
            callee: Some(Callee::Closure { .. }),
            args,
            ..
        } => Some(crate::mir::ssot::closure_call::closure_call_reject_code(
            crate::mir::ssot::closure_call::classify_closure_call_shape(*dst, args),
        )),
        _ => None,
    }
}

/// Allowlist for MIR -> JSON instruction emission (non-terminator payload).
pub fn is_supported_mir_json_instruction(inst: &MirInstruction) -> bool {
    if legacy_callsite_reject_code(inst).is_some() {
        return false;
    }
    if let MirInstruction::MemOp { kind, .. } = inst {
        return crate::mir::contracts::fastmem_ops::is_supported_memop_kind(
            crate::mir::contracts::fastmem_ops::FastMemBackend::MirJson,
            *kind,
        );
    }
    matches!(
        inst,
        MirInstruction::Copy { .. }
            | MirInstruction::CopyOwned { .. }
            | MirInstruction::DestroyOwned { .. }
            | MirInstruction::MapLiteralEntryWrite { .. }
            | MirInstruction::ArrayElementWrite { .. }
            | MirInstruction::ArrayRead {
                operation: crate::mir::instruction::ArrayReadOperationV1::Element { .. },
                ..
            }
            | MirInstruction::ArrayStateContractClaim { .. }
            | MirInstruction::LocalContractWrite { .. }
            | MirInstruction::RecordFieldContractCheck { .. }
            | MirInstruction::RecordValuePublish { .. }
            | MirInstruction::UnaryOp { .. }
            | MirInstruction::Const { .. }
            | MirInstruction::TypeOp { .. }
            | MirInstruction::BinOp { .. }
            | MirInstruction::Compare { .. }
            | MirInstruction::NullCompare { .. }
            | MirInstruction::StaticDataLoad { .. }
            | MirInstruction::Debug { .. }
            | MirInstruction::Select { .. }
            | MirInstruction::FieldGet { .. }
            | MirInstruction::FieldSet { .. }
            | MirInstruction::WeakFieldWrite { .. }
            | MirInstruction::VariantMake { .. }
            | MirInstruction::VariantTag { .. }
            | MirInstruction::VariantProject { .. }
            | MirInstruction::Call(_)
            | MirInstruction::LegacyCallV0 { .. }
            | MirInstruction::NewBox { .. }
            | MirInstruction::NewClosure { .. }
            | MirInstruction::Branch { .. }
            | MirInstruction::Jump { .. }
            | MirInstruction::Return { .. }
            | MirInstruction::CheckedCallOutNormalResult { .. }
            | MirInstruction::CheckedCallOutEnd { .. }
            | MirInstruction::WeakRef { .. }
            | MirInstruction::KeepAlive { .. }
            | MirInstruction::ReleaseStrong { .. }
            | MirInstruction::Safepoint
            | MirInstruction::FutureNew { .. }
            | MirInstruction::FutureSet { .. }
            | MirInstruction::Await { .. }
            | MirInstruction::Phi { .. }
            | MirInstruction::FaultFrameEnter { .. }
            | MirInstruction::InvokeNormalResult { .. }
            | MirInstruction::PinnedTextOp { .. }
    )
}

/// Allowlist for MIR terminator emission in MIR JSON.
pub fn is_supported_mir_json_terminator(inst: &MirInstruction) -> bool {
    matches!(
        inst,
        MirInstruction::Return { .. }
            | MirInstruction::Invoke { .. }
            | MirInstruction::ReturnFault { .. }
            | MirInstruction::Jump { .. }
            | MirInstruction::Branch { .. }
            | MirInstruction::CheckedCallOut { .. }
            | MirInstruction::CheckedCallOutFault { .. }
    )
}

/// Allowlist for MIR interpreter dispatch.
pub fn is_supported_vm_instruction(inst: &MirInstruction) -> bool {
    if legacy_callsite_reject_code(inst).is_some() {
        return false;
    }
    matches!(
        inst,
        MirInstruction::Const { .. }
            | MirInstruction::ArrayElementWrite { .. }
            | MirInstruction::ArrayRead { .. }
            | MirInstruction::ArrayStateContractClaim { .. }
            | MirInstruction::NewBox { .. }
            | MirInstruction::BinOp { .. }
            | MirInstruction::UnaryOp { .. }
            | MirInstruction::Compare { .. }
            | MirInstruction::StaticDataLoad { .. }
            | MirInstruction::TypeOp { .. }
            | MirInstruction::Copy { .. }
            | MirInstruction::CopyOwned { .. }
            | MirInstruction::DestroyOwned { .. }
            | MirInstruction::LocalContractWrite { .. }
            | MirInstruction::RecordFieldContractCheck { .. }
            | MirInstruction::RecordValuePublish { .. }
            | MirInstruction::FieldGet { .. }
            | MirInstruction::FieldSet { .. }
            | MirInstruction::VariantMake { .. }
            | MirInstruction::VariantTag { .. }
            | MirInstruction::VariantProject { .. }
            | MirInstruction::Load { .. }
            | MirInstruction::Store { .. }
            | MirInstruction::Call(_)
            | MirInstruction::LegacyCallV0 { .. }
            | MirInstruction::Debug { .. }
            | MirInstruction::Select { .. }
            | MirInstruction::WeakRef { .. }
            | MirInstruction::Barrier { .. }
            | MirInstruction::Safepoint
            | MirInstruction::FutureNew { .. }
            | MirInstruction::FutureSet { .. }
            | MirInstruction::Await { .. }
            | MirInstruction::KeepAlive { .. }
            | MirInstruction::ReleaseStrong { .. }
    )
}

/// Allowlist for MIR interpreter block terminators.
pub fn is_supported_vm_terminator(inst: &MirInstruction) -> bool {
    matches!(
        inst,
        MirInstruction::Return { .. } | MirInstruction::Jump { .. } | MirInstruction::Branch { .. }
    )
}

/// Canonical LLVM JSON opcode allowlist (Python lowerer frontend contract).
pub const LLVM_SUPPORTED_JSON_OPS: &[&str] = &[
    "const",
    "binop",
    "jump",
    "copy",
    "copy_owned",
    "destroy_owned",
    "branch",
    "ret",
    "phi",
    "compare",
    "static_data_load",
    "field_get",
    "field_set",
    "unop",
    "mir_call",
    "call",
    "boxcall",
    "externcall",
    "newbox",
    "typeop",
    "safepoint",
    "barrier",
    "keepalive",
    "release_strong",
    "select",
    "weak_new",
    "weak_load",
    "while",
    "memop",
];

/// MIR JSON operations retained for typed transport but deliberately rejected
/// by LLVM/backend lowering until their capability owner is implemented.
pub const MIR_JSON_TRANSPORT_ONLY_OPS: &[&str] = &[
    "map_literal_entry_write",
    "array_state_contract_claim",
    "array_element_write",
    "array_element_read",
    "local_contract_write",
    "record_field_contract_check",
    "record_value_publish",
    "checked_callout",
    "checked_callout_normal_result",
    "checked_callout_end",
    "checked_callout_fault",
    "pinned_text_op",
];

/// Canonical LLVM JSON opcode allowlist (Python lowerer frontend contract).
pub fn is_supported_llvm_json_op(op: &str) -> bool {
    LLVM_SUPPORTED_JSON_OPS.contains(&op)
}
