//! Exact cleanup stack construction for the one typed acquisition ledger.
use super::*;
use crate::mir::normal_callable_semantic_package::CarrierHandoffV1;

pub(in crate::mir::builder::ordinary_new_admission::selected) fn bool_condition_temporary_operations_v1(
    frame: &CheckedExpressionEvaluationV1,
    comparison: usize,
    body: &EmittedExpressionBodyV1,
) -> Result<Vec<HomeCleanupActionV1>, String> {
    let order = frame
        .scalar_invoke_input_order_v1(comparison)
        .ok_or_else(|| freeze("bool-condition/comparison-input-order"))?;
    let expected: std::collections::BTreeSet<_> = order
        .iter()
        .copied()
        .filter(|node| frame.owned_result_nodes().contains(node))
        .collect();
    let actual = body.temporaries.iter()
        .map(|(site, _)| frame.source().operation_expression_node_v1(site))
        .collect::<Option<std::collections::BTreeSet<_>>>()
        .ok_or_else(|| freeze("bool-condition/temporary-order-coverage"))?;
    if body.temporaries.len() != expected.len() || actual != expected {
        return Err(freeze("bool-condition/temporary-order-coverage"));
    }
    for (site, temporary) in &body.temporaries {
        let node = frame.source().operation_expression_node_v1(site)
            .ok_or_else(|| freeze("bool-condition/temporary-order-coverage"))?;
        if !temporary.matches_value_v1(body.values.get(node).and_then(Option::as_ref)) {
            return Err(freeze(match temporary {
                ExpressionOwnedTemporaryV1::String(_) => "bool-condition/string-temporary-coverage",
                _ => "bool-condition/dynamic-core-temporary-coverage",
            }));
        }
    }
    let mut dynamic_call_nodes = std::collections::BTreeSet::new();
    for packet in &body.dynamic_calls {
        let call = packet.source();
        let node = frame
            .source()
            .nodes()
            .iter()
            .position(|row| row.site() == call.site().site())
            .ok_or_else(|| freeze("bool-condition/dynamic-call-node"))?;
        if !expected.contains(&node)
            || !dynamic_call_nodes.insert(node)
            || call.dynamic_invocation_result_lifecycle_v1().is_none()
            || !frame.calls().iter().any(|original| original == call)
            || !body.temporaries.contains(&(
                frame.source().expression_operation_site_v1(node),
                ExpressionOwnedTemporaryV1::DynamicCarrier(packet.value()),
            ))
            || body.values.get(node).and_then(Option::as_ref)
                != Some(&Operand::DynamicCarrier(packet.value()).into())
        {
            return Err(freeze("bool-condition/dynamic-temporary-coverage"));
        }
    }
    for (site, temporary) in &body.temporaries {
        let node = frame.source().operation_expression_node_v1(site)
            .ok_or_else(|| freeze("bool-condition/temporary-order-coverage"))?;
        let ExpressionOwnedTemporaryV1::DynamicCarrier(value) = temporary else {
            continue;
        };
        if body.dynamic_calls.iter().any(|packet| {
            packet.value() == *value
                && frame.source().nodes()[node].site() == packet.source().site().site()
        }) {
            continue;
        }
        if body.calls.iter().any(|packet| {
            packet.call_site().site() == frame.source().nodes()[node].site()
                && matches!(packet.original_source().result(), Some(
                    crate::mir::instruction::InvokeCallResultKind::NullableText
                        | crate::mir::instruction::InvokeCallResultKind::OwnedDynamicCarrier
                ))
                && packet.outer_bindings().is_ok_and(|(_, normal)| {
                    matches!(normal.1, MirInstruction::InvokeNormalResult { dst, .. } if dst == *value)
                })
        }) {
            continue;
        }
        let source_producer = if let Some(core) = frame.cores().get(&node) {
            core.is_array_dynamic_get_v1()
        } else if let Some(operation) = frame
            .operations()
            .iter()
            .find(|operation| operation.node() == node)
        {
            operation.normal_result_v1() == Some(ResultKind::SelfContainedNonAliasingDynamicCarrier)
                && operation
                    .single_envelope()
                    .is_some_and(|envelope| matches!(envelope.domain().family(), OperatorFamily::Add | OperatorFamily::Sub))
        } else {
            false
        };
        if !source_producer {
            return Err(freeze("bool-condition/dynamic-core-temporary-coverage"));
        }
    }
    FaultCleanupPlanV1::owed_operations(&body.temporaries, &[])
}

