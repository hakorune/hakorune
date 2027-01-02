//! Exact root-owner BindingRef materialization for selected callable bodies.
//! Direct child Lambda captures consume the forest's ordered BindingRef
//! receipt through this root ledger. Lambda bodies and descendant-owner
//! materialization remain outside this authority.

use crate::ast::ASTNode;
use crate::mir::resolved_semantics::{ExprChildRoleV1, SourceExprSiteV1};
use crate::mir::{MirBuilder, ValueId};

use super::normal_callable_binding_materialization_port::{
    CallableBindingMaterializationPortV1, CallableEntryShapeV1,
};
use super::raw_invocation_source_transport::RawSourceTransportPortV1;
use super::recursive_child_lowering::{
    lower_raw_expression_with_recursion_guard_v1, RawInvocationChildPortV1, RecursiveChildLoweringPortV1,
};
use super::stmts::variable_assignment_completion::RawNoDisplacedHomeV1;

impl CallableBindingMaterializationPortV1 for RawInvocationChildPortV1<'_, '_> {
    fn callable_result_owner_v1(
        &self,
    ) -> Result<Option<crate::mir::resolved_semantics::FunctionOwnerIdV1>, String> {
        let owner = self.callable_owner_v1();
        if self.ordinary_new_claim_ledger.is_some() && owner.is_none() {
            return Err(freeze("result-source-owner-missing"));
        }
        Ok(owner)
    }
    fn prepare_callable_result_source_v1(
        &self,
    ) -> Result<Option<crate::mir::normal_callable_semantic_package::CallableResultSourceV1>, String>
    {
        let Some(owner) = self.callable_result_owner_v1()? else {
            return Ok(None);
        };
        let ledger = self
            .ordinary_new_claim_ledger
            .as_ref()
            .ok_or_else(|| freeze("result-source-ledger-missing"))?;
        let source = ledger.callable_result_source_v1(owner)?;
        if let Some(scalar) = source.as_ref().and_then(|source| source.scalar()) {
            ledger.stage_result_field_paths_v1(scalar)?;
        }
        Ok(source)
    }
    fn prepare_implicit_callable_end_v1(
        &self,
    ) -> Result<Option<super::port_aware_function_draft_impl::ImplicitCallableEndV1>, String> {
        let Some(owner) = self.callable_result_owner_v1()? else {
            return Ok(None);
        };
        let ledger = self
            .ordinary_new_claim_ledger
            .as_ref()
            .ok_or_else(|| freeze("implicit-end-ledger-missing"))?;
        let Some(completion) = ledger.implicit_unit_completion_source_v1(owner)? else {
            return Ok(None);
        };
        let state = self
            .source_ledger.callable()
            .ok_or_else(|| freeze("implicit-end-state-missing"))?;
        super::port_aware_function_draft_impl::ImplicitCallableEndV1::new(
            owner,
            completion,
            ledger.clone(),
            state.clone(),
        )
        .map(Some)
    }
    fn adopt_callable_entry_values_v1(
        &mut self,
        builder: &mut MirBuilder,
        shape: CallableEntryShapeV1,
    ) -> Result<(), String> {
        let Some(ledger) = self.source_ledger.callable().cloned() else {
            return Ok(());
        };
        let has_physical_formals = shape.has_physical_formals();
        let values = shape.prepare_values(builder)?;
        let exact_usize = ledger
            .borrow()
            .prepare_exact_usize_entry_projection(&values, builder)?;
        let carriers = ledger.borrow().prepare_borrowed_entry_carriers_for_shape(
            &values,
            builder,
            has_physical_formals,
        )?;
        ledger.borrow_mut().install_entry_values(&values)?;
        let declared = carriers
            .as_ref()
            .map(|(_, values)| values.as_slice())
            .unwrap_or(&[]);
        for (index, value) in exact_usize.into_iter().chain(declared.iter().copied()) {
            builder
                .function_state
                .current_function
                .as_mut()
                .unwrap()
                .signature
                .params[index] = crate::mir::MirType::Integer;
            builder
                .function_state
                .type_ctx
                .value_types
                .insert(value, crate::mir::MirType::Integer);
        }
        if let Some((carriers, _)) = carriers {
            // All checks precede entry installation; metadata commits last.
            builder
                .function_state
                .current_function
                .as_mut()
                .unwrap()
                .metadata
                .physical_param_carriers = Some(carriers);
        }
        // Real instance entry values already exist. Declaration defaults use
        // this receiver directly; they have no fabricated source read/site.
        loop {
            let Some(taken) = ledger
                .borrow_mut()
                .take_next_declaration_construction_store()?
            else {
                break;
            };
            ledger
                .borrow_mut()
                .emit_construction_store(builder, taken, None)?;
        }
        let owner = ledger.borrow().checked_compare_entry_owner_v1()?;
        if let Some(news) = self.ordinary_new_claim_ledger.as_ref()
            .filter(|news| news.has_borrowed_compare_source_v1(owner))
        {
            builder.function_state.checked_compare_reuse.adopt_entry(ledger, news)?;
        }
        Ok(())
    }
}

