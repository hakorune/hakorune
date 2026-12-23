//! Execution of original scheduled frames borrows the invocation's sole writers.
//! The whole-Loop driver still owns topology, joins, cleanup and completion.
use crate::mir::builder::condition_materialization::ConditionMaterializationCaptureV1;
use crate::mir::builder::raw_invocation_source_transport::RawInvocationSourceContextV1;
use crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1;
use crate::mir::builder::recursive_child_lowering::{
    RawInvocationChildPortV1, RecursiveChildLoweringPortV1, DirectCallDispositionPortV1,
    RawOrdinaryNewClaimPortV1,
};
use crate::mir::builder::{ConditionMaterializationV1, MirBuilder};
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2 as Product;
use crate::mir::resolved_semantics::home_new_prefix::LifecyclePrefixSourceV1 as Prefix;
use crate::mir::resolved_semantics::{OwnedExprSiteV1, SourceNodeSiteV1};
use crate::mir::{BasicBlockId, ValueId};
use std::rc::Rc;

/// Reuse the exact lexical read and the sole root FunctionExit writer. The
/// Loop retains observations only; it never substitutes Loop-port cleanup.
pub(super) fn emit_return(
    builder: &mut MirBuilder, port: &mut RawInvocationChildPortV1<'_, '_>, product: &Rc<Product>,
    source: &Rc<crate::mir::resolved_semantics::home_new_prefix::SourceLoopReturnV1>,
) -> Result<(ValueId, Option<crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1>,
    Vec<(BasicBlockId, crate::mir::MirInstruction)>), String> {
    use crate::mir::normal_callable_semantic_package::{ExpressionReferenceReadV1, CallValidationContextV1};
    let input = input(port, product)?;
    if !source.corroborates(input) || !product.schedule().returns_v2().any(|row| Rc::ptr_eq(row, source)) {
        return Err(freeze("call-source-drift"));
    }
    let claims = port.ordinary_new_claim_ledger.clone().ok_or_else(|| freeze("claim-ledger-missing"))?;
    let state = port.source_ledger.callable().cloned().ok_or_else(|| freeze("state-missing"))?;
    // Preparing the root exit consumes the existing Loop carrier census.
    let ends = carrier_ends(&claims, &state.borrow(), product, product.return_carriers_v2(source)?,
        &source.homes.homes().iter().map(|home| home.binding()).collect::<Vec<_>>())?;
    let prior = product.source.condition.prior_homes().iter().map(|home| home.binding()).collect();
    claims.attach_loop_return_carrier_ends_v2(input.owner(), &source.site, prior, ends)?;
    let mut exit_prepared = false;
    let (value, read) = if let Some(source_read) = &source.read {
        let mut state = state.borrow_mut();
        let prepared = state.prepare_exact_lexical_read(input.owner(), source_read.read().node(), source_read.binding())
            .map_err(|error| error.to_string())?;
        let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?;
        let producer = ExpressionReferenceReadV1::prepare_scalar_read_v2(&source.source, source_read,
            prepared.observation_v1(), CallValidationContextV1::Lowering(&claims), function)?;
        let read = state.commit_exact_lexical_reads(vec![prepared]).map_err(|error| error.to_string())?
            .pop().ok_or_else(|| freeze("call-source-missing"))?;
        let observed = producer.finish(read);
        let value = observed.scalar_read_value_v2(&source.source, source_read,
            CallValidationContextV1::Lowering(&claims), function)?;
        (value, Some(observed))
    } else if let (true, crate::mir::resolved_semantics::home_new_prefix::TerminalRelationV1::Value(terminal)) =
        (source.is_null_literal_v1(), &source.terminal) {
        // The Null producer is recorded on the prepared exit order itself.
        if !claims.prepare_root_home_exit(input.owner(), source.site.node())? { return Err(freeze("call-source-missing")); }
        exit_prepared = true;
        let at = OwnedExprSiteV1::new(input.owner(), terminal.value_site().clone());
        let loan = claims.prepare_terminal_null_literal_v1(at.clone())?
            .ok_or_else(|| freeze("literal-return-source"))?;
        let completed = crate::mir::builder::emission::constant::emit_null_recorded(builder)?;
        claims.complete_terminal_null_literal_v1(loan, at, &completed)?;
        (completed.value(), None)
    } else {
        let expected = claims.prepare_terminal_scalar_literal_return(input.owner(), source.site.node())?
            .ok_or_else(|| freeze("literal-return-source"))?;
        let crate::mir::ConstValue::Integer(integer) = expected else {
            return Err(freeze("literal-return-class"));
        };
        let value = crate::mir::builder::emission::constant::emit_integer(builder, integer)?;
        claims.record_terminal_scalar_literal_return(input.owner(), source.site.node(), value)?;
        let block = builder.function_state.current_block.ok_or_else(|| freeze("literal-return-block"))?;
        let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?;
        let instruction = function.blocks.get(&block)
            .and_then(|block| block.instructions.last())
            .ok_or_else(|| freeze("literal-return-producer"))?.clone();
        claims.record_terminal_literal_producer_v1(
            input.owner(), &source.site, (block, instruction), function,
        )?;
        (value, None)
    };
    if !exit_prepared && !claims.prepare_root_home_exit(input.owner(), source.site.node())? { return Err(freeze("call-source-missing")); }
    crate::mir::builder::ordinary_new_admission::selected::emit_root_home_exit(
        builder, &mut state.borrow_mut(), &claims, input.owner(), &source.site, value, None)?;
    Ok((value, read, claims.source_loop_return_bindings_v2(product, source)?))
}