pub(in crate::mir::builder::ordinary_new_admission::selected) fn finish_dynamic_initializer_continuation(
    builder: &mut MirBuilder,
    expression: &mut EmittedExpressionValueV1,
) -> Result<(Option<Binding>, Option<Binding>), String> {
    let Operand::DynamicCarrier(value) = expression.value.as_operand()? else {
        return Err(freeze("initializer-expression/dynamic-carrier-result"));
    };
    let projection = expression
        .body
        .bindings
        .iter()
        .find(|(_, row)| {
            matches!(row, MirInstruction::InvokeNormalResult { dst, .. } if *dst == *value)
        })
        .cloned()
        .ok_or_else(|| freeze("initializer-expression/dynamic-carrier-projection"))?;
    if expression
        .body
        .bindings
        .iter()
        .filter(|(_, row)| {
            matches!(row, MirInstruction::InvokeNormalResult { dst, .. } if *dst == *value)
        })
        .count()
        != 1
    {
        return Err(freeze("initializer-expression/dynamic-carrier-projection"));
    }
    if !matches!(expression.body.temporaries.last(), Some((site, ExpressionOwnedTemporaryV1::DynamicCarrier(carrier))) if site == &expression.body.root_site && carrier == value)
        || expression
            .body
            .temporaries
            .iter()
            .filter(|(_, temporary)| *temporary == ExpressionOwnedTemporaryV1::DynamicCarrier(*value))
            .count()
            != 1
    {
        return Err(freeze("initializer-expression/dynamic-carrier-order"));
    }
    let MirInstruction::InvokeNormalResult { invoke_block, .. } = projection.1 else {
        return Err(freeze("initializer-expression/dynamic-carrier-projection"));
    };
    // Transport does not select dispatch. Ordinary nullable Text calls lend
    // their exact checked Call/Normal pair, just as dynamic producers do.
    let carrier_invoke = |binding: &Binding| {
        if binding.0 != invoke_block {
            return false;
        }
        let MirInstruction::Invoke {
            operation,
            normal_landing,
            ..
        } = &binding.1
        else {
            return false;
        };
        if *normal_landing != projection.0 {
            return false;
        }
        match operation {
            InvokeOperation::DynamicInvocation(_)
            | InvokeOperation::DynamicArrayGet { .. }
            | InvokeOperation::DynamicCarrierSubI64 { .. }
            | InvokeOperation::DynamicAdd { .. } => true,
            InvokeOperation::Call {
                result: result @ (crate::mir::instruction::InvokeCallResultKind::NullableText | crate::mir::instruction::InvokeCallResultKind::OwnedDynamicCarrier),
                ..
            } => {
                let mut packets = expression.body.calls.iter().filter(|packet| {
                    packet.original_source().result()
                        == Some(*result)
                        && packet.outer_bindings().is_ok_and(|(invoke, normal)| {
                            invoke == binding && normal == &projection
                        })
                });
                packets.next().is_some() && packets.next().is_none()
            }
            _ => false,
        }
    };
    if expression
        .body
        .bindings
        .iter()
        .filter(|binding| carrier_invoke(binding))
        .count()
        != 1
    {
        return Err(freeze("initializer-expression/dynamic-carrier-invoke"));
    }
    finish_carrier_handoff(builder, &mut expression.body, *value, None, CarrierHandoffV1::Pending)
}

/// I64 purpose completion retains the scalar result and ends only its child
/// Text acquisitions. Prior Homes remain live on Normal and unwind on Fault.
pub(in crate::mir::builder::ordinary_new_admission::selected) fn finish_scalar_continuation(
    builder: &mut MirBuilder,
    expression: &mut EmittedExpressionValueV1,
) -> Result<(Option<Binding>, Option<Binding>), String> {
    finish_continuation(builder, expression, None, None, false)
}

