//! Physical construction of the exact source-owned Array holder.
use super::*;
use crate::mir::instruction::{OwnedArrayInvokeOperation as Array, OwnedArraySlotDescriptorV1};
use crate::mir::normal_callable_semantic_package::PreparedOwnedArrayConstructionV1;

pub(in crate::mir::builder) fn emit_construction(
    builder: &mut MirBuilder,
    owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
    state: &RefCell<CallableSemanticLoweringState>,
    ledger: &OrdinaryNewClaimLedgerV1,
    source: PreparedOwnedArrayConstructionV1,
    consume_receiver: &dyn Fn(&crate::mir::normal_callable_semantic_package::LexicalInstanceCallDispositionRowV1) -> Result<(), String>,
    static_source: Option<&dyn super::terminal_call::ExpressionSourceEmissionPortV1>,
    argument_frames: &[std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1>],
) -> Result<ValueId, String> {
    let site = source.site();
    if owner != site.owner() {
        return Err(freeze("owned-array-owner-drift"));
    }
    let plain = source.plain_value_source_v1().is_some();
    let allocation = source.allocation_operation_v1();
    let carrier_profile = source.uses_dynamic_carrier_array_abi();
    let descriptor = source.uses_owned_slots_v1().then(|| source.descriptor());
    let elements = source.literal_elements_v1().to_vec();
    let children = source.literal_child_elements_v1();
    ledger.begin_owned_array_construction(source)?;
    let frame = state.borrow_mut().materialize(builder)?;
    let mut bindings = vec![fault_frame_binding_with_port(builder, &*state.borrow(), frame)?];
    let allocation_fault = fault_landing_for(
        builder,
        frame,
        &FaultCleanupPlanV1::unwind(Vec::new(), ledger.owned_array_construction_unwind(&site)?),
        &mut bindings,
    )?;
    let array = super::invoke_operation::emit(
        builder,
        frame,
        allocation,
        allocation_fault,
        &mut bindings,
    )?
    .0
    .ok_or_else(|| freeze("owned-array-allocation-result"))?;
    if let Some(descriptor) = descriptor.filter(|_| plain) {
        // A counted holder of child Arrays ends by its share on every edge.
        let private = release_first(array, &[]);
        let homes = ledger.owned_array_construction_unwind(&site)?;
        let claim_fault = fault_landing_for(builder, frame, &FaultCleanupPlanV1::unwind(private, homes), &mut bindings)?;
        let claim = InvokeOperation::OwnedArray(Array::Claim { array, descriptor });
        super::invoke_operation::emit(builder, frame, claim, claim_fault, &mut bindings)?;
    } else if !plain {
        // A failed Claim has no owned-slot state. Release only its acquired outer
        // storage, then unwind the original prior Homes in source-issued order.
        let claim_fault = builder.next_block_id();
        let release = MirInstruction::ArrayResidenceRelease { value: array };
        bindings.push((claim_fault, release.clone()));
        append_block(
            builder,
            claim_fault,
            MirInstruction::Jump {
                target: allocation_fault,
                edge_args: None,
            },
            &mut bindings,
        )?;
        builder
            .function_state
            .current_function
            .as_mut()
            .ok_or_else(|| freeze("no-function"))?
            .blocks
            .get_mut(&claim_fault)
            .expect("fresh cleanup block")
            .add_instruction(release);
        let claim = match (carrier_profile, descriptor) {
            (true, None) => InvokeOperation::DynamicCarrierArray(
                crate::mir::instruction::DynamicCarrierArrayInvokeOperation::Claim { array },
            ),
            (false, Some(descriptor)) => {
                InvokeOperation::OwnedArray(Array::Claim { array, descriptor })
            }
            _ => return Err(freeze("owned-array-profile-drift")),
        };
        super::invoke_operation::emit(builder, frame, claim, claim_fault, &mut bindings)?;
    }
    builder
        .function_state
        .type_ctx
        .value_types
        .insert(array, MirType::Box("ArrayBox".into()));
    ledger.record_owned_array_construction(&site, array, bindings)?;
    let mut elements = elements.into_iter();
    let mut emit_leaf = |builder: &mut MirBuilder, receiver,
        evaluation: std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1>,
        held: &[HomeCleanupActionV1]| {
        let prefix = crate::mir::normal_callable_semantic_package::ExpressionCallTransientPrefixV1::for_array_element_v1(&evaluation, held)?;
        let mut element = super::expression_value::emit_with_text_root_v1(
            builder, state, ledger, &evaluation, super::expression_value::TextMaterialization::None,
            Some(&prefix), None, consume_receiver, static_source, argument_frames,
        )?;
        let (invoke, continuation) = element.finish_array_append(builder, receiver, evaluation.owns_dynamic_root_v1(), &evaluation,
            (crate::mir::ArrayElementWriteKind::LiteralAppend, crate::mir::ArrayWriteProducerKind::Literal), None)?;
        Ok::<_, String>((evaluation, element.body, invoke, continuation))
    };
    let release = release_first(array, &[]);
    if let Some(children) = children {
        let homes = ledger.owned_array_construction_unwind(&site)?;
        let mut bindings = Vec::new();
        let mut details = Vec::new();
        emit_elements(builder, frame, &children, array, &release, &homes, &mut bindings,
            &mut |builder, receiver, element, held, bindings| {
                let evaluation = elements.next().filter(|evaluation| evaluation.source().nodes()[0].site() == element)
                    .ok_or_else(|| freeze("array-literal/element-projection"))?;
                let detail = emit_leaf(builder, receiver, evaluation, held)?;
                for binding in &detail.1.bindings {
                    if !bindings.contains(binding) {
                        bindings.push(binding.clone());
                    }
                }
                details.push(detail);
                Ok(())
            })?;
        ledger.record_owned_array_construction(&site, array, bindings)?;
        for (evaluation, body, invoke, continuation) in details {
            ledger.record_owned_array_literal_element_v1(&site, evaluation, body, invoke, continuation)?;
        }
    } else {
        for evaluation in elements.by_ref() {
            let (evaluation, body, invoke, continuation) = emit_leaf(builder, array, evaluation, &release)?;
            ledger.record_owned_array_construction(&site, array, body.bindings.clone())?;
            ledger.record_owned_array_literal_element_v1(&site, evaluation, body, invoke, continuation)?;
        }
    }
    if elements.next().is_some() {
        return Err(freeze("array-literal/element-census"));
    }
    Ok(array)
}