impl RawInvocationChildPortV1<'_, '_> {
    pub(super) fn lower_callable_binding_rebind_v1(
        &mut self,
        builder: &mut MirBuilder,
        input: ASTNode,
        role: Option<ExprChildRoleV1>,
    ) -> Result<ValueId, String> {
        if let (Some(claims), Some(state)) = (
            self.ordinary_new_claim_ledger.clone(),
            self.source_ledger.callable().cloned(),
        ) {
            let site = self.current_callable_site_v1("rebind-expression/statement-site")?;
            if matches!(input, ASTNode::Assignment { .. }) {
                let context = self.current_source_context_v1()
                    .ok_or_else(|| freeze("rebind-parent-site"))?;
                let child = context.child_expression(&input, ExprChildRoleV1::AssignmentValue)?;
                let value_site = child.site().cloned().ok_or_else(|| freeze("rebind-value-site"))?;
                let owner = state.borrow().owner();
                let rhs_site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(
                    owner, crate::mir::resolved_semantics::SourceExprSiteV1::from_node(value_site),
                );
                let counted = claims.prepare_counted_binding_v1(owner, &site)?;
                let destination = if let Some((source, effect, _, _)) = counted.as_ref() {
                    let crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Assignment { assignment } = source.root() else {
                        return Err(freeze("counted-binding/rebind-purpose"));
                    };
                    if effect.site != rhs_site || effect.displaced.is_none() {
                        return Err(freeze("counted-binding/rebind-source-drift"));
                    }
                    Some((effect.destination, assignment.target_site().clone()))
                } else {
                    claims.binding_write_destination_v1(&rhs_site)
                };
                if let Some((binding, target_site)) = destination {
                    let ASTNode::Assignment { target, value, .. } = input else { unreachable!() };
                    let ASTNode::Variable { name, .. } = *target else {
                        return Err(freeze("rebind-target-site"));
                    };
                    let previous = state.borrow().value_for_exact_binding(owner, binding)
                        .map_err(|error| error.to_string())?;
                    if builder.function_state.variable_ctx.variable_map.get(&name) != Some(&previous) {
                        return Err(freeze("rebind-destination-drift"));
                    }
                    let acquisition = if let Some((_, effect, support, unwind)) = counted {
                        let node = effect.site.site().node();
                        if state.borrow().source_read_binding(node)? != effect.support
                            || state.borrow_mut().read_variable(node)? != support
                        {
                            return Err(freeze("counted-binding/source-drift"));
                        }
                        Some(super::ordinary_new_admission::selected::initializer_expression::emit_counted_binding_v1(
                            builder, &mut state.borrow_mut(), effect, support, unwind,
                        )?)
                    } else { None };
                    let rhs = if let Some(acquisition) = acquisition.as_ref() {
                        acquisition.value
                    } else {
                        self.with_prepared_child_source_v1(
                            super::raw_structured_child_scope::PreparedRawChildSourceV1::Exact(child),
                            |port| port.lower_expression(builder, *value),
                        )?
                    };
                    use super::stmts::variable_stmt::{emit_local_materialization, LocalValuePlacement};
                    let placement = if acquisition.is_some() {
                        LocalValuePlacement::ReuseInitializer
                    } else {
                        state.borrow().local_write_placement_v1(binding, rhs_site.site(), None, rhs, &claims)?
                    };
                    let (local, physical) = match placement {
                        LocalValuePlacement::Copy => {
                            let local = builder.next_value_id();
                            let physical = emit_local_materialization(
                                builder, crate::mir::MirInstruction::Copy { dst: local, src: rhs },
                            )?;
                            super::metadata::propagate::propagate(builder, rhs, local);
                            (local, Some(physical))
                        }
                        LocalValuePlacement::ReuseInitializer => (rhs, None),
                    };
                    state.borrow_mut().rebind_evaluated_write_v1(target_site.node(), binding, rhs, local, physical.as_ref())?;
                    builder.function_state.variable_ctx.variable_map.insert(name, local);
                    if let Some(acquisition) = acquisition {
                        let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?;
                        acquisition.publish(&claims, None, function)?;
                    } else {
                        let placed_at = builder.function_state.current_block
                            .ok_or_else(|| freeze("rebind-placement-block"))?;
                        claims.complete_binding_replacement_v1(&rhs_site, binding, rhs, local, placed_at, physical)?;
                    }
                    if let Some(plan) = claims.prepare_local_replacement_cleanup_v1(&rhs_site)? {
                        let emitted = super::ordinary_new_admission::selected::source_loop_cleanup::emit(
                            builder, &mut state.borrow_mut(), plan,
                        )?;
                        claims.record_lexical_body_cleanup(owner, std::rc::Rc::new(emitted))?;
                    }
                    return Ok(local);
                }
            }
            let frame = claims.rebind_expression_frame_v1(state.borrow().owner(), &site)?;
            if let Some(frame) = frame {
                let consume = self.lexical_self_receiver_locator_consumer_v1()?;
                let source_loop = frame.text_loop_carrier_v1()
                    .or_else(|| frame.owned_dynamic_loop_carrier_v2())
                    .map(|basis| claims.retained_source_loop_product_v2(frame.source().owner(), basis.source().site()))
                    .transpose()?.flatten().cloned();
                let argument_frames = self.retained_loop_argument_frames_v1(&site)?;
                let port = std::cell::RefCell::new(&mut *self);
                let issue_static = |builder: &mut MirBuilder,
                    original: &std::rc::Rc<crate::mir::normal_callable_semantic_package::StaticIncomingSourceV1>,
                    frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
                    observation: &crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1| {
                    super::static_result_publication_ingress::take_expression_static_packet_v1(
                        &mut port.borrow_mut(), builder, original, frame, observation, &claims)
                };
                return super::ordinary_new_admission::selected::binding_rebind_expression::emit(
                    builder,
                    &state,
                    &claims,
                    frame,
                    source_loop,
                    &consume,
                    Some(&issue_static),
                    &argument_frames,
                );
            }
        }
        let role = role.ok_or_else(|| freeze("rebind-source-drift"))?;
        let target_site = self
            .current_source_context_v1()
            .ok_or_else(|| freeze("rebind-parent-site"))?
            .child_expression(&input, role)?
            .site()
            .cloned()
            .ok_or_else(|| freeze("rebind-target-site"))?;
        let target = SourceExprSiteV1::from_node(target_site.clone());
        let proof = self.ordinary_new_claim_ledger.as_ref()
            .and_then(|claims| self.callable_owner_v1().and_then(|owner| claims.completion_for_owner(owner)))
            .and_then(|completion| completion.cleanup().no_displaced_home(&target));
        let value = if let Some(proof) = proof {
            let state = self.source_ledger.callable().cloned()
                .ok_or_else(|| freeze("scalar-rebind/destination-drift"))?;
            let site = self.current_callable_site_v1("rebind-expression/statement-site")?;
            let destination = RawNoDisplacedHomeV1::prepare(builder, state, proof, &site, &target)?;
            let node_kind = std::mem::discriminant(&input);
            let value = super::raw_expression_recursion_guard::with_legacy_expression_recursion_guard_v1(
                builder, node_kind,
                |builder| builder.build_expression_with_assignment_destination(self, input, Some(destination)),
            )?;
            if builder.is_current_block_terminated() {
                return Ok(value);
            }
            value
        } else {
            lower_raw_expression_with_recursion_guard_v1(builder, self, input)?
        };
        self.record_callable_rebind_v1(&target_site, value)?;
        Ok(value)
    }
    fn retained_loop_argument_frames_v1(&self, site: &crate::mir::resolved_semantics::SourceNodeSiteV1)
        -> Result<Vec<std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1>>, String>
    {
        use crate::mir::resolved_semantics::SourcePathSegmentV1;
        if SourcePathSegmentV1::nearest_enclosing_loop(site.segments()).is_none() {
            return Ok(Vec::new());
        }
        let input = self.source_input.ok_or_else(|| freeze("argument-expression/observation-missing"))?;
        let flow = self.ordinary_new_claim_ledger.as_ref()
            .and_then(|claims| claims.completion_for_owner(input.owner()))
            .and_then(|completion| completion.cleanup().root_flow())
            .ok_or_else(|| freeze("argument-expression/observation-missing"))?;
        Ok(flow.argument_frames_at_v1(site).cloned().collect())
    }

