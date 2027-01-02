//! Install one whole Print from the original pre-statement Home/actual basis.
use super::*;

pub(super) fn observe<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    locals: &mut PrefixLocalFlow<'_>,
    homes: &mut HomesV1,
    prefix_known: bool,
    unavailable: &mut Option<HomePrefixUnavailableV1>,
    local_calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut BTreeSet<OwnedExprSiteV1>,
    fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    staged: &mut BTreeSet<OwnedExprSiteV1>,
    actuals: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<Result<bool, &'static str>, E> {
    let mut planned = (|| {
        if !prefix_known {
            return Err(1);
        }
        let Some(shape) = input.body_shape() else {
            return Err(2);
        };
        // The statement's source is read the same way for any resolved owner.
        let Some(source_reads) = crate::mir::resolved_semantics::OwnerSourceReadsV1::from_forest(input.forest(), input.owner()) else {
            return Err(3);
        };
        let Ok(Some(source)) =
            crate::mir::resolved_value_profile::expression_plan::statement_expression_source_plan_v1(
                &source_reads,
                shape,
                statement.site(),
            )
        else {
            return Err(4);
        };
        Ok(source)
    })();
    if let Ok(source) = &planned {
        if !local_call_flow::stage_expression_actuals_v1(
            input, statement, source, locals, prefix_known, homes, local_calls,
            path_calls, fields, staged, actuals,
        )? {
            planned = Err(5);
        }
    }
    // Only edges outside the qualified plan receive the passive observation.
    super::branch::stage_unobserved_statement_actuals(
        input, statement, locals, prefix_known, homes, staged, actuals,
    )?;
    let source = match planned {
        Ok(source) => source,
        Err(gate) => return print_declined(statement.site(), gate).map(Ok),
    };
    let value = source.value_node_v1(0);
    let mut installation = None;
    let mut end_issue = None;
    let field_seeds = super::field_read::text_field_seeds_v1(input, &source, locals, fields);
    let plan = qualify_print_expression_v1(
        std::rc::Rc::clone(&source),
        homes,
        &mut |site| locals.static_text_reference(site),
        &mut |site| locals.text_reference(site),
        &mut |site| locals.loop_text_reference_v1(site, homes),
        &mut |site| locals.current_scalar_read_v1(site, local_calls),
        &mut |site| {
            use super::CheckedExpressionReferenceV1 as Reference;
            locals.dynamic_invocation_result_reference_v1(site)
                .map(Reference::DynamicInvocationResult)
                .or_else(|| locals.loop_dynamic_reference_v1(site).map(Reference::LoopDynamic))
                // `print(n)` of a Local that holds the stored null.
                .or_else(|| (source.nodes()[value].site() == site).then(|| locals.direct_local_read_v1(input.owner(), site, homes))
                    .flatten().filter(|read| read.acquisition.is_none()).map(Reference::Direct))
                .or_else(|| locals.compared_direct_read_v1(input.owner(), &source, site, homes).map(Reference::Direct))
                .or_else(|| locals.float_local_read_v1(site).map(Reference::FloatLocal))
        },
        &mut |site| super::field_read::expression_field_read_request(input, &source, site, locals),
        &field_seeds,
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
        &mut |plan| {
            let evaluation = plan.print_frame().expect("Print qualifier retains its frame").evaluation();
            if let Err(issue) = locals.validate_expression_end_v1(evaluation, homes) {
                end_issue = Some(issue);
                return false;
            }
            let mut candidate = locals.expression_installation();
            if !candidate.approve(plan) {
                return false;
            }
            installation = Some(candidate);
            true
        },
        &mut |requests, demand| Ok(fields.local_field_read(requests, demand)?.is_some()),
    )?;
    if let Some(issue) = end_issue {
        unavailable.get_or_insert(issue);
        return Ok(Ok(true));
    }
    let plan = match plan {
        Ok(Some(plan)) => plan,
        Ok(None) => return print_declined(statement.site(), 99).map(Ok),
        Err(reason) => return Ok(Err(reason)),
    };
    // The last atomic field batch succeeded. Publication of the exact approved
    // immutable frame and its original call observations cannot reject now.
    let calls = plan
        .print_frame()
        .expect("Print qualifier retains its frame")
        .calls();
    installation.expect("approved Print installation").commit();
    path_calls.extend(calls.iter().map(|call| call.site().clone()));
    local_calls.extend_from_slice(calls);
    locals.apply_expression_end_v1(plan.print_frame().expect("Print qualifier retains its frame").evaluation(), homes);
    Ok(Ok(true))
}

/// Default-off: which gate left this statement expression uncovered.
fn print_declined<E>(statement: &SourceStmtSiteV1, gate: u32) -> Result<bool, E> {
    if crate::config::env::builder_debug_enabled() {
        eprintln!("[print-expression] statement={statement:?} declined gate={gate}");
    }
    Ok(false)
}