type ArrayLeafEmitter<'a> = dyn FnMut(
    &mut MirBuilder, ValueId, &crate::mir::resolved_semantics::SourceExprSiteV1,
    &[HomeCleanupActionV1], &mut Vec<(BasicBlockId, MirInstruction)>,
) -> Result<(), String> + 'a;

/// A fresh literal Array built where the builder stands. `outer` is owed while
/// it does not exist; on Normal the caller holds its one share.
fn emit_fresh_array(
    builder: &mut MirBuilder,
    frame: ValueId,
    literal: &crate::mir::resolved_semantics::ArrayLiteralV1,
    outer: &[HomeCleanupActionV1],
    homes: &[HomeCleanupActionV1],
    bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
    emit_leaf: &mut ArrayLeafEmitter<'_>,
) -> Result<ValueId, String> {
    let fault = fault_landing_for(builder, frame, &FaultCleanupPlanV1::unwind(outer.to_vec(), homes.to_vec()), bindings)?;
    let allocation = InvokeOperation::IntrinsicArrayNew { placement: crate::mir::instruction::MapPlacementV1::DirectCounted };
    let array = super::invoke_operation::emit(builder, frame, allocation, fault, bindings)?
        .0
        .ok_or_else(|| freeze("array-child/allocation-result"))?;
    builder.function_state.type_ctx.value_types.insert(array, MirType::Box("ArrayBox".into()));
    let release = release_first(array, outer);
    if literal.holds_arrays() {
        let fault = fault_landing_for(builder, frame, &FaultCleanupPlanV1::unwind(release.clone(), homes.to_vec()), bindings)?;
        let claim = InvokeOperation::OwnedArray(Array::Claim {
            array, descriptor: OwnedArraySlotDescriptorV1::counted_array(false),
        });
        super::invoke_operation::emit(builder, frame, claim, fault, bindings)?;
    }
    emit_elements(builder, frame, literal.elements(), array, &release, homes, bindings, emit_leaf)?;
    Ok(array)
}

