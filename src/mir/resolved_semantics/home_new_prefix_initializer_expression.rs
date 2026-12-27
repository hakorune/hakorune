//! Real Local initializer qualification and Normal-only Text installation.
use super::*;
use crate::mir::resolved_value_profile::expression_plan::{
    local_expression_source_plan_v1, ExpressionNodeSourceV1, ExpressionSourcePlanV1,
};

/// The Local statement's one preparation of an initializer's right-hand side:
/// the expression source plan of that exact initializer, with its call
/// actuals already staged in source postorder (or its direct arguments when
/// the plan has no postorder). The whole-expression lane reads it and
/// neither rebuilds the plan nor stages again.
pub(super) fn prepare_initializer_v1<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    initializer: &super::super::ResolvedInitializerRelationV1,
    root: &OwnedExprSiteV1,
    locals: &PrefixLocalFlow<'_>,
    prefix_known: bool,
    homes: &[LiveHomeV1],
    local_calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut BTreeSet<OwnedExprSiteV1>,
    scalar_source: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    port: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<Option<std::rc::Rc<ExpressionSourcePlanV1>>, E> {
    let whole = input.forest().callable_source_ledger(input.owner()).ok()
        .and_then(|ledger| local_expression_source_plan_v1(&ledger, input.body_shape(), initializer).ok());
    let staged_whole = match &whole {
        Some(plan) => local_call_flow::stage_expression_actuals_v1(
            input, statement, plan, locals, prefix_known, homes, local_calls, path_calls,
            scalar_source, port,
        )?,
        None => false,
    };
    if !staged_whole {
        local_call_flow::stage_argument_expressions(
            input, statement, root, locals, prefix_known, homes, local_calls, path_calls,
            scalar_source, port,
        )?;
    }
    Ok(whole)
}

