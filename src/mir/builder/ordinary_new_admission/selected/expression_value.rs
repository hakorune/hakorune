//! Sole ordered expression descent, independent of the terminal consumer.
//! Returns live acquisitions; the purpose wrapper owns cleanup and publication.
use crate::mir::resolved_semantics::OperationSiteV1;
use crate::mir::normal_callable_semantic_package::EvaluatedExpressionValueV1;
use super::*;
use crate::mir::dynamic_operator_contract::{
    DynamicOperatorFamilyV1 as OperatorFamily, DynamicOperatorNormalResultV1 as ResultKind,
};
use crate::mir::instruction::{StringInvokeOperand as Operand, StringInvokeOperation as Operation};
use crate::mir::normal_callable_semantic_package::{EmittedDynamicInvocationCallProjectionV1, EmittedLexicalCallProjectionV1, ExpressionReferenceReadV1, CallValidationContextV1, ExpressionCallTransientPrefixV1};
use crate::mir::resolved_semantics::home_new_prefix::{CheckedExpressionEvaluationV1, CheckedExpressionReferenceV1, ExpressionReadDemandV1, ExpressionScalarOperationLoanV1, LocalCallObservationV1};
use crate::mir::resolved_semantics::{OwnedExprSiteV1, ResolvedLiteralSourceV1 as Literal};
use crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1 as Node;
use std::rc::Rc;
type Binding = (BasicBlockId, MirInstruction);

#[path = "expression_value/cleanup.rs"]
mod cleanup;
pub(super) use cleanup::{
    bool_condition_temporary_operations_v1, check_i64_destination_v1, finish_bool_condition_continuation_v1,
    finish_deferred_argument_continuation, finish_dynamic_initializer_continuation,
    finish_rebind_continuation, finish_residence_with_displaced_continuation,
    finish_carrier_handoff, finish_scalar_continuation, finish_value_continuation_v1, materialize_carrier_return_v1, materialize_text_root,
    materialize_text_root_for_destination_v1,
};

#[path = "expression_value/invoke.rs"]
mod invoke;
use invoke::emit_string_value;
pub(super) use invoke::{emit_checked_scalar_condition_v1, emit_dynamic_with_argument_cleanup_v1};
pub(in crate::mir::builder) use invoke::{
    emit_dynamic_acquisition_v1, emit_scalar_operation_to_landing_v1, emit_scalar_operation_with_pending_v1,
};

#[path = "expression_value/reads.rs"]
mod reads;
#[path = "expression_value/model.rs"]
mod model;
pub(super) use model::EmittedExpressionValueV1;
pub(in crate::mir) use model::{EmittedExpressionBodyV1, ExpressionOwnedTemporaryV1};

pub(in crate::mir::builder) enum ExpressionCallEmissionV1 {
    Lexical(EmittedLexicalCallProjectionV1),
    Dynamic(Rc<EmittedDynamicInvocationCallProjectionV1>),
}

impl From<EmittedLexicalCallProjectionV1> for ExpressionCallEmissionV1 {
    fn from(call: EmittedLexicalCallProjectionV1) -> Self {
        Self::Lexical(call)
    }
}

pub(in crate::mir::builder) fn emit<T: Into<ExpressionCallEmissionV1>>(
    builder: &mut MirBuilder,
    state: &RefCell<CallableSemanticLoweringState>,
    ledger: &OrdinaryNewClaimLedgerV1,
    frame: &CheckedExpressionEvaluationV1,
    inherited: Option<&ExpressionCallTransientPrefixV1<'_>>,
    fault_prefix: Option<&[HomeCleanupActionV1]>,
    root_cleanup: Option<(Binding, Option<BasicBlockId>)>,
    emit_call: &mut impl FnMut(
        &mut MirBuilder, &RefCell<CallableSemanticLoweringState>,
        &LocalCallObservationV1, &[(OperationSiteV1, ExpressionOwnedTemporaryV1)], &[Option<EvaluatedExpressionValueV1>], &mut Vec<Binding>,
    ) -> Result<T, String>,
) -> Result<EmittedExpressionValueV1, String> {
    let (body, assignment_result) = emit_body_with_prefix(builder, state, ledger, frame, None, inherited, fault_prefix, root_cleanup,
        &mut |builder, state, call, acquired, values, bindings|
            emit_call(builder, state, call, acquired, values, bindings).map(Into::into),
    )?;
    let value = assignment_result
        .or_else(|| body.values[0].clone()).ok_or_else(|| freeze("print-expression/root-value"))?;
    Ok(EmittedExpressionValueV1 { value, purpose_acquisition: None, body })
}

#[derive(Clone, Copy)]
pub(super) enum TextMaterialization {
    None,
    Snapshot,
    CheckDynamic,
}