pub(super) fn emit_array_append(
    builder: &mut MirBuilder, port: &mut RawInvocationChildPortV1<'_, '_>, product: &Rc<Product>,
    statement: &crate::mir::resolved_semantics::SourceStmtSiteV1,
    observation: &crate::mir::resolved_semantics::home_new_prefix::NamedArrayHomeObservationV1,
) -> Result<crate::mir::normal_callable_semantic_package::RootLifecyclePrefixBindingGroupV1, String> {
    let input = input(port, product)?;
    let site = OwnedExprSiteV1::new(input.owner(),
        crate::mir::resolved_semantics::SourceExprSiteV1::from_node(statement.node().clone()));
    if product.array_append_v2(&site) != Some(observation) {
        return Err(freeze("array-append-source-drift"));
    }
    let original = input.core().method_call(site.site()).ok_or_else(|| freeze("array-append-original-missing"))?;
    if let crate::mir::resolved_semantics::home_new_prefix::NamedArrayHomeObservationV1::FieldIntegerAppend { evaluation, .. } = observation {
        let claims = port.ordinary_new_claim_ledger.clone().ok_or_else(|| freeze("claim-ledger-missing"))?;
        let state = port.source_ledger.callable().cloned().ok_or_else(|| freeze("state-missing"))?;
        let mut state = state.borrow_mut();
        let ends = carrier_ends(&claims, &state, product, product.call_carriers_v2(&site)?,
            &evaluation.prior_homes().iter().map(|home| home.binding()).collect::<Vec<_>>())?;
        claims.record_loop_call_text_carrier_ends_v2(site.clone(), product, ends)?;
        let (receiver, emission) = state.take_source_array_push(site.site(), original.selector(), original.arity())?
            .ok_or_else(|| freeze("array-append-source-missing"))?;
        let (source, receiver_read) = emission.field_append_source_v1(&claims)?;
        if !source.matches_loop_observation_v1(observation) { return Err(freeze("array-append-source-drift")); }
        crate::mir::builder::ordinary_new_admission::selected::field_array_append::emit(
            builder, &mut state, &claims, source, receiver_read, receiver, &emission)?;
        return claims.source_loop_effect_group_v2(product, &site);
    }
    let crate::mir::resolved_semantics::home_new_prefix::NamedArrayHomeObservationV1::Append {
        source: holder, call, candidate, ..
    } = observation else { return Err(freeze("array-append-purpose")); };
    if call != &site { return Err(freeze("array-append-source-drift")); }
    let nested_argument_frames = product.argument_frames_v2()
        .filter(|frame| frame.source().root().statement() == statement)
        .cloned().collect::<Vec<_>>();
    let source = context(port, statement.node())?;
    port.with_prepared_child_source_v1(source, |port| {
        let packet = port.emit_owned_array_append_v1(
            builder,
            Some((original.selector(), original.arity() as usize)),
            &nested_argument_frames,
        )?
            .ok_or_else(|| freeze("array-append-source-missing"))?;
        if !packet.source().matches_original_v1(holder, candidate) {
            return Err(freeze("array-append-source-drift"));
        }
        port.ordinary_new_claim_ledger.as_ref().ok_or_else(|| freeze("claim-ledger-missing"))?
            .source_loop_effect_group_v2(product, &site)
    })
}