/// Fill the fresh Array in source order; `release` ends it and what it holds.
fn emit_elements(
    builder: &mut MirBuilder,
    frame: ValueId,
    elements: &[crate::mir::resolved_semantics::ArrayLiteralElementV1],
    array: ValueId,
    release: &[HomeCleanupActionV1],
    homes: &[HomeCleanupActionV1],
    bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
    emit_leaf: &mut ArrayLeafEmitter<'_>,
) -> Result<(), String> {
    use crate::mir::builder::emission::constant;
    use crate::mir::instruction::{ArrayElementWriteValueV1 as Value, StringInvokeOperand};
    use crate::mir::resolved_semantics::{ArrayLiteralElementV1 as Element, ResolvedLiteralSourceV1 as Literal};
    for element in elements {
        let (operation, unwind) = match element {
            Element::Array(child) => {
                let candidate = emit_fresh_array(builder, frame, child, release, homes, bindings, emit_leaf)?;
                let descriptor = OwnedArraySlotDescriptorV1::counted_array(false);
                (slot_append(array, candidate, descriptor), release_first(candidate, release))
            }
            Element::Evaluated { element, .. } => {
                emit_leaf(builder, array, element, release, bindings)?;
                continue;
            }
            Element::Constant(literal) => {
                let value = match literal {
                    Literal::Integer(value) => Value::Scalar(
                        constant::emit_integer_recorded(builder, *value)?.into_recorded_value(bindings)),
                    Literal::Float(bits) => Value::F64(
                        constant::emit_float_recorded(builder, f64::from_bits(*bits))?.into_recorded_value(bindings)),
                    Literal::Bool(value) => Value::Bool(
                        constant::emit_bool_recorded(builder, *value)?.into_recorded_value(bindings)),
                    Literal::Null => Value::Null(
                        constant::emit_null_recorded(builder)?.into_recorded_value(bindings)),
                    Literal::String(text) => Value::Text(StringInvokeOperand::StaticText { utf8: text.to_string() }),
                    _ => return Err(freeze("array-child/constant-source")),
                };
                (InvokeOperation::ArrayElementWrite {
                    site_id: builder.next_array_write_site_id(),
                    kind: crate::mir::ArrayElementWriteKind::LiteralAppend,
                    producer: crate::mir::ArrayWriteProducerKind::Literal,
                    receiver: array,
                    index: None,
                    value,
                }, release.to_vec())
            }
        };
        let fault = fault_landing_for(builder, frame, &FaultCleanupPlanV1::unwind(unwind, homes.to_vec()), bindings)?;
        super::invoke_operation::emit(builder, frame, operation, fault, bindings)?;
    }
    Ok(())
}

/// The one constructor of a slot transfer.
fn slot_append(array: ValueId, candidate: ValueId, descriptor: OwnedArraySlotDescriptorV1) -> InvokeOperation {
    InvokeOperation::OwnedArray(Array::Append { array, candidate, descriptor })
}

fn release_first(array: ValueId, rest: &[HomeCleanupActionV1]) -> Vec<HomeCleanupActionV1> {
    crate::mir::normal_callable_semantic_package::release_array_first_v1(array, rest)
}

/// Materialize the original read as part of its enclosing argument packet.
/// The caller retains its argument ordinal/formal and exact physical group.
pub(in crate::mir::builder) fn emit_read(
    builder: &mut MirBuilder,
    state: &mut CallableSemanticLoweringState,
    ledger: &OrdinaryNewClaimLedgerV1,
    call: &crate::mir::resolved_semantics::OwnedExprSiteV1,
    source: crate::mir::normal_callable_semantic_package::OwnedArrayReadSourceLoanV1,
    bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
) -> Result<
    std::rc::Rc<crate::mir::normal_callable_semantic_package::EmittedOwnedArrayReadV1>,
    String,
