//! Shared physical operation/Normal writers; source laws stay with the loans.
use super::*;

pub(super) fn emit_string_value(
    builder: &mut MirBuilder,
    writer: &mut RawRootGraphWriterV1,
    operation: Operation,
    site: OperationSiteV1,
    fault_frame: ValueId,
    temporaries: &mut Vec<(OperationSiteV1, ExpressionOwnedTemporaryV1)>,
    private_prefix: &[HomeCleanupActionV1],
    homes: &[HomeCleanupActionV1],
    bindings: &mut Vec<Binding>,
) -> Result<Operand, String> {
    let (value, result) = emit_string_operation_v1(
        builder,
        writer,
        operation,
        site,
        fault_frame,
        temporaries,
        private_prefix,
        homes,
        bindings,
    )?;
    match result {
        crate::mir::instruction::InvokeNormalResultKind::OwnedString => {
            Ok(Operand::OwnedString(value))
        }
        crate::mir::instruction::InvokeNormalResultKind::I64 => Ok(Operand::NormalInteger(value)),
        _ => Err(freeze("expression/string-value-result")),
    }
}

/// One canonical String operation writer, shared with recursive Bool descent.
/// The enclosing purpose determines when this node is reached and owns cleanup.
pub(in crate::mir::builder::ordinary_new_admission::selected) fn emit_string_operation_v1(
    builder: &mut MirBuilder,
    writer: &mut RawRootGraphWriterV1,
    operation: Operation,
    site: OperationSiteV1,
    fault_frame: ValueId,
    temporaries: &mut Vec<(OperationSiteV1, ExpressionOwnedTemporaryV1)>,
    private_prefix: &[HomeCleanupActionV1],
    homes: &[HomeCleanupActionV1],
    bindings: &mut Vec<Binding>,
) -> Result<(ValueId, crate::mir::instruction::InvokeNormalResultKind), String> {
    let pending = FaultCleanupPlanV1::pending(temporaries, private_prefix, homes)?;
    let (value, result, _) = emit_scalar_operation_with_pending_v1(
        builder,
        writer,
        InvokeOperation::String(operation),
        fault_frame,
        &pending,
        bindings,
    )?;
    if result == crate::mir::instruction::InvokeNormalResultKind::OwnedString {
        temporaries.push((site, ExpressionOwnedTemporaryV1::String(value)));
    }
    Ok((value, result))
}

/// Physical Invoke/Normal writer shared by source nodes and purpose acquisition.
/// Only the caller that owns a source node may add it to the source-node stack.
/// Share source-derived comparison emission across conditions and value consumers.
pub(super) fn emit_frame_free_text_read_v1(
    builder: &mut MirBuilder,
    read: &crate::mir::normal_callable_semantic_package::FrameFreeExpressionReadV1,
    bindings: &mut Vec<Binding>,
) -> Result<ValueId, String> {
    let dst = builder.next_value_id();
    let block = builder
        .function_state
        .current_block
        .ok_or_else(|| freeze("no-block"))?;
    let row = read
        .text_instruction_v1(dst)
        .ok_or_else(|| freeze("expression-core/operation-domain"))?;
    builder.emit_instruction(row.clone())?;
    builder
        .function_state
        .type_ctx
        .value_types
        .insert(dst, read.result_type_v1());
    bindings.push((block, row));
    Ok(dst)
}