    pub(in crate::mir::builder) fn emit_checked_print_value_v1(
        &mut self,
        builder: &mut MirBuilder,
        frame: std::rc::Rc<
            crate::mir::resolved_semantics::home_new_prefix::CheckedPrintExpressionFrameV1,
        >,
    ) -> Result<ValueId, String> {
        let node = self
            .current_source_site_v1()
            .ok_or_else(|| "[freeze:contract][print-expression/value-site-missing]".to_owned())?;
        if self.callable_owner_v1() != Some(frame.source().owner())
            || frame.source().nodes()[0].site().node() != &node
        {
            return Err("[freeze:contract][print-expression/value-source-drift]".into());
        }
        let ledger = self
            .ordinary_new_claim_ledger
            .clone()
            .ok_or_else(|| "[freeze:contract][print-expression/ledger-missing]".to_owned())?;
        let state = self
            .source_ledger.callable().cloned()
            .ok_or_else(|| "[freeze:contract][print-expression/state-missing]".to_owned())?;
        let consume_receiver = self.lexical_self_receiver_locator_consumer_v1()?;
        let port = std::cell::RefCell::new(self);
        let issue_static = |builder: &mut MirBuilder,
            original: &std::rc::Rc<crate::mir::normal_callable_semantic_package::StaticIncomingSourceV1>,
            evaluation: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
            observation: &crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1| {
            super::static_result_publication_ingress::take_expression_static_packet_v1(
                &mut port.borrow_mut(), builder, original, evaluation, observation, &ledger)
        };
        super::ordinary_new_admission::selected::print_expression::emit(
            builder,
            &state,
            &ledger,
            frame,
            &consume_receiver,
            Some(&issue_static),
        )?;
        // Print has a genuine Unit statement result, outside the expression's
        // Continue boundary. Never invent an SSA String for inline StaticText.
        super::emission::constant::emit_void(builder)
    }