/// Delegate the original Local statement or discarded Call to its sole writer.
/// The schedule's CallSlot is a slot, never an empty receiver/argument list.
/// End each original carrier still owed at one Fault/exit point.
pub(in crate::mir::builder) fn carrier_ends(
    claims: &crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1,
    state: &crate::mir::builder::normal_callable_semantic_lowering_state::CallableSemanticLoweringState,
    product: &Product,
    carriers: Vec<(crate::mir::resolved_semantics::BindingRefV1, crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1)>,
    homes: &[crate::mir::resolved_semantics::BindingRefV1],
) -> Result<Vec<(crate::mir::normal_callable_semantic_package::RootHomeReleaseSubjectV1, crate::mir::normal_callable_semantic_package::HomeCleanupActionV1)>, String> {
    use crate::mir::normal_callable_semantic_package::RootHomeReleaseSubjectV1 as Subject;
    use crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1 as Producer;
    let mut ends = Vec::new();
    for (binding, producer) in carriers {
        let read = state.observe_binding_value_v2(binding).map_err(|error| error.to_string())?;
        let subject = match &producer {
            Producer::Text(text) if text.needs_port_end_v1(homes.contains(&binding)) =>
                Subject::TextCarrier(binding),
            Producer::Text(_) => continue,
            Producer::Dynamic(_) if homes.contains(&binding) == product.displaced_dynamic_entry_home_v2(binding).is_some() =>
                Subject::Binding(binding),
            _ => return Err(freeze("carrier-source")),
        };
        if let Some(end) = claims.project_loop_carrier_end_v2(
            &read, &producer, "loop-text-carrier/producer", "loop-text-carrier/end",
        )? {
            ends.push((subject, end));
        }
    }
    Ok(ends)
}

/// Calls evaluated inside a checked frame borrow that frame's original
/// carrier snapshot through the same Fault-unwind index as scheduled Calls.
fn prepare_frame_call_unwinds_v2(
    port: &RawInvocationChildPortV1<'_, '_>,
    product: &Rc<Product>,
    evaluation: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
) -> Result<(), String> {
    if evaluation.calls().is_empty() {
        return Ok(());
    }
    let Some(carriers) = product.dynamic_expression_carrier_fault_producers_v2(evaluation.source())? else {
        return Ok(());
    };
    let claims = port.ordinary_new_claim_ledger.as_ref().ok_or_else(|| freeze("claim-ledger-missing"))?;
    let state = port.source_ledger.callable().ok_or_else(|| freeze("state-missing"))?;
    let homes = evaluation.prior_homes().iter().map(|home| home.binding()).collect::<Vec<_>>();
    let ends = carrier_ends(claims, &state.borrow(), product, carriers, &homes)?;
    for call in evaluation.calls() {
        let scheduled = product.schedule().calls_v2().any(|step| matches!(step,
            crate::mir::loop_recipe_contract::SourceLoopScheduledStepV2::Call { observation, .. }
                if observation.site() == call.site()));
        if !scheduled {
            claims.record_loop_call_text_carrier_ends_v2(
                call.site().clone(), product, ends.clone(),
            )?;
        }
    }
    Ok(())
}