pub(super) fn observe<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    initializer: &super::super::ResolvedInitializerRelationV1,
    whole: Option<&std::rc::Rc<ExpressionSourcePlanV1>>,
    locals: &mut PrefixLocalFlow<'_>,
    homes: &mut HomesV1,
    prefix_known: bool,
    unavailable: &mut Option<HomePrefixUnavailableV1>,
    local_calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut BTreeSet<OwnedExprSiteV1>,
    scalar_source: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    port: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
    checked_add_operand: &mut impl FnMut(&OwnedExprSiteV1, &OwnedExprSiteV1) -> Result<bool, E>,
) -> Result<bool, E> {
    let debug = crate::config::env::builder_debug_enabled();
    if !prefix_known {
        if debug {
            eprintln!(
                "[initializer-expression] statement={:?} prefix unavailable",
                statement.site()
            );
        }
        return declined(statement.site(), 1);
    }
    let Some(site) = initializer.initializer_site() else {
        return declined(statement.site(), 2);
    };
    if initializer.binding().owner() != input.owner()
        || !matches!(initializer.declaration_site(), SourceBindingSiteV1::Local { statement: original, .. } if original == statement.site())
    {
        return declined(statement.site(), 3);
    }
    if matches!(
        input.core().expression_source().literal(site),
        Some(ResolvedLiteralSourceV1::String(_))
    ) {
        locals.install_static_text(initializer.binding(), site.clone());
        return Ok(true);
    }
    if let Some(read) = locals.static_text_reference(site) {
        locals.install_static_text(initializer.binding(), read.definition().clone());
        return Ok(true);
    }
    if let Some((_, root, acquisition)) = locals.text_reference(site) {
        locals.install_text_alias(initializer.binding(), root, acquisition);
        return Ok(true);
    }
    let owned = OwnedExprSiteV1::new(input.owner(), site.clone());
    // Ordinary expression descent emits the checked comparison from its source
    // proof. A selected Loop initializer still needs its complete frame.
    if !locals.in_source_loop_v1() && locals.has_comparison_prefix(&owned) {
        locals.install_scalar_call_result(initializer.binding(), SourceScalarKind::Bool);
        return Ok(true);
    }
    let Some(source) = whole.cloned() else {
        return declined(statement.site(), 5);
    };
    let copy_requested = source.contains_copy_v1();
    // A `not` over literals and locals is this frame's own value. A member
    // read or a Call under it keeps the road it had on its own.
    let unary_root = source.not_operand_node_v1(0).is_some()
        && source.nodes().iter().all(|node| matches!(node.source(),
            ExpressionNodeSourceV1::Unary(_) | ExpressionNodeSourceV1::Binary(_)
                | ExpressionNodeSourceV1::Literal(_) | ExpressionNodeSourceV1::Reference(_)));
    let root_reference = matches!(
        source.nodes()[0].source(),
        ExpressionNodeSourceV1::Reference(_)
    );
    // An arithmetic root is settled once by the whole-expression evaluation,
    // inside or outside a source Loop and whether or not a later read asks
    // for its frame.
    let arithmetic_requested = source.nodes()[0].binary().is_some_and(|binary|
        super::scalar_expression::is_arithmetic_operator_v1(binary.operator()));
    // R16: any comparison root (the comparison table, not a list of operators).
    let root_compare = source.nodes()[0].binary().is_some_and(|binary| crate::mir::resolved_value_profile::expression_class::comparison_operator_family_v1(binary.operator()).is_some());
    // Every Local of a selected source Loop body needs its complete
    // evaluation frame, including a scalar literal or a plain read.
    let loop_scalar_requested = locals.in_source_loop_v1() && (root_reference || matches!(source.nodes()[0].source(),
        ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::Integer(_) | ResolvedLiteralSourceV1::Bool(_))));
    // A negative Float literal is one constant of this frame; the ordinary
    // lowering would compute it with a Float negation.
    let float_literal = input.core().expression_source().negative_float_immediate(site).is_some();
    if !copy_requested && !arithmetic_requested && !float_literal
        && !loop_scalar_requested
        && !root_reference
        && !root_compare
        && !unary_root
        && !matches!(
            source.nodes()[0].source(),
            ExpressionNodeSourceV1::MethodCall
        )
    {
        return declined(statement.site(), 6);
    }
    let branch_text_ended = locals.has_preceding_branch_text_end_v1(statement.site());
    let field_seeds = field_read::text_field_seeds_v1(input, &source, locals, scalar_source);
    let Some(prepared) = super::expression_plan::prepare_expression_calls_v1(
        &source,
        super::expression_plan::ExpressionLeafProfileV1::LocalInitializer,
        &field_seeds,
        homes,
        &mut |call_site| {
            let checked_local_text_inputs = branch_text_ended
                && call_site == &owned
                && input.core().method_call_source_v1(call_site.site()).is_some_and(|call| {
                    !call.arguments().is_empty()
                        && call.arguments().iter().all(|argument| {
                            locals.static_text_reference(argument.site()).is_some()
                                || locals.text_reference(argument.site()).is_some()
                        })
                });
            local_call_flow::issue_source_expression_call_v1(
                input,
                &source,
                call_site,
                homes,
                locals.local_aggregate_read_source_v1(&source, call_site, homes),
                &mut |binding| locals.field_alias_call_path(binding),
                &mut |site, request| {
                    let request = match request {
                        BorrowedCallActualRequestV1::SourceResultArguments { expression, receiver_acquisition, .. } =>
                            BorrowedCallActualRequestV1::SourceResultArguments {
                                expression,
                                checked_local_text_inputs,
                                receiver_acquisition,
                            },
                        other => other,
                    };
                    port(site, request)
                },
            )
        },
    )?
    else {
        if debug {
            eprintln!("[initializer-expression] statement={:?} site={site:?} call preparation unavailable", statement.site());
        }
        return selected_unproved(statement.site(), arithmetic_requested, unavailable, 7);
    };
    let text_destination = super::expression_plan::declares_text_v1(initializer);
    let mut reads = Vec::new();
    let mut dynamic_reads = Vec::new();
    let mut checked_add_reads = Vec::new();
    for (index, node) in source.nodes().iter().enumerate() {
        if !prepared.is_active_reference(index) {
            continue;
        }
        let Some((binding, root)) =
            super::argument_expression::entry_formal_reference(input, locals, node.site())
        else {
            continue;
        };
        let prefer_tagged = text_destination && index == 0
            || super::argument_expression::scalar_dynamic_demand_v1(
                input, locals, local_calls, node.site(), true,
            );
        if !prefer_tagged {
            if let Some(BorrowedCallArgumentsV1::FiniteEntryRead(read)) = port(
                &owned,
                BorrowedCallActualRequestV1::FiniteEntryRead {
                    input,
                    plan: &source,
                    read: node.site(),
                    binding,
                    root,
                },
            )? {
                reads.push(read);
                continue;
            }
        }
        if let Some(BorrowedCallArgumentsV1::DynamicEntryRead(read)) = port(
            &owned,
            BorrowedCallActualRequestV1::DynamicEntryRead {
                input,
                plan: &source,
                read: node.site(),
                binding,
                root, integer_order: None,
            },
        )? {
            // The package already answers whether this formal read may be
            // an integer for its parent Add; the Entry read is lent to that
            // use only, and every other read stays Dynamic.
            let parent = source.nodes().iter().find(|parent| parent.binary().is_some_and(|binary|
                binary.operator() == super::super::ResolvedBinaryOperatorV1::Add
                    && (binary.lhs() == node.site() || binary.rhs() == node.site())));
            if let Some(parent) = parent {
                let binary = OwnedExprSiteV1::new(input.owner(), parent.site().clone());
                if checked_add_operand(&OwnedExprSiteV1::new(input.owner(), node.site().clone()), &binary)? {
                    checked_add_reads.push((read, binary));
                    continue;
                }
            }
            dynamic_reads.push(read);
        }
    }
    let mut local_text = LocalExpressionTextReadsV1::default();
    local_text.collect(locals, &source, homes, None);
    let signed_entry = root_reference
        && reads
            .iter()
            .any(|read| read.requirement().node() == 0 && read.signed_only());
    let signed_root_sum = if root_reference
        && !signed_entry
        && scalar_source.requires_initializer_use_frame(&owned)?
    {
        locals
            .current_scalar_read_v1(site, local_calls)
            .and_then(|read| scalar_source.scalar_read_sum(&read))
            .filter(|sum| sum.signed_only())
    } else {
        None
    };
    let lexical_carrier = |site: &SourceExprSiteV1| locals.current_dynamic_argument_read_v1(site, homes)
        .filter(CheckedExpressionReferenceV1::is_lexical_dynamic_carrier_v1);
    let root_carrier = root_reference.then(|| lexical_carrier(site)).flatten();
    let direct_reads = (!locals.in_source_loop_v1())
        .then(|| direct_comparison_reads_v1(&source, |read| locals.direct_local_read_v1(input.owner(), read, homes)))
        .flatten()
        .unwrap_or_default();
    if !prepared.has_core()
        && !prepared.has_owned_text_call()
        && !prepared.has_static_i64_call()
        && !prepared.has_dynamic_invocation_call()
        && root_carrier.is_none()
        && !root_compare
        && !signed_entry
        && !(text_destination && dynamic_reads.iter().any(|read| read.requirement().node() == 0))
        && signed_root_sum.is_none()
        && !arithmetic_requested
        && !loop_scalar_requested && !copy_requested && !unary_root
        && !float_literal
    {
        if debug {
            eprintln!("[initializer-expression] statement={:?} site={site:?} no admissible call or root", statement.site());
        }
        return declined(statement.site(), 8);
    }
    let mut installation = None;
    let plan = super::expression_plan::qualify_initializer_expression_v1(
        prepared,
        &reads,
        &dynamic_reads,
        &checked_add_reads,
        &mut |read| {
            if let Some(direct) = direct_reads.iter().find(|direct| direct.site == *read) {
                Some(CheckedExpressionReferenceV1::Direct(direct.clone()))
            } else if read == site {
                root_carrier.clone()
            } else {
                lexical_carrier(read)
            }
        },
        signed_root_sum,
        loop_scalar_requested,
        &mut |site| super::argument_expression::entry_formal_reference(input, locals, site),
        &mut |site, binding, root| locals.entry_null_exclusion(site, binding, root),
        &local_text,
        &mut |site| locals.current_scalar_read_v1(site, local_calls),
        &mut |site| field_read::expression_field_read_request(input, &source, site, locals),
        &mut |plan| {
            let mut candidate = locals.expression_installation();
            if !candidate.approve(plan) {
                return false;
            }
            installation = Some(candidate);
            true
        },
        &mut |requests, demand| Ok(scalar_source.local_field_read(requests, demand)?.is_some()),
    )?;
    if plan.is_none() && debug {
        eprintln!("[initializer-expression] statement={:?} site={site:?} qualification unavailable reads={}", statement.site(), reads.len());
    }
    let Some(plan) = plan else {
        return selected_unproved(statement.site(), arithmetic_requested, unavailable, 10);
    };
    let frame = std::rc::Rc::clone(plan.initializer_frame().expect("Local initializer purpose"));
    // Decide the result destination before anything is recorded. Every
    // qualified initializer frame is Bool, I64, an owned or aliased Dynamic
    // result, or a Text residence (`initializer_plan_v1`), so gate 9 records
    // nothing even if a new frame kind ever reached it.
    let destination = if frame.is_bool() {
        InitializerDestinationKindV1::Bool
    } else if frame.is_i64() {
        InitializerDestinationKindV1::Integer
    } else if frame.owns_dynamic_result_v1() {
        InitializerDestinationKindV1::DynamicResult
    } else if frame.is_dynamic_alias() {
        InitializerDestinationKindV1::DynamicAlias
    } else if frame.is_text_residence() {
        InitializerDestinationKindV1::TextResidence
    } else if float_literal {
        InitializerDestinationKindV1::Float
    } else {
        return declined(statement.site(), 9);
    };
    // The End is checked before the plan and its calls are recorded: a
    // refused End closes this statement with no partial record.
    if let Err(issue) = locals.validate_expression_end_v1(frame.evaluation(), homes) {
        unavailable.get_or_insert(issue);
        return Ok(true);
    }
    let calls = frame.evaluation().calls();
    installation
        .expect("approved initializer installation")
        .commit();
    path_calls.extend(calls.iter().map(|call| call.site().clone()));
    local_calls.extend_from_slice(calls);
    locals.apply_expression_end_v1(frame.evaluation(), homes);
    if debug {
        eprintln!("[initializer-expression] statement={:?} installed i64={} dynamic_result={} dynamic_alias={} text={}",
            statement.site(), frame.is_i64(), frame.owns_dynamic_result_v1(), frame.is_dynamic_alias(), frame.is_text_residence());
    }
    match destination {
        InitializerDestinationKindV1::Float => locals.install_float_literal(frame.binding()),
        InitializerDestinationKindV1::Bool => {
            locals.install_scalar_call_result(frame.binding(), SourceScalarKind::Bool)
        }
        InitializerDestinationKindV1::Integer => {
            locals.install_scalar_call_result(frame.binding(), SourceScalarKind::Integer)
        }
        InitializerDestinationKindV1::DynamicResult => {
            locals.acquire_dynamic_result(homes, frame.binding(), std::rc::Rc::clone(&frame))
        }
        InitializerDestinationKindV1::DynamicAlias => {
            locals.install_dynamic_invocation_result(frame.binding(), std::rc::Rc::clone(&frame))
        }
        InitializerDestinationKindV1::TextResidence => locals.acquire_text_initializer(homes, frame),
    }
    Ok(true)
}

