mod array_write;
mod basic;
pub(super) mod boxes;
mod calls;
mod control_flow;
mod fastmem;
mod fields;
mod invoke;
mod phi;
mod sum;
mod weak;

use crate::mir::function::ExactNumericRuntimeCheckContractKind;
use crate::mir::instruction::plugin_wire::PluginWireDeclarations;
use super::canonical_transport::TransportV1;
use crate::mir::MirInstruction as I;

/// Why the writer wrote no row: an instruction or terminator the chosen
/// transport cannot represent, or any other broken contract. The text is the
/// refusal it has always shown.
#[derive(Debug)]
pub(crate) enum MirJsonEmitErrorV1 {
    Unsupported(String),
    Broken(String),
}

impl From<String> for MirJsonEmitErrorV1 {
    fn from(error: String) -> Self {
        Self::Broken(error)
    }
}

impl From<&str> for MirJsonEmitErrorV1 {
    fn from(error: &str) -> Self {
        Self::Broken(error.to_owned())
    }
}

impl From<MirJsonEmitErrorV1> for String {
    fn from(error: MirJsonEmitErrorV1) -> Self {
        match error {
            MirJsonEmitErrorV1::Unsupported(error) | MirJsonEmitErrorV1::Broken(error) => error,
        }
    }
}

pub(crate) fn emit_phi_instructions(
    func: &crate::mir::MirFunction,
    block: &crate::mir::BasicBlock,
    transport: TransportV1,
) -> Result<Vec<serde_json::Value>, String> {
    let mut insts = Vec::new();
    for inst in &block.instructions {
        if let I::Phi { type_hint, .. } = inst {
            if let Some(mut value) = phi::emit_phi(inst, &func.metadata.value_types) {
                if transport.canonical() {
                    value["type_hint"] = match type_hint {
                        Some(hint) => super::canonical_transport::ty(hint, transport.hint_vocabulary())?,
                        None => serde_json::Value::Null,
                    };
                }
                insts.push(value);
            }
        }
    }
    Ok(insts)
}

pub(crate) fn emit_non_phi_instructions(
    func: &crate::mir::MirFunction,
    block: &crate::mir::BasicBlock,
    local_slot_writes: Option<&crate::mir::verification::local_slot_writes::VerifiedLocalSlotWrites<'_>>,
    transport: TransportV1,
    boxed_sum_abi_plans: &[crate::mir::boxed_sum_abi_plan::BoxedSumAbiPlanV1],
    boxed_sum_site_plans: &std::collections::BTreeMap<
        (crate::mir::BasicBlockId, usize),
        crate::mir::boxed_sum_abi_plan::BoxedSumSitePlan,
    >,
    insts: &mut Vec<serde_json::Value>,
) -> Result<(), String> {
    emit_non_phi_instructions_with_proven(
        func, block, local_slot_writes, None, transport,
        boxed_sum_abi_plans, boxed_sum_site_plans, insts,
    )
    .map_err(String::from)
}

/// As above; a NullCompare whose result the compiler proved is written as
/// that Bool constant, the transcription of the finished result.
pub(crate) fn emit_non_phi_instructions_with_proven(
    func: &crate::mir::MirFunction,
    block: &crate::mir::BasicBlock,
    local_slot_writes: Option<&crate::mir::verification::local_slot_writes::VerifiedLocalSlotWrites<'_>>,
    proven: Option<&crate::mir::finalized_root_handoff::ProvenNullComparisonsV1>,
    transport: TransportV1,
    boxed_sum_abi_plans: &[crate::mir::boxed_sum_abi_plan::BoxedSumAbiPlanV1],
    boxed_sum_site_plans: &std::collections::BTreeMap<
        (crate::mir::BasicBlockId, usize),
        crate::mir::boxed_sum_abi_plan::BoxedSumSitePlan,
    >,
    insts: &mut Vec<serde_json::Value>,
) -> Result<(), MirJsonEmitErrorV1> {
    for (instruction_index, inst) in block.instructions.iter().enumerate() {
        if let I::Phi { .. } = inst {
            continue;
        }
        // A canonical row is checked as the source wrote it, before any
        // proven rewrite below replaces it.
        if transport.canonical() && !transport.seed() {
            super::canonical_transport::instruction(inst, transport)?;
        }
        let copy = local_slot_writes
            .and_then(|proofs| proofs.copy_operands(func, block.id, instruction_index, inst))
            .map(|(dst, src)| I::Copy { dst, src })
            .or_else(|| match (proven, inst) {
                (Some(proven), I::NullCompare { dst, .. }) => proven
                    .result(&func.signature.name, *dst)
                    .map(|value| I::Const { dst: *dst, value: crate::mir::ConstValue::Bool(value) }),
                _ => None,
            });
        let value = emit_instruction(
            func,
            block.id,
            instruction_index,
            copy.as_ref().unwrap_or(inst),
            transport,
            boxed_sum_abi_plans,
            boxed_sum_site_plans,
        )?;
        insts.push(value);
    }
    Ok(())
}