> {
    if state.owner() != call.owner() || call.owner() != source.site().owner() {
        return Err(freeze("owned-array-read-owner"));
    }
    let array = ledger.live_owned_array_read_value_v1(&source)?;
    let receiver = state
        .take_exact_lexical_read(call.owner(), source.receiver()?.node(), source.holder())
        .map_err(|issue| format!("{}: {issue:?}", freeze("owned-array-read-receiver")))?;
    let frame = state.borrow_fault_frame(builder)?;
    let mut fault_bindings = vec![fault_frame_binding(builder, state, frame)?];
    let fault = fault_landing_for(
        builder,
        frame,
        &FaultCleanupPlanV1::unwind(ledger.owned_array_read_fault_unwind_v1(call, &source)?, Vec::new()),
        &mut fault_bindings,
    )?;
    let block = builder
        .function_state
        .current_block
        .ok_or_else(|| freeze("no-block"))?;
    let index = crate::mir::builder::emission::constant::emit_integer(builder, source.index()?)?;
    let index_binding = (
        block,
        MirInstruction::Const {
            dst: index,
            value: crate::mir::ConstValue::Integer(source.index()?),
        },
    );
    let mut read_bindings = Vec::new();
    let (value, projection) = super::invoke_operation::emit(
        builder,
        frame,
        InvokeOperation::OwnedArray(Array::Get {
            array,
            descriptor: source.descriptor(),
            index,
        }),
        fault,
        &mut read_bindings,
    )?;
    let value = value.ok_or_else(|| freeze("owned-array-read-normal-result"))?;
    let projection = projection.ok_or_else(|| freeze("owned-array-read-normal-projection"))?;
    let invoke = read_bindings
        .first()
        .cloned()
        .ok_or_else(|| freeze("owned-array-read-invoke"))?;
    let observed = crate::mir::normal_callable_semantic_package::EmittedOwnedArrayReadV1::new(
        source,
        call.clone(),
        receiver,
        index_binding,
        invoke,
        projection,
        fault_bindings,
        ledger,
    )?;
    observed.check_raw_v1(
        builder
            .function_state
            .current_function
            .as_ref()
            .ok_or_else(|| freeze("no-function"))?,
        ledger,
    )?;
    builder
        .function_state
        .type_ctx
        .value_types
        .insert(value, MirType::Unknown);
    for binding in observed.bindings() {
        // One shared function frame is a common dependency, not a repeated
        // effect. Preserve every actual Get/index/Normal/cleanup operation.
        if matches!(binding.1, MirInstruction::FaultFrameEnter { .. }) && bindings.contains(binding)
        {
            continue;
        }
        bindings.push(binding.clone());
    }
    let observed = std::rc::Rc::new(observed);
    ledger.record_owned_array_read_v1(std::rc::Rc::clone(&observed))?;
    Ok(observed)
}

/// A discarded original Append consumes one ephemeral candidate on Normal.
/// Fault cancels that candidate completely before the original holder prefix.
pub(in crate::mir::builder) fn emit_append(
    builder: &mut MirBuilder,
    state: &RefCell<CallableSemanticLoweringState>,
    ledger: &OrdinaryNewClaimLedgerV1,
    source: crate::mir::normal_callable_semantic_package::OwnedArrayAppendSourceLoanV1,
    candidate_row: Option<
        crate::mir::normal_callable_semantic_package::LexicalInstanceCallDispositionRowV1,
    >,
    consume_receiver: &dyn Fn(
        &crate::mir::normal_callable_semantic_package::LexicalInstanceCallDispositionRowV1,
    ) -> Result<(), String>,
    static_source: Option<&dyn super::terminal_call::ExpressionSourceEmissionPortV1>,
    nested_argument_frames: &[std::rc::Rc<
        crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1,
    >],
) -> Result<
    std::rc::Rc<crate::mir::normal_callable_semantic_package::EmittedOwnedArrayAppendV1>,
    String,