pub(in crate::mir::builder::ordinary_new_admission::selected) fn finish_residence_with_displaced_continuation(
    builder: &mut MirBuilder,
    expression: &mut EmittedExpressionValueV1,
    displaced: Option<InvokeOperation>,
) -> Result<(Option<Binding>, Option<Binding>), String> {
    let Operand::OwnedString(root) = expression.value.as_operand()?.clone() else {
        return Err(freeze("expression/residence-root"));
    };
    let materialized = expression
        .purpose_acquisition
        .as_ref()
        .and_then(|pair| pair[1].1.dst_value());
    if materialized != Some(root)
        && expression
            .body
            .string_acquisitions_v1()
            .last()
            .is_none_or(|(_, value)| *value != root)
    {
        return Err(freeze("expression/residence-acquisition-order"));
    }
    finish_continuation(builder, expression, Some(root), displaced.map(Into::into), false)
}

/// An owned argument lends its entire remaining stack to the enclosing Call.
/// The newest root prevents earlier children from ending before that Call.
pub(in crate::mir::builder::ordinary_new_admission::selected) fn finish_deferred_argument_continuation(
    builder: &mut MirBuilder,
    expression: &mut EmittedExpressionValueV1,
) -> Result<(Option<Binding>, Option<Binding>), String> {
    let Operand::OwnedString(root) = expression.value.as_operand()?.clone() else {
        return Err(freeze("argument-expression/deferred-root"));
    };
    let materialized = expression
        .purpose_acquisition
        .as_ref()
        .and_then(|pair| pair[1].1.dst_value());
    if materialized != Some(root) && expression.body.string_acquisitions_v1().last() != Some(&(expression.body.root_site.clone(), root)) {
        return Err(freeze("argument-expression/deferred-acquisition-order"));
    }
    let mut writer = RawRootGraphWriterV1;
    let next = writer.reserve_block(builder)?;
    let clean = writer.reserve_block(builder)?;
    let continuation = (
        clean,
        MirInstruction::Jump {
            target: next,
            edge_args: None,
        },
    );
    writer.append_terminated(
        builder,
        clean,
        continuation.1.clone(),
        &mut expression.body.bindings,
    )?;
    let terminal = writer.emit_current(
        builder,
        MirInstruction::Jump {
            target: clean,
            edge_args: None,
        },
    )?;
    expression.body.bindings.push(terminal.clone());
    builder.start_new_block(next)?;
    Ok((Some(terminal), Some(continuation)))
}

/// Materialize after the original source acquisition-prefix validation. The
/// original operand table and node stack remain untouched for both final scans.
/// Shared purpose acquisition; preserve the original evaluation operands.
pub(in crate::mir::builder::ordinary_new_admission::selected) fn materialize_text_root(
    builder: &mut MirBuilder,
    expression: &mut EmittedExpressionValueV1,
    required: bool,
    source: &CheckedExpressionEvaluationV1,
) -> Result<(), String> {
    materialize_text_root_for_destination_v1(builder, expression, required, source, false)
}

pub(in crate::mir::builder::ordinary_new_admission::selected) fn materialize_text_root_for_destination_v1(
    builder: &mut MirBuilder,
    expression: &mut EmittedExpressionValueV1,
    required: bool,
    source: &CheckedExpressionEvaluationV1,
    checks_dynamic: bool,
) -> Result<(), String> {
    if !required {
        return Ok(());
    }
    let operand = expression.value.as_operand()?;
    let snapshot = matches!(operand, Operand::DynamicCarrier(_))
        && source.text_snapshot_root_v1().is_some_and(|node| {
            expression.body.values.get(node).and_then(Option::as_ref) == Some(&expression.value)
        });
    let checked_dynamic = checks_dynamic
        && matches!(operand, Operand::Dynamic(_) | Operand::DynamicCarrier(_));
    if !(operand.is_text() || snapshot || checked_dynamic) || expression.purpose_acquisition.is_some() {
        return Err(freeze("rebind-expression/materialize-domain"));
    }
    let pending = FaultCleanupPlanV1::pending(
        &expression.body.temporaries,
        &expression.body.private_prefix,
        &expression.body.homes,
    )?;
    let (value, _, pair) = emit_scalar_operation_with_pending_v1(
        builder,
        &mut RawRootGraphWriterV1,
        InvokeOperation::String(Operation::Materialize {
            value: expression.value.as_operand()?.clone(),
        }),
        expression.body.required_fault_frame_v1()?,
        &pending,
        &mut expression.body.bindings,
    )?;
    expression.purpose_acquisition = Some(pair);
    expression.value = Operand::OwnedString(value).into();
    Ok(())
}