pub(super) fn emit_call(
    builder: &mut MirBuilder, port: &mut RawInvocationChildPortV1<'_, '_>, product: &Rc<Product>,
    statement: &crate::mir::resolved_semantics::SourceStmtSiteV1,
    observation: &crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1,
) -> Result<(crate::mir::normal_callable_semantic_package::RootLifecyclePrefixBindingGroupV1,
    Option<(ValueId, ValueId)>), String> {
    use crate::mir::resolved_semantics::{SourceBindingSiteV1, home_new_prefix::LocalCallResultClassV1 as Class};
    let input = input(port, product)?;
    if !product.schedule().calls_v2().any(|step| matches!(step,
        crate::mir::loop_recipe_contract::SourceLoopScheduledStepV2::Call { site, observation: original, .. }
            if site == statement && original == observation)) {
        return Err(freeze("call-source-drift"));
    }
    let claims = port.ordinary_new_claim_ledger.clone().ok_or_else(|| freeze("claim-ledger-missing"))?;
    {
        // The Call's Fault unwind also owes the live Text carriers' Ends.
        let state = port.source_ledger.callable().cloned().ok_or_else(|| freeze("state-missing"))?;
        let state = state.borrow();
        let ends = carrier_ends(
            &claims,
            &state,
            product,
            product.call_carriers_v2(observation.site())?,
            &observation
                .prior_homes()
                .iter()
                .map(|home| home.binding())
                .collect::<Vec<_>>(),
        )?;
        claims.record_loop_call_text_carrier_ends_v2(
            observation.site().clone(),
            product,
            ends,
        )?;
    }
        let value = if let Some((declaration, binding)) = observation.local_binding() {
        let SourceBindingSiteV1::Local { statement: original_statement, ordinal } = declaration
            else { return Err(freeze("call-local-declaration")); };
        if original_statement != statement || input.core().declaration_binding(declaration) != Some(binding) {
            return Err(freeze("call-local-declaration"));
        }
        let original = input.source().exact_stmt(statement).map_err(|error| format!("{error:?}"))?;
        let source = context(port, statement.node())?;
        let completed = port.with_prepared_child_source_v1(source, |port|
            port.lower_source_local_v1(builder, original.node().clone()))?;
        let receipt = completed.bindings().iter().find(|row| row.ordinal() == *ordinal)
            .ok_or_else(|| freeze("call-completed-local"))?;
        if receipt.initializer() != receipt.local() {
            let (block, _) = receipt.copy().ok_or_else(|| freeze("call-completed-local"))?;
            let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?;
            builder.function_state.local_ssa_correspondence.record_pin_copy(
                function, receipt.initializer(), receipt.local(), *block)?;
        }
        Some((receipt.initializer(), receipt.local()))
        } else {
        let original = input.core().method_calls().find(|(site, _)| *site == observation.site().site())
            .map(|(_, call)| call).ok_or_else(|| freeze("call-original-missing"))?;
        let source = context(port, observation.site().site().node())?;
        port.with_prepared_child_source_v1(source, |port| {
            if observation.result() == Class::Unit {
                    if observation.is_expression_value() {
                        return Err(freeze("call-unit-expression-result"));
                    }
                if !port.try_emit_unit_discard(builder, original.selector(), original.arity() as usize)? {
                    return Err(freeze("call-source-missing"));
                }
                    Ok(None)
            } else if let Some(selected) = claims.selected_static_local_source_v1(observation.site())? {
                    let value = port.emit_local_static_lifecycle_call_v1(builder, selected.target().owner(),
                        original.selector(), original.arity() as usize)?.ok_or_else(|| freeze("call-source-missing"))?;
                    Ok(observation.is_expression_value().then_some((value, value)))
                } else {
                    let value = port.emit_local_lexical_lifecycle_call_v1(builder, original.selector())?
                        .ok_or_else(|| freeze("call-source-missing"))?;
                    Ok(observation.is_expression_value().then_some((value, value)))
                }
            })?
    };
    let packet = claims.source_loop_effect_group_v2(product, observation.site())?;
    Ok((packet, value))
}

/// Validate the existing invocation and immutable product BEFORE opening a
/// narrower source scope. No module port, scope or child evaluator is rebuilt.
pub(super) fn input<'source>(
    port: &RawInvocationChildPortV1<'source, '_>,
    product: &Rc<Product>,
) -> Result<ResolvedOwnerLoweringInputV1<'source>, String> {
    let input = port
        .source_input
        .ok_or_else(|| freeze("source-input-missing"))?;
    let claims = port
        .ordinary_new_claim_ledger
        .as_ref()
        .ok_or_else(|| freeze("claim-ledger-missing"))?;
    let state = port
        .source_ledger.callable()
        .ok_or_else(|| freeze("state-missing"))?;
    if port.callable_loop_root_scope.is_none()
        || input.owner() != product.source.source.owner()
        || state.borrow().owner() != input.owner()
        || state
            .borrow()
            .ordinary_new_claim_ledger()
            .is_none_or(|actual| !Rc::ptr_eq(actual, claims))
        || port.active_source.as_ref().and_then(|source| source.site())
            != Some(product.source.source.site().node())
        || claims
            .retained_source_loop_recipe_v2(input.owner(), product.source.source.site())?
            .is_none_or(|original| !Rc::ptr_eq(original, product))
    {
        return Err(freeze("invocation-source-drift"));
    }
    Ok(input)
}