/// Lower a binding write RHS or a call argument, then materialize its Text
/// root as asked, before the parent consumes the value. `inherited` reaches
/// both the body and its inner calls; the parent keeps its own ends.
pub(super) fn emit_with_text_root_v1(
    builder: &mut MirBuilder,
    state: &RefCell<CallableSemanticLoweringState>,
    ledger: &OrdinaryNewClaimLedgerV1,
    evaluation: &CheckedExpressionEvaluationV1,
    text_materialization: TextMaterialization,
    inherited: Option<&ExpressionCallTransientPrefixV1<'_>>,
    fault_prefix: Option<&[HomeCleanupActionV1]>,
    consume_receiver: &dyn Fn(&crate::mir::normal_callable_semantic_package::LexicalInstanceCallDispositionRowV1) -> Result<(), String>,
    static_source: Option<&terminal_call::StaticExpressionCallIssuerV1<'_>>,
    argument_frames: &[Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1>],
) -> Result<EmittedExpressionValueV1, String> {
    let mut expression = emit(
        builder, state, ledger, evaluation, inherited, fault_prefix, None,
        &mut |builder, state, call, acquired, values, bindings| {
            terminal_call::emit_expression_call_with_dynamic_and_argument_frames(
                builder, state, ledger, evaluation, call, acquired, values, bindings,
                consume_receiver, static_source, argument_frames, inherited, None,
            )
        },
    )?;
    materialize_text_root_for_destination_v1(
        builder, &mut expression, !matches!(text_materialization, TextMaterialization::None),
        evaluation, matches!(text_materialization, TextMaterialization::CheckDynamic),
    )?;
    Ok(expression)
}

pub(super) fn emit_comparison_inputs_v1(builder: &mut MirBuilder, state: &RefCell<CallableSemanticLoweringState>,
    ledger: &OrdinaryNewClaimLedgerV1, frame: &CheckedExpressionEvaluationV1, comparison: usize,
    consume_receiver: &dyn Fn(&crate::mir::normal_callable_semantic_package::LexicalInstanceCallDispositionRowV1) -> Result<(), String>,
    static_source: &terminal_call::StaticExpressionCallIssuerV1<'_>,
    retained_argument_frames: &[std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1>],
    unwind: Option<&[HomeCleanupActionV1]>,
) -> Result<EmittedExpressionBodyV1, String> {
    emit_body_with_prefix(builder, state, ledger, frame, Some(comparison), None, unwind, None,
        &mut |builder, state, call, acquired, values, bindings|
            super::terminal_call::emit_expression_call_with_dynamic_and_argument_frames(
                builder, state, ledger, frame, call, acquired, values, bindings,
                consume_receiver, Some(static_source), retained_argument_frames, None, Some(comparison),
            )).map(|(body, _)| body)
}

pub(in crate::mir::builder) fn emit_original_scalar_copy_v1(
    builder: &mut MirBuilder,
    block: BasicBlockId,
    dst: ValueId,
    src: ValueId,
    ty: MirType,
) -> Result<Binding, String> {
    let instruction = MirInstruction::Copy { dst, src };
    builder.emit_instruction(instruction.clone())?;
    builder.function_state.type_ctx.value_types.insert(dst, ty);
    Ok((block, instruction))
}