/// Acquire the original, still-live tagged borrow before the Return cleanup.
pub(in crate::mir::builder::ordinary_new_admission::selected) fn materialize_carrier_return_v1(
    builder: &mut MirBuilder,
    expression: &mut EmittedExpressionValueV1,
    source: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
) -> Result<(), String> {
    let operand = expression.value.owned_carrier_operand_v1(source)?;
    if expression.purpose_acquisition.is_some() {
        return Err(freeze("expression/return-carrier-origin"));
    }
    let pending = FaultCleanupPlanV1::pending(&expression.body.temporaries, &expression.body.private_prefix, &expression.body.homes)?;
    let (value, pair) = super::emit_dynamic_acquisition_v1(
        builder, operand, expression.body.required_fault_frame_v1()?,
        &pending, &mut expression.body.bindings,
    )?;
    expression.body.temporaries.push((expression.body.root_site.clone(), ExpressionOwnedTemporaryV1::DynamicCarrier(value)));
    expression.purpose_acquisition = Some(pair);
    expression.value = Operand::DynamicCarrier(value).into();
    Ok(())
}

/// A typed destination checks the original Dynamic result without consuming
/// the carrier. The common cleanup still owns its End on both edges.
pub(in crate::mir::builder::ordinary_new_admission::selected) fn check_i64_destination_v1(
    builder: &mut MirBuilder,
    expression: &mut EmittedExpressionValueV1,
) -> Result<(), String> {
    let Operand::DynamicCarrier(carrier) = expression.value.as_operand()? else {
        return Err(freeze("expression/scalar-continuation-result"));
    };
    if expression.purpose_acquisition.is_some() {
        return Err(freeze("expression/scalar-continuation-result"));
    }
    let pending = FaultCleanupPlanV1::pending(&expression.body.temporaries, &expression.body.private_prefix, &expression.body.homes)?;
    let (value, result, pair) = emit_scalar_operation_with_pending_v1(
        builder,
        &mut RawRootGraphWriterV1,
        InvokeOperation::DynamicCarrierInteger { carrier: *carrier },
        expression.body.required_fault_frame_v1()?,
        &pending,
        &mut expression.body.bindings,
    )?;
    if result != crate::mir::instruction::InvokeNormalResultKind::I64 {
        return Err(freeze("expression/scalar-continuation-result"));
    }
    expression.purpose_acquisition = Some(pair);
    expression.value = Operand::NormalInteger(value).into();
    Ok(())
}

pub(in crate::mir::builder::ordinary_new_admission::selected) fn finish_rebind_continuation(
    builder: &mut MirBuilder,
    expression: &mut EmittedExpressionValueV1,
    frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1,
    displaced: Option<HomeCleanupActionV1>,
) -> Result<(Option<Binding>, Option<Binding>), String> {
    if frame.declared_read_v1().is_some() {
        if !matches!(
            expression.value,
            EvaluatedExpressionValueV1::BoxReference(_)
        ) {
            return Err(freeze("expression/scalar-continuation-result"));
        }
        return finish_body_continuation(builder, &mut expression.body, None, None, false);
    }
    if frame.retains_dynamic_root_v2() {
        let Operand::DynamicCarrier(carrier) = expression.value.as_operand()? else {
            return Err(freeze("expression/return-carrier-origin"));
        };
        return finish_carrier_handoff(builder, &mut expression.body, *carrier, displaced, CarrierHandoffV1::Rebind);
    }
    if frame.evaluation().is_text_constant_v1() {
        return finish_body_continuation(builder, &mut expression.body, None, displaced, false);
    }
    if !frame.is_text_residence() {
        return finish_continuation(
            builder,
            expression,
            None,
            displaced.filter(|_| frame.ends_displaced_home_v1()),
            frame.is_dynamic_rebind_v1(),
        );
    }
    let Operand::OwnedString(root) = expression.value.as_operand()?.clone() else {
        return Err(freeze("expression/residence-root"));
    };
    if expression.purpose_acquisition.is_some() != frame.materializes_root()
        || !frame.materializes_root() && expression.body.string_acquisitions_v1().last() != Some(&(expression.body.root_site.clone(), root))
    {
        return Err(freeze("expression/residence-acquisition-order"));
    }
    finish_continuation(builder, expression, Some(root), displaced, false)
}

