//! Prepare one checked value evaluation independently of its destination.
use super::*;

pub(in crate::mir::resolved_semantics::home_new_prefix) fn prepare_value_evaluation_v1<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: std::rc::Rc<
        crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    >,
    expected: crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1,
    // An Array element may be a Bool or a missing value, as a printed one may.
    element: bool,
    purpose_site: &OwnedExprSiteV1,
    locals: &PrefixLocalFlow<'_>,
    homes: &[crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1],
    calls: &[crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1],
    actuals: &mut impl FnMut(
        &OwnedExprSiteV1,
        crate::mir::resolved_semantics::home_new_prefix::BorrowedCallActualRequestV1<'_>,
    ) -> Result<
        Option<crate::mir::resolved_semantics::home_new_prefix::BorrowedCallArgumentsV1>,
        E,
    >,
    field_text_source: Option<
        &crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1,
    >,
    field_seeds: &std::collections::BTreeMap<
        usize,
        crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1,
    >,
    root_core: Option<crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1>,
    materialized_return: Option<crate::mir::normal_callable_semantic_package::DynamicEntryReadV1>,
    field_request: &mut impl FnMut(
        &SourceExprSiteV1,
    ) -> Option<super::super::super::LocalFieldReadRequestV1>,
) -> Result<
    Result<
        (
            std::rc::Rc<
                crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
            >,
            Vec<super::super::super::LocalFieldReadRequestV1>,
        ),
        &'static str,
    >,
    E,
