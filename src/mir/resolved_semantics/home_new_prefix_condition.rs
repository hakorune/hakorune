//! Install the original whole Bool condition in the shared Home transaction.
//! Applicability is source morphology; selected refusal never retries a profile.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_semantics::BodyExpressionShapeV1;
use crate::mir::resolved_value_profile::expression_plan::{
    condition_expression_source_plan_v1, ExpressionNodeSourceV1 as Node, ExpressionSourcePlanV1,
};
use std::rc::Rc;

pub(super) enum ConditionInstallationV1 {
    Unselected,
    Refused,
    Installed(Rc<CheckedBoolConditionFrameV1>),
}

/// Request the original verified walk even with no existing Home. This passive
/// morphology selects no operand class, frame, terminal or physical permission.
fn requests_condition(
    input: ResolvedOwnerLoweringInputV1<'_>,
    condition: &SourceExprSiteV1,
) -> bool {
    if input
        .core()
        .expression_source()
        .unary(condition)
        .is_some_and(|unary| unary.is_explicit_copy_v1())
    {
        return true;
    }
    input.core().method_call(condition).is_some_and(|call| {
        call.selector() == "has"
            && input.body_shape().is_some_and(|shape| {
                matches!(
                    shape.expression_shape(call.receiver_site()),
                    Some(BodyExpressionShapeV1::FieldAccess { .. })
                )
            })
    }) || matches!(
        input.core().variable_ref(condition),
        Some(ResolvedLexicalRefV1::Local(_))
    ) || input
        .core()
        .expression_source()
        .binary(condition)
        .is_some_and(|binary| {
            let operator = binary.operator();
            super::scalar_expression::is_logical_operator_v1(operator)
                || super::scalar_expression::is_comparison_operator_v1(operator)
        })
}
pub(crate) fn requires_condition_expression_walk_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
) -> bool {
    use crate::mir::resolved_semantics::{SourcePathSegmentV1, SourcePathV1};
    input.core().if_region_sites().any(|statement| {
        let condition = SourcePathV1::from_node(statement.node())
            .child(SourcePathSegmentV1::IfCondition)
            .expr();
        requests_condition(input, &condition) || has_unconditional_nested_call_v1(input, &statement)
    }) || input.core().loop_sites().any(|statement| {
        let condition = SourcePathV1::from_node(statement.node())
            .child(SourcePathSegmentV1::LoopCondition)
            .expr();
        // Pure Loop conditions need the same source packet and final-use
        // closure even when the function acquires no object Home.
        requests_condition(input, &condition)
    })
}

pub(crate) fn requires_nested_call_argument_walk_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
) -> bool {
    input
        .core()
        .if_region_sites()
        .any(|statement| has_unconditional_nested_call_v1(input, &statement))
}

/// A call nested in another call's original argument needs the same Prefix
/// walk as Local/Return expressions so its owned result and cleanup stay tied
/// to that argument frame. This selects only source plans whose child reach is
/// unconditional; short-circuit calls keep their existing control owner.
fn has_unconditional_nested_call_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &SourceStmtSiteV1,
) -> bool {
    condition_expression_source_plan_v1(input, statement)
        .is_ok_and(|source| has_unconditional_nested_call_in_plan_v1(input, &source))
}

fn has_unconditional_nested_call_in_plan_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: &ExpressionSourcePlanV1,
) -> bool {
    use crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1;
    if !source.children_always_known_v1() {
        return false;
    }
    source.nodes().iter().any(|outer| {
        if !matches!(outer.source(), ExpressionNodeSourceV1::MethodCall) {
            return false;
        }
        let Some(call) = input.core().method_call(outer.site()) else {
            return false;
        };
        call.arguments().iter().any(|argument| {
            source.nodes().iter().any(|inner| {
                inner
                    .site()
                    .node()
                    .segments()
                    .starts_with(argument.site().node().segments())
                    && matches!(inner.source(), ExpressionNodeSourceV1::MethodCall)
            })
        })
    })
}