    pub(in crate::mir::builder) fn emit_checked_local_initializer_v1(&mut self, builder: &mut MirBuilder,
        source: &super::raw_structured_child_scope::PreparedRawChildSourceV1, statement: &ASTNode, ordinal: u32,
    ) -> Result<Option<super::ordinary_new_admission::selected::initializer_expression::PendingInitializerExpressionV1>, String>{
        let (Some(claims), Some(state)) = (
            self.ordinary_new_claim_ledger.clone(),
            self.source_ledger.callable().cloned(),
        ) else {
            return Ok(None);
        };
        let site = self.current_callable_site_v1("initializer-expression/statement-site")?;
        let owner = state.borrow().owner();
        if let Some((plan, effect, support, unwind)) = claims.prepare_counted_binding_v1(owner, &site)? {
            let super::raw_structured_child_scope::PreparedRawChildSourceV1::Exact(context) = source else {
                return Err(freeze("counted-binding/exact-source-required"));
            };
            let initializer = plan.root().initializer().ok_or_else(|| freeze("counted-binding/initializer-missing"))?;
            let declaration = initializer.declaration_site();
            let node = effect.site.site().node();
            if context.site() != Some(node)
                || !matches!(declaration, crate::mir::resolved_semantics::SourceBindingSiteV1::Local { ordinal: original, .. } if *original == ordinal)
                || (effect.slot_read.is_none() &&
                    (state.borrow().source_read_binding(node)? != effect.support
                        || state.borrow_mut().read_variable(node)? != support))
            {
                return Err(freeze("counted-binding/source-drift"));
            }
            use super::ordinary_new_admission::selected::initializer_expression::{emit_counted_binding_v1, PendingInitializerExpressionV1};
            let acquisition = emit_counted_binding_v1(
                builder, &mut state.borrow_mut(), effect, support, unwind,
            )?;
            return Ok(Some(PendingInitializerExpressionV1::Counted {
                ordinal, acquisition, declaration: declaration.clone(),
            }));
        }
        if let Some((plan, payload_source, prior_homes)) =
            claims.shared_initializer_v1(owner, &site)?
        {
            use crate::mir::resolved_semantics::home_new_prefix::SharedPayloadSourceV1 as P;
            let (from, acquisition, is_clone) = match payload_source {
                P::Fresh { site: payload_site } => {
                    use super::recursive_child_lowering_port::RecursiveChildLoweringPortV1;
                    let super::raw_structured_child_scope::PreparedRawChildSourceV1::Exact(context) =
                        source
                    else {
                        return Err(freeze("shared-fresh/exact-source-required"));
                    };
                    let ASTNode::Local { initial_values, .. } = statement else {
                        return Err(freeze("shared-fresh/local-source"));
                    };
                    let Some(unary) = initial_values
                        .get(ordinal as usize)
                        .and_then(Option::as_deref)
                    else {
                        return Err(freeze("shared-fresh/unary-source"));
                    };
                    let ASTNode::UnaryOp {
                        operator: crate::ast::UnaryOperator::Shared,
                        operand,
                        ..
                    } = unary
                    else {
                        return Err(freeze("shared-fresh/unary-source"));
                    };
                    let initializer = plan
                        .root()
                        .initializer()
                        .ok_or_else(|| freeze("shared-fresh/source-missing"))?;
                    if context.site() != Some(plan.nodes()[0].site().node())
                        || !matches!(initializer.declaration_site(), crate::mir::resolved_semantics::SourceBindingSiteV1::Local { ordinal: original, .. } if *original == ordinal)
                    {
                        return Err(freeze("shared-fresh/source-drift"));
                    }
                    let binding = initializer.binding();
                    let child = context.child_expression(unary, ExprChildRoleV1::UnaryOperand)?;
                    if child.site() != Some(payload_site.site().node()) {
                        return Err(freeze("shared-fresh/payload-site"));
                    }
                    let payload = self.with_prepared_child_source_v1(
                        super::raw_structured_child_scope::PreparedRawChildSourceV1::Exact(child),
                        |port| {
                            lower_raw_expression_with_recursion_guard_v1(
                                builder,
                                port,
                                (**operand).clone(),
                            )
                        },
                    )?;
                    let shared_site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(
                        owner,
                        plan.nodes()[0].site().clone(),
                    );
                    let pending = super::ordinary_new_admission::selected::initializer_expression::emit_shared_fresh_initializer_v1(
                        builder, &mut state.borrow_mut(), &claims, ordinal, plan, payload_site, shared_site, binding, prior_homes, payload)?;
                    return Ok(Some(pending));
                }
                P::Existing {
                    from,
                    acquisition,
                    is_clone,
                } => (from, acquisition, is_clone),
            };
            let super::raw_structured_child_scope::PreparedRawChildSourceV1::Exact(context) =
                source
            else {
                return Err(freeze("shared-initializer/exact-source-required"));
            };
            let read_node = plan
                .nodes()
                .last()
                .ok_or_else(|| freeze("shared-initializer/source-missing"))?
                .site()
                .node();
            let initializer = plan
                .root()
                .initializer()
                .ok_or_else(|| freeze("shared-initializer/source-missing"))?;
            if context.site() != Some(plan.nodes()[0].site().node())
                || !matches!(initializer.declaration_site(), crate::mir::resolved_semantics::SourceBindingSiteV1::Local { ordinal: original, .. } if *original == ordinal)
                || state.borrow().source_read_binding(read_node)? != from
            {
                return Err(freeze("shared-initializer/source-drift"));
            }
            let value = state.borrow_mut().read_variable(read_node)?;
            let pending = super::ordinary_new_admission::selected::initializer_expression::emit_shared_initializer_v1(
                builder, &mut state.borrow_mut(), &claims, ordinal, plan, from, acquisition, prior_homes, value, is_clone)?;
            return Ok(Some(pending));
        }
        if let Some((plan, from, _acquisition)) = claims.move_initializer_v1(owner, &site)? {
            let super::raw_structured_child_scope::PreparedRawChildSourceV1::Exact(context) =
                source
            else {
                return Err(freeze("move-initializer/exact-source-required"));
            };
            let initializer = plan
                .root()
                .initializer()
                .ok_or_else(|| freeze("move-initializer/source-missing"))?;
            if context.site() != Some(plan.nodes()[0].site().node())
                || !matches!(initializer.declaration_site(), crate::mir::resolved_semantics::SourceBindingSiteV1::Local { ordinal: original, .. } if *original == ordinal)
                || state
                    .borrow()
                    .source_read_binding(plan.nodes()[1].site().node())?
                    != from
            {
                return Err(freeze("move-initializer/source-drift"));
            }
            let value = state
                .borrow_mut()
                .read_variable(plan.nodes()[1].site().node())?;
            return Ok(Some(super::ordinary_new_admission::selected::initializer_expression::PendingInitializerExpressionV1::Move { ordinal, value }));
        }
        if let Some(frame) = claims.stored_map_get_local_source_v1(owner, &site)? {
            let super::raw_structured_child_scope::PreparedRawChildSourceV1::Exact(context) =
                source
            else {
                return Err(freeze("initializer-expression/exact-source-required"));
            };
            let relation = state
                .borrow()
                .expression_initializer(frame.site().site().node())?;
            if context.site() != Some(frame.site().site().node())
                || relation.binding() != frame.binding()
                || relation.declaration_site() != frame.declaration()
                || !matches!(frame.declaration(), crate::mir::resolved_semantics::SourceBindingSiteV1::Local { ordinal: original, .. } if *original == ordinal)
            {
                return Err(freeze("initializer-expression/source-drift"));
            }
            if relation.declared_type_name().is_some() {
                return Err(freeze(
                    "initializer-expression/local-contract-receipt-pending",
                ));
            }
            let pending = super::ordinary_new_admission::selected::terminal_map_get::emit_local(
                builder,
                &state,
                &claims,
                frame,
                ordinal,
            )?;
            return Ok(Some(super::ordinary_new_admission::selected::initializer_expression::PendingInitializerExpressionV1::StoredMapGet(pending)));
        }
        let Some(frame) = claims.initializer_expression_frame_v1(state.borrow().owner(), &site)?
        else {
            return Ok(None);
        };
        let super::raw_structured_child_scope::PreparedRawChildSourceV1::Exact(context) = source
        else {
            return Err(freeze("initializer-expression/exact-source-required"));
        };
        if context.site() != Some(frame.source().nodes()[0].site().node())
            || !matches!(frame.source().root().initializer().map(|row| row.declaration_site()),
                Some(crate::mir::resolved_semantics::SourceBindingSiteV1::Local { ordinal: source_ordinal, .. }) if *source_ordinal == ordinal)
        {
            return Err(freeze("initializer-expression/source-drift"));
        }
        let consume = self.lexical_self_receiver_locator_consumer_v1()?;
        let retained_argument_frames = self.retained_loop_argument_frames_v1(&site)?;
        let port = std::cell::RefCell::new(self);
        let issue_static = |builder: &mut MirBuilder,
            original: &std::rc::Rc<crate::mir::normal_callable_semantic_package::StaticIncomingSourceV1>,
            frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
            observation: &crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1| {
            super::static_result_publication_ingress::take_expression_static_packet_v1(
                &mut port.borrow_mut(), builder, original, frame, observation, &claims)
        };
        let result = super::ordinary_new_admission::selected::initializer_expression::emit(
            builder,
            &state,
            &claims,
            frame,
            ordinal,
            &consume,
            Some(&issue_static),
            &retained_argument_frames,
        )
        .map(Some);
        result
    }
    /// Whether this `new` was issued as the builtin empty Map. The builder does
    /// not decide the construction target: the batch issuer already did and
    /// left the answer in the body-shape row of this site (`MapLiteral`, which a
    /// `New` node only gets from that issuer). Any other row is a user
    /// construction. A site without a row has no source answer, which is a
    /// contract violation, not a reason to try another route.
    pub(super) fn issued_builtin_empty_map_construction_v1(&self) -> Result<bool, String> {
        let site = self.current_callable_site_v1("map-site")?;
        crate::mir::callable_semantic_batch::builtin_map_construction::issued_builtin_empty_map_new_v1(
            self.source_input.and_then(|input| input.body_shape()),
            &crate::mir::resolved_semantics::SourceExprSiteV1::from_node(site),
        )
        .map_err(freeze)
    }

