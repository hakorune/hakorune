//! The one evaluation of an original Return expression and the exit its kind selects.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::TerminalRelationV1;

/// The value is evaluated once; its class and the function's exit contract then
/// select the Text, Dynamic or scalar exit. `None` leaves the Return to the
/// terminals that hand on an existing value or call.
pub(in crate::mir::resolved_semantics::home_new_prefix) fn observe_return_expression_v1<
    E,
>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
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
    fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
) -> Result<Option<Result<TerminalRelationV1, super::super::HomePrefixUnavailableV1>>, E> {
    let Ok(value) = input
        .source()
        .child_expr_from_stmt(statement, super::super::ExprChildRoleV1::ReturnValue)
    else {
        return Ok(None);
    };
    use crate::mir::callable_result_representation::NormalReturnValueV1 as ReturnValue;
    let planned = input.planned_carrier_return_v1(statement.site());
    let materialize_scalar = planned.filter(|value| matches!(value, ReturnValue::I64 | ReturnValue::Bool | ReturnValue::Null));
    let stored_field = input.body_shape().is_some_and(|shape| {
        matches!(
            shape.expression_shape(value.site()),
            Some(crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { .. })
        )
    });
    let purpose = OwnedExprSiteV1::new(input.owner(), value.site().clone());
    let owns_inputs = matches!(actuals(
        &purpose,
        super::super::super::BorrowedCallActualRequestV1::CallEntryHomes(input),
    )?, Some(super::super::super::BorrowedCallArgumentsV1::CallEntryHomes { taken, instance_input: true, .. }) if !taken.is_empty());
    let owned_parameter_receiver = input
        .core()
        .method_call_source_v1(value.site())
        .is_some_and(|call| {
            use crate::mir::resolved_semantics::{
                BindingKindV1, ResolvedLexicalRefV1, ResolvedMethodCallReceiverSourceV1,
            };
            let ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding)) =
                call.receiver()
            else {
                return false;
            };
            input
                .core()
                .binding(binding)
                .is_some_and(|row| matches!(row.kind(), BindingKindV1::Parameter { .. }))
                && homes.iter().any(|home| home.is_stable_binding(binding))
        });
    // A call that takes a Home of this frame is evaluated here, whoever else
    // could name its result.
    let moves_inputs = owned_parameter_receiver || owns_inputs;
    let root_is_call = input.core().method_call_source_v1(value.site()).is_some();
    let unannotated = input.has_unannotated_result_v1();
    let borrowed_return = unannotated
        .then(|| {
            crate::mir::resolved_semantics::home_new_prefix::argument_expression::entry_formal_reference(
                input, locals, value.site(),
            )
        })
        .flatten();
    let refused = || {
        Some(Err(
            super::super::HomePrefixUnavailableV1::ReturnValueNotCovered(statement.site().clone()),
        ))
    };
    let Some(shape) = input.body_shape() else {
        return Ok(planned.and_then(|_| refused()));
    };
    let Ok(ledger) = input.forest().callable_source_ledger(input.owner()) else {
        return Ok(planned.and_then(|_| refused()));
    };
    let Ok(Some(source)) =
        crate::mir::resolved_value_profile::expression_plan::statement_expression_source_plan_v1(
            &ledger,
            shape,
            statement.site(),
        )
    else {
        return Ok(planned.and_then(|_| refused()));
    };
    use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
    let borrowed_materialization = if let Some((binding, root)) = borrowed_return {
        use crate::mir::resolved_semantics::home_new_prefix::{BorrowedCallActualRequestV1, BorrowedCallArgumentsV1};
        match actuals(&purpose, BorrowedCallActualRequestV1::ReturnEntryRead {
            input, plan: &source, read: value.site(), binding, root,
        })? {
            Some(BorrowedCallArgumentsV1::DynamicEntryRead(read)) => Some(read),
            _ => None,
        }
    } else { None };
    let materializes_dynamic = borrowed_materialization.is_some();
    // Instance calls name no static route, so an instance borrowed exit is
    // planned only when a value arrives for it to acquire.
    let instance = input.core().bindings().any(|(_, row)|
        row.kind() == crate::mir::resolved_semantics::BindingKindV1::Receiver);
    let planned = planned.filter(|value| !instance || *value != ReturnValue::Borrowed || materializes_dynamic);
    let declares_i64 = input.declares_i64_result_v1();
    let dynamic_source = !materializes_dynamic && (declares_i64 || unannotated) && matches!(
        actuals(&purpose, super::super::super::BorrowedCallActualRequestV1::DynamicInvocationSource {
            input, plan: &source,
        })?,
        Some(super::super::super::BorrowedCallArgumentsV1::DynamicInvocationSource { .. })
    );
    let checked_i64 = declares_i64 && dynamic_source;
    let mut root_argument_evaluation = false;
    if !moves_inputs {
        if let Some(call) = input.core().method_call_source_v1(value.site()) {
            use crate::mir::resolved_semantics::home_new_prefix::{
                BorrowedCallActualRequestV1, BorrowedCallArgumentsV1,
            };
            for argument in call.arguments() {
                if let Some(BorrowedCallArgumentsV1::ArgumentExpressionSource(loan)) = actuals(
                    &purpose,
                    BorrowedCallActualRequestV1::ArgumentExpressionSource(
                        input,
                        argument.ordinal(),
                        locals.current_scalar_read_v1(argument.site(), calls).as_ref(),
                    ),
                )? {
                    // Text arguments retain the checked evaluation even for a
                    // literal or reference, so the Call owns their preparation.
                    if loan.requires_text_v1()
                        || !matches!(
                            loan.plan().nodes().first().map(|node| node.source()),
                            Some(
                                crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::Literal(_)
                                    | crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::Reference(_)
                            )
                        )
                    {
                        root_argument_evaluation = true;
                    }
                }
            }
        }
    }
    let aggregate = locals.local_aggregate_read_source_v1(&source, &purpose, homes)
        .and_then(|core| core.scalar_read_result_class_v1().map(|class| (core, class)));
    let root_call_class = if !root_is_call || moves_inputs || aggregate.is_some() {
        None
    } else {
        match actuals(
            &purpose,
            super::super::super::BorrowedCallActualRequestV1::StaticScalarReturnArguments(&source),
        )? {
            Some(super::super::super::BorrowedCallArgumentsV1::SourceResult {
                loan: super::super::super::LocalCallResultSourceV1::Ordinary(loan),
                ..
            }) if loan.static_source().is_some_and(|original| {
                original.is_scalar_return_source_v1(&source)
                    || unannotated && loan.result().is_carrier()
                        && original.is_return_root_v1(&source)
            }) =>
            {
                Some(loan.result())
            }
            _ => None,
        }
    };
    // A Core call names its own result even when it is not a scalar one.
    let mut core_call = aggregate.is_some();
    let root_core = if !root_is_call || moves_inputs || aggregate.is_some() || materializes_dynamic
        || checked_i64 || root_call_class.is_some() {
        aggregate
    } else {
        use crate::mir::resolved_semantics::home_new_prefix::{
            BorrowedCallActualRequestV1, BorrowedCallArgumentsV1,
        };
        match actuals(
            &purpose,
            BorrowedCallActualRequestV1::ExpressionCoreSource {
                input,
                plan: &source,
            },
        )? {
            Some(BorrowedCallArgumentsV1::ExpressionCoreSource(core)) => {
                core_call = true;
                core.scalar_read_result_class_v1().map(|class| (core, class))
            }
            _ => None,
        }
    };
    let core_result_class = root_core.as_ref().map(|(_, class)| *class);
    // The unannotated Return uses the exact Core or ordinary call result
    // when that source has been proved. A Dynamic candidate alone cannot
    // replace a known result (e.g. the length of a checked Text receiver).
    let returns_owned_carrier = unannotated
        && root_call_class.is_some_and(super::super::super::LocalCallResultClassV1::is_carrier);
    let dynamic_return = materializes_dynamic
        || checked_i64
        || returns_owned_carrier
        || (unannotated && dynamic_source && root_is_call && !moves_inputs
            && root_call_class.is_none() && !core_call);
    let root_core = root_core.map(|(core, _)| core);
    let mut field_seeds =
        super::super::super::field_read::text_field_seeds_v1(input, &source, locals, fields);
    // The field a Return names itself: an element of a stored Map is read
    // through its checked get, and only this object's own field is its text.
    let mut root = 0;
    while let Some(tail) = source.transparent_tail_node_v1(root) {
        root = tail;
    }
    let mut foreign_root_field = false;
    if matches!(source.nodes()[root].source(), crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::Shape(
        crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { .. })) {
        if let Some(request) = super::super::super::field_read::expression_field_read_request(
            input, &source, source.nodes()[root].site(), locals)
        {
            if matches!(request.received, Some(crate::mir::resolved_semantics::home_new_prefix::ReceivedFieldReadRequestV1::StoredMapGet { .. })) {
                if let Some(seed) = super::super::super::field_read::probed_text_field_seed_v1(&source, &request, fields)? {
                    field_seeds.insert(root, seed);
                }
            } else {
                foreign_root_field = input.core().binding(request.receiver).is_none_or(|binding|
                    binding.kind() != crate::mir::resolved_semantics::BindingKindV1::Receiver);
            }
        }
    }
    // The complete Return evaluation borrows its Call and field leaves from
    // their existing source issuers and retains their ordered cleanup proof.
    let planned_class = planned.and_then(|value| match value {
        ReturnValue::I64 => Some(Class::I64),
        ReturnValue::Bool => Some(Class::Bool),
        ReturnValue::Null => Some(Class::Null),
        ReturnValue::Borrowed | ReturnValue::TextLiteral => Some(Class::Dynamic),
        ReturnValue::Unknown => None,
    });
    let carried = match planned_class {
        Some(class) => class == Class::Dynamic,
        None => dynamic_return || core_result_class == Some(Class::Dynamic)
            || root_call_class == Some(crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::OwnedDynamic),
    };
    let prepared = prepare_value_evaluation_v1(
        input,
        std::rc::Rc::clone(&source),
        crate::mir::resolved_semantics::home_new_prefix::expression_plan::SelectedReadsV1 {
            operand_below_root: true,
            dynamic_result: carried,
            ..Default::default()
        },
        &purpose,
        locals,
        homes,
        calls,
        actuals,
        None,
        &field_seeds,
        root_core,
        borrowed_materialization,
        &mut |site| {
            super::super::super::field_read::expression_field_read_request(
                input, &source, site, locals,
            )
        },
    )?;
    // A carried exit hands a Dynamic carrier to the caller; others hand a
    // known value. The declaration's plan may carry a Text literal in it.
    let prepared = prepared.and_then(|(mut evaluation, requests)| {
        if planned == Some(ReturnValue::TextLiteral)
            && !std::rc::Rc::make_mut(&mut evaluation).carry_text_literal_v1()
        {
            return Err("return-text-literal-root");
        }
        Ok((evaluation, requests))
    });
    let taken: &[Class] = if carried { &[Class::Dynamic] } else { &[Class::I64, Class::Bool, Class::String] };
    let prepared = crate::mir::resolved_semantics::home_new_prefix::expression_plan::take_value_classes_v1(prepared, taken);
    let (mut evaluation, requests) = match prepared {
        Ok(prepared) => prepared,
        Err(reason) => {
            if crate::config::env::builder_debug_enabled() {
                eprintln!(
                    "[scalar-return] owner={:?} declined: {reason}",
                    input.owner()
                );
            }
            // An all-Integer expression has no other terminal to go to.
            use crate::mir::resolved_value_profile::{
                expression_class::ExpressionValueClassV1 as Operand,
                expression_projection::{project_expression_class_v1, ExpressionLeafClassV1 as Leaf},
            };
            let integer_source = project_expression_class_v1(&source, |index| {
                match locals.current_scalar_read_v1(source.nodes()[index].site(), calls) {
                    Some(read) if read.kind() == crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind::Integer =>
                        Leaf::Value(Operand::I64),
                    _ => Leaf::Unresolved,
                }
            }) == Some(Operand::I64);
            return Ok(if planned.is_some() || integer_source { refused() } else { None });
        }
    };
    use crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1 as Leaf;
    if planned_class.is_some_and(|class| evaluation.root_class() != Leaf::Value(class)) {
        return Ok(refused());
    }
    let text = planned.is_none() && !dynamic_return && evaluation.root_class() == Leaf::Value(Class::String);
    // A Text the locals already hold leaves with the caller as it is.
    if text && (foreign_root_field || locals.text_reference(value.site()).is_some()
        || !source.children_always_known_v1())
    {
        return Ok(None);
    }
    if let Some(scalar) = materialize_scalar {
        std::rc::Rc::make_mut(&mut evaluation).scalar_carrier_return = Some(scalar);
    }
    // Qualified scalar Core operands keep their acquisition and Fault duties
    // in the shared evaluation; other terminal owners retain their boundary.
    if !text && root_is_call && !moves_inputs && planned.is_none() && !dynamic_return
        && !root_argument_evaluation
        && core_result_class.is_none()
        && root_call_class.is_none()
        && evaluation.requires_fault_frame_v1(true, |_| None)
    {
        return Ok(None);
    }
    // A value already available at this point needs no new evaluation.
    // Every computation uses the shared expression writer.
    if !text && planned.is_none() && !materializes_dynamic
        && evaluation.operations().is_empty()
        && evaluation.calls().is_empty()
        && evaluation.cores().is_empty()
        && evaluation.owned_result_nodes().is_empty()
        && requests.is_empty()
        && matches!(source.nodes().first().map(|node| node.source()),
            Some(crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::Literal(_)
                | crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::Reference(_)))
    {
        return Ok(None);
    }

    if !text && stored_field {
        // Only an integer field belongs to this scalar lane; Text and others keep theirs.
        let probed = fields.local_field_read(
            &requests,
            super::super::super::LocalFieldReadDemandV1::SourceExpression {
                probe: true,
                plan: std::rc::Rc::clone(&source),
            },
        )?;
        if !probed.as_deref().is_some_and(|rows| {
            rows.iter()
                .all(|row| matches!(row, super::super::super::LocalFieldReadResultV1::Scalar))
        }) {
            return Ok(None);
        }
    }
    if !requests.is_empty() {
        let Some(candidate) =
            super::super::super::HomeExpressionPlanV1::terminal_fields_v1(&evaluation, &requests)
        else {
            return Ok(refused());
        };
        let mut installation = locals.expression_installation();
        if !installation.approve(&candidate) {
            return Ok(refused());
        }
        if fields
            .local_field_read(
                &requests,
                super::super::super::LocalFieldReadDemandV1::SourceExpression {
                    probe: false,
                    plan: source,
                },
            )?
            .is_none()
        {
            return Ok(refused());
        }
        installation.commit();
    }
    if unannotated && (dynamic_return || planned.is_some()) {
        let materialize = evaluation.materializes_dynamic_root_v1();
        let relation = if (evaluation.owned_result_nodes().contains(&0) || materialize)
            && evaluation.reference_coverage_is_exact()
        {
            Ok(TerminalRelationV1::Value(TerminalValueReturnV1::issue(
                input.owner(),
                statement.site().clone(),
                value.site().clone(),
                TerminalReturnedSourceV1::DynamicExpression { source: evaluation, materialize },
            )))
        } else {
            Err(super::super::HomePrefixUnavailableV1::ReturnValueNotCovered(
                statement.site().clone(),
            ))
        };
        return Ok(Some(relation));
    }
    if text {
        return Ok(Some(Ok(TerminalRelationV1::Value(TerminalValueReturnV1::issue(
            input.owner(),
            statement.site().clone(),
            value.site().clone(),
            TerminalReturnedSourceV1::TextExpression(evaluation),
        )))));
    }
    Ok(Some(
        TerminalScalarReturnV1::issue(
            input.owner(),
            statement.site().clone(),
            value.site().clone(),
        )
        .with_evaluation_v1(evaluation, dynamic_return)
        .map(TerminalRelationV1::Scalar)
        .ok_or_else(|| {
            super::super::HomePrefixUnavailableV1::ReturnValueNotCovered(statement.site().clone())
        }),
    ))
}