/// Selection retains original local Home obligations even when a field has no
/// ready frame. Formal and received receiver lanes keep their existing owners.
fn contains_local_home_field(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: &ExpressionSourcePlanV1,
    locals: &PrefixLocalFlow<'_>,
) -> bool {
    source.nodes().iter().any(|node| {
        let Node::Shape(BodyExpressionShapeV1::FieldAccess { object, .. }) = node.source() else {
            return false;
        };
        let Some(ResolvedLexicalRefV1::Local(binding)) = input.core().variable_ref(object)
        else {
            return false;
        };
        let root = match locals.field_read_receiver(binding, None) {
            Some(local_flow::FieldReadReceiverV1::OwnedHome) => binding,
            Some(local_flow::FieldReadReceiverV1::RootedHandle(root)) => root,
            _ => return false,
        };
        locals.home_acquisition(root).is_some()
    })
}

/// An arithmetic operation whose every leaf is a proven integer. Text `+`,
/// Dynamic values and Calls are not: their condition keeps its own owner.
fn integer_operation_v1(
    source: &ExpressionSourcePlanV1,
    locals: &PrefixLocalFlow<'_>,
    index: usize,
) -> bool {
    let node = &source.nodes()[index];
    let Some(binary) = node.binary() else {
        return matches!(node.source(), Node::Literal(
            crate::mir::resolved_semantics::ResolvedLiteralSourceV1::Integer(_)))
            || matches!(locals.observe(node.site()), Some(OrdinaryObservation::Integer(_)
                | OrdinaryObservation::TrivialLocal(_, Some(super::SourceScalarKind::Integer))));
    };
    super::scalar_expression::is_arithmetic_operator_v1(binary.operator())
        && [binary.lhs(), binary.rhs()].into_iter().all(|site| {
            source.nodes().iter().position(|node| node.site() == site)
                .is_some_and(|child| child != index && integer_operation_v1(source, locals, child))
        })
}