/// Reopen only a checked frame's original statement/expression. The source view
/// separately validates owner inventory and projects the exact syntax node.
fn context(
    port: &RawInvocationChildPortV1<'_, '_>,
    site: &SourceNodeSiteV1,
) -> Result<PreparedRawChildSourceV1, String> {
    let root = port
        .active_source
        .as_ref()
        .and_then(|source| source.root_lineage())
        .ok_or_else(|| freeze("root-lineage-missing"))?;
    Ok(PreparedRawChildSourceV1::Exact(
        RawInvocationSourceContextV1::Located {
            root: root.clone(),
            site: site.clone(),
            body_kind: None,
        },
    ))
}

pub(super) fn prepare_if_observer(
    builder: &MirBuilder, port: &mut RawInvocationChildPortV1<'_, '_>,
    product: &Rc<Product>, condition: usize,
) -> Result<Option<Box<dyn crate::mir::builder::if_form::IfFormPhysicalObserverV1>>, String> {
    input(port, product)?;
    let frame = product.schedule().frames().get(condition).ok_or_else(|| freeze("frame-index"))?;
    let source = context(port, frame.prefix().statement().node())?;
    port.with_prepared_child_source_v1(source, |port| port.if_state_observer_v1(builder, Some(Rc::clone(product))))
}

/// Lower a child source Loop through the SAME raw Loop entry as any other
/// Loop statement. Its own retained product, Phi session and completion own
/// the child; this parent only borrows the published After values.
pub(super) fn emit_child_loop(
    builder: &mut MirBuilder,
    port: &mut RawInvocationChildPortV1<'_, '_>,
    product: &Rc<Product>,
    site: &crate::mir::resolved_semantics::SourceStmtSiteV1,
) -> Result<(), String> {
    use crate::mir::builder::raw_loop_child_port::RawLoopChildEntryPortV1;
    let input = input(port, product)?;
    let original = input.source().exact_stmt(site).map_err(|error| format!("{error:?}"))?;
    if !matches!(original.node(), crate::ast::ASTNode::Loop { .. }) {
        return Err(freeze("child-loop-statement"));
    }
    let source = context(port, site.node())?;
    port.with_prepared_child_source_v1(source, |port| port.lower_loop(builder, original.node().clone()))?;
    Ok(())
}