fn emit_body_with_prefix(builder: &mut MirBuilder, state: &RefCell<CallableSemanticLoweringState>,
    ledger: &OrdinaryNewClaimLedgerV1, frame: &CheckedExpressionEvaluationV1,
    comparison: Option<usize>, inherited: Option<&ExpressionCallTransientPrefixV1<'_>>,
    fault_prefix: Option<&[HomeCleanupActionV1]>,
    root_cleanup: Option<(Binding, Option<BasicBlockId>)>,
    emit_call: &mut impl FnMut(&mut MirBuilder, &RefCell<CallableSemanticLoweringState>,
        &LocalCallObservationV1, &[(OperationSiteV1, ExpressionOwnedTemporaryV1)], &[Option<EvaluatedExpressionValueV1>], &mut Vec<Binding>)
        -> Result<ExpressionCallEmissionV1, String>,
) -> Result<(EmittedExpressionBodyV1, Option<EvaluatedExpressionValueV1>), String> {
    let order = match comparison {
        Some(node) => frame.scalar_invoke_input_order_v1(node).ok_or_else(|| freeze("bool-condition/text-comparison-source"))?,
        None => frame.ordered_nodes().to_vec(),
    };
    let owner = frame.source().owner();
    if state.borrow().owner() != owner { return Err(freeze("expression-value/state-owner")); }
    if !frame.reference_coverage_is_exact() { return Err(freeze("expression/reference-source-coverage")); }
    let mut prefix = None;
    let project_homes = |current| ledger.expression_home_unwind_at_v1(frame, current, None);
    let mut homes = Vec::new();
    let pending = |temporaries: &[_], private: &[HomeCleanupActionV1], homes: &[HomeCleanupActionV1]| {
        let (private, homes) = if root_cleanup.is_some() { (&[][..], &[][..]) } else { (private, homes) };
        FaultCleanupPlanV1::pending(temporaries, private, homes)
    };
    let source = frame.source();
    let result_node = source.value_node_v1(0);
    let mut bindings = Vec::new();
    let mut writer = RawRootGraphWriterV1;
    let mut entry = None;
    let mut fault_frame = None;
    let mut inline_start = None;
    let mut reads = Vec::new();
    let mut path_reads = std::collections::BTreeMap::new();
    let mut reference_reads = std::collections::BTreeMap::new();
    let mut direct_fields = std::collections::BTreeMap::new();
    let mut values: Vec<Option<EvaluatedExpressionValueV1>> = vec![None; source.nodes().len()];
    let mut field_outputs: Vec<Option<ValueId>> = vec![None; source.nodes().len()];
    let mut temporaries = Vec::new();
    let mut calls = Vec::new();
    let mut dynamic_calls = Vec::new();
    let acquire_operation = |builder: &mut MirBuilder, writer: &mut RawRootGraphWriterV1,
        operation, site, temporaries: &mut Vec<_>, private: &[_], homes: &[_], fault_frame, bindings: &mut Vec<_>| {
        let pending = pending(temporaries, private, homes)?;
        let (value, result, _) = emit_scalar_operation_with_pending_v1(
            builder, writer, operation, required_fault_frame(fault_frame)?, &pending, bindings)?;
        let (temporary, operand) = match result {
            crate::mir::instruction::InvokeNormalResultKind::OwnedString =>
                (ExpressionOwnedTemporaryV1::String(value), Operand::OwnedString(value)),
            crate::mir::instruction::InvokeNormalResultKind::DynamicCarrier =>
                (ExpressionOwnedTemporaryV1::DynamicCarrier(value), Operand::DynamicCarrier(value)),
            _ => return Err(freeze("print-expression/operator-result")),
        };
        temporaries.push((site, temporary));
        Ok(operand)
    };
    let intervals = crate::mir::resolved_value_profile::expression_children::evaluation_intervals_v1(&order);
    // Prepare the interval's reads before emitting any of its nodes. The
    // enclosing values, temporaries and unwind prefix span the intervals.
    let steps = intervals.flat_map(|interval| {
        std::iter::once((interval, None)).chain(interval.iter().map(move |&index| (interval, Some(index))))
    });
    for (order, index) in steps {
        let Some(index) = index else {
            let mut state = state.borrow_mut();
            validate_interval_reads_v1(builder, &state, ledger, frame, order)?;
            if prefix.is_none() {
                let mut private = inherited.map(|prefix| prefix.for_argument(frame)).transpose()?.unwrap_or_default();
                private.extend(fault_prefix.into_iter().flatten().cloned());
                homes = project_homes(frame.prior_homes())?;
                prefix = Some(private);
            }
            let mut inputs = reads::fulfill_v1(builder, &mut state, ledger, frame, order)?;
            reads = inputs.reads;
            path_reads.append(&mut inputs.path_reads);
            reference_reads.append(&mut inputs.reference_reads);
            direct_fields = inputs.direct_fields;
            if entry.is_none() && inputs.needs_fault_frame {
                let frame = state.borrow_fault_frame(builder)?;
                bindings.push(fault_frame_binding(builder, &state, frame)?);
                let start = writer.reserve_block(builder)?;
                let jump = writer.emit_current(builder, MirInstruction::Jump { target: start, edge_args: None })?;
                bindings.push(jump.clone());
                builder.start_new_block(start)?;
                fault_frame = Some(frame);
                entry = Some(jump);
            }
            inline_start = inline_start.or(inputs.inline_start);
            continue;
        };
        let private = prefix.as_deref().ok_or_else(|| freeze("expression/interval-prefix"))?;
        let require_fault_frame = || required_fault_frame(fault_frame);
        let node = &source.nodes()[index];
        if let Some(access) = frame.cores().values().filter(|core| order.contains(&core.node()))
            .filter_map(|core| core.field_array_access_v1())
            .find(|access| access.receiver_alias_v1().is_some() && access.receiver().site() == node.site()) {
            let read = path_reads.get(access.receiver()).ok_or_else(|| freeze("expression-value/read-slot"))?;
            let (value, _) = ledger.array_alias_operation_read_v1(access, read, CallValidationContextV1::Lowering(ledger))?;
            values[index] = Some(Operand::NormalInteger(value).into());
            continue;
        }
        if let Some(core) = frame.cores().values().filter(|core| order.contains(&core.node()))
            .find(|core| core.local_receiver_v1().is_some() && core.source().source().receiver_site() == node.site()) {
            let site = OwnedExprSiteV1::new(owner, node.site().clone());
            let read = path_reads.get(&site).ok_or_else(|| freeze("expression-value/read-slot"))?;
            let value = ledger.local_core_receiver_read_v1(core, read)?;
            values[index] = Some(Operand::NormalInteger(value).into());
            continue;
        }
        if frame.transfers_node(index) && !frame.direct_array_receiver_v1(index)
            .is_some_and(|core| order.contains(&core.node())) { continue; }
        if frame.node_is_identity(index) && !matches!(node.source(), Node::Shape(
            crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { .. })) { continue; }
        let site = OwnedExprSiteV1::new(owner, node.site().clone());
        if frame.ownership_v1().has_transfers() || inherited.is_some() {
            let current = frame.ownership_v1().before_site(&site)
                .ok_or_else(|| freeze("expression/argument-owner-unavailable"))?;
            let current = inherited.map(|prefix| prefix.homes_before_site_v1(&site, current))
                .transpose()?.unwrap_or(current);
            homes = project_homes(current)?;
        }
        if let Some(path) = ledger.statement_field_path_v1(&site, crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(ledger))? {
            let base = if let Some(parent) = path.parent() {
                source.nodes().iter().position(|node| node.site() == parent.site())
                    .and_then(|index| field_outputs[index]).ok_or_else(|| freeze("print-expression/path-parent-missing"))?
            } else {
                let root_site = OwnedExprSiteV1::new(owner, path.root_site().clone());
                path_reads.get(&root_site).ok_or_else(|| freeze("print-expression/path-root-missing"))?
                    .value_for(owner, path.root_site().node(), path.root()).map_err(|error| error.to_string())?
            };
            let descriptor = ledger.bind_result_path_receiver_v1(&site, base)?;
            let path_text = matches!(descriptor.result(), crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadResultV1::Text(_));
            let value = if descriptor.requires_checked_field_read_v1() {
                let normal = writer.reserve_block(builder)?;
                let pending = pending(&temporaries, private, &homes)?;
                let graph = root_graph::emit_cleanup_suffixes_with_parent_v1(&mut writer, builder, require_fault_frame()?,
                    normal, &pending, root_cleanup.as_ref().and_then(|(_, entry)| *entry), &mut bindings)?;
                let (value, pair, prefix) = builder.append_checked_received_field_read_v1(base, &descriptor,
                    &site, ledger, require_fault_frame()?, normal, graph.acquisition_fault)?;
                // A direct path uses the SAME committed root read. Nested
                // paths retain their existing checked-parent Normal proof.
                let read = if path.parent().is_none() {
                    let root_site = OwnedExprSiteV1::new(owner, path.root_site().clone());
                    Some(Rc::clone(path_reads.get(&root_site).ok_or_else(|| freeze("print-expression/path-root-missing"))?))
                } else { None };
                ledger.record_enclosed_checked_local_field_read_v1(&site, &descriptor, read, pair[0].clone(), pair[1].clone(), prefix.clone())?;
                bindings.extend(prefix);
                bindings.extend(pair);
                value
            } else {
                let (value, binding) = builder.complete_exact_field_read_v1(base, descriptor.field(), &site, ledger,
                    crate::mir::builder::fields::PreparedExactFieldReadClaimV1::Local(Rc::clone(&descriptor)))?;
                bindings.push(binding);
                value
            };
            field_outputs[index] = Some(value);
            if !frame.node_is_identity(index) {
                // A final Text hop is an independent copy the expression owns until End.
                if path_text {
                    temporaries.push((OperationSiteV1::Expression(site.clone()), ExpressionOwnedTemporaryV1::String(value)));
                    }
                values[index] = Some(EvaluatedExpressionValueV1::field_read_v1(value, &descriptor, frame, index));
            }
            continue;
        }
        if let Some(operation) = frame.operations().iter().find(|loan| loan.node() == index && loan.scalar_copy_v1().is_some()) {
            let (operand, kind) = operation.scalar_copy_v1().ok_or_else(|| freeze("expression/copy-contract"))?;
            let value = values[operand].as_ref().ok_or_else(|| freeze("expression/copy-contract"))?;
            let copied = builder.next_value_id();
            let result = match (kind, value) {
                (crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind::Integer, EvaluatedExpressionValueV1::Operand(Operand::NormalInteger(_))) => EvaluatedExpressionValueV1::Operand(Operand::NormalInteger(copied)),
                (crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind::Bool, EvaluatedExpressionValueV1::Bool(_) | EvaluatedExpressionValueV1::Operand(Operand::NormalInteger(_))) => EvaluatedExpressionValueV1::Bool(copied),
                _ => return Err(freeze("expression/copy-contract")),
            };
            let original = value.value().ok_or_else(|| freeze("expression/copy-contract"))?;
            let block = builder.function_state.current_block.ok_or_else(|| freeze("no-block"))?;
            let ty = match kind {
                crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind::Integer => MirType::Integer,
                crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind::Bool => MirType::Bool,
            };
            bindings.push(emit_original_scalar_copy_v1(builder, block, copied, original, ty)?);
            values[index] = Some(result);
            continue;
        }
        if let Some((op, operand)) = source.unary_operand_node_v1(index) {
            let boolean = op == crate::mir::UnaryOp::Not;
            let input = if boolean && frame.truth_node_v1(operand) {
                let pending = pending(&temporaries, private, &homes)?;
                emit_checked_scalar_condition_v1(builder, frame, operand, &values, None,
                    fault_frame, &pending, root_cleanup.as_ref().and_then(|(_, fault)| *fault), &mut bindings)?
            } else {
                values[operand].as_ref().and_then(|value| value.value()).ok_or_else(|| freeze("expression/not-operand"))?
            };
            let result = builder.next_value_id();
            let block = builder.function_state.current_block.ok_or_else(|| freeze("no-block"))?;
            let (ty, value) = if boolean {
                (MirType::Bool, EvaluatedExpressionValueV1::Bool(result))
            } else {
                (MirType::Integer, EvaluatedExpressionValueV1::Operand(Operand::NormalInteger(result)))
            };
            bindings.push((block, crate::mir::builder::ops::unary::emit_unary_row_v1(
                builder, result, op, input, ty)?));
            values[index] = Some(value);
            continue;
        }
        if let Some(tail) = source.transparent_tail_node_v1(index) {
            values[index] = Some(values[tail].clone().ok_or_else(|| freeze("print-expression/node-value"))?);
            continue;
        }
        if let Some(reference) = frame.references().get(&index).filter(|reference| reference.read_demand_v1() == Some(ExpressionReadDemandV1::Declared)) {
            let read = reference_reads.get(&index).ok_or_else(|| freeze("expression/reference-read-missing"))?;
            let value = read.declared_read_value_v1(frame, index, CallValidationContextV1::Lowering(ledger))?;
            values[index] = Some(EvaluatedExpressionValueV1::declared_value_v1(value, reference)?);
            continue;
        }
        let produces_result = index == result_node;
        let local_result = produces_result && source.root().initializer().is_some();
        if frame.is_unread_null_v1(index) { continue; }
        if let Node::Literal(Literal::Null) = node.source() {
            let printed = produces_result && matches!(source.root(),
                crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Statement {
                    role: crate::mir::resolved_value_profile::expression_root::StatementExpressionRoleV1::PrintValue, ..
                });
            // A missing value has one display text, so print takes that text.
            if printed {
                values[index] = Some(EvaluatedExpressionValueV1::Operand(Operand::StaticText { utf8: "null".into() }));
                continue;
            }
            // A root `null` is the whole value Resolve admitted (a Local
            // initializer or an Array element).
            if !produces_result && !frame.is_compared_null_v1(index) && !frame.operations().iter().any(|loan| {
                loan.nullable_alias_null_v1()
                    .is_some_and(|(_, null)| null == index)
            }) {
                return Err(freeze("expression/reference-source-node"));
            }
            let value = builder.next_value_id();
            let block = builder
                .function_state
                .current_block
                .ok_or_else(|| freeze("no-block"))?;
            let instruction = MirInstruction::Const {
                dst: value,
                value: crate::mir::ConstValue::Null,
            };
            builder.emit_instruction(instruction.clone())?;
            bindings.push((block, instruction));
            values[index] = Some(EvaluatedExpressionValueV1::Null(value));
            continue;
        }
        if let Node::Literal(Literal::Bool(literal)) = node.source() {
            builder.function_state.current_block.ok_or_else(|| freeze("no-block"))?;
            let value = crate::mir::builder::emission::constant::emit_bool_recorded(builder, *literal)?
                .into_recorded_value(&mut bindings);
            values[index] = Some(EvaluatedExpressionValueV1::Bool(value));
            continue;
        }
        if let Node::Literal(Literal::Float(bits)) = node.source() {
            builder.function_state.current_block.ok_or_else(|| freeze("no-block"))?;
            let value = crate::mir::builder::emission::constant::emit_float_recorded(builder, f64::from_bits(*bits))?
                .into_recorded_value(&mut bindings);
            values[index] = Some(EvaluatedExpressionValueV1::Float(value));
            continue;
        }
        let value = match node.source() {
            Node::Literal(Literal::String(text)) if local_result || produces_result && frame.records_root_literal_v1() => Operand::TextOperand(
                crate::mir::builder::emission::constant::emit_string_recorded(builder, text.to_string())?
                    .into_recorded_value(&mut bindings),
            ),
            Node::Literal(Literal::String(text)) => Operand::StaticText { utf8: text.to_string() },
            Node::Literal(Literal::Integer(literal)) => {
                builder.function_state.current_block.ok_or_else(|| freeze("no-block"))?;
                let value = crate::mir::builder::emission::constant::emit_integer_recorded(builder, *literal)?
                    .into_recorded_value(&mut bindings);
                Operand::NormalInteger(value)
            }
            Node::Shape(crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { .. }) => {
                let site = OwnedExprSiteV1::new(owner, node.site().clone());
                let (base, source, slot) = direct_fields.remove(&index)
                    .ok_or_else(|| freeze("print-expression/field-source-missing"))?;
                let original_read = reads[slot].take();
                let text = matches!(source.result(), crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadResultV1::Text(_));
                let value = if source.requires_checked_field_read_v1() {
                    let normal = writer.reserve_block(builder)?;
                    let pending = pending(&temporaries, private, &homes)?;
                    let graph = root_graph::emit_cleanup_suffixes_with_parent_v1(&mut writer, builder, require_fault_frame()?,
                        normal, &pending, root_cleanup.as_ref().and_then(|(_, entry)| *entry), &mut bindings)?;
                    let (value, pair, prefix) = builder.append_checked_received_field_read_v1(base, &source,
                        &site, ledger, require_fault_frame()?, normal, graph.acquisition_fault)?;
                    ledger.record_enclosed_checked_local_field_read_v1(&site, &source,
                        Some(Rc::new(original_read.ok_or_else(|| freeze("print-expression/field-exact-read-missing"))?)), pair[0].clone(), pair[1].clone(), prefix.clone())?;
                    bindings.extend(prefix);
                    bindings.extend(pair);
                    value
                } else {
                    let (value, binding) = builder.complete_exact_field_read_v1(base, source.field(), &site, ledger,
                        crate::mir::builder::fields::PreparedExactFieldReadClaimV1::Local(Rc::clone(&source)))?;
                    if let Some(read) = original_read {
                        ledger.retain_raw_field_receiver_v1(&site, &source, Rc::new(read))?;
                    } else if source.requires_exact_receiver_v1() {
                        return Err(freeze("print-expression/field-exact-read-missing"));
                    }
                    bindings.push(binding);
                    value
                };
                if text {
                    temporaries.push((OperationSiteV1::Expression(site.clone()), ExpressionOwnedTemporaryV1::String(value)));
                }
                values[index] = Some(EvaluatedExpressionValueV1::field_read_v1(value, &source, frame, index));
                continue;
            }
            Node::Reference(_) => {
                let observed = reference_reads.get(&index).ok_or_else(|| freeze("expression/reference-read-missing"))?;
                observed.operand(frame, index, CallValidationContextV1::Lowering(ledger))?
            }
            Node::MethodCall if frame.cores().contains_key(&index) => {
                let operation = crate::mir::normal_callable_semantic_package::checked_expression_core_with_index_v1(
                    &frame.cores()[&index],
                    &values,
                    |carrier| {
                        let pending = pending(&temporaries, private, &homes)?;
                        let (integer, _, _) = emit_scalar_operation_with_pending_v1(
                            builder, &mut writer, InvokeOperation::DynamicCarrierInteger { carrier },
                            require_fault_frame()?, &pending, &mut bindings,
                        )?;
                        Ok(integer)
                    },
                )?;
                let operation = match operation {
                    std::ops::ControlFlow::Continue(read) => {
                        let dst = if let Some(receiver) = read.array_receiver_v1() {
                            let dst = builder.next_value_id();
                            let block = builder.function_state.current_block.ok_or_else(|| freeze("no-block"))?;
                            let core = &frame.cores()[&index];
                            let operation = crate::mir::instruction::ArrayReadOperationV1::Count;
                            let read = if let Some(holder) = core.local_array_v1() {
                                if ledger.live_named_array_holder_value_v1(holder)? != receiver {
                                    return Err(freeze("expression-core/source-identity"));
                                }
                                builder.emit_recorded_array_count_v1(block, receiver, dst)?
                            } else {
                                let recipe = ledger.field_array_read_recipe_v1(owner, &site)?
                                    .ok_or_else(|| freeze("expression-core/source-identity"))?;
                                if core.field_array_access_v1().is_none_or(|source|
                                    source.as_ref() != recipe.source().as_ref()) {
                                    return Err(freeze("expression-core/source-identity"));
                                }
                                let site_id = builder.emit_checked_field_array_read_v1(&recipe, receiver, operation, dst)?;
                                state.borrow_mut().record_field_array_read_v1(recipe, site_id, receiver, operation, dst)?;
                                (block, MirInstruction::ArrayRead { site_id, dst: Some(dst), receiver, operation })
                            };
                            bindings.push(read);
                            dst
                        } else { invoke::emit_frame_free_text_read_v1(builder, &read, &mut bindings)? };
                        values[index] = Some(read.evaluated_result_v1(dst));
                        state.borrow_mut().complete_expression_core_source_v1(&frame.cores()[&index])?;
                        continue;
                    }
                    std::ops::ControlFlow::Break(operation) => operation,
                };
                let value = match operation {
                    InvokeOperation::String(operation) => emit_string_value(builder, &mut writer, operation,
                        source.expression_operation_site_v1(index), require_fault_frame()?, &mut temporaries,
                        private, &homes, &mut bindings)?,
                    operation @ InvokeOperation::DynamicArrayGet { .. } => {
                        let pending = pending(&temporaries, private, &homes)?;
                        let (value, result, _) = emit_scalar_operation_with_pending_v1(
                            builder, &mut writer, operation, require_fault_frame()?, &pending, &mut bindings)?;
                        if result != crate::mir::instruction::InvokeNormalResultKind::DynamicCarrier {
                            return Err(freeze("expression-core/array-get-result"));
                        }
                        temporaries.push((source.expression_operation_site_v1(index), ExpressionOwnedTemporaryV1::DynamicCarrier(value)));
                        Operand::DynamicCarrier(value)
                    }
                    // A checked i64 read of a named-local Map: a normal scalar, no
                    // owned temporary; a Fault unwinds the live Homes, Map included.
                    operation @ InvokeOperation::Map(crate::mir::instruction::MapInvokeOperation::CheckedGetI64 { .. }) => {
                        let pending = pending(&temporaries, private, &homes)?;
                        let (value, result, _) = emit_scalar_operation_with_pending_v1(
                            builder, &mut writer, operation, require_fault_frame()?, &pending, &mut bindings)?;
                        if result != crate::mir::instruction::InvokeNormalResultKind::I64 {
                            return Err(freeze("expression-core/map-get-result"));
                        }
                        Operand::NormalInteger(value)
                    }
                    _ => return Err(freeze("expression-core/operation-domain")),
                };
                state.borrow_mut().complete_expression_core_source_v1(&frame.cores()[&index])?;
                value
            }
            Node::MethodCall => {
                let call = frame.calls().iter().find(|call| call.site().site() == node.site())
                    .ok_or_else(|| freeze("print-expression/call-source-missing"))?;
                match emit_call(builder, state, call, &temporaries, &values, &mut bindings)? {
                    ExpressionCallEmissionV1::Lexical(packet) => {
                        let packet = Rc::new(packet);
                        let value = packet.value_with_ledger(owner, call.arguments(), ledger)?;
                        let owned = frame.owned_result_nodes().contains(&index);
                        let result = packet.original_source().result();
                        if owned != matches!(result, Some(crate::mir::instruction::InvokeCallResultKind::OwnedString
                            | crate::mir::instruction::InvokeCallResultKind::NullableText | crate::mir::instruction::InvokeCallResultKind::OwnedDynamicCarrier)) {
                            return Err(freeze("print-expression/call-source-missing"));
                        }
                        calls.push(packet);
                        if result.is_some_and(crate::mir::instruction::InvokeCallResultKind::yields_carrier) {
                            if call.dynamic_invocation_result_lifecycle_v1().is_none() {
                                return Err(freeze("print-expression/call-source-missing"));
                            }
                            temporaries.push((source.expression_operation_site_v1(index), ExpressionOwnedTemporaryV1::DynamicCarrier(value)));
                            Operand::DynamicCarrier(value)
                        } else if owned {
                            temporaries.push((OperationSiteV1::Expression(site.clone()), ExpressionOwnedTemporaryV1::String(value)));
                            Operand::OwnedString(value)
                        } else if result == Some(crate::mir::instruction::InvokeCallResultKind::Bool) {
                            values[index] = Some(EvaluatedExpressionValueV1::Bool(value));
                            continue;
                        }
                        else { Operand::NormalInteger(value) }
                    }
                    ExpressionCallEmissionV1::Dynamic(packet) => {
                        if !matches!(call.result_source(), Some(crate::mir::resolved_semantics::home_new_prefix::LocalCallResultSourceV1::DynamicInvocation(_)))
                            || call.dynamic_invocation_result_lifecycle_v1().is_none() {
                            return Err(freeze("dynamic-expression/call-source"));
                        }
                        let value = packet.value();
                        dynamic_calls.push(packet);
                        temporaries.push((source.expression_operation_site_v1(index), ExpressionOwnedTemporaryV1::DynamicCarrier(value)));
                        Operand::DynamicCarrier(value)
                    }
                }
            }
            Node::Binary(_) if frame.operations().iter().any(|operation|
                operation.node() == index && operation.normal_result_v1() == Some(ResultKind::TrivialBool)) => {
                let pending = pending(&temporaries, private, &homes)?;
                let value = emit_checked_scalar_condition_v1(builder, frame, index, &values, None,
                    fault_frame, &pending, root_cleanup.as_ref().and_then(|(_, fault)| *fault), &mut bindings)?;
                values[index] = Some(EvaluatedExpressionValueV1::Bool(value));
                continue;
            }
            Node::Binary(binary) => {
                let operand = |site| source.nodes().iter().position(|node| node.site() == site)
                    .and_then(|node| values[node].as_ref()).ok_or_else(|| freeze("print-expression/operand-missing"))
                    .and_then(|value| value.binary_operand_v1());
                let left = operand(binary.lhs())?;
                let right = operand(binary.rhs())?;
                let operation = frame.operations().iter().find(|loan| loan.node() == index)
                    .ok_or_else(|| freeze("print-expression/operator-source-missing"))?;
                match operation.normal_result_v1().ok_or_else(|| freeze("expression/finite-envelope-execution-pending"))? {
                    ResultKind::NormalInteger => {
                        let (Operand::NormalInteger(lhs), Operand::NormalInteger(rhs)) = (left, right) else {
                            return Err(freeze("print-expression/integer-operands"));
                        };
                        let operator = operation.integer_operator_v1().ok_or_else(|| freeze("print-expression/operator-source-missing"))?;
                        let binding = emit_integer_operation(builder, ledger, operator, operation.scalar_source_v1(), (lhs, rhs), &mut bindings)?;
                        let value = binding.1.dst_value().ok_or_else(|| freeze("print-expression/integer-result"))?;
                        // A checked operation already proves the result's
                        // scalar kind, including an opaque entry's I64 view.
                        builder.function_state.type_ctx.value_types.entry(value).or_insert(MirType::Integer);
                        bindings.push(binding);
                        Operand::NormalInteger(value)
                    }
                    normal @ (ResultKind::OwnedStringValue | ResultKind::SelfContainedNonAliasingDynamicCarrier) => {
                        if !frame.owned_result_nodes().contains(&index) {
                            return Err(freeze("print-expression/dynamic-operator-contract"));
                        }
                        let family = if normal == ResultKind::OwnedStringValue {
                            Some(OperatorFamily::Add)
                        } else {
                            operation.single_envelope().map(|law| law.domain().family())
                        };
                        let invocation = match family {
                            Some(OperatorFamily::Add) => frame.owned_add_v1(normal, [binary.lhs(), binary.rhs()], left, right)?,
                            Some(OperatorFamily::Sub) => {
                                let (Operand::Dynamic(lhs) | Operand::DynamicCarrier(lhs), Operand::NormalInteger(rhs)) = (left, right) else {
                                    return Err(freeze("print-expression/dynamic-sub-operands"));
                                };
                                InvokeOperation::DynamicCarrierSubI64 { carrier: lhs, rhs }
                            }
                            _ => return Err(freeze("print-expression/dynamic-operator-contract")),
                        };
                        acquire_operation(builder, &mut writer, invocation, source.expression_operation_site_v1(index),
                            &mut temporaries, private, &homes, fault_frame, &mut bindings)?
                    }
                    _ => return Err(freeze("print-expression/operator-result")),
                }
            }
            _ => return Err(freeze("print-expression/source-node")),
        };
        values[index] = Some(value.into());
    }
    crate::mir::normal_callable_semantic_package::validate_expression_acquisition_prefix_v1(frame, comparison, None, &temporaries, &values,
        builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?)?;
    if frame.ownership_v1().has_transfers() || inherited.is_some() {
        let site = frame.ownership_v1().last_site().cloned().unwrap_or_else(||
            OwnedExprSiteV1::new(owner, frame.source().nodes()[0].site().clone()));
        let current = inherited.map(|prefix| prefix.homes_after_site_v1(&site, frame.ownership_v1().end()))
            .transpose()?.unwrap_or_else(|| frame.ownership_v1().end());
        homes = project_homes(current)?;
    }
    let private_prefix = prefix.ok_or_else(|| freeze("expression/interval-prefix"))?;
    let private = private_prefix.as_slice();
    let root_site = source.result_operation_site_v1();
    let assignment_result = if let Some((operator, old)) = source.assignment_operation() {
        let operand = |index: usize| values[index].as_ref().ok_or_else(|| freeze("rebind-expression/operands"))?.binary_operand_v1();
        let (left, right) = (operand(old)?, operand(0)?);
        let result = if let Some(envelope) = frame.assignment_envelope_v1() {
            let invocation = frame.owned_add_v1(envelope.normal_result(), [source.nodes()[old].site(), source.nodes()[0].site()], left, right)?;
            acquire_operation(builder, &mut writer, invocation, root_site.clone(), &mut temporaries, private, &homes, fault_frame, &mut bindings)?
        } else {
            let (Operand::NormalInteger(left), Operand::NormalInteger(right)) = (left, right)
                else { return Err(freeze("print-expression/integer-operands")); };
            let binding = emit_integer_operation(builder, ledger, operator, frame.assignment_scalar_v1(), (left, right), &mut bindings)?;
            let value = binding.1.dst_value().ok_or_else(|| freeze("rebind-expression/result-definition"))?;
            bindings.push(binding);
            Operand::NormalInteger(value)
        };
        Some(result.into())
    } else { None };
    let inline_range = cleanup::finish_inline_scope_v1(builder, inline_start)?;
    Ok((EmittedExpressionBodyV1 { root_site, values, calls, dynamic_calls,
        path_reads: path_reads.into_values().collect(), reference_reads, temporaries, private_prefix, homes, fault_frame, entry, inline_range, bindings, root_cleanup }, assignment_result))
}

