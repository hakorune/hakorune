//! Bind the SAME source-scoped recursive descent to whole-condition evidence.
use super::*;
use crate::mir::builder::ordinary_new_admission::selected::{
    bool_condition as physical, emit_original_scalar_copy_v1, terminal_call,
};
use crate::mir::normal_callable_semantic_package::{
    BoolConditionNodeProjectionV1, BoolConditionValueProofV1 as Proof,
};
use crate::mir::resolved_semantics::{
    home_new_prefix::CheckedBoolConditionFrameV1, OwnedExprSiteV1, SourceExprSiteV1,
};
use crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1 as Node;

impl RawInvocationChildPortV1<'_, '_> {
    pub(super) fn observe_completed_source_binary_v1(
        &mut self,
        builder: &mut MirBuilder,
        children: (ValueId, ValueId),
        completed: &crate::mir::builder::ops::CompletedOrdinaryBinaryV1,
    ) -> Result<(), String> {
        self.observe_write_guard_binary_v1(builder, children, completed)
    }

    pub(super) fn source_bool_condition_frame_v1(
        &self,
    ) -> Result<Option<Rc<CheckedBoolConditionFrameV1>>, String> {
        let (Some(ledger), Some(owner)) =
            (&self.ordinary_new_claim_ledger, self.callable_owner_v1())
        else {
            return Ok(None);
        };
        let node = self
            .current_source_site_v1()
            .ok_or("[freeze:contract][bool-condition/statement-site-missing]")?;
        ledger.bool_condition_frame_v1(
            owner,
            &crate::mir::resolved_semantics::SourceStmtSiteV1::from_node(node),
        )
    }
    pub(super) fn source_comparison_plan_v1(
        &self,
    ) -> Result<
        Option<crate::mir::resolved_semantics::home_new_prefix::ComparisonExecutionPlanV1>,
        String,
    > {
        let Some(site) = self.current_source_site_v1() else {
            return Ok(None);
        };
        if let Some(emission) = &self.bool_condition_emission {
            let emission = emission.borrow();
            let node = emission
                .frame
                .source()
                .nodes()
                .iter()
                .position(|node| node.site().node() == &site)
                .ok_or("[freeze:contract][bool-condition/foreign-source-node]")?;
            return emission
                .frame
                .evaluation()
                .comparison_plan_v1(node)
                .map_err(|reason| format!("[freeze:contract][{reason}]"));
        }
        let site = SourceExprSiteV1::from_node(site);
        let Some(input) = self.source_input else {
            return Ok(None);
        };
        Ok(crate::mir::resolved_semantics::home_new_prefix::ComparisonExecutionPlanV1::original_null_v1(
            input.core().expression_source(), &site,
        ))
    }

    pub(super) fn lower_whole_bool_condition_v1(
        &mut self,
        builder: &mut MirBuilder,
        frame: Rc<CheckedBoolConditionFrameV1>,
        condition: ASTNode,
    ) -> Result<physical::LoweredBoolConditionV1, String> {
        if self.bool_condition_emission.is_some()
            || self.field_write_rhs_emission.is_some()
            || self.callable_owner_v1() != Some(frame.source().owner())
            || self.current_source_site_v1().as_ref()
                != Some(frame.source().nodes()[0].site().node())
        {
            return Err("[freeze:contract][bool-condition/source-scope]".into());
        }
        let ledger = self
            .ordinary_new_claim_ledger
            .clone()
            .ok_or("[freeze:contract][bool-condition/no-ledger]")?;
        ledger.validate_bool_condition_source_v1(&frame)?;
        let retained_argument_frames = ledger.bool_condition_argument_frames_v1(&frame)?;
        let emission = Rc::new(RefCell::new(physical::BoolConditionEmissionV1::begin(
            builder,
            frame,
            retained_argument_frames,
        )?));
        self.bool_condition_emission = Some(Rc::clone(&emission));
        let value = self.lower_expression(builder, condition);
        self.bool_condition_emission = None;
        let value = value?;
        Rc::try_unwrap(emission)
            .map_err(|_| "[freeze:contract][bool-condition/escaped-emission-scope]".to_owned())?
            .into_inner()
            .finish(value, ledger)
    }