pub(super) fn emit_binding(
    builder: &mut MirBuilder,
    port: &mut RawInvocationChildPortV1<'_, '_>,
    product: &Rc<Product>,
    index: usize,
) -> Result<ValueId, String> {
    let input = input(port, product)?;
    let scheduled = product
        .schedule()
        .frames()
        .get(index)
        .ok_or_else(|| freeze("frame-index"))?;
    let claims = port
        .ordinary_new_claim_ledger
        .clone()
        .ok_or_else(|| freeze("claim-ledger-missing"))?;
    let statement = scheduled.prefix().statement();
    let original = input
        .source()
        .exact_stmt(statement)
        .map_err(|error| format!("{error:?}"))?;
    match scheduled.prefix() {
        Prefix::InitializerExpression { frame, .. } => {
            let selected = claims
                .initializer_expression_frame_v1(input.owner(), statement.node())?
                .ok_or_else(|| freeze("initializer-source-missing"))?;
            if !Rc::ptr_eq(frame, &selected) {
                return Err(freeze("initializer-source-drift"));
            }
            claims.validate_initializer_expression_source_v1(frame)?;
            prepare_frame_call_unwinds_v2(port, product, frame.evaluation())?;
            let relation = frame
                .source()
                .root()
                .initializer()
                .ok_or_else(|| freeze("initializer-relation"))?;
            let crate::mir::resolved_semantics::SourceBindingSiteV1::Local {
                statement: declaration,
                ordinal,
            } = relation.declaration_site()
            else {
                return Err(freeze("initializer-declaration"));
            };
            if declaration != statement || relation.binding() != frame.binding() {
                return Err(freeze("initializer-declaration"));
            }
            let completed = port.with_source_loop_product_v2(Rc::clone(product), |port| {
                let source = context(port, statement.node())?;
                port.with_prepared_child_source_v1(source, |port| {
                    port.lower_source_local_v1(builder, original.node().clone())
                })
            })?;
            // The sole Local owner already installed state and consumed/published
            // its checked lease. Borrow its real ordinal, not a synthetic receipt.
            let receipt = completed
                .bindings()
                .iter()
                .find(|row| row.ordinal() == *ordinal)
                .ok_or_else(|| freeze("initializer-completed-ordinal"))?;
            if receipt.initializer() != receipt.local() {
                let (block, _) = receipt.copy().ok_or_else(|| freeze("initializer-completed-local"))?;
                let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?;
                builder.function_state.local_ssa_correspondence.record_pin_copy(
                    function, receipt.initializer(), receipt.local(), *block)?;
            }
            Ok(receipt.initializer())
        }
        Prefix::BindingRebind { frame, .. } => {
            let selected = claims
                .rebind_expression_frame_v1(input.owner(), statement.node())?
                .ok_or_else(|| freeze("rebind-source-missing"))?;
            if !Rc::ptr_eq(frame, &selected) {
                return Err(freeze("rebind-source-drift"));
            }
            claims.validate_rebind_expression_source_v1(frame)?;
            prepare_frame_call_unwinds_v2(port, product, frame.evaluation())?;
            // Rebind consumes this same Loop's lifecycle transition. Keep the
            // original product in scope just as for initializer descent.
            port.with_source_loop_product_v2(Rc::clone(product), |port| {
                let source = context(port, statement.node())?;
                port.with_prepared_child_source_v1(source, |port| {
                    let node = original.node();
                    let role = crate::mir::builder::raw_invocation_source_transport::binding_rebind_target_role_v1(node);
                    port.lower_callable_binding_rebind_v1(builder, node.clone(), role)
                })
            })
        }
        Prefix::PrintExpression { frame, .. } => {
            let selected = claims
                .print_expression_frame_v1(input.owner(), statement)?
                .ok_or_else(|| freeze("print-source-missing"))?;
            if !Rc::ptr_eq(frame, &selected) {
                return Err(freeze("print-source-drift"));
            }
            prepare_frame_call_unwinds_v2(port, product, frame.evaluation())?;
            // The straight-line Print writer emits the value and its ends.
            port.with_source_loop_product_v2(Rc::clone(product), |port| {
                let source = context(port, statement.node())?;
                port.with_prepared_child_source_v1(source, |port| {
                    crate::mir::builder::stmts::print_stmt::lower_raw_print_statement_with_port_v1(
                        builder, port, original.node().clone())
                })
            })
        }
        _ => Err(freeze("binding-frame-purpose")),
    }
}

pub(super) fn emit_map_store(
    builder: &mut MirBuilder, port: &mut RawInvocationChildPortV1<'_, '_>, product: &Rc<Product>,
    site: &crate::mir::resolved_semantics::SourceStmtSiteV1,
    store: &crate::mir::resolved_semantics::home_new_prefix::MapLocalStoreV1,
) -> Result<(), String> {
    let input = input(port, product)?;
    if store.call().owner() != input.owner() || store.call().site().node() != site.node() {
        return Err(freeze("map-store-source-drift"));
    }
    let claims = port.ordinary_new_claim_ledger.as_ref().ok_or_else(|| freeze("claim-ledger-missing"))?;
    let (original, map_site) = claims.map_local_store_at_v1(store.call())?
        .ok_or_else(|| freeze("map-store-source-missing"))?;
    if &original != store {
        return Err(freeze("map-store-source-drift"));
    }
    let state = port.source_ledger.callable().ok_or_else(|| freeze("state-missing"))?;
    crate::mir::builder::ordinary_new_admission::selected::map_local_store::emit(
        builder, &mut state.borrow_mut(), claims, store, &map_site,
    )
}