/// Calls and field receivers remain opaque to this morphology selector. Their
/// exact original inputs are obligations of the shared leaf/Call/field owners.
fn selects(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: &ExpressionSourcePlanV1,
    locals: &PrefixLocalFlow<'_>,
    local_calls: &[LocalCallObservationV1],
    integer_root: bool,
) -> bool {
    use crate::mir::resolved_semantics::{
        ResolvedBinaryOperatorV1 as Op, ResolvedLiteralSourceV1 as Literal,
    };
    if source.contains_copy_v1() {
        return true;
    }
    let divisor_proven = |binary: &crate::mir::resolved_semantics::ResolvedBinaryExpressionSourceV1| {
        super::ExpressionScalarOperationLoanV1::proven_positive_divisor_v1(
            source,
            binary,
            locals.current_scalar_read_v1(binary.rhs(), local_calls).as_ref(),
        )
        .is_some()
    };
    // An arithmetic node follows the original integer operator law; a node
    // the law makes need a divisor is selected only with its positive proof.
    fn supported(
        source: &ExpressionSourcePlanV1,
        index: usize,
        divisor_proven: &dyn Fn(&crate::mir::resolved_semantics::ResolvedBinaryExpressionSourceV1) -> bool,
    ) -> bool {
        let node = &source.nodes()[index];
        if let Some(binary) = node.binary() {
            let operator = binary.operator();
            let admitted = super::scalar_expression::is_logical_operator_v1(operator)
                || super::scalar_expression::is_comparison_operator_v1(operator)
                || super::ExpressionScalarOperationLoanV1::original_integer_operator_law_v1(operator)
                    .is_some_and(|(_, needs_divisor)| !needs_divisor || divisor_proven(binary));
            if !admitted {
                return false;
            }
            return [binary.lhs(), binary.rhs()].into_iter().all(|site| {
                source
                    .nodes()
                    .iter()
                    .position(|node| node.site() == site)
                    .is_some_and(|child| child != index && supported(source, child, divisor_proven))
            });
        }
        if let Node::Shape(crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess {
            object,
            ..
        }) = node.source()
        {
            return source
                .nodes()
                .iter()
                .find(|node| node.site() == object)
                .is_some_and(|receiver| {
                    matches!(
                        receiver.source(),
                        Node::Reference(
                            crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(_)
                        ) | Node::Shape(
                            crate::mir::resolved_semantics::BodyExpressionShapeV1::Me {
                                receiver: crate::mir::resolved_semantics::BodyMeReceiverV1::Lexical(
                                    _
                                ),
                                ..
                            }
                        )
                    )
                });
        }
        if let Some(operand) = source.not_operand_node_v1(index) {
            return supported(source, operand, divisor_proven);
        }
        matches!(
            node.source(),
            Node::MethodCall
                | Node::Literal(
                    Literal::Integer(_) | Literal::Bool(_) | Literal::String(_) | Literal::Null
                )
                | Node::Reference(crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(
                    _
                ))
        )
    }
    // Only direct expression Calls participate here. A Call owns its receiver
    // and actual subtrees; those are not sibling scalar-expression demands.
    fn instance_calls(
        input: ResolvedOwnerLoweringInputV1<'_>,
        source: &ExpressionSourcePlanV1,
        index: usize,
    ) -> Option<usize> {
        let node = &source.nodes()[index];
        if let Some(binary) = node.binary() {
            let mut count = 0;
            for site in [binary.lhs(), binary.rhs()] {
                let child = source.nodes().iter().position(|node| node.site() == site)?;
                count += instance_calls(input, source, child)?;
            }
            return Some(count);
        }
        if !matches!(node.source(), Node::MethodCall) {
            return Some(0);
        }
        let call = input.core().method_call(node.site())?;
        let receiver = source
            .nodes()
            .iter()
            .find(|node| node.site() == call.receiver_site())?;
        matches!(
            receiver.source(),
            Node::Reference(crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(
                _
            )) | Node::ReceiverQualification {
                receiver: crate::mir::resolved_semantics::ResolvedMethodCallReceiverSourceV1::QualifiedUnbound,
                ..
            } | Node::Shape(crate::mir::resolved_semantics::BodyExpressionShapeV1::Me {
                receiver: crate::mir::resolved_semantics::BodyMeReceiverV1::Lexical(_),
                ..
            })
        )
        .then_some(1)
    }
    let Some(binary) = source.nodes().first().and_then(|node| node.binary()) else {
        // The caller already checked the original or nested-call profile.
        // A bare local still needs the existing outside-Loop selection rule.
        if source
            .nodes()
            .first()
            .is_some_and(|node| matches!(node.source(), Node::MethodCall))
            || source.not_operand_node_v1(0).is_some()
        {
            return true;
        }
        // A held Dynamic value is truth-tested inside a Loop body as well.
        let root = source.nodes()[0].site();
        return (!locals.in_source_loop_v1()
            || locals.dynamic_invocation_result_reference_v1(root).is_some()
            || locals.loop_dynamic_reference_v1(root).is_some())
            && source.nodes().len() == 1
            && matches!(
                source.nodes()[0].source(),
                Node::Reference(ResolvedLexicalRefV1::Local(_))
            );
    };
    // Plain scalar comparisons borrow a complete original read census. Calls
    // and field receivers retain their existing owners; one scalar sibling does
    // not authorize selecting their whole expression through another Call lane.
    let plain_scalar = source.nodes().iter().all(|node| match node.source() {
        Node::Binary(_) | Node::Literal(Literal::Integer(_) | Literal::Bool(_)) => true,
        Node::Reference(_) => locals
            .current_scalar_read_v1(node.site(), local_calls)
            .is_some(),
        _ => false,
    }) && source
        .nodes()
        .iter()
        .any(|node| matches!(node.source(), Node::Reference(_)));
    let nullable_null = binary.operator() == Op::Equal
        && [(binary.lhs(), binary.rhs()), (binary.rhs(), binary.lhs())]
            .into_iter()
            .any(|(read, null)| {
                (locals.nullable_result_reference_v1(read).is_some()
                    || super::field_read::field_read_request(input, read, locals).is_some())
                    && source.nodes().iter().any(|node| {
                        node.site() == null && matches!(node.source(), Node::Literal(Literal::Null))
                    })
            });
    let selected = nullable_null
        || locals.in_source_loop_v1()
            && super::scalar_expression::is_comparison_operator_v1(binary.operator())
        || (plain_scalar
            && super::scalar_expression::is_comparison_operator_v1(binary.operator()))
        || super::scalar_expression::is_logical_operator_v1(binary.operator())
        || integer_root
        || source.nodes_outside_calls().any(|(_, node)| {
            matches!(node.source(), Node::Literal(Literal::String(_)))
                || matches!(node.source(), Node::Reference(_))
                    && (locals.static_text_reference(node.site()).is_some()
                        || locals.text_reference(node.site()).is_some())
        })
        // A held Dynamic value is compared through its checked reader.
        || (super::scalar_expression::is_comparison_operator_v1(binary.operator())
            && source.nodes_outside_calls().any(|(_, node)| matches!(node.source(), Node::Reference(_))
                && (locals.dynamic_invocation_result_reference_v1(node.site()).is_some()
                    || locals.loop_dynamic_reference_v1(node.site()).is_some())))
        || (super::scalar_expression::is_comparison_operator_v1(binary.operator()) && instance_calls(input, source, 0).is_some_and(|count| count > 0))
        // `<field array>.length()` compared with a scalar: the Count is read by
        // the checked field-array writer, not by a Call lane.
        || (super::scalar_expression::is_comparison_operator_v1(binary.operator()) && source.nodes().iter().any(|node| matches!(node.source(), Node::MethodCall)
            && input.core().method_call(node.site()).is_some_and(|call| {
                call.selector() == "length" && call.arguments().is_empty()
                    && input.body_shape().is_some_and(|shape| matches!(
                        shape.expression_shape(call.receiver_site()),
                        Some(BodyExpressionShapeV1::FieldAccess { .. })))
            })))
        // `me.<field> <op> <scalar>`: the field is read by the checked field
        // reader, so the comparison borrows its exact read, not a legacy FieldGet.
        || (super::scalar_expression::is_comparison_operator_v1(binary.operator()) && source.nodes().iter().all(|node| matches!(node.source(),
            Node::Binary(_) | Node::Literal(Literal::Integer(_) | Literal::Bool(_))
                | Node::Reference(ResolvedLexicalRefV1::Local(_))
                | Node::Shape(BodyExpressionShapeV1::FieldAccess { .. } | BodyExpressionShapeV1::Me { .. })))
            && source.nodes().iter().any(|node| matches!(node.source(),
                Node::Shape(BodyExpressionShapeV1::FieldAccess { .. }))));
    if crate::config::env::builder_debug_enabled() {
        eprintln!("[condition-select] owner={:?} statement={:?} selected={selected} supported={}", input.owner(), source.root().statement(), supported(source, 0, &divisor_proven));
    }
    selected && supported(source, 0, &divisor_proven)
}