fn finish_continuation(
    builder: &mut MirBuilder,
    expression: &mut EmittedExpressionValueV1,
    residence: Option<ValueId>,
    displaced: Option<HomeCleanupActionV1>,
    dynamic_loop_carrier: bool,
) -> Result<(Option<Binding>, Option<Binding>), String> {
    let scalar_result = matches!(
        expression.value,
        EvaluatedExpressionValueV1::Operand(Operand::NormalInteger(_))
            | EvaluatedExpressionValueV1::Bool(_)
            | EvaluatedExpressionValueV1::Float(_)
            | EvaluatedExpressionValueV1::Null(_)
    ) || dynamic_loop_carrier
        && matches!(
            expression.value,
            EvaluatedExpressionValueV1::Operand(Operand::Dynamic(_) | Operand::DynamicCarrier(_))
        );
    if residence.is_none() && !scalar_result {
        return Err(freeze("expression/scalar-continuation-result"));
    }
    finish_body_continuation(
        builder,
        &mut expression.body,
        residence,
        displaced,
        residence.is_some() && expression.purpose_acquisition.is_some(),
    )
}

pub(in crate::mir::builder::ordinary_new_admission::selected) fn finish_value_continuation_v1(
    builder: &mut MirBuilder,
    body: &mut EmittedExpressionBodyV1,
) -> Result<(Option<Binding>, Option<Binding>), String> {
    finish_body_continuation(builder, body, None, None, false)
}

pub(in crate::mir::builder::ordinary_new_admission::selected) fn finish_bool_condition_continuation_v1(
    builder: &mut MirBuilder,
    body: &mut EmittedExpressionBodyV1,
    normal: Vec<HomeCleanupActionV1>,
) -> Result<(Option<Binding>, Option<Binding>), String> {
    let private = normal.iter().cloned().chain(body.private_prefix.iter().cloned()).collect();
    finish_body_cleanup(builder, body, (0..normal.len()).collect(), private, None)
}

/// Transfer the exact Normal Dynamic carrier result into its Local receipt.
/// The carrier is intentionally left live here; its Local scope owner must
/// later discharge it with DynamicCarrierEnd on every exit path.
fn finish_body_continuation(
    builder: &mut MirBuilder,
    body: &mut EmittedExpressionBodyV1,
    residence: Option<ValueId>,
    displaced: Option<HomeCleanupActionV1>,
    materialized: bool,
) -> Result<(Option<Binding>, Option<Binding>), String> {
    if let Some(value) = residence {
        let block = builder
            .function_state
            .current_block
            .ok_or_else(|| freeze("no-block"))?;
        let replaces = match displaced.as_ref() {
            Some(HomeCleanupActionV1::Invoke(InvokeOperation::String(
                Operation::End { value } | Operation::EndIfOwned { value },
            ))) => Some(*value),
            // A replaced carrier is no String residence; only its End runs.
            Some(HomeCleanupActionV1::Invoke(InvokeOperation::DynamicCarrierEnd { .. }
                | InvokeOperation::CountedBox(crate::mir::instruction::CountedBoxInvokeOperation::Release { .. }))) => None,
            Some(_) => return Err(freeze("expression/residence-replacement-kind")),
            None => None,
        };
        let install = MirInstruction::StringResidenceInstall {
            value,
            replaces,
            returning: false,
        };
        builder.emit_instruction(install.clone())?;
        body.bindings.push((block, install));
        if !materialized {
            if body.temporaries.pop() != Some((body.root_site.clone(), ExpressionOwnedTemporaryV1::String(value))) {
                return Err(freeze("expression/residence-acquisition-order"));
            }
        }
    }
    let normal = (0..body.temporaries.len()).collect();
    let mut private = FaultCleanupPlanV1::owed_operations(&body.temporaries, &[])?;
    if let Some(value) = residence {
        private.push(InvokeOperation::String(Operation::End { value }).into());
    }
    private.extend(body.private_prefix.iter().cloned());
    finish_body_cleanup(builder, body, normal, private, displaced)
}