/// The direct Local reads a root comparison lends, only as a whole pair: two
/// live Homes (`==`, `!=`), or a live Home or the stored null against the
/// original null literal (`==`). Any other operand lends none.
fn direct_comparison_reads_v1(
    source: &crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    mut read: impl FnMut(&SourceExprSiteV1) -> Option<crate::mir::resolved_semantics::home_new_prefix::DirectLocalReadV1>,
) -> Option<Vec<crate::mir::resolved_semantics::home_new_prefix::DirectLocalReadV1>> {
    use crate::mir::resolved_semantics::ResolvedBinaryOperatorV1 as Op;
    let binary = source.nodes().first()?.binary()?;
    let null = |site| source.nodes().iter().any(|node| node.site() == site
        && matches!(node.source(), ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::Null)));
    let (lhs, rhs) = (binary.lhs(), binary.rhs());
    match binary.operator() {
        Op::Equal | Op::NotEqual if !null(lhs) && !null(rhs) => {
            let pair = vec![read(lhs)?, read(rhs)?];
            pair.iter().all(|read| read.acquisition.is_some()).then_some(pair)
        }
        Op::Equal if null(rhs) && !null(lhs) => Some(vec![read(lhs)?]),
        Op::Equal if null(lhs) && !null(rhs) => Some(vec![read(rhs)?]),
        _ => None,
    }
}