> {
    use crate::mir::resolved_semantics::home_new_prefix::expression_plan::ExpressionLeafProfileV1;
    use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1;
    use crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1;
    // The Dynamic source value must survive to the checked destination.
    let checked_dynamic = expected == ExpressionValueClassV1::Dynamic;
    // The declaration's plan carries this exit's Text literal in its result.
    let text_exit = matches!(source.root(),
        crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Statement { statement, .. }
            if input.planned_carrier_return_v1(statement)
                == Some(crate::mir::callable_result_representation::NormalReturnValueV1::TextLiteral));
    let profile = if checked_dynamic && !text_exit {
        ExpressionLeafProfileV1::CheckedScalarDestination
    } else {
        ExpressionLeafProfileV1::Print
    };
    let mut root_core = root_core;
    let Some(prepared) = crate::mir::resolved_semantics::home_new_prefix::expression_plan::prepare_expression_calls_v1(
        &source,
        profile,
        field_seeds,
        homes,
        &mut |site| {
            if site == purpose_site {
                if let Some(core) = root_core.take() {
                    return Ok(Some(crate::mir::resolved_semantics::home_new_prefix::ExpressionCallSourceV1::Core(core)));
                }
            }
            super::super::super::local_call_flow::issue_source_expression_call_v1(
                input, &source, site, homes,
                locals.local_aggregate_read_source_v1(&source, site, homes),
                &mut |binding| locals.field_alias_call_path(binding), actuals,
            )
        },
    )? else {
        return Ok(Err("call-preparation-declined"));
    };
    let mut initial = Vec::new();
    if let Some(read) = materialized_return {
        use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1;
        initial.push((0, CheckedExpressionReferenceV1::DynamicEntry(read)));
    }
    let text_append = match source.root() {
        crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::CallArgument { call, ordinal: 0, .. } =>
            locals.available_named_array_holder(call.receiver_site()).is_some_and(|holder|
                holder.owns_plain_values_v1() && holder.append_carrier_producer_v1(purpose_site).is_none()
                    && holder.append_candidate(purpose_site).is_some_and(|candidate|
                    source.nodes().first().is_some_and(|root| root.site() == candidate.site()))),
        _ => false,
    };
    for (node, original) in source.nodes().iter().enumerate() {
        if !prepared.is_active_reference(node) || (node == 0 && !initial.is_empty()) {
            continue;
        }
        if checked_dynamic {
            if let Some(frame) = locals.dynamic_invocation_result_reference_v1(original.site()) {
                initial.push((node, crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1::DynamicInvocationResult(frame)));
                continue;
            }
        }
        if text_append
            && source.nodes().iter().any(|parent| {
                parent.binary().is_some_and(|binary| {
                    binary.operator().text_left_returns_text() && binary.rhs() == original.site()
                })
            })
        {
            if let Some((binding, root)) = crate::mir::resolved_semantics::home_new_prefix::argument_expression::entry_formal_reference(
                input, locals, original.site())
            {
                use crate::mir::resolved_semantics::home_new_prefix::{BorrowedCallActualRequestV1, BorrowedCallArgumentsV1, CheckedExpressionReferenceV1};
                if let Some(BorrowedCallArgumentsV1::DynamicEntryRead(read)) = actuals(purpose_site,
                    BorrowedCallActualRequestV1::DynamicEntryRead {
                        input, plan: &source, read: original.site(), binding, root, integer_order: None,
                    })?
                {
                    initial.push((node, CheckedExpressionReferenceV1::DynamicEntry(read)));
                    continue;
                }
            }
        }
        let Some((binding, root)) =
            crate::mir::resolved_semantics::home_new_prefix::argument_expression::text_reference(
                input,
                locals,
                original.site(),
            )
        else {
            continue;
        };
        let owned = purpose_site.clone();
        if let Some(field_text_source) = field_text_source {
            let Some(crate::mir::resolved_semantics::home_new_prefix::BorrowedCallArgumentsV1::TextEntryRead(read)) = actuals(&owned,
                crate::mir::resolved_semantics::home_new_prefix::BorrowedCallActualRequestV1::FieldArrayTextEntryRead {
                    input,
                    source: field_text_source,
                    plan: &source,
                    read: original.site(),
                    binding,
                    root,
                })? else {
                if crate::config::env::builder_debug_field_text_append() {
                    eprintln!("[field-text-append] owner={:?} reason=text-entry-read-unavailable read={:?}", input.owner(), original.site());
                }
                return Ok(Err("text-entry-read-unavailable"));
            };
            initial.push((node, crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1::ArgumentEntry(read)));
        } else if let Some(crate::mir::resolved_semantics::home_new_prefix::BorrowedCallArgumentsV1::FiniteEntryRead(read)) = actuals(&owned,
            crate::mir::resolved_semantics::home_new_prefix::BorrowedCallActualRequestV1::FiniteEntryRead { input, plan: &source, read: original.site(), binding, root })? {
            initial.push((node, crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1::FiniteEntry {
                read, exclusion: locals.entry_null_exclusion(original.site(), binding, root),
            }));
        }
    }
    let (mut evaluation, fields, _) = match crate::mir::resolved_semantics::home_new_prefix::expression_plan::qualify_expression_evaluation_v1(prepared, initial,
        &mut |site| locals.static_text_reference(site), &mut |site| locals.text_reference(site),
        &mut |site| locals.loop_text_reference_v1(site, homes),
        &mut |site| locals.current_scalar_read_v1(site, calls).map(crate::mir::resolved_semantics::home_new_prefix::CheckedScalarReferenceV1::Original), field_request)? {
            Ok(qualified) => qualified,
            Err(reason) => {
                if crate::config::env::builder_debug_field_text_append() {
                    eprintln!("[field-text-append] owner={:?} reason=evaluation-qualification-missing:{reason}", input.owner());
                }
                return Ok(Err(reason));
            }
        };
    if text_exit && !evaluation.carry_text_literal_v1() {
        return Ok(Err("return-text-literal-root"));
    }
    if evaluation.root_class() != ExpressionLeafClassV1::Value(expected)
        || (!checked_dynamic
            && !(element && matches!(expected, ExpressionValueClassV1::Bool | ExpressionValueClassV1::Null | ExpressionValueClassV1::F64))
            && !crate::mir::resolved_semantics::home_new_prefix::expression_plan::admits_statement_value_v1(
                &evaluation,
            ))
    {
        return Ok(Err("root-class-mismatch"));
    }
    Ok(Ok((std::rc::Rc::new(evaluation), fields)))
}