pub(in crate::mir::builder::ordinary_new_admission::selected) fn finish_carrier_handoff(
    builder: &mut MirBuilder,
    body: &mut EmittedExpressionBodyV1,
    carrier: ValueId,
    displaced: Option<HomeCleanupActionV1>,
    handoff: CarrierHandoffV1,
) -> Result<(Option<Binding>, Option<Binding>), String> {
    if body.temporaries.last() != Some(&(body.root_site.clone(), ExpressionOwnedTemporaryV1::DynamicCarrier(carrier))) {
        return Err(freeze("expression/return-carrier-origin"));
    }
    body.temporaries.pop();
    let mut private = FaultCleanupPlanV1::owed_operations(&body.temporaries, &[])?;
    let mut normal = (0..body.temporaries.len()).collect::<Vec<_>>();
    if !normal.is_empty() || displaced.is_some() {
        handoff.place_fault_end(carrier, &mut private, &mut normal);
    }
    private.extend(body.private_prefix.iter().cloned());
    finish_body_cleanup(builder, body, normal, private, displaced)
}

fn finish_body_cleanup(
    builder: &mut MirBuilder,
    body: &mut EmittedExpressionBodyV1,
    normal: Vec<usize>,
    private: Vec<HomeCleanupActionV1>,
    displaced: Option<HomeCleanupActionV1>,
) -> Result<(Option<Binding>, Option<Binding>), String> {
    if (body.fault_frame.is_none() || body.root_cleanup.is_some())
        && (!normal.is_empty() || displaced.is_some())
    {
        return Err(freeze("expression/fault-frame-required"));
    }
    let Some(fault_frame) = body.fault_frame else {
        return Ok((None, None));
    };
    if let Some((continuation, _)) = &body.root_cleanup {
        if private != body.private_prefix {
            return Err(freeze("expression/fault-frame-required"));
        }
        let terminal = RawRootGraphWriterV1.emit_current(
            builder,
            MirInstruction::Jump {
                target: continuation.0,
                edge_args: None,
            },
        )?;
        body.bindings.push(terminal.clone());
        return Ok((Some(terminal), Some(continuation.clone())));
    }
    emit_body_continuation(
        builder,
        body,
        fault_frame,
        |body| FaultCleanupPlanV1::body(normal, private, body.homes.clone(), displaced, &[]),
        BodyContinuationV1::Value,
    )
}

impl EmittedExpressionValueV1 {
    pub(in crate::mir::builder::ordinary_new_admission::selected) fn finish_statement(
        &mut self,
        builder: &mut MirBuilder,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedPrintExpressionFrameV1,
    ) -> Result<(Option<Binding>, Option<Binding>), String> {
        if let Some(fault_frame) = self.body.fault_frame {
            let operation = if frame.is_discard() {
                None
            } else {
                Some(InvokeOperation::String(Operation::Print {
                    value: self.value.print_operand_v1(frame.evaluation())?,
                }))
            };
            emit_body_continuation(
                builder,
                &mut self.body,
                fault_frame,
                |body| {
                    FaultCleanupPlanV1::temporaries_then_homes(
                        &body.temporaries,
                        &body.private_prefix,
                        &body.homes,
                        !frame.is_discard(),
                    )
                },
                BodyContinuationV1::Statement(operation),
            )
        } else {
            if !frame.is_discard() {
                return Err(freeze("expression/fault-frame-required"));
            }
            let continuation = finish_value_continuation_v1(builder, &mut self.body)?;
            deduplicate_body_bindings(&mut self.body);
            Ok(continuation)
        }
    }
}

