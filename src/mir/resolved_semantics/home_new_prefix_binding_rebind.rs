//! Plain checked rebind; RHS reads the old state before the destination transition.
use super::*;
use crate::mir::resolved_value_profile::expression_plan::assignment_expression_source_plan_v1;
use std::rc::Rc;
use super::expression_plan::BindingRebindModeV1 as Mode;
use crate::mir::resolved_value_profile::{
    expression_class::ExpressionValueClassV1 as Class,
    expression_projection::ExpressionLeafClassV1 as Leaf,
};

pub(super) fn observe<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    locals: &mut PrefixLocalFlow<'_>,
    homes: &mut HomesV1,
    maps: &mut [MapHomeObservation],
    known: bool,
    unavailable: &mut Option<HomePrefixUnavailableV1>,
    calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut BTreeSet<OwnedExprSiteV1>,
    fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    staged: &mut BTreeSet<OwnedExprSiteV1>,
    actuals: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
    refusal: &mut Option<&'static str>,
) -> Result<bool, E> {
    if !known || !matches!(statement.node(), ASTNode::Assignment { .. }) {
        return Ok(false);
    }
    let Some(shape) = input.body_shape() else {
        return Ok(false);
    };
    let mut assignments = shape
        .assignment_sources()
        .iter()
        .filter(|row| row.statement_site() == statement.site());
    let Some(assignment) = assignments.next() else {
        return Ok(false);
    };
    if assignments.next().is_some() {
        return Ok(false);
    }
    let Some(super::super::ResolvedAssignmentTargetV1::BindingRebind(target)) =
        input.core().assignment_target(assignment.target_site())
    else {
        return Ok(false);
    };
    let destination = locals.declared_read_rebind_v1(*target, assignment.value_site(), homes)
        .map(|read| (BindingRebindDestinationV1::new(input, *target, Mode::DeclaredRead(read), None), Class::BoxReference))
        .or_else(|| locals.rebind_destination_v1(*target, homes));
    if destination.is_none() && input.counted_direct_object().is_none()
        && !locals.is_map_local(*target) && !locals.is_named_array_holder(*target) {
        return Ok(false);
    }
    let Ok(ledger) = input.forest().callable_source_ledger(input.owner()) else {
        return Ok(false);
    };
    let Ok(source) = assignment_expression_source_plan_v1(&ledger, shape, assignment) else {
        return Ok(false);
    };
    let owned = OwnedExprSiteV1::new(input.owner(), assignment.value_site().clone());
    if let Some(installed) = locals.install_counted_rebind(Rc::clone(&source), *target, owned.clone(), homes, maps) {
        if !installed {
            unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
        }
        return Ok(true);
    }
    let Some((mut destination, current_class)) = destination else { return Ok(false); };
    if let Some(retirement) = &locals.tail_text_retirement {
        if current_class == Class::String && destination.is_local_without_text()
            && &retirement.assignment == statement.site() && retirement.target == *target
        {
            destination.retire_scope_text(retirement.prior.clone());
        }
    }
    // A Call below an operation of the right-hand side is not a direct argument
    // of the root Call; stage every Call in source order.
    let staged_whole = source.has_call_below_operation_v1()
        && local_call_flow::stage_expression_actuals_v1(
            input, statement, &source, locals, known, homes, calls, path_calls, fields, staged, actuals,
        )?;
    if !staged_whole {
        local_call_flow::stage_argument_expressions(
            input, statement, &owned, locals, known, homes, calls, path_calls, fields, staged, actuals,
        )?;
    }
    let Some(prepared) = expression_plan::prepare_expression_calls_v1(
        &source,
        expression_plan::ExpressionLeafProfileV1::BindingRebind,
        &BTreeMap::new(),
        homes,
        &mut |site| {
            local_call_flow::issue_source_expression_call_v1(
                input,
                &source,
                site,
                homes,
                locals.local_aggregate_read_source_v1(&source, site, homes),
                &mut |binding| locals.field_alias_call_path(binding),
                actuals,
            )
        },
    )?
    else {
        *refusal = Some("rebind-call-preparation-unavailable");
        return Ok(false);
    };
    let mut installation = None;
    let mut end_issue = None;
    let plan = qualify_binding_rebind_expression_with_loop_dynamic_v1(
        input,
        prepared,
        (destination, current_class),
        locals.scalar_can_rebind_dynamic_v1(*target),
        &mut |site| locals.static_text_reference(site),
        &mut |site| locals.text_reference(site),
        &mut |site| locals.loop_text_reference_v1(site, homes),
        &mut |site| {
            use CheckedExpressionReferenceV1 as Reference;
            locals.dynamic_invocation_result_reference_v1(site).map(Reference::DynamicInvocationResult)
                .or_else(|| locals.loop_dynamic_reference_v1(site).map(Reference::LoopDynamic))
                .or_else(|| locals.float_local_read_v1(site).map(Reference::FloatLocal))
                .or_else(|| locals.direct_local_read_v1(input.owner(), site, homes)
                    .filter(|read| read.acquisition.is_none()).map(Reference::Direct))
        },
        &mut |site| {
            locals.current_scalar_read_v1(site, calls)
        },
        &mut |site| field_read::expression_field_read_request(input, &source, site, locals),
        &mut |plan| {
            let evaluation = plan.rebind_frame().expect("rebind purpose").evaluation();
            if let Err(issue) = locals.validate_expression_end_v1(evaluation, homes) {
                end_issue = Some(issue);
                return false;
            }
            let mut pending = locals.expression_installation();
            if !pending.approve(plan) {
                return false;
            }
            installation = Some(pending);
            true
        },
        &mut |requests, demand| Ok(fields.local_field_read(requests, demand)?.is_some()),
        refusal,
    )?;
    if let Some(issue) = end_issue {
        unavailable.get_or_insert(issue);
        return Ok(true);
    }
    let Some(plan) = plan else { return Ok(false); };
    let frame = plan.rebind_frame().expect("rebind purpose");
    installation
        .take()
        .expect("approved rebind installation")
        .commit();
    drop(installation);
    path_calls.extend(
        frame
            .evaluation()
            .calls()
            .iter()
            .map(|call| call.site().clone()),
    );
    calls.extend_from_slice(frame.evaluation().calls());
    locals.apply_expression_end_v1(frame.evaluation(), homes);
    if let Some(read) = frame.declared_read_v1() {
        if !locals.install_declared_read_alias_v1(*target, read.read().site()) { return Ok(false); }
    } else if frame.evaluation().is_text_constant_v1() {
        if frame.previous_text_home_v1().is_some() {
            locals.release_replaced_home_v1(homes, *target);
        }
        locals.install_static_text(*target, assignment.value_site().clone());
    } else if frame.is_text_residence() {
        locals.rebind_text(homes, frame);
    } else if frame.is_lexical_dynamic_rebind_v1() {
        if !locals.rebind_dynamic_v1(homes, frame) {
            unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
        }
    } else if frame.owned_dynamic_loop_carrier_v2().is_some() {
        if !homes.commit_dynamic_rebind_v1(frame, None) {
            unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
        }
    } else if !frame.is_dynamic_loop_carrier_v1() {
        if frame.ends_displaced_home_v1() {
            locals.release_replaced_home_v1(homes, *target);
        }
        match frame.evaluation().root_class() {
            Leaf::Value(Class::I64) => locals.install_scalar_call_result(*target, SourceScalarKind::Integer),
            Leaf::Value(Class::Bool) => locals.install_scalar_call_result(*target, SourceScalarKind::Bool),
            Leaf::Value(Class::F64) => locals.install_float_literal(*target),
            Leaf::Value(Class::Null) => locals.install_observed(*target, OrdinaryObservation::Null),
            _ => unreachable!("checked local rebind result"),
        }
    }
    Ok(true)
}