    pub(super) fn lower_callable_map_v1(
        &mut self,
        builder: &mut MirBuilder,
    ) -> Result<ValueId, String> {
        use crate::mir::resolved_semantics::home_new_prefix::MapDestinationV1;
        let state = self
            .source_ledger.callable().cloned()
            .ok_or_else(|| freeze("map-no-state"))?;
        let claims = self
            .ordinary_new_claim_ledger
            .clone()
            .ok_or_else(|| freeze("map-no-claims"))?;
        let site = self.current_callable_site_v1("map-site")?;
        let mut state = state.borrow_mut();
        let owned = crate::mir::resolved_semantics::OwnedExprSiteV1::new(
            state.owner(),
            crate::mir::resolved_semantics::SourceExprSiteV1::from_node(site.clone()),
        );
        // The sealed flow destination selects the consumer: a local
        // initializer keeps the install path, `return %{...}` transfers the
        // lease through the function boundary. Other destinations (call
        // arguments, nested slots, containment) stay unadmitted here.
        match claims.map_flow(&owned)?.destination() {
            MapDestinationV1::LocalBinding(_) => {
                let relation = state.expression_initializer(&site)?;
                crate::mir::builder::ordinary_new_admission::selected::map::emit(
                    builder, &mut state, &claims, &owned, &relation,
                )
            }
            MapDestinationV1::ReturnBoundary(_) => {
                crate::mir::builder::ordinary_new_admission::selected::map::emit_return(
                    builder, &mut state, &claims, &owned,
                )
            }
            MapDestinationV1::EntrySlot { .. }
            | MapDestinationV1::CallArgument { .. }
            | MapDestinationV1::ContainedIn { .. } => Err(freeze("map-destination-unsupported")),
        }
    }