    /// A NullCompare at a site where Resolve fixed the result is recorded
    /// for the final check; no other comparison is.
    pub(super) fn observe_null_comparison_v1(
        &self,
        completed: &crate::mir::builder::ops::CompletedOrdinaryBinaryV1,
    ) {
        let (Some(ledger), Some(owner), Some(node)) = (
            &self.ordinary_new_claim_ledger,
            self.callable_owner_v1(),
            self.current_source_site_v1(),
        ) else {
            return;
        };
        if let Some(original) = completed.comparison_original()
            .filter(|(_, instruction)| matches!(instruction, crate::mir::MirInstruction::NullCompare { .. }))
        {
            ledger.record_null_comparison_emission_v1(
                OwnedExprSiteV1::new(owner, SourceExprSiteV1::from_node(node)),
                original.clone(),
            );
        }
    }

    pub(super) fn observe_bool_binary_v1(
        &mut self,
        completed: &crate::mir::builder::ops::CompletedOrdinaryBinaryV1,
    ) -> Result<(), String> {
        let Some(emission) = &self.bool_condition_emission else {
            return Ok(());
        };
        let site = self
            .current_source_site_v1()
            .ok_or("[freeze:contract][bool-condition/binary-site]")?;
        let binding = completed
            .comparison_original()
            .or_else(|| completed.arithmetic_original())
            .ok_or("[freeze:contract][bool-condition/binary-writer]")?
            .clone();
        if emission
            .borrow_mut()
            .binary
            .insert(SourceExprSiteV1::from_node(site), binding)
            .is_some()
        {
            return Err("[freeze:contract][bool-condition/binary-emitted-twice]".into());
        }
        Ok(())
    }
    pub(super) fn observe_bool_logical_v1(
        &mut self,
        completed: &crate::mir::builder::ops::CompletedLogicalShortCircuitV1,
    ) -> Result<(), String> {
        let Some(emission) = &self.bool_condition_emission else {
            return Ok(());
        };
        let site = self
            .current_source_site_v1()
            .ok_or("[freeze:contract][bool-condition/logical-site]")?;
        if emission
            .borrow_mut()
            .logical
            .insert(SourceExprSiteV1::from_node(site), completed.clone())
            .is_some()
        {
            return Err("[freeze:contract][bool-condition/logical-emitted-twice]".into());
        }
        Ok(())
    }
    fn emit_scalar_condition_inputs_v1(
        &mut self,
        builder: &mut MirBuilder,
        state: &std::cell::RefCell<crate::mir::builder::normal_callable_semantic_lowering_state::CallableSemanticLoweringState>,
        ledger: &crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedBoolConditionFrameV1,
        index: usize,
        argument_frames: &[Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1>],
    ) -> Result<(ValueId, Proof), String> {
        let consume_receiver = self.lexical_self_receiver_locator_consumer_v1()?;
        let source_loop = self.active_source_loop_product.clone();
        let port = std::cell::RefCell::new(self);
        let issue_static = |builder: &mut MirBuilder,
            original: &Rc<crate::mir::normal_callable_semantic_package::StaticIncomingSourceV1>,
            evaluation: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
            call: &crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1| {
            crate::mir::builder::static_result_publication_ingress::take_expression_static_packet_v1(
                &mut port.borrow_mut(), builder, original, evaluation, call, ledger)
        };
        physical::emit_scalar_condition_v1(
            builder, &mut state.borrow_mut(), ledger, frame, index, &consume_receiver, &issue_static,
            argument_frames, source_loop.as_ref(),
        )
    }