pub(in crate::mir::builder::ordinary_new_admission::selected) fn emit_checked_scalar_condition_v1(
    builder: &mut MirBuilder,
    frame: &CheckedExpressionEvaluationV1,
    node: usize,
    values: &[Option<EvaluatedExpressionValueV1>],
    receiver: Option<&crate::mir::builder::ExactLexicalReadV1>,
    fault_frame: Option<ValueId>,
    pending: &FaultCleanupPlanV1,
    older: Option<BasicBlockId>,
    bindings: &mut Vec<Binding>,
) -> Result<ValueId, String> {
    let plan = crate::mir::normal_callable_semantic_package::checked_scalar_invoke_operation_v1(
        frame, node, values, receiver,
    )?;
    if let Some((plan, left, right)) = plan.direct_observation_v1() {
        let result = builder.next_value_id();
        bindings.push(
            crate::mir::builder::emission::compare::emit_planned_recorded(
                builder, plan, result, left, right,
            )?,
        );
        return Ok(result);
    }
    if let Some(integer) = plan.integer_truth_v1() {
        let zero = crate::mir::builder::emission::constant::emit_integer_recorded(builder, 0)?
            .into_recorded_value(bindings);
        let result = builder.next_value_id();
        bindings.push(crate::mir::builder::emission::compare::emit_to_recorded(
            builder, result, crate::mir::CompareOp::Ne, integer, zero,
        )?);
        return Ok(result);
    }
    if let Some(read) = plan.read() {
        return emit_frame_free_text_read_v1(builder, read, bindings);
    }
    let (normal, kind) = match (plan.operation(), plan.direct_integer()) {
        (Some(operation), _) => {
            let frame = fault_frame.ok_or_else(|| freeze("expression/fault-frame-required"))?;
            let mut writer = RawRootGraphWriterV1;
            let normal = writer.reserve_block(builder)?;
            let graph = root_graph::emit_cleanup_suffixes_with_parent_v1(
                &mut writer,
                builder,
                frame,
                normal,
                pending,
                older,
                bindings,
            )?;
            let (normal, kind, _) = emit_scalar_operation_to_landing_v1(
                builder,
                &mut writer,
                operation.clone(),
                frame,
                normal,
                graph.acquisition_fault,
                bindings,
            )?;
            (normal, kind)
        }
        // Two exact i64 operand values compare directly; nothing is invoked.
        (None, Some(integer)) => (
            integer,
            crate::mir::instruction::InvokeNormalResultKind::I64,
        ),
        (None, None) => return Err(freeze("bool-condition/text-result")),
    };
    if plan.is_integer_comparison() {
        if kind != crate::mir::instruction::InvokeNormalResultKind::I64 {
            return Err(freeze("bool-condition/text-result"));
        }
        let result = builder.next_value_id();
        let comparison = plan
            .comparison_instruction(normal, result)
            .ok_or_else(|| freeze("bool-condition/text-result"))?;
        let MirInstruction::Compare { dst, op, lhs, rhs } = comparison else {
            unreachable!()
        };
        bindings.push(crate::mir::builder::emission::compare::emit_to_recorded(
            builder, dst, op, lhs, rhs,
        )?);
        Ok(result)
    } else {
        if kind != crate::mir::instruction::InvokeNormalResultKind::Bool {
            return Err(freeze("bool-condition/text-result"));
        }
        Ok(normal)
    }
}

pub(in crate::mir::builder) fn emit_scalar_operation_with_pending_v1(
    builder: &mut MirBuilder,
    writer: &mut RawRootGraphWriterV1,
    operation: InvokeOperation,
    fault_frame: ValueId,
    pending: &FaultCleanupPlanV1,
    bindings: &mut Vec<Binding>,
) -> Result<
    (
        ValueId,
        crate::mir::instruction::InvokeNormalResultKind,
        [Binding; 2],
    ),
    String,
> {
    operation
        .normal_result_kind()
        .ok_or_else(|| freeze("expression/string-result"))?;
    let normal = writer.reserve_block(builder)?;
    let graph = root_graph::emit_cleanup_suffixes_with_parent_v1(
        writer,
        builder,
        fault_frame,
        normal,
        pending, None,
        bindings,
    )?;
    emit_scalar_operation_to_landing_v1(
        builder,
        writer,
        operation,
        fault_frame,
        normal,
        graph.acquisition_fault,
        bindings,
    )
}

pub(in crate::mir::builder) fn emit_dynamic_acquisition_v1(
    builder: &mut MirBuilder,
    operand: crate::mir::instruction::DynamicMaterializationOperandV1,
    frame: ValueId,
    pending: &FaultCleanupPlanV1,
    bindings: &mut Vec<Binding>,
) -> Result<(ValueId, [Binding; 2]), String> {
    let (value, _, pair) = emit_scalar_operation_with_pending_v1(
        builder, &mut RawRootGraphWriterV1,
        InvokeOperation::DynamicMaterializeBorrowed { operand }, frame, pending, bindings,
    )?;
    Ok((value, pair))
}

/// The purpose lends its already checked Fault continuation. This sole writer
/// never replaces constructor field discharge with an expression ReturnFault.
pub(in crate::mir::builder) fn emit_scalar_operation_to_landing_v1(
    builder: &mut MirBuilder,
    writer: &mut RawRootGraphWriterV1,
    operation: InvokeOperation,
    fault_frame: ValueId,
    normal: BasicBlockId,
    fault: BasicBlockId,
    bindings: &mut Vec<Binding>,
) -> Result<
    (
        ValueId,
        crate::mir::instruction::InvokeNormalResultKind,
        [Binding; 2],
    ),
    String,
> {
    let value = builder.next_value_id();
    emit_scalar_operation_at_value_v1(builder, writer, operation, fault_frame, normal, fault, value, bindings)
}