pub(super) fn observe<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: Option<Rc<ExpressionSourcePlanV1>>,
    locals: &PrefixLocalFlow<'_>,
    homes: &[LiveHomeV1],
    prefix_known: bool,
    local_calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut BTreeSet<OwnedExprSiteV1>,
    fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    actuals: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<ConditionInstallationV1, E> {
    let Some(source) = source else {
        return Ok(ConditionInstallationV1::Refused);
    };
    let dynamic_get = |site: &crate::mir::resolved_semantics::SourceExprSiteV1| {
        locals.local_aggregate_read_source_v1(&source,
            &OwnedExprSiteV1::new(input.owner(), site.clone()), homes)
            .is_some_and(|core| core.is_array_dynamic_get_v1())
    };
    // `not` is owned here when the truth of what it reads is known in this
    // walk: a Bool, an Integer, an `and`/`or` over them, or a Dynamic value.
    let mut negated = source.not_operand_node_v1(0);
    while let Some(inner) = negated.and_then(|node| source.not_operand_node_v1(node)) {
        negated = Some(inner);
    }
    let negated_truth = negated.is_some_and(|operand| {
        let node = &source.nodes()[operand];
        let site = node.site();
        node.binary().is_some_and(|binary|
            super::scalar_expression::is_logical_operator_v1(binary.operator()))
            || integer_operation_v1(&source, locals, operand)
            || matches!(node.source(), Node::Literal(
                crate::mir::resolved_semantics::ResolvedLiteralSourceV1::Integer(_)
                    | crate::mir::resolved_semantics::ResolvedLiteralSourceV1::Bool(_)))
            || matches!(locals.observe(site), Some(OrdinaryObservation::TrivialLocal(_, Some(_))))
            || locals.dynamic_invocation_result_reference_v1(site).is_some()
            || locals.loop_dynamic_reference_v1(site).is_some()
            || dynamic_get(site)
    });
    // `<local array>.get(i)` as a whole condition is truth-tested.
    let integer_root = source.nodes()[0].binary().is_some()
        && integer_operation_v1(&source, locals, 0);
    let original_profile = requests_condition(input, source.nodes()[0].site())
        || negated_truth
        || integer_root
        || dynamic_get(source.nodes()[0].site());
    let nested_call_profile = has_unconditional_nested_call_in_plan_v1(input, &source);
    // Original finite-input membership selects this owner before execution.
    // Other borrowed profiles keep their existing null-guard owner; a selected
    // finite-input failure never retries that owner.
    let mut entry_guard = Vec::new();
    if let Some(binary) = source.nodes().first().and_then(|node| node.binary()) {
        if binary.operator() == crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::Equal {
            for (read, null) in [(binary.lhs(), binary.rhs()), (binary.rhs(), binary.lhs())] {
                if !source.nodes().iter().any(|node| {
                    node.site() == null
                        && matches!(
                            node.source(),
                            Node::Literal(
                                crate::mir::resolved_semantics::ResolvedLiteralSourceV1::Null
                            )
                        )
                }) {
                    continue;
                }
                let Some((binding, root)) =
                    super::argument_expression::text_reference(input, locals, read)
                else {
                    continue;
                };
                let owned = OwnedExprSiteV1::new(input.owner(), source.nodes()[0].site().clone());
                if let Some(BorrowedCallArgumentsV1::FiniteEntryRead(original)) = actuals(
                    &owned,
                    BorrowedCallActualRequestV1::FiniteEntryRead {
                        input,
                        plan: &source,
                        read,
                        binding,
                        root,
                    },
                )? {
                    if original.null_compare_v1().is_some() {
                        let Some(index) =
                            source.nodes().iter().position(|node| node.site() == read)
                        else {
                            return Ok(ConditionInstallationV1::Refused);
                        };
                        entry_guard.push((
                            index,
                            CheckedExpressionReferenceV1::FiniteEntry {
                                read: original,
                                exclusion: None,
                            },
                        ));
                    }
                }
            }
        }
    }
    let dynamic_scalar = source.nodes_outside_calls().any(|(_, node)| {
        let read = node.site();
        let returned = locals.dynamic_invocation_result_reference_v1(read).is_some()
            || locals.loop_dynamic_reference_v1(read).is_some();
        let formal = super::argument_expression::entry_formal_reference(input, locals, read).is_some();
        (returned || formal) && super::argument_expression::scalar_dynamic_demand_v1(input, locals, local_calls, read, !returned)
    });
    let selected = (original_profile || nested_call_profile)
        && (dynamic_scalar || selects(input, &source, locals, local_calls, integer_root));
    let known_scalar_reads = || {
        source.nodes_outside_calls().all(|(_, node)| {
            !matches!(node.source(), Node::Reference(_))
                || locals.current_scalar_read_v1(node.site(), local_calls).is_some()
        })
    };
    let static_operand = if !selected && prefix_known && known_scalar_reads() {
        local_call_flow::select_static_comparison_operand_v1(
            input, &source, homes, path_calls, actuals,
        )?
    } else {
        None
    };
    if entry_guard.is_empty()
        && !contains_local_home_field(input, &source, locals)
        && !selected
        && static_operand.is_none()
    {
        if prefix_known {
            locals.record_null_comparison_evidence_v1(&source, local_calls);
            if let Some(plan) =
                locals.observe_raw_null_condition_v1(&source, homes, local_calls, path_calls)
            {
                let candidate =
                    super::HomeExpressionPlanV1::observed_null_condition_v1(source, plan);
                let mut pending = locals.expression_installation();
                if !pending.approve(&candidate) {
                    return Ok(ConditionInstallationV1::Refused);
                }
                pending.commit();
            }
        }
        return Ok(ConditionInstallationV1::Unselected);
    }
    if !prefix_known {
        return Ok(ConditionInstallationV1::Refused);
    }
    let installed = install_source(
        input,
        source,
        &entry_guard,
        static_operand,
        locals,
        homes,
        local_calls,
        path_calls,
        fields,
        actuals,
    )?;
    Ok(match installed {
        Some(frame) => ConditionInstallationV1::Installed(frame),
        None => ConditionInstallationV1::Refused,
    })
}

