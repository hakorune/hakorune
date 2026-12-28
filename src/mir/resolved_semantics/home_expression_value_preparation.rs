//! Prepare one checked value evaluation independently of its destination.
use super::*;

/// The reads a parent still selects, beyond those every value has. Each one
/// should become a rule of the node; removing it widens what is accepted.
#[derive(Clone, Copy, Default)]
pub(in crate::mir::resolved_semantics::home_new_prefix) struct SelectedReadsV1 {
    /// The right side of a Text `+` reads its formal as issued.
    pub text_right_side: bool,
    /// An operand below the root with no known scalar value reads its formal.
    pub operand_below_root: bool,
    /// A Local holding a dynamic call's result is read as that result.
    pub dynamic_result: bool,
}

/// Keep one evaluation only when its class is one of those its parent takes.
/// What the parent then does with the value is the parent's own operation.
pub(in crate::mir::resolved_semantics::home_new_prefix) fn take_value_classes_v1<T>(
    prepared: Result<
        (
            std::rc::Rc<
                crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
            >,
            T,
        ),
        &'static str,
    >,
    taken: &[crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1],
) -> Result<
    (
        std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1>,
        T,
    ),
    &'static str,
> {
    use crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1;
    let prepared = prepared?;
    match prepared.0.root_class() {
        ExpressionLeafClassV1::Value(class) if taken.contains(&class) => Ok(prepared),
        _ => Err("root-class-mismatch"),
    }
}

pub(in crate::mir::resolved_semantics::home_new_prefix) fn prepare_value_evaluation_v1<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: std::rc::Rc<
        crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    >,
    reads: SelectedReadsV1,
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
    let mut root_core = root_core;
    let Some(prepared) = crate::mir::resolved_semantics::home_new_prefix::expression_plan::prepare_expression_calls_v1(
        &source,
        ExpressionLeafProfileV1::Print,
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
    for (node, original) in source.nodes().iter().enumerate() {
        if !prepared.is_active_reference(node) || (node == 0 && !initial.is_empty()) {
            continue;
        }
        // A lone Local that stores null or a Float is read as `print` reads it.
        if node == 0 {
            use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Reference;
            if let Some(read) = locals.float_local_read_v1(original.site()) {
                initial.push((node, Reference::FloatLocal(read)));
                continue;
            }
            if let Some(read) = locals
                .direct_local_read_v1(input.owner(), original.site(), homes)
                .filter(|read| read.acquisition.is_none())
            {
                initial.push((node, Reference::Direct(read)));
                continue;
            }
        }
        if reads.dynamic_result {
            if let Some(frame) = locals.dynamic_invocation_result_reference_v1(original.site()) {
                initial.push((node, crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1::DynamicInvocationResult(frame)));
                continue;
            }
        }
        if reads.text_right_side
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
        // An operand with no known scalar value reads its entry formal, as a
        // Local initializer does. A bare `return a` stays with the terminal
        // that hands the formal on.
        use crate::mir::resolved_semantics::home_new_prefix::argument_expression;
        let formal = if node != 0
            && reads.operand_below_root
            && locals
                .current_scalar_read_v1(original.site(), calls)
                .is_none()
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
    let (evaluation, fields, _) = match crate::mir::resolved_semantics::home_new_prefix::expression_plan::qualify_expression_evaluation_v1(prepared, initial,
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
    Ok(Ok((std::rc::Rc::new(evaluation), fields)))
}