fn emit_scalar_operation_at_value_v1(
    builder: &mut MirBuilder,
    writer: &mut RawRootGraphWriterV1,
    operation: InvokeOperation,
    fault_frame: ValueId,
    normal: BasicBlockId,
    fault: BasicBlockId,
    value: ValueId,
    bindings: &mut Vec<Binding>,
) -> Result<
    (
        ValueId,
        crate::mir::instruction::InvokeNormalResultKind,
        [Binding; 2],
    ),
    String,
> {
    let result = operation
        .normal_result_kind()
        .ok_or_else(|| freeze("expression/string-result"))?;
    let plugin_type = match &operation {
        InvokeOperation::PluginInvoke(call) => Some(call.declaration.box_name.clone()),
        _ => None,
    };
    let invoke = writer.emit_current(
        builder,
        MirInstruction::Invoke {
            operation,
            fault_frame,
            normal_landing: normal,
            fault_landing: fault,
        },
    )?;
    builder.start_new_block(normal)?;
    let projection = MirInstruction::InvokeNormalResult {
        invoke_block: invoke.0,
        dst: value,
    };
    writer.insert_projection(builder, normal, projection.clone())?;
    let pair = [invoke, (normal, projection)];
    bindings.extend(pair.iter().cloned());
    let kind = match result {
        crate::mir::instruction::InvokeNormalResultKind::OwnedString => MirType::String,
        crate::mir::instruction::InvokeNormalResultKind::I64 => MirType::Integer,
        crate::mir::instruction::InvokeNormalResultKind::Bool => MirType::Bool,
        crate::mir::instruction::InvokeNormalResultKind::DynamicCarrier => MirType::DynamicCarrier,
        crate::mir::instruction::InvokeNormalResultKind::Handle if plugin_type.is_some() =>
            MirType::Box(plugin_type.expect("external birth has a box name")),
        _ => return Err(freeze("expression/string-result")),
    };
    builder
        .function_state
        .type_ctx
        .value_types
        .insert(value, kind);
    Ok((value, result, pair))
}

/// Emit through the same result writer while reserving an affine result for
/// the cancellation branch of an argument End.
pub(in crate::mir::builder::ordinary_new_admission::selected) fn emit_dynamic_with_argument_cleanup_v1(
    builder: &mut MirBuilder,
    operation: InvokeOperation,
    fault_frame: ValueId,
    ends: Vec<InvokeOperation>,
    private_prefix: Vec<HomeCleanupActionV1>,
    homes: Vec<HomeCleanupActionV1>,
    bindings: &mut Vec<Binding>,
) -> Result<(ValueId, [Binding; 2], Option<(BasicBlockId, Vec<Binding>)>), String> {
    use crate::mir::instruction::InvokeNormalResultKind as Kind;
    let mut writer = RawRootGraphWriterV1;
    if ends.is_empty() {
        let (value, kind, pair) = emit_scalar_operation_with_pending_v1(
            builder, &mut writer, operation, fault_frame, &FaultCleanupPlanV1::unwind(private_prefix, homes), bindings,
        )?;
        if kind != Kind::DynamicCarrier {
            return Err(freeze("dynamic-expression/result-kind"));
        }
        return Ok((value, pair, None));
    }
    if operation.normal_result_kind() != Some(Kind::DynamicCarrier) {
        return Err(freeze("dynamic-expression/result-kind"));
    }
    let value = builder.next_value_id();
    let normal = writer.reserve_block(builder)?;
    let continuation = writer.reserve_block(builder)?;
    let plan = FaultCleanupPlanV1::operation(
        ends,
        &[InvokeOperation::DynamicCarrierEnd { carrier: value }.into()],
        private_prefix,
        homes,
    )?;
    plan.reject_duplicate_acquisition()?;
    let graph = root_graph::emit_cleanup_suffixes_with_parent_v1(
        &mut writer, builder, fault_frame, continuation, &plan, None, bindings,
    )?;
    let (_, _, pair) = emit_scalar_operation_at_value_v1(
        builder, &mut writer, operation, fault_frame, normal, graph.acquisition_fault, value, bindings,
    )?;
    let ingress = writer.emit_current(builder, MirInstruction::Jump { target: graph.clean, edge_args: None })?;
    bindings.push(ingress);
    builder.start_new_block(continuation)?;
    // The continuation may still be empty while the caller projects the
    // result. The exact final source verifier checks this destination.
    Ok((value, pair, Some((continuation, graph.normal_origins))))
}