pub(super) fn observe_loop<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: &Rc<crate::mir::builder::RetainedCallableLoopSourceV1>,
    locals: &PrefixLocalFlow<'_>,
    homes: &[LiveHomeV1],
    local_calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut BTreeSet<OwnedExprSiteV1>,
    fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    actuals: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<Option<Rc<CheckedBoolConditionFrameV1>>, E> {
    if !locals.in_source_loop_v1() {
        return Ok(None);
    }
    let Some(condition) = source.condition_source_v1(input) else {
        return Ok(None);
    };
    // Lend original actuals at the verified Header before lending the Call
    // result. Effectful argument frames and path calls are committed only
    // after the condition has been selected.
    if condition.children_always_known_v1() {
        let root = condition.root().expression_site();
        if let Some(root) = root {
            super::branch::stage_subtree_call_actuals(
                input, root.node(), locals, true, homes, |_| true, actuals,
            )?;
        }
    }
    let Some(frame) = install_source(
        input,
        Rc::clone(condition),
        &[],
        None,
        locals,
        homes,
        local_calls,
        path_calls,
        fields,
        actuals,
    )?
    else {
        return Ok(None);
    };

    if condition.has_conditional_children_v1() {
        return Ok(Some(frame));
    }

    // A LoopCondition's call nodes are retained by its BoolCondition owner,
    // while their argument purposes live as separate checked expression
    // frames. Stage those frames here so conditional calls can reuse them at
    // their original reach without asking the completed root-flow inventory.
    let Ok(statement) = input.source().exact_stmt(source.site()) else {
        return Ok(None);
    };
    for call in frame.calls() {
        let root = OwnedExprSiteV1::new(input.owner(), call.site().site().clone());
        super::local_call_flow::stage_argument_expressions(
            input,
            &statement,
            &root,
            locals,
            true,
            homes,
            local_calls,
            path_calls,
            fields,
            actuals,
        )?;
    }
    Ok(Some(frame))
}