    pub(super) fn read_callable_variable_v1(&self) -> Result<ValueId, String> {
        let ledger = self
            .source_ledger.callable()
            .expect("callable variable lowering requires its scoped ledger");
        let site = self.current_callable_site_v1("variable-site")?;
        let expression = crate::mir::resolved_semantics::SourceExprSiteV1::from_node(site.clone());
        let statement = self.source_input.and_then(|input| {
            input.core().source_site_inventory().containing_statement(&expression)
        });
        ledger.borrow_mut().read_variable_retaining_return_v1(&site, statement)
    }

    pub(super) fn record_callable_rebind_v1(
        &mut self,
        site: &crate::mir::resolved_semantics::SourceNodeSiteV1,
        value: ValueId,
    ) -> Result<(), String> {
        self.source_ledger.callable()
            .expect("callable rebind lowering requires its scoped ledger")
            .borrow_mut()
            .rebind(site, value)
    }

    pub(super) fn current_callable_site_v1(
        &self,
        reason: &str,
    ) -> Result<crate::mir::resolved_semantics::SourceNodeSiteV1, String> {
        self.current_source_context_v1()
            .and_then(|context| context.site().cloned())
            .ok_or_else(|| format!("[freeze:contract][callable-semantic-lowering/{reason}]"))
    }
}

pub(super) fn freeze(reason: &str) -> String {
    format!("[freeze:contract][callable-semantic-lowering/{reason}]")
}

impl RawInvocationChildPortV1<'_, '_> {}