fn required_fault_frame(frame: Option<ValueId>) -> Result<ValueId, String> {
    frame.ok_or_else(|| freeze("expression/fault-frame-required"))
}

fn validate_interval_reads_v1(
    builder: &MirBuilder,
    state: &CallableSemanticLoweringState,
    ledger: &OrdinaryNewClaimLedgerV1,
    frame: &CheckedExpressionEvaluationV1,
    order: &[usize],
) -> Result<(), String> {
    let owner = frame.source().owner();
    // Reject unconnected carriers/finite selection before any committed read,
    // FaultFrame or MIR effect; a retained source class is not a physical value.
    // Corroborate every original finite requirement before the retained
    // multi-envelope execution fence. Preparation consumes no source read.
    for (_, original) in frame.references().iter().filter(|(node, _)| order.contains(node)) {
        if let CheckedExpressionReferenceV1::FiniteEntry { read, exclusion } = original {
            let prepared = state.prepare_exact_lexical_read(owner, read.requirement().read().node(), read.requirement().binding())
                .map_err(|error| error.to_string())?;
            let (_, _, domain) = ledger.validate_prepared_finite_entry_read_v1(read.requirement(),
                builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?, prepared.observation_v1(), None)?;
            if !read.corroborates_finite_domain_v1(&domain) || read.execution_leaf_class_v1(exclusion.as_deref()).is_none() {
                return Err(freeze("expression/reference-initializer-domain"));
            }
        }
    }
    if frame.operations().iter().any(|operation| operation.normal_result_v1().is_none()) {
        return Err(freeze("expression/finite-envelope-execution-pending"));
    }
    for &index in order {
        if frame.transfers_node(index) || frame.node_is_identity(index) { continue; }
        if matches!(frame.references().get(&index), Some(CheckedExpressionReferenceV1::Scalar(read)) if read.is_obligation_v1()) {
            return Err(freeze("expression/reference-scalar-obligation"));
        }
        if let Some(CheckedExpressionReferenceV1::ArgumentEntry(requirement)) = frame.references().get(&index) {
            let prepared = state.prepare_exact_lexical_read(owner, requirement.read().node(), requirement.binding()).map_err(|error| error.to_string())?;
            ledger.validate_prepared_text_entry_read_v1(requirement,
                builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?, prepared.observation_v1())?;
        }
        if matches!(frame.source().nodes()[index].source(), Node::Reference(_))
            && frame.references().get(&index).is_none_or(|reference| reference.read_demand_v1() == Some(ExpressionReadDemandV1::Pending)) {
            return Err(freeze("expression/reference-execution-pending"));
        }
    }
    Ok(())
}