    pub(super) fn lower_with_bool_condition_v1(
        &mut self,
        builder: &mut MirBuilder,
        input: ASTNode,
    ) -> Result<ValueId, String> {
        let Some(emission) = self.bool_condition_emission.clone() else {
            return self.lower_expression_unobserved_v1(builder, input);
        };
        let site = SourceExprSiteV1::from_node(
            self.current_source_site_v1()
                .ok_or("[freeze:contract][bool-condition/node-site]")?,
        );
        let frame = Rc::clone(&emission.borrow().frame);
        let source = frame.source();
        let index = source
            .nodes()
            .iter()
            .position(|node| node.site() == &site)
            .ok_or("[freeze:contract][bool-condition/foreign-source-node]")?;
        if frame.transfers_node(index)
            && frame.evaluation().direct_array_receiver_v1(index).is_none()
        {
            return Err("[freeze:contract][bool-condition/transferred-node-emitted]".into());
        }
        let entry = physical::cursor(builder)?;
        let state = self
            .source_ledger.callable().cloned()
            .ok_or("[freeze:contract][bool-condition/no-state]")?;
        let ledger = self
            .ordinary_new_claim_ledger
            .clone()
            .ok_or("[freeze:contract][bool-condition/no-ledger]")?;
        let retained_argument_frames = emission.borrow().retained_argument_frames.clone();
        let (value, proof) = match source.nodes()[index].source() {
            node if frame.evaluation().truth_node_v1(index)
                || matches!(node, Node::Binary(_)) && frame.comparison_input_children_v1(index).is_some() => {
                self.emit_scalar_condition_inputs_v1(
                    builder, &state, &ledger, &frame, index,
                    &retained_argument_frames,
                )?
            }
            Node::Reference(_) => {
                use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Reference;
                let reference = frame
                    .references()
                    .get(&index)
                    .ok_or("[freeze:contract][bool-condition/reference-kind]")?;
                // A condition's checked read also takes a declared value and the
                // stored Map result the general expression path cannot emit.
                use crate::mir::resolved_semantics::home_new_prefix::ExpressionReadDemandV1 as Demand;
                if matches!(reference.read_demand_v1(), Some(Demand::Original | Demand::Declared | Demand::Pending)) {
                    use crate::mir::normal_callable_semantic_package::{
                        CallValidationContextV1, ExpressionReferenceReadV1,
                    };
                    let mut state = state.borrow_mut();
                    let prepared = state
                        .prepare_exact_lexical_read(
                            source.owner(),
                            site.node(),
                            reference.binding(),
                        )
                        .map_err(|error| error.to_string())?;
                    let function = builder
                        .function_state
                        .current_function
                        .as_ref()
                        .ok_or("[freeze:contract][bool-condition/no-function]")?;
                    let producer = ExpressionReferenceReadV1::prepare(
                        frame.evaluation(),
                        index,
                        prepared.observation_v1(),
                        CallValidationContextV1::Lowering(&ledger),
                        function,
                    )?;
                    let read = state
                        .commit_exact_lexical_reads(vec![prepared])
                        .map_err(|error| error.to_string())?
                        .pop()
                        .ok_or("[freeze:contract][bool-condition/reference-commit]")?;
                    let observed = producer.finish(read);
                    let value = observed.source_reference_value_v1(
                        source,
                        index,
                        reference,
                        CallValidationContextV1::Lowering(&ledger),
                        function,
                    )?;
                    (value, Proof::OriginalReference(observed))
                } else {
                    let Reference::Scalar(reference) = reference else {
                        return Err("[freeze:contract][bool-condition/reference-kind]".into());
                    };
                    let binding = reference.binding();
                    let read = state
                        .borrow_mut()
                        .take_exact_lexical_read(source.owner(), site.node(), binding)
                        .map_err(|error| error.to_string())?;
                    let value = read
                        .value_for(source.owner(), site.node(), binding)
                        .map_err(|error| error.to_string())?;
                    let function = builder
                        .function_state
                        .current_function
                        .as_ref()
                        .ok_or("[freeze:contract][bool-condition/no-function]")?;
                    (
                        value,
                        Proof::Reference {
                            read,
                            producer: physical::definition(function, value)?,
                        },
                    )
                }
            }
            Node::Shape(crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess {
                object,
                ..
            }) => {
                let owned = OwnedExprSiteV1::new(source.owner(), site.clone());
                let mut exact_read = None;
                let (base, read) = ledger
                    .take_local_field_read(&owned, |binding| {
                        let read = state
                            .borrow_mut()
                            .take_exact_lexical_read(source.owner(), object.node(), binding)
                            .map_err(|error| error.to_string())?;
                        let value = read
                            .value_for(source.owner(), object.node(), binding)
                            .map_err(|error| error.to_string())?;
                        exact_read = Some(Rc::new(read));
                        Ok(value)
                    })?
                    .ok_or("[freeze:contract][bool-condition/field-source]")?;
                let (value, binding) = if read.requires_exact_receiver_v1() {
                    builder.complete_source_checked_field_read_v1(
                        base,
                        read.field(),
                        &owned,
                        &ledger,
                        &read,
                        exact_read.ok_or("[freeze:contract][bool-condition/checked-receiver]")?,
                        &mut state.borrow_mut(),
                        None,
                    )?
                } else {
                    builder.complete_exact_field_read_v1(
                        base,
                        read.field(),
                        &owned,
                        &ledger,
                        crate::mir::builder::fields::PreparedExactFieldReadClaimV1::Local(read),
                    )?
                };
                (value, Proof::Field(binding))
            }
            Node::MethodCall
                if frame
                    .evaluation()
                    .cores()
                    .get(&index)
                    .is_some_and(|core| core.field_map().is_some()) =>
            {
                self.emit_scalar_condition_inputs_v1(
                    builder, &state, &ledger, &frame, index,
                    &retained_argument_frames,
                )?
            }
            Node::MethodCall
                if frame.evaluation().cores().get(&index).is_some_and(|core| core.counts_named_array_v1()) =>
            {
                let core = &frame.evaluation().cores()[&index];
                let (site, binding) = core.path_read_receiver_v1()
                    .ok_or("[freeze:contract][bool-condition/array-count-source]")?;
                let receiver = state.borrow_mut()
                    .take_exact_lexical_read(source.owner(), site.site().node(), binding)
                    .map_err(|error| error.to_string())?;
                let array = ledger.local_core_receiver_read_v1(core, &receiver)?;
                let value = builder.next_value_id();
                let block = builder.function_state.current_block
                    .ok_or("[freeze:contract][bool-condition/no-block]")?;
                let read = builder.emit_recorded_array_count_v1(block, array, value)?;
                (value, Proof::LocalArrayCount { receiver, read })
            }
            Node::MethodCall
                if frame.evaluation().cores().get(&index).is_some_and(|core| {
                    core.field_array_access_v1()
                        .is_some_and(|access| access.is_count())
                }) =>
            {
                // The checked field-array writer emits the Count read; the node keeps it as its proof.
                let value = self.lower_expression_unobserved_v1(builder, input)?;
                let function = builder
                    .function_state
                    .current_function
                    .as_ref()
                    .ok_or("[freeze:contract][bool-condition/no-function]")?;
                let read = physical::definition(function, value)?
                    .ok_or("[freeze:contract][bool-condition/array-count-writer]")?;
                let mut receivers = std::mem::take(&mut emission.borrow_mut().receiver_reads);
                let (Some(field), None) = (receivers.pop(), receivers.pop()) else {
                    return Err("[freeze:contract][bool-condition/array-count-receiver]".into());
                };
                (value, Proof::FieldArrayCount { field, read })
            }
            Node::MethodCall => {
                let observation = frame
                    .calls()
                    .iter()
                    .find(|call| call.site().site() == &site)
                    .ok_or("[freeze:contract][bool-condition/call-source]")?;
                if let Some(effect) = crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(&ledger)
                    .source_loop_bool_call_effect_v2(&frame, observation)?
                {
                    if !observation.is_expression_value() {
                        return Err(
                            "[freeze:contract][bool-condition/call-result-not-expression]".into(),
                        );
                    }
                    let packet = effect
                        .lexical_rc_v1()
                        .ok_or("[freeze:contract][bool-condition/source-loop-call-packet]")?;
                    if packet.call_site() != observation.site() {
                        return Err(
                            "[freeze:contract][bool-condition/source-loop-call-site]".into()
                        );
                    }
                    let value = packet.value_with_ledger(
                        source.owner(),
                        observation.arguments(),
                        &ledger,
                    )?;
                    (
                        value,
                        Proof::ScheduledSourceLoopCall {
                            packet,
                            bindings: effect.bindings().to_vec().into_boxed_slice(),
                        },
                    )
                } else {
                    let mut bindings = Vec::new();
                    let consume_receiver = self.lexical_self_receiver_locator_consumer_v1()?;
                    let port = std::cell::RefCell::new(&mut *self);
                    let issue_static = |builder: &mut MirBuilder,
                        original: &Rc<crate::mir::normal_callable_semantic_package::StaticIncomingSourceV1>,
                        evaluation: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
                        call: &crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1| {
                        crate::mir::builder::static_result_publication_ingress::take_expression_static_packet_v1(
                            &mut port.borrow_mut(), builder, original, evaluation, call, &ledger)
                    };
                    let packet = Rc::new(terminal_call::emit_bool_condition_call(
                        builder,
                        &mut state.borrow_mut(),
                        &ledger,
                        &frame,
                        observation,
                        &mut bindings,
                        &consume_receiver,
                        Some(&issue_static),
                    )?);
                    bindings.extend(packet.copy_dependencies(&ledger)?.into_iter().map(|(_, binding)| binding));
                    let value = packet.value_with_ledger(
                        source.owner(),
                        observation.arguments(),
                        &ledger,
                    )?;
                    (
                        value,
                        Proof::Call {
                            packet,
                            bindings: bindings.into_boxed_slice(),
                        },
                    )
                }
            }
            Node::Literal(_) => {
                let value = self.lower_expression_unobserved_v1(builder, input)?;
                let function = builder
                    .function_state
                    .current_function
                    .as_ref()
                    .ok_or("[freeze:contract][bool-condition/no-function]")?;
                (
                    value,
                    Proof::Literal(
                        physical::definition(function, value)?
                            .ok_or("[freeze:contract][bool-condition/literal-writer]")?,
                    ),
                )
            }
            Node::Unary(unary) if unary.is_explicit_copy_v1() => {
                let Some(copy) = frame
                    .operations()
                    .iter()
                    .find(|loan| loan.node() == index)
                    .and_then(|loan| loan.scalar_copy_v1())
                else {
                    return Err("[freeze:contract][bool-condition/copy-source]".into());
                };
                let child_source = self.prepare_expression_child_source_v1(
                    &input,
                    crate::mir::resolved_semantics::ExprChildRoleV1::UnaryOperand,
                )?;
                let ASTNode::UnaryOp {
                    operator: crate::ast::UnaryOperator::Copy,
                    operand,
                    ..
                } = input
                else {
                    return Err("[freeze:contract][bool-condition/copy-source]".into());
                };
                let original = self.with_prepared_child_source_v1(child_source, |port| {
                    crate::mir::builder::recursive_child_lowering::drive_legacy_expression_v1(
                        builder, port, *operand,
                    )
                })?;
                let expected = emission.borrow().value_at(source.nodes()[copy.0].site())?;
                let value = builder.next_value_id();
                let block = physical::cursor(builder)?.block;
                let append = emit_original_scalar_copy_v1(
                    builder, block, value, original, crate::mir::MirType::Bool,
                )?;
                let function = builder
                    .function_state
                    .current_function
                    .as_ref()
                    .ok_or("[freeze:contract][bool-condition/no-function]")?;
                let operand = builder
                    .function_state
                    .local_ssa_correspondence
                    .loan(function, expected, original)
                    .ok_or("[freeze:contract][bool-condition/copy-operand]")?;
                (value, Proof::Copy { append, operand })
            }
            Node::Unary(unary) if unary.is_not_v1() => {
                let value = self.lower_expression_unobserved_v1(builder, input)?;
                let child = source.not_operand_node_v1(index)
                    .ok_or("[freeze:contract][bool-condition/not-source]")?;
                let expected = emission.borrow().value_at(source.nodes()[child].site())?;
                let function = builder.function_state.current_function.as_ref()
                    .ok_or("[freeze:contract][bool-condition/no-function]")?;
                let append = physical::definition(function, value)?
                    .ok_or("[freeze:contract][bool-condition/not-writer]")?;
                let crate::mir::MirInstruction::UnaryOp { operand, .. } = append.1
                    else { return Err("[freeze:contract][bool-condition/not-writer]".into()) };
                let operand = builder.function_state.local_ssa_correspondence
                    .loan(function, expected, operand)
                    .ok_or("[freeze:contract][bool-condition/not-operand]")?;
                (value, Proof::Not { append, operand })
            }
            Node::Binary(binary) => {
                let value = self.lower_expression_unobserved_v1(builder, input)?;
                if matches!(
                    binary.operator(),
                    crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::And
                        | crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::Or
                ) {
                    let completed =
                        emission.borrow_mut().logical.remove(&site).ok_or(
                            "[freeze:contract][bool-condition/logical-observation-missing]",
                        )?;
                    let function = builder
                        .function_state
                        .current_function
                        .as_ref()
                        .ok_or("[freeze:contract][bool-condition/no-function]")?;
                    let relations = &mut builder.function_state.local_ssa_correspondence;
                    let conditions = completed.conditions();
                    let left = relations
                        .loan(function, completed.pinned_lhs(), conditions.0)
                        .ok_or("[freeze:contract][bool-condition/logical-left-correspondence]")?;
                    let right = relations
                        .loan(function, completed.operands().1, conditions.1)
                        .ok_or("[freeze:contract][bool-condition/logical-right-correspondence]")?;
                    (
                        value,
                        Proof::Logical {
                            completed,
                            conditions: [left, right],
                        },
                    )
                } else {
                    let append =
                        emission.borrow_mut().binary.remove(&site).ok_or(
                            "[freeze:contract][bool-condition/binary-observation-missing]",
                        )?;
                    let (lhs, rhs) = match append.1 {
                        crate::mir::MirInstruction::Compare { lhs, rhs, .. }
                        | crate::mir::MirInstruction::NullCompare { lhs, rhs, .. }
                        | crate::mir::MirInstruction::BinOp { lhs, rhs, .. } => (lhs, rhs),
                        _ => {
                            return Err(
                                "[freeze:contract][bool-condition/binary-append-kind]".into()
                            )
                        }
                    };
                    let inputs = (
                        emission.borrow().value_at(binary.lhs())?,
                        emission.borrow().value_at(binary.rhs())?,
                    );
                    let function = builder
                        .function_state
                        .current_function
                        .as_ref()
                        .ok_or("[freeze:contract][bool-condition/no-function]")?;
                    let (lhs, rhs) = crate::mir::function::integer_comparison_record::ComparisonBinding::for_result(function, value)
                        .map_or((lhs, rhs), |comparison| comparison.original_operands());
                    let relations = &mut builder.function_state.local_ssa_correspondence;
                    let left = relations
                        .loan(function, inputs.0, lhs)
                        .ok_or("[freeze:contract][bool-condition/left-correspondence]")?;
                    let right = relations
                        .loan(function, inputs.1, rhs)
                        .ok_or("[freeze:contract][bool-condition/right-correspondence]")?;
                    (
                        value,
                        Proof::Binary {
                            append,
                            operands: [left, right],
                        },
                    )
                }
            }
            _ => return Err("[freeze:contract][bool-condition/node-consumer-missing]".into()),
        };
        let exit = physical::cursor(builder)?;
        if frame.transfers_node(index) {
            // A direct array receiver is read for its Count node, not projected on its own.
            let Proof::Field(binding) = proof else {
                return Err("[freeze:contract][bool-condition/array-count-receiver]".into());
            };
            emission.borrow_mut().receiver_reads.push(binding);
            return Ok(value);
        }
        emission
            .borrow_mut()
            .nodes
            .push(BoolConditionNodeProjectionV1 {
                node: index,
                entry,
                exit,
                value,
                proof,
            });
        Ok(value)
    }
}
