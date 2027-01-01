//! Conditional named-Array Homes in the same source walk. No storage, Normal
//! producer, commit, borrowed value or End execution capability is issued here.
use super::*;
use crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NamedArrayHomeObservationV1 {
    FieldTextAppend(std::rc::Rc<super::CheckedFieldArrayTextAppendV1>),
    FieldIntegerAppend {
        loop_site: SourceStmtSiteV1,
        call: OwnedExprSiteV1,
        requirement: std::rc::Rc<crate::mir::resolved_semantics::NamedArrayFieldResidenceRequirementV1>,
        evaluation: std::rc::Rc<super::CheckedExpressionEvaluationV1>,
    },
    Initializer {
        source: NamedArrayHolderSourceLoanV1,
        prefix: Result<CallerNewHomePrefixV1, HomePrefixUnavailableV1>,
        /// A literal's element values, evaluated in source order before the
        /// holder is bound. Child Array literals are built from their trees.
        elements: Box<[std::rc::Rc<super::CheckedExpressionEvaluationV1>]>,
    },
    Append {
        source: NamedArrayHolderSourceLoanV1,
        call: OwnedExprSiteV1,
        candidate: OwnedExprSiteV1,
        value_evaluation: Option<std::rc::Rc<super::CheckedExpressionEvaluationV1>>,
        /// A Set or Insert's index, evaluated before the value.
        index_evaluation: Option<std::rc::Rc<super::CheckedExpressionEvaluationV1>>,
        counted_support: Option<LiveHomeV1>,
        availability: Result<(), HomePrefixUnavailableV1>,
        prior_homes: Box<[LiveHomeV1]>,
        covered_statements: Box<[SourceStmtSiteV1]>,
    },
}

impl NamedArrayHomeObservationV1 {
    pub(super) fn append_value_evaluation_v1(&self) -> Option<&CheckedExpressionEvaluationV1> {
        match self {
            Self::Append { value_evaluation, .. } => value_evaluation.as_deref(),
            Self::FieldTextAppend(frame) => Some(frame.evaluation()),
            _ => None,
        }
    }

    pub(crate) fn append_call_v1(&self) -> Option<&OwnedExprSiteV1> {
        match self {
            Self::Append { call, .. } | Self::FieldIntegerAppend { call, .. } => Some(call),
            _ => None,
        }
    }

}