impl EmittedExpressionValueV1 {
    pub(in crate::mir::builder::ordinary_new_admission::selected) fn finish_array_append(
        &mut self,
        builder: &mut MirBuilder,
        receiver: ValueId,
        borrow_carrier: bool,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
        (kind, producer): (crate::mir::ArrayElementWriteKind, crate::mir::ArrayWriteProducerKind),
        index: Option<ValueId>,
    ) -> Result<(Binding, Binding), String> {
        use crate::mir::instruction::ArrayElementWriteValueV1 as Value;
        use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
        use crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1 as Leaf;
        // The evaluation says what kind of value it made; that decides the store.
        let value = match (frame.root_class(), &self.value) {
            (Leaf::Value(Class::Bool), EvaluatedExpressionValueV1::Bool(value)) => Value::Bool(*value),
            (Leaf::Value(Class::Bool), EvaluatedExpressionValueV1::Operand(Operand::NormalInteger(value))) => Value::Bool(*value),
            // A Local's stored `null` is a Copy of its constant; the element
            // takes the constant itself, which the target accepts.
            (Leaf::Value(Class::Null), EvaluatedExpressionValueV1::Null(value)) => {
                let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?;
                let definitions = crate::mir::value_origin::build_value_def_map(function);
                Value::Null(crate::mir::value_origin::resolve_value_origin(function, &definitions, *value))
            }
            (Leaf::Value(Class::F64), EvaluatedExpressionValueV1::Float(value)) => Value::F64(*value),
            (class, evaluated) => match (class, frame.borrowed_carrier_operand_v1(0, evaluated.as_operand()?)) {
                (Leaf::Value(Class::Dynamic), Operand::DynamicCarrier(value)) if borrow_carrier => Value::DynamicCarrier(value),
                (Leaf::Value(Class::I64), Operand::NormalInteger(value)) if !borrow_carrier => Value::Scalar(value),
                (Leaf::Value(Class::String), text) if !borrow_carrier && text.is_text() => Value::Text(text),
                _ => return Err(freeze("array-append/value-source")),
            },
        };
        let site_id = builder.next_array_write_site_id();
        // The original row issued the surface; the operand only has to fit it.
        if !value.valid_for(kind, producer, index) {
            return Err(freeze("array-append/value-source"));
        }
        let operation = InvokeOperation::ArrayElementWrite { site_id, kind, producer, receiver, index, value };
        let frame = self.body.required_fault_frame_v1()?;
        let (terminal, continuation) = emit_body_continuation(
            builder,
            &mut self.body,
            frame,
            |body| FaultCleanupPlanV1::temporaries_then_homes(&body.temporaries, &body.private_prefix, &body.homes, true),
            BodyContinuationV1::Statement(Some(operation)),
        )?;
        Ok((
            terminal.ok_or_else(|| freeze("array-append/value-invoke-missing"))?,
            continuation.ok_or_else(|| freeze("array-append/value-continuation-missing"))?,
        ))
    }
}

enum BodyContinuationV1 {
    Value,
    Statement(Option<InvokeOperation>),
}

fn emit_body_continuation(
    builder: &mut MirBuilder,
    body: &mut EmittedExpressionBodyV1,
    fault_frame: ValueId,
    make_plan: impl FnOnce(&EmittedExpressionBodyV1) -> Result<FaultCleanupPlanV1, String>,
    consumer: BodyContinuationV1,
) -> Result<(Option<Binding>, Option<Binding>), String> {
    let mut writer = RawRootGraphWriterV1;
    let next = writer.reserve_block(builder)?;
    let clean = writer.reserve_block(builder)?;
    let continuation = (
        clean,
        MirInstruction::Jump {
            target: next,
            edge_args: None,
        },
    );
    writer.append_terminated(builder, clean, continuation.1.clone(), &mut body.bindings)?;
    let plan = make_plan(body)?;
    // A statement with no sink and nothing to end needs no Fault landing.
    let instruction = if matches!(consumer, BodyContinuationV1::Statement(Some(_))) || !plan.normal().is_empty() {
        let graph = root_graph::emit_cleanup_suffixes_with_parent_v1(
            &mut writer, builder, fault_frame, clean, &plan, None, &mut body.bindings,
        )?;
        match consumer {
            BodyContinuationV1::Statement(Some(operation)) => MirInstruction::Invoke {
                operation,
                fault_frame,
                normal_landing: graph.clean,
                fault_landing: graph.acquisition_fault,
            },
            _ => MirInstruction::Jump { target: graph.clean, edge_args: None },
        }
    } else {
        MirInstruction::Jump { target: clean, edge_args: None }
    };
    let terminal = writer.emit_current(builder, instruction)?;
    body.bindings.push(terminal.clone());
    builder.start_new_block(next)?;
    deduplicate_body_bindings(body);
    Ok((Some(terminal), Some(continuation)))
}

fn deduplicate_body_bindings(body: &mut EmittedExpressionBodyV1) {
    let mut unique = Vec::new();
    for binding in std::mem::take(&mut body.bindings) {
        if !unique.contains(&binding) {
            unique.push(binding);
        }
    }
    body.bindings = unique;
}

#[path = "inline.rs"]
mod inline;
pub(super) use inline::{begin_inline_scope_v1, finish_inline_scope_v1};
