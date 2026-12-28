//! Prepare one checked value evaluation independently of its destination.
use super::*;

/// What the destination asks of one value evaluation.
#[derive(Clone, Copy)]
pub(in crate::mir::resolved_semantics::home_new_prefix) enum ValueDemandV1 {
    /// A value of exactly this class.
    Exact(crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1),
    /// The value of an Array write, whose class is the evaluation's answer.
    Element(ElementValueV1),
    /// The value of a Return, whose class is the evaluation's answer. A carried
    /// exit hands a Dynamic carrier to the caller; others hand a known value.
    Return { carried: bool },
}

/// Which Array write takes the value.
#[derive(Clone, Copy)]
pub(in crate::mir::resolved_semantics::home_new_prefix) enum ElementValueV1 {
    /// The source produces a Dynamic carrier, so the value must be one.
    Carried,
    /// An append, which reads an entry formal into the Text it builds.
    Appended,
    /// A Set or Insert.
    Written,
}

pub(in crate::mir::resolved_semantics::home_new_prefix) fn prepare_value_evaluation_v1<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: std::rc::Rc<
        crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    >,
    demand: ValueDemandV1,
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
    let checked_dynamic = matches!(demand,
        ValueDemandV1::Exact(ExpressionValueClassV1::Dynamic) | ValueDemandV1::Element(ElementValueV1::Carried)
            | ValueDemandV1::Return { carried: true });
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
    // A Text the write builds from an entry formal reads that formal as issued.
    let text_append = matches!(demand, ValueDemandV1::Element(ElementValueV1::Appended));
    for (node, original) in source.nodes().iter().enumerate() {
        if !prepared.is_active_reference(node) || (node == 0 && !initial.is_empty()) {
            continue;
        }
        // A literal element takes a Local's stored null or Float as `print` does.
        if node == 0 && matches!(source.root(),
            crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::ArrayElement { .. })
        {
            use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Reference;
            if let Some(read) = locals.float_local_read_v1(original.site()) {
                initial.push((node, Reference::FloatLocal(read)));
                continue;
            }
            if let Some(read) = locals.direct_local_read_v1(input.owner(), original.site(), homes)
                .filter(|read| read.acquisition.is_none())
            {
                initial.push((node, Reference::Direct(read)));
                continue;
            }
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
        // A Return operand with no known scalar value reads its entry formal,
        // as a Local initializer does. A bare `return a` stays with the
        // terminal that hands the formal on.
        use crate::mir::resolved_semantics::home_new_prefix::argument_expression;
        let formal = if node != 0 && matches!(demand, ValueDemandV1::Return { .. })
            && locals.current_scalar_read_v1(original.site(), calls).is_none()
        {
            argument_expression::entry_formal_reference(input, locals, original.site())
        } else {
            argument_expression::text_reference(input, locals, original.site())
        };
        let Some((binding, root)) = formal else {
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
    use ExpressionValueClassV1 as Class;
    let statement_value = || crate::mir::resolved_semantics::home_new_prefix::expression_plan::admits_statement_value_v1(
        &evaluation,
    );
    let admitted = match (demand, evaluation.root_class()) {
        (ValueDemandV1::Exact(expected), ExpressionLeafClassV1::Value(class)) =>
            class == expected && (checked_dynamic || statement_value()),
        (ValueDemandV1::Element(ElementValueV1::Carried) | ValueDemandV1::Return { carried: true },
            ExpressionLeafClassV1::Value(class)) => class == Class::Dynamic,
        (ValueDemandV1::Return { carried: false }, ExpressionLeafClassV1::Value(class)) =>
            matches!(class, Class::I64 | Class::Bool | Class::String) && statement_value(),
        // An Array element may be a Bool or a missing value, as a printed one may.
        (ValueDemandV1::Element(_), ExpressionLeafClassV1::Value(class)) => match class {
            Class::Bool | Class::Null | Class::F64 => true,
            Class::I64 | Class::String => statement_value(),
            _ => false,
        },
        _ => false,
    };
    if !admitted {
        return Ok(Err("root-class-mismatch"));
    }
    Ok(Ok((std::rc::Rc::new(evaluation), fields)))
}