pub(super) fn observe_initializer<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    site: &OwnedExprSiteV1,
    binding: BindingRefV1,
    assignment: Option<&crate::mir::resolved_semantics::ResolvedAssignmentSourceV1>,
    locals: &mut PrefixLocalFlow<'_>,
    homes: &mut HomesV1,
    unavailable: &mut Option<HomePrefixUnavailableV1>,
    calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut BTreeSet<OwnedExprSiteV1>,
    fields: &mut impl HomeFieldSourceConsultV1<E>,
    borrow: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<bool, E> {
    if !input
        .source()
        .expr_at(site)
        .is_ok_and(|located| matches!(located.node(), ASTNode::New { .. } | ASTNode::ArrayLiteral { .. }))
    {
        return Ok(false);
    }
    let response = borrow(
        site,
        BorrowedCallActualRequestV1::NamedArrayHolderInitializer(binding),
    )?;
    let Some(response) = response else {
        if crate::config::env::builder_debug_enabled() {
            eprintln!("[named-array-initializer] no holder for {site:?}");
        }
        return Ok(false);
    };
    let BorrowedCallArgumentsV1::NamedArrayHolderSource(source) = response else {
        unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
        return Ok(true);
    };
    let previous = homes.iter().find(|home| home.binding() == binding).cloned();
    let replacement = assignment.map(|assignment| LocalHomeReplacementV1 {
        target: assignment.target_site().clone(),
        previous: previous.clone(),
    });
    let understood_destination = match &replacement {
        None => previous.is_none(),
        Some(change) if source.is_counted_local_v1() => match &change.previous {
            Some(_) => locals.is_named_array_holder(binding),
            None => locals.displaced_home_absent(binding, homes),
        },
        Some(_) => false,
    };
    if source.binding() != binding || source.construction() != *site
        || input.owner() != binding.owner() || !understood_destination
    {
        unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
        return Ok(true);
    }
    let allocation_homes = homes.clone();
    let mut elements = Vec::new();
    if unavailable.is_none() {
        for (literal, element) in source.literal_value_elements_v1() {
            let literal = OwnedExprSiteV1::new(site.owner(), literal);
            match element_evaluation(input, statement, &literal, &element, locals, homes, calls, path_calls, fields, borrow)? {
                Ok(evaluation) => {
                    if &literal != site && evaluation.ownership_v1().has_transfers() {
                        unavailable.get_or_insert(HomePrefixUnavailableV1::PrefixNotCovered(
                            statement.site().clone(), Some("array-child/entry-transfer-unavailable"),
                        ));
                        break;
                    }
                    if let Err(issue) = commit_sink_evaluation_v1(locals, homes, calls, path_calls, &evaluation) {
                        unavailable.get_or_insert(issue);
                        break;
                    }
                    elements.push(evaluation);
                }
                // The group stays selected: the first element refused says why.
                Err(reason) => {
                    *unavailable = input.core().source_site_inventory().containing_statement(&element)
                        .map(|statement| HomePrefixUnavailableV1::PrefixNotCovered(statement.clone(), Some(reason)))
                        .or(Some(HomePrefixUnavailableV1::SourceMismatch));
                    break;
                }
            }
        }
    }
    let prefix = match unavailable.as_ref() {
        Some(issue) => Err(issue.clone()),
        None => if source.owns_counted_maps_v1() {
            crate::mir::resolved_control_flow::issue_scoped_local_new_fault_continuation_v1(input, site)
        } else {
            issue_new_fault_continuation_v1(input, site)
        }
            .map_err(|_| HomePrefixUnavailableV1::SourceMismatch)
            .map(|outward_fault| {
                let mut prefix = CallerNewHomePrefixV1::from_transition(binding, &allocation_homes, &[], outward_fault);
                prefix.replacement = replacement.clone();
                prefix
            }),
    };
    if let Err(issue) = &prefix {
        unavailable.get_or_insert(issue.clone());
    }
    locals.acquire_named_array_holder(homes, source.clone(), replacement.as_ref());
    locals.retain_named_array_observation(NamedArrayHomeObservationV1::Initializer {
        source,
        prefix,
        elements: elements.into_boxed_slice(),
    });
    Ok(true)
}

/// One literal element through the same value evaluation an Array write uses.
fn element_evaluation<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    literal: &OwnedExprSiteV1,
    element: &SourceExprSiteV1,
    locals: &PrefixLocalFlow<'_>,
    homes: &HomesV1,
    calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut BTreeSet<OwnedExprSiteV1>,
    fields: &mut impl HomeFieldSourceConsultV1<E>,
    borrow: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<Result<std::rc::Rc<super::CheckedExpressionEvaluationV1>, &'static str>, E> {
    use super::expression_plan::{prepare_value_evaluation_v1, take_value_classes_v1};
    let Some(plan) = input.forest().callable_source_ledger(input.owner()).ok().zip(input.body_shape())
        .and_then(|(ledger, shape)| crate::mir::resolved_value_profile::expression_plan
            ::array_element_expression_source_plan_v1(&ledger, shape, literal.site(), element).ok())
    else {
        return Ok(Err("array-element-source"));
    };
    if !local_call_flow::stage_expression_actuals_v1(
        input, statement, &plan, locals, true, homes, calls, path_calls, fields, &mut BTreeSet::new(), borrow,
    )? {
        return Ok(Err("array-element-actual-order"));
    }
    let at = OwnedExprSiteV1::new(literal.owner(), element.clone());
    let prepared = prepare_value_evaluation_v1(input, plan, Default::default(), &at,
        locals, homes, calls, borrow, None, &std::collections::BTreeMap::new(), None, None, &mut |_| None)?;
    use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
    let classes: &[Class] = if prepared.as_ref().is_ok_and(|(value, _)| value.owns_dynamic_root_v1()) {
        &[Class::Dynamic]
    } else {
        &ELEMENT_VALUE_CLASSES
    };
    Ok(match take_value_classes_v1(prepared, classes) {
        Ok((evaluation, requests)) if requests.is_empty() => Ok(evaluation),
        Ok(_) => Err("evaluation-requests-field-reads"),
        Err(reason) => Err(reason),
    })
}