> {
    use crate::mir::normal_callable_semantic_package::{
        EmittedOwnedArrayAppendV1, OwnedArrayAppendCandidateV1 as Candidate,
    };
    use std::rc::Rc;
    if state.borrow().owner() != source.site().owner() {
        return Err(freeze("array-append/owner"));
    }
    let array = ledger.live_owned_array_append_value_v1(&source)?;
    if let Some(evaluation) = source.value_evaluation_v1() {
        let borrow_carrier = source.borrows_value_carrier_v1();
        let (receiver, text_emission) = if !source.requires_text_marker_v1() {
            let receiver = state.borrow_mut().take_exact_lexical_read(
                source.site().owner(), source.receiver().node(), source.holder(),
            ).map_err(|issue| issue.to_string())?;
            (Rc::new(receiver), None)
        } else {
            let (value, emission) = state.borrow_mut()
                .take_source_array_push(source.site().site(), "push", 1)?
                .ok_or_else(|| freeze("array-append/text-core-source-missing"))?;
            if value != array {
                return Err(freeze("array-append/text-marker-receiver"));
            }
            (emission.text_append_receiver_v1()?, Some(emission))
        };
        let index = match source.index_evaluation_v1() {
            Some(frame) => {
                let mut emitted = super::expression_value::emit_with_text_root_v1(
                    builder, state, ledger, frame, super::expression_value::TextMaterialization::None,
                    None, None, consume_receiver, static_source, nested_argument_frames,
                )?;
                use crate::mir::instruction::StringInvokeOperand as Operand;
                if matches!(emitted.value.as_operand()?, Operand::DynamicCarrier(_)) {
                    super::expression_value::check_i64_destination_v1(builder, &mut emitted)?;
                }
                let Operand::NormalInteger(value) = *emitted.value.as_operand()? else {
                    return Err(freeze("array-write/index-source"));
                };
                let end = super::expression_value::finish_value_continuation_v1(builder, &mut emitted.body)?;
                Some((emitted.body, value, end, emitted.purpose_acquisition))
            }
            None => None,
        };
        let mut expression = if text_emission.is_none() {
            super::expression_value::emit_with_text_root_v1(
                builder, state, ledger, evaluation, super::expression_value::TextMaterialization::None, None, None,
                consume_receiver, static_source, nested_argument_frames,
            )?
        } else {
            super::expression_value::emit(
                builder, state, ledger, evaluation, None, None, None,
                &mut |_, _, _, _, _, _| Err::<super::expression_value::ExpressionCallEmissionV1, _>(freeze("array-append/text-source-call")),
            )?
        };
        let (invoke, continuation) = expression.finish_array_append(
            builder, array, borrow_carrier, evaluation,
            source.write_surface_v1(), index.as_ref().map(|(_, value, _, _)| *value),
        )?;
        let function = builder
            .function_state
            .current_function
            .as_mut()
            .ok_or_else(|| freeze("no-function"))?;
        let packet = Rc::new(EmittedOwnedArrayAppendV1::new_value(
            source, receiver, expression.body, invoke, continuation, ledger, function,
            index.map(|(body, _, end, check)| (body, end, check)),
        )?);
        if let Some(emission) = text_emission {
            function.metadata.named_array_write_obligations.push(emission.record_text_append_v1(Rc::clone(&packet))?);
        }
        ledger.record_owned_array_append_bindings_v1(
            Rc::clone(&packet),
            packet.original_bindings_v1().to_vec(),
        )?;
        return Ok(packet);
    }
    // Receiver is evaluated before the candidate; no AST child is re-lowered.
    let receiver = state.borrow_mut()
        .take_exact_lexical_read(
            source.site().owner(),
            source.receiver().node(),
            source.holder(),
        )
        .map_err(|issue| issue.to_string())?;
    let child = source.child_literal_v1().cloned();
    if (source.null_candidate() || source.counted_support_v1().is_some() || child.is_some()) == candidate_row.is_some() {
        return Err(freeze("array-append/candidate-source-kind"));
    }
    let mut bindings = Vec::new();
    let (candidate, value, cancellation) = if let Some(support) = source.counted_support_v1() {
        use crate::mir::instruction::{CountedBoxInvokeOperation, CountedBoxTargetV1};
        let read = state.borrow_mut().take_exact_lexical_read(
            source.site().owner(), source.candidate().site().node(), support.binding(),
        ).map_err(|issue| issue.to_string())?;
        let raw = read.value_for(source.site().owner(), source.candidate().site().node(), support.binding())
            .map_err(|issue| issue.to_string())?;
        if ledger.map_value_at_home_v1(support) != Some(raw) {
            return Err(freeze("array-append/share-source-drift"));
        }
        let frame = state.borrow_mut().borrow_fault_frame(builder)?;
        bindings.push(fault_frame_binding(builder, &state.borrow(), frame)?);
        let fault = fault_landing_for(
            builder, frame, &FaultCleanupPlanV1::unwind(Vec::new(), ledger.owned_array_append_unwind_v1(&source)?),
            &mut bindings,
        )?;
        let (value, copy, retain) = super::initializer_expression::emit_share_retain_v1(
            builder, frame, fault, raw, CountedBoxTargetV1::Map, false, &mut bindings,
        )?;
        let release = InvokeOperation::CountedBox(CountedBoxInvokeOperation::release_share(
            CountedBoxTargetV1::Map, value, false,
        ));
        (Candidate::RetainedMap { read, copy, retain }, value, vec![release.into()])
    } else if let Some(literal) = child {
        let frame = state.borrow_mut().borrow_fault_frame(builder)?;
        bindings.push(fault_frame_binding(builder, &state.borrow(), frame)?);
        let homes = ledger.owned_array_append_unwind_v1(&source)?;
        let value = emit_fresh_array(builder, frame, &literal, &[], &homes, &mut bindings,
            &mut |_, _, _, _, _| Err(freeze("array-child/append-leaf-source")))?;
        let release = release_first(value, &[]);
        let entry = bindings.iter().find(|(_, row)| matches!(row, MirInstruction::Invoke {
            operation: InvokeOperation::IntrinsicArrayNew { .. }, ..
        })).cloned().ok_or_else(|| freeze("array-child/allocation-missing"))?;
        (Candidate::Fresh(entry), value, release)
    } else if source.null_candidate() {
        let block = builder
            .function_state
            .current_block
            .ok_or_else(|| freeze("no-block"))?;
        let value = builder.next_value_id();
        let null = MirInstruction::Const {
            dst: value,
            value: crate::mir::ConstValue::Null,
        };
        builder.emit_instruction(null.clone())?;
        bindings.push((block, null.clone()));
        (Candidate::Null((block, null)), value, Vec::new())
    } else {
        let (packet, value, cancellation) = super::terminal_call::emit_object_expression(
            builder,
            state,
            ledger,
            &source,
            candidate_row.ok_or_else(|| freeze("array-append/candidate-disposition-missing"))?,
            &mut bindings,
            consume_receiver,
        )?;
        (Candidate::Call(packet), value, cancellation)
    };
    let frame = state.borrow_mut().borrow_fault_frame(builder)?;
    let frame_binding = fault_frame_binding(builder, &state.borrow(), frame)?;
    if !bindings.contains(&frame_binding) {
        bindings.push(frame_binding);
    }
    let homes = ledger.owned_array_append_unwind_v1(&source)?;
    let fault = fault_landing_for(builder, frame, &FaultCleanupPlanV1::unwind(cancellation, homes), &mut bindings)?;
    let mut append = Vec::new();
    let descriptor = source
        .descriptor()
        .ok_or_else(|| freeze("array-append/typed-descriptor-missing"))?;
    let operation = slot_append(array, value, descriptor);
    let (result, projection) = super::invoke_operation::emit(
        builder,
        frame,
        operation,
        fault,
        &mut append,
    )?;
    if result.is_some() || projection.is_some() {
        return Err(freeze("array-append/unit-result-drift"));
    }
    let invoke = append
        .pop()
        .ok_or_else(|| freeze("array-append/invoke-missing"))?;
    bindings.push(invoke.clone());
    let normal = builder
        .function_state
        .current_block
        .ok_or_else(|| freeze("no-block"))?;
    let next = builder.next_block_id();
    let continuation = MirInstruction::Jump {
        target: next,
        edge_args: None,
    };
    builder.emit_instruction(continuation.clone())?;
    bindings.push((normal, continuation.clone()));
    builder.start_new_block(next)?;
    let packet = EmittedOwnedArrayAppendV1::new(
        source,
        receiver,
        candidate,
        invoke,
        (normal, continuation),
        bindings.clone(),
        ledger,
        builder
            .function_state
            .current_function
            .as_ref()
            .ok_or_else(|| freeze("no-function"))?,
    )?;
    let packet = Rc::new(packet);
    ledger.record_owned_array_append_bindings_v1(Rc::clone(&packet), bindings)?;
    Ok(packet)
}

#[cfg(test)]
#[path = "owned_array_nested_tests.rs"]
mod nested_tests;