pub(crate) fn emit_terminator(
    terminator: &Option<crate::mir::MirInstruction>,
    transport: TransportV1,
    plugin_declarations: &mut PluginWireDeclarations,
) -> Result<Option<serde_json::Value>, MirJsonEmitErrorV1> {
    let Some(term) = terminator.as_ref() else {
        return Ok(None);
    };
    if transport.canonical() && !transport.seed() {
        super::canonical_transport::instruction(term, transport)?;
    }
    if !crate::mir::contracts::backend_core_ops::is_supported_mir_json_terminator(term) {
        return Err(MirJsonEmitErrorV1::Unsupported(format!(
            "MIR JSON emit contract violation: unsupported terminator {}",
            crate::mir::contracts::backend_core_ops::instruction_tag(term)
        )));
    }
    Ok(Some(control_flow::emit_terminator(term, transport, plugin_declarations)?))
}

fn emit_instruction(
    func: &crate::mir::MirFunction,
    block: crate::mir::BasicBlockId,
    instruction_index: usize,
    inst: &crate::mir::MirInstruction,
    transport: TransportV1,
    boxed_sum_abi_plans: &[crate::mir::boxed_sum_abi_plan::BoxedSumAbiPlanV1],
    boxed_sum_site_plans: &std::collections::BTreeMap<
        (crate::mir::BasicBlockId, usize),
        crate::mir::boxed_sum_abi_plan::BoxedSumSitePlan,
    >,
) -> Result<serde_json::Value, MirJsonEmitErrorV1> {
    if transport.seed() {
        if let Some(row) = invoke::string_seed_read(inst) {
            return Ok(row);
        }
    }
    if !crate::mir::contracts::backend_core_ops::is_supported_mir_json_instruction(inst)
        || (transport.canonical() && matches!(inst, I::NullCompare { .. }))
    {
        return Err(MirJsonEmitErrorV1::Unsupported(format!(
            "MIR JSON emit contract violation: unsupported instruction {}",
            crate::mir::contracts::backend_core_ops::instruction_tag(inst)
        )));
    }
    Ok(emit_supported_instruction(
        func, block, instruction_index, inst, transport,
        boxed_sum_abi_plans, boxed_sum_site_plans,
    )?)
}