/// Where a qualified initializer frame installs its result.
enum InitializerDestinationKindV1 {
    /// A Float literal: carried and displayed, with no obligation.
    Float,
    Bool,
    Integer,
    DynamicResult,
    DynamicAlias,
    TextResidence,
}

/// A selected arithmetic root this evaluation could not prove closes with its
/// original statement site as the reason; no older lane judges it again. Any
/// other initializer is left to the later lanes.
fn selected_unproved<E>(
    statement: &SourceStmtSiteV1,
    selected: bool,
    unavailable: &mut Option<HomePrefixUnavailableV1>,
    gate: u32,
) -> Result<bool, E> {
    if !selected {
        return declined(statement, gate);
    }
    unavailable.get_or_insert_with(|| HomePrefixUnavailableV1::PrefixNotCovered(statement.clone()));
    Ok(true)
}

/// Default-off: which gate left this Local initializer to the later lanes.
fn declined<E>(statement: &SourceStmtSiteV1, gate: u32) -> Result<bool, E> {
    if crate::config::env::builder_debug_enabled() {
        eprintln!("[initializer-expression] statement={statement:?} declined gate={gate}");
    }
    Ok(false)
}

#[cfg(test)]
pub(crate) fn observe_for_test<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    parameters: Vec<(
        u32,
        BindingRefV1,
        crate::mir::callable_parameter_contract::CallableParameterContractKindV1,
    )>,
    prefix_known: bool,
    invalid: Option<BindingRefV1>,
    fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    port: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<(Vec<HomeExpressionPlanV1>, Vec<LiveHomeV1>), E> {
    let mut locals = PrefixLocalFlow::new(input);
    assert!(locals.install_parameters(parameters));
    if let Some(binding) = invalid {
        locals.install_uninitialized(binding);
    }
    let mut homes = HomesV1::entry(Vec::new());
    let mut calls = Vec::new();
    let mut path = BTreeSet::new();
    let mut known = prefix_known;
    let body = input.source().root_body().unwrap();
    for index in 0..body.statements().len() {
        let statement = input.source().body_stmt(&body, index).unwrap();
        if !matches!(statement.node(), ASTNode::Local { .. }) {
            continue;
        }
        let initializer = input.core().expression_source().initializers()
            .find(|row| matches!(row.declaration_site(), SourceBindingSiteV1::Local { statement: site, ordinal: 0 } if site == statement.site())).unwrap();
        let root = OwnedExprSiteV1::new(
            input.owner(),
            initializer.initializer_site().unwrap().clone(),
        );
        let whole = prepare_initializer_v1(
            input, &statement, initializer, &root, &locals, known, &homes, &mut calls, &mut path,
            fields, port,
        )?;
        if !observe(
            input,
            &statement,
            initializer,
            whole.as_ref(),
            &mut locals,
            &mut homes,
            known,
            &mut None,
            &mut calls,
            &mut path,
            fields,
            port,
            &mut |_, _| Ok(false),
        )? {
            // Same generic alias/scalar installation used by the production
            // Local walker after the Text purpose declines this initializer.
            if known {
                if let Some(value) = locals.observe(initializer.initializer_site().unwrap()) {
                    locals.install_observed(initializer.binding(), value);
                } else {
                    known = false;
                }
            }
        }
    }
    Ok((locals.expression_plans(), homes.to_vec()))
}