fn commit_sink_evaluation_v1(
    locals: &mut PrefixLocalFlow<'_>,
    homes: &mut HomesV1,
    calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut BTreeSet<OwnedExprSiteV1>,
    evaluation: &CheckedExpressionEvaluationV1,
) -> Result<(), HomePrefixUnavailableV1> {
    locals.commit_expression_end_v1(evaluation, homes)?;
    path_calls.extend(evaluation.calls().iter().map(|call| call.site().clone()));
    calls.extend_from_slice(evaluation.calls());
    Ok(())
}

/// The values an Array element stores without a carrier.
const ELEMENT_VALUE_CLASSES: [crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1; 5] = {
    use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
    [Class::I64, Class::String, Class::Bool, Class::Null, Class::F64]
};

pub(super) fn observe_append<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    locals: &mut PrefixLocalFlow<'_>,
    homes: &mut HomesV1,
    covered: &[SourceStmtSiteV1],
    unavailable: &mut Option<HomePrefixUnavailableV1>,
    calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut std::collections::BTreeSet<OwnedExprSiteV1>,
    maps: &mut [MapHomeObservation],
    fields: &mut impl HomeFieldSourceConsultV1<E>,
    borrow: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<bool, E> {
    let call = OwnedExprSiteV1::new(
        input.owner(),
        SourceExprSiteV1::from_node(statement.site().node().clone()),
    );
    // The write's statement: a method call, or a plain index assignment.
    let (write, receiver_site, binding) = match statement.node() {
        ASTNode::MethodCall { .. } => {
            let Some(original) = input.core().method_call_source_v1(call.site()) else {
                return Ok(false);
            };
            let ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding)) =
                original.receiver()
            else {
                return Ok(false);
            };
            (WriteStatementV1::Call(original), original.receiver_site(), binding)
        }
        ASTNode::Assignment { target, .. } if matches!(target.as_ref(), ASTNode::Index { .. }) => {
            let Some(assignment) = input.body_shape().and_then(|shape| shape.assignment_sources().iter()
                .find(|row| row.statement_site() == statement.site()))
            else {
                return Ok(false);
            };
            let Some(crate::mir::resolved_semantics::ResolvedAssignmentTargetV1::IndexWrite { receiver }) =
                input.core().assignment_target(assignment.target_site())
            else {
                return Ok(false);
            };
            let Some(ResolvedLexicalRefV1::Local(binding)) = input.core().variable_ref(receiver) else {
                return Ok(false);
            };
            (WriteStatementV1::Assignment(assignment), receiver, binding)
        }
        _ => return Ok(false),
    };
    // A field-resident integer Push is a method call only.
    if let (WriteStatementV1::Call(original), Some(requirement)) = (&write, fields.array_integer_append_source(&call)) {
        let original = *original;
        let Some(loop_site) = locals.current_source_loop_site_v1().cloned() else {
            unavailable.get_or_insert(HomePrefixUnavailableV1::PrefixNotCovered(statement.site().clone(), None));
            return Ok(true);
        };
        if unavailable.is_some() {
            return Ok(true);
        }
        if let Some(evaluation) = field_append_argument(
            input, &call, original, binding, &requirement, locals, homes, calls, borrow,
        )? {
            if let Err(issue) = commit_sink_evaluation_v1(locals, homes, calls, path_calls, &evaluation) {
                unavailable.get_or_insert(issue);
                return Ok(true);
            }
            let observation = NamedArrayHomeObservationV1::FieldIntegerAppend { loop_site, call, requirement, evaluation };
            locals.retain_named_array_observation(observation);
            return Ok(true);
        }
        unavailable.get_or_insert(HomePrefixUnavailableV1::PrefixNotCovered(statement.site().clone(), None));
        return Ok(true);
    }
    if !locals.is_named_array_holder(binding) {
        return Ok(false);
    }
    let Some(source) = locals.available_named_array_holder(receiver_site) else {
        unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
        return Ok(true);
    };
    // Only a write row is a write; a read statement is a discarded value.
    if source.append_candidate(&call).is_none() {
        return Ok(false);
    }
    let response = borrow(
        &call,
        BorrowedCallActualRequestV1::NamedArrayAppendStatement {
            binding,
            source: &source,
        },
    )?;
    let Some(response) = response else {
        return Ok(false);
    };
    let BorrowedCallArgumentsV1::NamedArrayHolderSource(source) = response else {
        unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
        return Ok(true);
    };
    let Some(candidate) = source.append_candidate(&call) else {
        unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
        return Ok(true);
    };
    if !homes.iter().any(|home| home.binding() == source.binding())
        || !locals.has_named_array_holder(&source)
    {
        unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
        return Ok(true);
    }
    let counted_support = source.append_map_binding_v1(&call).and_then(|binding|
        locals.prepare_counted_map_share_v1(binding, homes, maps));
    if source.owns_counted_maps_v1() && counted_support.is_none() {
        unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
    }
    let index = source.write_row_v1(&call).and_then(|row| row.index()).cloned();
    let mut index_evaluation = None;
    let mut staged_actuals = BTreeSet::new();
    if let Some(index) = &index {
        if source.owns_plain_values_v1() && unavailable.is_none() {
            if let Some(plan) = write.index_plan(input).filter(|plan| {
                plan.nodes().first().is_some_and(|node| node.site() == index)
            }) {
                if local_call_flow::stage_expression_actuals_v1(
                    input, statement, &plan, locals, true, homes, calls, path_calls, fields, &mut staged_actuals, borrow,
                )? {
                    let prepared = super::expression_plan::prepare_value_evaluation_v1(
                        input, plan, Default::default(), &call, locals, homes, calls, borrow, None,
                        &std::collections::BTreeMap::new(), None, None, &mut |_| None,
                    )?;
                    if let Ok((evaluation, requests)) = prepared {
                        use crate::mir::resolved_value_profile::{
                            expression_class::{require_integer_index, ExpressionValueClassV1 as Class},
                            expression_projection::ExpressionLeafClassV1,
                        };
                        if let Some(class) = match evaluation.root_class() {
                            ExpressionLeafClassV1::Value(class) if class != Class::Opaque => Some(class),
                            _ => None,
                        } {
                            match require_integer_index(class) {
                                Ok(_) if requests.is_empty() => index_evaluation = Some(evaluation),
                                Ok(_) => {}
                                Err(_) => {
                                    *unavailable = Some(HomePrefixUnavailableV1::ArrayIndexKind(index.clone()));
                                    return Ok(true);
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(evaluation) = &index_evaluation {
            if let Err(issue) = commit_sink_evaluation_v1(locals, homes, calls, path_calls, evaluation) {
                unavailable.get_or_insert(issue);
            }
        } else {
            unavailable.get_or_insert(HomePrefixUnavailableV1::PrefixNotCovered(statement.site().clone(), None));
        }
    }
    let value_ordinal = u32::from(index.is_some());
    // A fresh child Array is its own construction; it has no value to evaluate.
    let plain_value = source.owns_plain_values_v1() && source.child_literal_v1(call.site()).is_none();
    let value_evaluation = if plain_value && unavailable.is_none() {
        let evaluation = match write.value_plan(input, value_ordinal) {
            Ok(plan) if plan.nodes().first().is_some_and(|node| node.site() == candidate.site()) => {
                use super::expression_plan::{take_value_classes_v1, SelectedReadsV1};
                use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
                // A carrier producer stores only the carrier; an unindexed
                // append also reads a formal into the Text it builds.
                let (taken, reads): (&[Class], _) = if source.append_carrier_producer_v1(&call).is_some() {
                    (&[Class::Dynamic], SelectedReadsV1::default())
                } else {
                    (&ELEMENT_VALUE_CLASSES, SelectedReadsV1 {
                        text_right_side: index.is_none(),
                        ..Default::default()
                    })
                };
                if !local_call_flow::stage_expression_actuals_v1(
                    input, statement, &plan, locals, true, homes, calls, path_calls, fields, &mut staged_actuals, borrow,
                )? {
                    unavailable.get_or_insert(HomePrefixUnavailableV1::PrefixNotCovered(
                        statement.site().clone(), Some("array-element-actual-order"),
                    ));
                    return Ok(true);
                }
                let prepared = super::expression_plan::prepare_value_evaluation_v1(
                    input, plan, reads, &call, locals, homes, calls, borrow, None,
                    &std::collections::BTreeMap::new(), None, None, &mut |_| None,
                )?;
                // A checked Push or Set can borrow an already acquired result.
                // The evaluator still owes that result's End on both edges.
                use crate::mir::ArrayElementWriteKind::{Push, Set};
                let can_write_carrier = source.write_row_v1(&call)
                    .is_some_and(|row| matches!(row.surface().0, Push | Set));
                let taken: &[Class] = match &prepared {
                    Ok((evaluation, _)) if can_write_carrier && evaluation.owns_dynamic_root_v1() =>
                        &[Class::Dynamic],
                    _ => taken,
                };
                match take_value_classes_v1(prepared, taken) {
                    Ok((evaluation, fields)) if fields.is_empty() => Ok(evaluation),
                    Ok(_) => Err("evaluation-requests-field-reads"),
                    Err(reason) => Err(reason),
                }
            }
            Ok(_) => Err("argument-site-drift"),
            Err(_) => Err("argument-plan-missing"),
        };
        if let Err(reason) = evaluation.as_ref() {
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[named-array-append] {call:?}: {reason}");
            }
        }
        evaluation.ok()
    } else {
        None
    };
    if plain_value && value_evaluation.is_none() {
        unavailable.get_or_insert(HomePrefixUnavailableV1::PrefixNotCovered(
            statement.site().clone(), None,
        ));
    }
    let prior_homes = homes.to_vec().into_boxed_slice();
    if let Some(evaluation) = &value_evaluation {
        if let Err(issue) = commit_sink_evaluation_v1(locals, homes, calls, path_calls, evaluation) {
            unavailable.get_or_insert(issue);
        }
    }
    let observation = NamedArrayHomeObservationV1::Append {
        source,
        call,
        candidate,
        value_evaluation,
        index_evaluation,
        counted_support,
        availability: unavailable.as_ref().cloned().map_or(Ok(()), Err),
        // Match expression/Call source order; the unwind owner reverses once.
        prior_homes,
        covered_statements: covered.to_vec().into_boxed_slice(),
    };
    locals.retain_named_array_observation(observation);
    // The source store is covered; actual candidate ownership and successful
    // commit must still be established by the existing acquisition/physical owner.
    Ok(true)
}

fn field_append_argument<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    call: &OwnedExprSiteV1,
    original: &std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>,
    binding: BindingRefV1,
    requirement: &crate::mir::resolved_semantics::NamedArrayFieldResidenceRequirementV1,
    locals: &PrefixLocalFlow<'_>,
    homes: &[LiveHomeV1],
    calls: &[LocalCallObservationV1],
    borrow: &mut impl FnMut(&OwnedExprSiteV1, BorrowedCallActualRequestV1<'_>)
        -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<Option<std::rc::Rc<super::CheckedExpressionEvaluationV1>>, E> {
    if requirement.binding() != binding || requirement.owner() != call.owner()
        || requirement.call() != call.site()
        || input.core().variable_ref(original.receiver_site()) != Some(ResolvedLexicalRefV1::Local(binding))
        || !locals.has_array_field_residence_v1(requirement)
    { return Ok(None); }
    if !matches!(original.arguments(), [argument] if argument.site() == requirement.argument()) {
        return Ok(None);
    }
    let Ok(plan) = crate::mir::resolved_value_profile::expression_plan::call_argument_expression_source_plan_v1(
        input, original, 0) else { return Ok(None); };
    prepare_field_append_integer_v1(input, plan, requirement.argument(), call, locals, homes, calls, borrow)
}

/// The statement a local holder's write comes from, and where its index and
/// value plans start: a method call's arguments or an index assignment.
enum WriteStatementV1<'a> {
    Call(&'a std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>),
    Assignment(&'a crate::mir::resolved_semantics::ResolvedAssignmentSourceV1),
}

impl WriteStatementV1<'_> {
    fn index_plan(
        &self,
        input: ResolvedOwnerLoweringInputV1<'_>,
    ) -> Option<std::rc::Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>> {
        use crate::mir::resolved_value_profile::expression_plan as plans;
        match self {
            Self::Call(original) => plans::call_argument_expression_source_plan_v1(input, original, 0).ok(),
            Self::Assignment(assignment) => {
                let ledger = input.forest().callable_source_ledger(input.owner()).ok()?;
                plans::index_write_subscript_expression_source_plan_v1(&ledger, input.body_shape()?, assignment).ok()
            }
        }
    }

    fn value_plan(
        &self,
        input: ResolvedOwnerLoweringInputV1<'_>,
        ordinal: u32,
    ) -> Result<std::rc::Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>, ()> {
        use crate::mir::resolved_value_profile::expression_plan as plans;
        match self {
            Self::Call(original) => plans::call_argument_expression_source_plan_v1(input, original, ordinal).map_err(|_| ()),
            Self::Assignment(assignment) => {
                let ledger = input.forest().callable_source_ledger(input.owner()).map_err(|_| ())?;
                let shape = input.body_shape().ok_or(())?;
                plans::assignment_expression_source_plan_v1(&ledger, shape, assignment).map_err(|_| ())
            }
        }
    }
}

/// One planned expression as a passive integer: no field read, no Core call
/// and no Fault frame. The write itself owns the call's Fault edge and the
/// associated Home unwind.
fn prepare_field_append_integer_v1<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    plan: std::rc::Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>,
    site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    call: &OwnedExprSiteV1,
    locals: &PrefixLocalFlow<'_>,
    homes: &[LiveHomeV1],
    calls: &[LocalCallObservationV1],
    borrow: &mut impl FnMut(&OwnedExprSiteV1, BorrowedCallActualRequestV1<'_>)
        -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<Option<std::rc::Rc<super::CheckedExpressionEvaluationV1>>, E> {
    use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1;
    if plan.nodes().first().is_none_or(|node| node.site() != site) {
        return Ok(None);
    }
    let prepared = super::expression_plan::prepare_value_evaluation_v1(
        input, plan, Default::default(), call, locals, homes, calls, borrow, None,
        &std::collections::BTreeMap::new(), None, None, &mut |_| None,
    )?;
    let result = super::expression_plan::take_value_classes_v1(prepared, &[ExpressionValueClassV1::I64]);
    Ok(result.ok().and_then(|(evaluation, fields)| {
        (fields.is_empty()
            && evaluation.cores().is_empty()
            && !evaluation.body_requires_fault_frame_v1(|_| None))
        .then_some(evaluation)
    }))
}