pub(super) fn emit_binding_effect(
    builder: &mut MirBuilder,
    port: &mut RawInvocationChildPortV1<'_, '_>,
    product: &Rc<Product>,
    source: &crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
) -> Result<(), String> {
    let input = input(port, product)?;
    let statement = source.root().statement();
    let original = input.source().exact_stmt(statement).map_err(|error| format!("{error:?}"))?;
    port.with_source_loop_product_v2(Rc::clone(product), |port| {
        let source = context(port, statement.node())?;
        port.with_prepared_child_source_v1(source, |port| {
            port.lower_source_local_v1(builder, original.node().clone()).map(drop)
        })
    })
}

pub(super) fn lower_condition(
    builder: &mut MirBuilder,
    port: &mut RawInvocationChildPortV1<'_, '_>,
    product: &Rc<Product>,
    index: usize,
) -> Result<crate::mir::builder::ordinary_new_admission::selected::bool_condition::LoweredBoolConditionV1, String> {
    let input = input(port, product)?;
    let scheduled = product
        .schedule()
        .frames()
        .get(index)
        .ok_or_else(|| freeze("frame-index"))?;
    let Prefix::BoolCondition { frame, .. } = scheduled.prefix() else {
        return Err(freeze("condition-frame-purpose"));
    };
    let claims = port
        .ordinary_new_claim_ledger
        .clone()
        .ok_or_else(|| freeze("claim-ledger-missing"))?;
    crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(&claims)
        .validate_source_loop_bool_frame_v2(product, index, frame)?;
    prepare_frame_call_unwinds_v2(port, product, frame.evaluation())?;
    let site = OwnedExprSiteV1::new(input.owner(), frame.source().nodes()[0].site().clone());
    let original = input
        .source()
        .expr_at(&site)
        .map_err(|error| format!("{error:?}"))?;
    let source = context(port, site.site().node())?;
    port.with_source_loop_product_v2(Rc::clone(product), |port| {
        port.with_prepared_child_source_v1(source, |port| {
            port.lower_checked_bool_condition_v1(builder, Rc::clone(frame), original.node().clone())
        })
    })
}

pub(super) fn emit_condition(
    builder: &mut MirBuilder,
    port: &mut RawInvocationChildPortV1<'_, '_>,
    product: &Rc<Product>,
    index: usize,
    targets: (BasicBlockId, BasicBlockId),
) -> Result<Rc<ConditionMaterializationV1>, String> {
    if targets.0 == targets.1 {
        return Err(freeze("condition-targets"));
    }
    let mut lowered = lower_condition(builder, port, product, index)?;
    let capture = ConditionMaterializationCaptureV1::begin(builder, lowered.value())?;
    let mut value = crate::mir::builder::ssa::local::try_cond(builder, lowered.value())?;
    crate::mir::builder::ssa::local::finalize_branch_cond(builder, &mut value)?;
    let from = builder
        .function_state
        .current_block
        .ok_or_else(|| freeze("condition-block"))?;
    let materialization = capture.finish(builder, from, value)?;
    let function = builder
        .function_state
        .current_function
        .as_ref()
        .ok_or_else(|| freeze("function-missing"))?;
    lowered.prepare_source_loop_branch_v2(
        function,
        Rc::clone(product),
        index,
        Rc::clone(&materialization),
        targets,
    )?;
    let empty = crate::mir::EdgeArgs {
        layout: crate::mir::edge_args::JumpArgsLayout::CarriersOnly,
        values: Vec::new(),
    };
    crate::mir::builder::emission::branch::emit_conditional(
        builder, from, value, targets, (Some(empty.clone()), Some(empty)),
    )?;
    let function = builder
        .function_state
        .current_function
        .as_ref()
        .ok_or_else(|| freeze("function-missing"))?;
    let branch = function
        .blocks
        .get(&from)
        .and_then(|body| body.terminator.clone())
        .ok_or_else(|| freeze("condition-branch-missing"))?;
    lowered.seal_source_loop_branch_v2(function, &materialization, (from, branch))?;
    Ok(materialization)
}

fn freeze(reason: &str) -> String {
    format!("[freeze:contract][source-loop/frame-writer/{reason}]")
}