fn install_source<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: Rc<ExpressionSourcePlanV1>,
    source_references: &[(usize, CheckedExpressionReferenceV1)],
    static_operand: Option<LocalCallObservationV1>,
    locals: &PrefixLocalFlow<'_>,
    homes: &[LiveHomeV1],
    local_calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut BTreeSet<OwnedExprSiteV1>,
    fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    actuals: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<Option<Rc<CheckedBoolConditionFrameV1>>, E> {
    local_call_flow::select_condition_actuals_v1(
        input, &source, locals, local_calls, path_calls,
        |statement, local_calls, path_calls| {
            qualify_source_v1(
                input, &source, source_references, static_operand, locals, homes,
                local_calls, path_calls, fields, actuals, statement,
            )
        },
    )
}

fn qualify_source_v1<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: &Rc<ExpressionSourcePlanV1>,
    source_references: &[(usize, CheckedExpressionReferenceV1)],
    mut static_operand: Option<LocalCallObservationV1>,
    locals: &PrefixLocalFlow<'_>,
    homes: &[LiveHomeV1],
    local_calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut BTreeSet<OwnedExprSiteV1>,
    fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    actuals: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
    statement: Option<&crate::mir::compiler::located::LocatedStmtV1<'_>>,
) -> Result<Option<Rc<CheckedBoolConditionFrameV1>>, E> {
    use crate::mir::resolved_value_profile::{expression_class::ExpressionValueClassV1, expression_projection::ExpressionLeafClassV1};
    use super::expression_plan::CheckedScalarReferenceV1 as Scalar;
    let Some(prepared) = super::expression_plan::prepare_expression_calls_v1(
        source,
        super::expression_plan::ExpressionLeafProfileV1::BoolCondition,
        &BTreeMap::new(),
        homes,
        &mut |site| {
            if static_operand
                .as_ref()
                .is_some_and(|call| call.site() == site)
            {
                return Ok(static_operand.take().map(ExpressionCallSourceV1::Ordinary));
            }
            match local_call_flow::issue_source_expression_call_v1(
                input, &source, site, homes, locals.local_aggregate_read_source_v1(source, site, homes),
                &mut |binding| locals.field_alias_call_path(binding),
                &mut |site, request| {
                    // The Core loan is checked before this request. Only the
                    // ordinary result needs the separately owned actuals.
                    if let (Some(statement), BorrowedCallActualRequestV1::DynamicInvocationSource { .. }) =
                        (statement, &request)
                    {
                        local_call_flow::stage_selected_call_actuals_v1(
                            input, statement, source, site, locals, homes,
                            local_calls, path_calls, fields, actuals,
                        )?;
                    }
                    actuals(site, request)
                },
            )? {
                Some(ExpressionCallSourceV1::Core(core)) if core.local_array_v1().is_some() => {
                    return Ok(Some(ExpressionCallSourceV1::Core(core)));
                }
                Some(ExpressionCallSourceV1::Ordinary(call))
                    if call.dynamic_invocation_result_lifecycle_v1().is_some() =>
                {
                    return Ok(Some(ExpressionCallSourceV1::Ordinary(call)));
                }
                _ => {}
            }
            match actuals(
                site,
                BorrowedCallActualRequestV1::ExpressionCoreSource {
                    input,
                    plan: source,
                },
            )? {
                Some(BorrowedCallArgumentsV1::ExpressionCoreSource(core)) => {
                    return Ok(Some(ExpressionCallSourceV1::Core(core)))
                }
                Some(_) => return Ok(None),
                None => {}
            }
            if let Some(call) = local_call_flow::issue_source_static_scalar_frame_call_v1(
                input, &source, site, homes, actuals,
            )? {
                return Ok(Some(ExpressionCallSourceV1::Ordinary(call)));
            }
            local_call_flow::issue_source_scalar_frame_call_v1(
                input,
                source,
                site,
                homes,
                &mut |binding| locals.field_alias_call_path(binding),
                actuals,
            )
            .map(|call| call.map(ExpressionCallSourceV1::Ordinary))
        },
    )?
    else {
        if crate::config::env::builder_debug_enabled() {
            eprintln!(
                "[condition] call preparation refused for {:?}",
                source.nodes()[0].site()
            );
        }
        return Ok(None);
    };
    let mut initial_references = source_references.to_vec();
    let owned = OwnedExprSiteV1::new(input.owner(), source.nodes()[0].site().clone());
    // Core inputs remain active; Ordinary Calls own their transferred children.
    for (index, node) in source.nodes().iter().enumerate() {
        if !prepared.is_active_reference(index)
            || initial_references
                .iter()
                .any(|(original, _)| *original == index)
        {
            continue;
        }
        if !matches!(node.source(), Node::Reference(_)) {
            continue;
        }
        if let Some(frame) = locals.nullable_result_reference_v1(node.site()) {
            initial_references.push((index, CheckedExpressionReferenceV1::NullableResult(frame)));
            continue;
        }
        if let Some(frame) = locals.dynamic_invocation_result_reference_v1(node.site()) {
            initial_references.push((
                index,
                CheckedExpressionReferenceV1::DynamicInvocationResult(frame),
            ));
            continue;
        }
        if let Some(read) = locals.loop_dynamic_reference_v1(node.site()) {
            initial_references.push((index, CheckedExpressionReferenceV1::LoopDynamic(read)));
            continue;
        }
        let Some((binding, root)) =
            super::argument_expression::entry_formal_reference(input, locals, node.site())
        else {
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[condition] reference {:?} has no stored-get, dynamic-result, loop or formal source", node.site());
            }
            continue;
        };
        let integer_order = locals.borrowed_integer_order_read(source, node.site(), root);
        let prefer_tagged =
            super::argument_expression::scalar_dynamic_demand_v1(input, locals, local_calls, node.site(), true);
        let proven_text = |site: &SourceExprSiteV1| {
            locals.static_text_reference(site).is_some() || locals.text_reference(site).is_some()
                || matches!(input.core().expression_source().literal(site),
                    Some(crate::mir::resolved_semantics::ResolvedLiteralSourceV1::String(_)))
        };
        // A truth test or a Text comparison reads the value itself: a finite
        // entry answers it only as that class, others need their runtime tag.
        let truth = source.boolean_context_node_v1(index);
        let text_compare = source.compares_with_proven_text_v1(index, proven_text);
        let required = if truth { Some(ExpressionValueClassV1::Bool) }
            else { text_compare.then_some(ExpressionValueClassV1::String) };
        if !prefer_tagged {
            if let Some(BorrowedCallArgumentsV1::FiniteEntryRead(read)) = actuals(
                &owned,
                BorrowedCallActualRequestV1::FiniteEntryRead {
                    input, plan: source, read: node.site(), binding, root,
                },
            )? {
                // The original signed entry already owns the checked Integer
                // view. Other ordering operands retain their runtime tag check.
                if (integer_order.is_none() || read.signed_only())
                    && read.leaf_class(None).is_some_and(|class|
                        required.is_none_or(|required| class == ExpressionLeafClassV1::Value(required)))
                {
                    initial_references.push((index, CheckedExpressionReferenceV1::FiniteEntry {
                        read, exclusion: None,
                    }));
                    continue;
                }
            }
        }
        if prefer_tagged || truth || integer_order.is_some() || text_compare
            || source.string_add_rhs_v1(node.site()).is_some_and(proven_text)
        {
            if let Some(BorrowedCallArgumentsV1::DynamicEntryRead(read)) = actuals(
                &owned,
                BorrowedCallActualRequestV1::DynamicEntryRead {
                    input, plan: source, read: node.site(), binding, root,
                    integer_order: integer_order.as_ref(),
                },
            )? {
                initial_references.push((index, CheckedExpressionReferenceV1::DynamicEntry(read)));
            }
        }
    }
    let mut installation = None;
    let plan = qualify_condition_expression_v1(
        prepared,
        &initial_references,
        &mut |site| locals.static_text_reference(site),
        &mut |site| locals.text_reference(site),
        &mut |site| {
            let Some(OrdinaryObservation::TrivialLocal(binding, Some(kind))) = locals.observe(site)
            else {
                return None;
            };
            if let Some(read) = locals.current_scalar_read_v1(site, local_calls) {
                Some(Scalar::Original(read))
            } else if locals.in_source_loop_v1() {
                None
            } else {
                Some(Scalar::Obligation { binding, kind })
            }
        },
        &mut |site| super::field_read::field_read_request(input, site, locals),
        &mut |plan| {
            let mut candidate = locals.expression_installation();
            if !candidate.approve(plan) {
                return false;
            }
            installation = Some(candidate);
            true
        },
        &mut |requests, demand| {
            Ok(fields
                .local_field_read(requests, demand)?
                .is_some_and(|results| {
                    results.len() == requests.len()
                        && results.iter().all(|result| {
                            matches!(
                                result,
                                LocalFieldReadResultV1::Scalar
                                    | LocalFieldReadResultV1::BorrowedObject(_)
                                    | LocalFieldReadResultV1::ArrayField(_)
                            )
                        })
                }))
        },
    )?;
    let Some(plan) = plan else {
        if crate::config::env::builder_debug_enabled() {
            eprintln!(
                "[condition] qualification refused for {:?}",
                source.nodes()[0].site()
            );
        }
        return Ok(None);
    };
    let frame = Rc::clone(
        plan.condition_frame()
            .expect("Bool qualifier retains its frame"),
    );
    installation
        .take()
        .expect("approved condition installation")
        .commit();
    drop(installation);
    path_calls.extend(frame.calls().iter().map(|call| call.site().clone()));
    local_calls.extend_from_slice(frame.calls());
    Ok(Some(frame))
}