fn emit_integer_operation(
    builder: &mut MirBuilder, ledger: &OrdinaryNewClaimLedgerV1, operator: crate::mir::BinaryOp,
    scalar: Option<&Rc<ExpressionScalarOperationLoanV1>>, (lhs, rhs): (ValueId, ValueId),
    bindings: &mut Vec<Binding>,
) -> Result<Binding, String> {
    use crate::ast::BinaryOperator as Ast;
    use crate::mir::BinaryOp;
    let Some(scalar) = scalar else {
        return crate::mir::builder::ops::arithmetic::build_arithmetic_op_recorded(builder, operator, lhs, rhs)?
            .original().cloned().ok_or_else(|| freeze("print-expression/integer-append"));
    };
    let operator = match operator {
        BinaryOp::Add => Ast::Add,
        BinaryOp::Sub => Ast::Subtract,
        BinaryOp::Div => Ast::Divide,
        BinaryOp::Mod => Ast::Modulo,
        _ => return Err(freeze("print-expression/operator-source-missing")),
    };
    let (completed, relations) = builder.build_source_scalar_with_divisor_from_values_recorded(operator, lhs, rhs, scalar.positive_divisor())?;
    for relation in &relations {
        relation.append_materialization_chain_v1(bindings);
    }
    let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?;
    let record = ledger.record_scalar_operation_append_v1(Rc::clone(scalar), (lhs, rhs), relations,
        &completed, builder.local_ssa_physical_correspondence_v1(), function)?;
    let binding = record.original().clone();
    builder.function_state.local_ssa_correspondence.install_scalar_original(function, record)?;
    Ok(binding)
}