fn emit_supported_instruction(
    func: &crate::mir::MirFunction,
    block: crate::mir::BasicBlockId,
    instruction_index: usize,
    inst: &crate::mir::MirInstruction,
    transport: TransportV1,
    boxed_sum_abi_plans: &[crate::mir::boxed_sum_abi_plan::BoxedSumAbiPlanV1],
    boxed_sum_site_plans: &std::collections::BTreeMap<
        (crate::mir::BasicBlockId, usize),
        crate::mir::boxed_sum_abi_plan::BoxedSumSitePlan,
    >,
) -> Result<serde_json::Value, String> {
    let canonical_transport = transport.canonical();

    if canonical_transport {
        if let I::Call(call) = inst {
            return Ok(
                serde_json::json!({"op":"canonical_call", "call":invoke::call_payload(call)?}),
            );
        }
    }
    match inst {
        I::ObjectFieldGet { .. } => {
            Err("[freeze:contract][mir-json/object-field-get-requires-published-view]".into())
        }
        I::ArrayStateContractClaim { contract_id, array } => Ok(serde_json::json!({
            "op": "array_state_contract_claim",
            "contract_id": contract_id,
            "array": array.as_u32(),
        })),
        I::Copy { dst, src } => Ok(basic::emit_copy(dst, src)),
        I::LocalContractWrite {
            dst,
            src,
            local_slot_id,
            write_kind,
        } => Ok(serde_json::json!({
            "op": "local_contract_write",
            "dst": dst.as_u32(),
            "src": src.as_u32(),
            "local_slot_id": local_slot_id.binding_id().raw(),
            "write_kind": match write_kind {
                crate::mir::function::LocalContractWriteKind::Init => "init",
                crate::mir::function::LocalContractWriteKind::Reassign => "reassign",
            },
        })),
        I::RecordFieldContractCheck {
            contract_id,
            schema_fingerprint,
            field_index,
            value,
        } => Ok(serde_json::json!({
            "op": "record_field_contract_check",
            "contract_id": contract_id,
            "schema_fingerprint": schema_fingerprint,
            "field_index": field_index,
            "value": value.as_u32(),
        })),
        I::RecordValuePublish {
            dst,
            contract_id,
            boundary,
            diagnostic_record_name,
            schema_fingerprint,
            base,
            fields,
        } => Ok(serde_json::json!({
            "op": "record_value_publish",
            "dst": dst.as_u32(),
            "contract_id": contract_id,
            "boundary": match boundary {
                crate::mir::function::RecordValueBoundaryKind::Construct => "construct",
                crate::mir::function::RecordValueBoundaryKind::WithUpdate => "with_update",
            },
            "diagnostic_record_name": diagnostic_record_name,
            "schema_fingerprint": schema_fingerprint,
            "base": base.map(|value| value.as_u32()),
            "fields": fields.iter().map(|value| value.as_u32()).collect::<Vec<_>>(),
        })),
        I::UnaryOp { dst, op, operand } => Ok(basic::emit_unary_op(dst, op, operand)),
        I::Const {
            dst,
            value: crate::mir::ConstValue::Bool(value),
        } if canonical_transport => Ok(
            serde_json::json!({"op": "const", "dst": dst.as_u32(), "value": {"type": "i1", "value": value}}),
        ),
        I::Const { dst, value: crate::mir::ConstValue::String(text) } if transport.boxes() => {
            Ok(boxes::text_constant(*dst, text))
        }
        I::Const { dst, value } => Ok(basic::emit_const(dst, value)),
        I::InvokeNormalResult { .. } => invoke::emit(inst, transport, None),
        I::StaticDataLoad {
            dst,
            source_name,
            symbol,
            element,
            len,
            align,
            index,
        } => Ok(basic::emit_static_data_load(
            dst,
            source_name,
            symbol,
            element,
            *len,
            *align,
            index,
        )),
        I::TypeOp { dst, op, value, ty } => Ok(basic::emit_type_op(dst, op, value, ty)),
        I::BinOp { dst, op, lhs, rhs } => {
            let mut row = basic::emit_bin_op(dst, op, lhs, rhs, &func.metadata.value_types);
            if canonical_transport {
                row.as_object_mut().unwrap().remove("dst_type");
                if let Some(ty) = func.metadata.value_types.get(dst) {
                    row["dst_type"] = super::canonical_transport::ty(ty, transport.hint_vocabulary())?;
                }
            }
            Ok(row)
        }
        // The compatibility wire retains its old comparison spelling. This
        // cannot select the canonical source transport or lifecycle admission.
        I::Compare { dst, op, lhs, rhs } | I::NullCompare { dst, op, lhs, rhs } => Ok(
            basic::emit_compare(dst, op, lhs, rhs, &func.metadata.value_types),
        ),
        I::Debug { value, message } => Ok(basic::emit_debug(value, message)),
        I::Safepoint => Ok(basic::emit_safepoint()),
        I::FutureNew { dst, value } => Ok(basic::emit_future_new(dst, value)),
        I::FutureSet { future, value } => Ok(basic::emit_future_set(future, value)),
        I::Await { dst, future } => Ok(basic::emit_await(dst, future)),
        I::FieldGet {
            dst,
            base,
            field,
            declared_type,
        } => Ok(fields::emit_field_get(dst, base, field, declared_type)),
        I::FieldSet {
            base,
            field,
            value,
            declared_type,
        } => Ok(fields::emit_field_set(
            base,
            field,
            value,
            declared_type,
            exact_numeric_runtime_check_for_field_set(func, block, instruction_index, field, value),
        )),
        I::WeakFieldWrite {
            site_id,
            contract_id,
            base,
            field_index,
            value,
        } => Ok(fields::emit_weak_field_write(
            site_id,
            contract_id,
            base,
            *field_index,
            value,
        )),
        I::VariantMake {
            dst,
            enum_name,
            variant,
            tag,
            payload,
            payload_type,
        } => Ok(sum::emit_variant_make(
            dst,
            enum_name,
            variant,
            *tag,
            payload.as_ref(),
            payload_type.as_ref(),
            boxed_sum_site_plans.get(&(block, instruction_index)),
        )),
        I::VariantTag {
            dst,
            value,
            enum_name,
        } => Ok(sum::emit_variant_tag(
            dst,
            value,
            enum_name,
            boxed_sum_site_plans.get(&(block, instruction_index)),
        )),
        I::VariantProject {
            dst,
            value,
            enum_name,
            variant,
            tag,
            payload_type,
        } => Ok(sum::emit_variant_project(
            boxed_sum_abi_plans,
            dst,
            value,
            enum_name,
            variant,
            *tag,
            payload_type.as_ref(),
        )),
        I::Select {
            dst,
            cond,
            then_val,
            else_val,
            ..
        } => Ok(basic::emit_select(dst, cond, then_val, else_val)),
        I::MemOp {
            region,
            kind,
            dst,
            operands,
            access,
            effects,
        } => Ok(fastmem::emit_memop(
            region, kind, dst, operands, access, effects,
        )),
        I::MapLiteralEntryWrite {
            receiver,
            key,
            value,
        } => Ok(serde_json::json!({
            "op": "map_literal_entry_write", "receiver": receiver.as_u32(),
            "key": key.as_u32(), "value": value.as_u32()
        })),
        I::NewBox {
            dst,
            target: crate::mir::ConstructionTarget::IntrinsicMap,
            args,
        } => {
            if !args.is_empty() {
                return Err("[freeze:contract][intrinsic-map/constructor-args]".into());
            }
            Ok(
                serde_json::json!({"op": "newbox", "target": {"kind": "intrinsic_map"},
                "dst": dst.as_u32(), "args": []}),
            )
        }
        I::ArrayElementWrite {
            site_id,
            dst,
            kind,
            producer,
            receiver,
            index,
            value,
        } => Ok(array_write::emit(
            *site_id, *dst, *kind, *producer, *receiver, *index, *value,
        )),
        I::ArrayRead {
            site_id,
            dst,
            receiver,
            operation: crate::mir::instruction::ArrayReadOperationV1::Element { index },
        } => Ok(serde_json::json!({
            "op": "array_element_read",
            "site_id": site_id.0,
            "dst": dst.map(|value| value.as_u32()),
            "receiver": receiver.as_u32(),
            "index": index.as_u32(),
        })),
        I::Call(call) => Ok(calls::emit_call(
            &call.dst,
            &call.callee,
            &call.args,
            &call.effects,
        )),

        I::CheckedCallOutNormalResult { site_id, dst } => Ok(
            control_flow::emit_checked_callout_normal_result(site_id, dst),
        ),
        I::CheckedCallOutEnd {
            site_id,
            lease_slot,
        } => Ok(control_flow::emit_checked_callout_end(site_id, lease_slot)),
        I::NewBox {
            dst,
            target: crate::mir::ConstructionTarget::IntrinsicArray,
            args,
        } => {
            if !args.is_empty() {
                return Err("[freeze:contract][intrinsic-array/constructor-args]".into());
            }
            Ok(serde_json::json!({
                "op": "newbox", "target": {"kind": "intrinsic_array"},
                "dst": dst.as_u32(), "args": []
            }))
        }
        I::NewBox {
            dst,
            target: crate::mir::ConstructionTarget::Named(box_type),
            args,
        } => Ok(calls::emit_new_box(dst, box_type, args)),
        I::NewClosure {
            dst,
            params,
            body_id,
            body,
            captures,
            me,
        } => calls::emit_new_closure(dst, params, body_id, body, captures, me),
        I::Branch {
            condition,
            then_bb,
            else_bb,
            ..
        } => Ok(control_flow::emit_branch(condition, then_bb, else_bb)),
        I::Jump { target, .. } => Ok(control_flow::emit_jump(target)),
        I::Return { value } => Ok(control_flow::emit_return(value.as_ref())),
        I::WeakRef { dst, op, value } => Ok(weak::emit_weak_ref(dst, op, value)),
        I::KeepAlive { values } => Ok(weak::emit_keep_alive(values)),
        I::CopyOwned { dst, src } => Ok(weak::emit_copy_owned(*dst, *src)),
        I::DestroyOwned { value } => Ok(weak::emit_destroy_owned(*value)),
        I::ReleaseStrong { values } => Ok(weak::emit_release_strong(values)),
        I::FaultFrameEnter { dst, mode } => Ok(serde_json::json!({
            "op": "fault_frame_enter",
            "dst": dst.as_u32(),
            "mode": match mode {
                crate::mir::instruction::FaultFrameMode::RootOwned => "root_owned",
                crate::mir::instruction::FaultFrameMode::Borrowed => "borrowed",
            },
        })),
        _ => unreachable!("pre-checked by backend_core_ops allowlist"),
    }
}

fn exact_numeric_runtime_check_for_field_set<'a>(
    func: &'a crate::mir::MirFunction,
    block: crate::mir::BasicBlockId,
    instruction_index: usize,
    field: &str,
    value: &crate::mir::ValueId,
) -> Option<&'a str> {
    func.metadata
        .exact_numeric_runtime_check_contracts
        .iter()
        .find(|contract| {
            contract.kind == ExactNumericRuntimeCheckContractKind::DynamicIntegerRange
                && contract.block == block
                && contract.instruction_index == instruction_index
                && contract.field == field
                && contract.value == *value
        })
        .map(|contract| contract.declared_type_name.as_str())
}
