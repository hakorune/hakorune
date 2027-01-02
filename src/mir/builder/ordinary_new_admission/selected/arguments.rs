//! Physical materialization of one prepared claim's argument rows. This is
//! the sole argument-value owner inside the selected `new` admission: it
//! validates the row/source relation, then emits the physical operand for
//! each kind — never a second issuer of argument meaning.
use super::{expression_value, freeze, terminal_call};
use crate::mir::builder::normal_callable_semantic_lowering_state::CallableSemanticLoweringState;
use crate::mir::instruction::BirthArgumentV1;
use crate::mir::normal_callable_semantic_package::{
    CallValidationContextV1, EmittedNewArgumentV1, EmittedNewExpressionV1,
    ExpressionCallTransientPrefixV1, OrdinaryNewClaimLedgerV1, SelectedNewArgumentKindV1,
    OrdinaryNewTrivialArgumentV1,
};
use crate::mir::{MirBuilder, MirInstruction};
use std::cell::RefCell;
use std::rc::Rc;
#[path = "argument_cleanup.rs"]
mod cleanup;
pub(super) use cleanup::{finish_new_arguments_v1, temporary_ends_v1};

pub(super) fn materialize_arguments(
    builder: &mut MirBuilder,
    state: &RefCell<CallableSemanticLoweringState>,
    ledger: &OrdinaryNewClaimLedgerV1,
    site: &crate::mir::resolved_semantics::OwnedExprSiteV1,
    arity: usize,
    rows: &[OrdinaryNewTrivialArgumentV1],
    consume_receiver: &dyn Fn(
        &crate::mir::normal_callable_semantic_package::LexicalInstanceCallDispositionRowV1,
    ) -> Result<(), String>,
    static_source: Option<&dyn terminal_call::ExpressionSourceEmissionPortV1>,
    inherited: &[crate::mir::normal_callable_semantic_package::HomeCleanupActionV1],
    bindings: &mut Vec<(crate::mir::BasicBlockId, MirInstruction)>,
) -> Result<Vec<EmittedNewArgumentV1>, String> {
    validate_argument_rows_v1(site.owner(), site, arity, rows)?;
    let mut arguments = Vec::with_capacity(rows.len());
    for row in rows {
        if let SelectedNewArgumentKindV1::Expression { evaluation } = row.kind() {
            let inherited = ExpressionCallTransientPrefixV1::for_prepared_new_argument_v1(
                row,
                &arguments,
                rows,
                inherited,
                CallValidationContextV1::Lowering(ledger),
            )?;
            let mut expression = expression_value::emit(
                builder,
                state,
                ledger,
                evaluation,
                Some(&inherited), None, None,
                &mut |builder, state, call, acquired, values, bindings| {
                    terminal_call::emit_expression_call_with_prefix(
                        builder,
                        state,
                        ledger,
                        evaluation,
                        call,
                        acquired,
                        values,
                        bindings,
                        consume_receiver,
                        static_source,
                        Some(&inherited),
                        None,
                    )
                },
            )?;
            if !expression.value.as_operand()?.is_text() || expression.purpose_acquisition.is_some()
            {
                return Err(freeze("argument-source-unavailable"));
            }
            let (terminal, continuation) = if expression.body.string_acquisitions_v1().is_empty() {
                expression_value::finish_value_continuation_v1(builder, &mut expression.body)?
            } else {
                expression_value::finish_deferred_argument_continuation(builder, &mut expression)?
            };
            let payload = BirthArgumentV1::Text(expression.value.as_operand()?.clone());
            let body = expression.body;
            let acquired = body.string_acquisitions_v1();
            let packet = Rc::new(EmittedNewExpressionV1::new(
                Rc::clone(evaluation),
                body.values,
                body.calls,
                body.path_reads,
                body.reference_reads,
                acquired,
                body.entry,
                body.inline_range,
                terminal,
                continuation,
                body.bindings,
            ));
            packet.validate_emitted_v1(
                row,
                &payload,
                ledger,
                builder
                    .function_state
                    .current_function
                    .as_ref()
                    .ok_or_else(|| freeze("no-function"))?,
                Some(&inherited),
            )?;
            arguments.push(EmittedNewArgumentV1::new_v1(
                row.clone(),
                payload,
                None,
                Some(packet),
            ));
            continue;
        }
        let value = match row.kind() {
            SelectedNewArgumentKindV1::Integer(value) => {
                crate::mir::builder::emission::constant::emit_integer_recorded(builder, *value)
                    .map(|value| value.into_recorded_value(bindings))
            }
            SelectedNewArgumentKindV1::Bool(value) => {
                crate::mir::builder::emission::constant::emit_bool_recorded(builder, *value)
                    .map(|value| value.into_recorded_value(bindings))
            }
            SelectedNewArgumentKindV1::Null => {
                crate::mir::builder::emission::constant::emit_null_recorded(builder)
                    .map(|value| value.into_recorded_value(bindings))
            }
            SelectedNewArgumentKindV1::Local { binding }
            | SelectedNewArgumentKindV1::Handle { binding }
            | SelectedNewArgumentKindV1::BoundValue { binding } => {
                let value = state.borrow()
                    .value_for_exact_binding(site.owner(), *binding)
                    .map_err(|_| freeze("argument-binding-unavailable"))?;
                // An explicit `move x` actual observes `x` at the move's operand
                // site; the state validates that site is a read of this binding.
                let operand =
                    crate::mir::resolved_semantics::SourcePathV1::from_node(row.site().node())
                        .child(crate::mir::resolved_semantics::SourcePathSegmentV1::Operand)
                        .expr();
                let observed = state.borrow().actual_variable_site(row.site().node(), operand.node());
                state.borrow_mut()
                    .observe_variable_site(observed, *binding, value)
                    .map_err(|_| freeze("argument-local-observation"))?;
                Ok(value)
            }
            // `QualifiedStaticCall` is a provider-`new`-only row sealed by
            // the Birth construction plan; the selected `local x = new`
            // lane never admits it. A row reaching this owner is issuer
            // drift, not a supported actual.
            SelectedNewArgumentKindV1::Expression { .. }
            | SelectedNewArgumentKindV1::QualifiedStaticCall { .. } => {
                return Err(freeze("argument-kind-provider-only"))
            }
            SelectedNewArgumentKindV1::I64Field { object } => {
                // The read site is this row's exact `FieldAccess`
                // expression site; the staged issuer proof under it is
                // taken once and must resolve to the receiver's live value.
                let read_site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(
                    site.owner(),
                    row.site().clone(),
                );
                let (base, source) = ledger.take_argument_field_read(
                    &read_site,
                    *object,
                    |binding, receiver_site| {
                        let value = state.borrow_mut()
                            .read_variable(receiver_site)
                            .map_err(|_| freeze("argument-field-observation"))?;
                        let expected = state.borrow()
                            .value_for_exact_binding(site.owner(), binding)
                            .map_err(|_| freeze("argument-binding-unavailable"))?;
                        if value != expected {
                            return Err(freeze("argument-field-binding-drift"));
                        }
                        Ok(value)
                    },
                )?;
                let block = builder
                    .function_state
                    .current_block
                    .ok_or_else(|| freeze("no-block"))?;
                let (ty, compatibility) = source
                    .raw_projection_v1()
                    .ok_or_else(|| freeze("argument-field-observation"))?;
                if compatibility.is_some() {
                    return Err(freeze("argument-field-observation"));
                }
                let (dst, (_, instruction)) =
                    builder.append_object_field_read_v1(base, source.field(), None)?;
                builder.function_state.type_ctx.value_types.insert(dst, ty);
                bindings.push((block, instruction.clone()));
                ledger.record_argument_field_read(&read_site, block, instruction, &source)?;
                Ok(dst)
            }
        }?;
        let read = row
            .field_array_read()
            .map(|source| {
                state.borrow_mut().field_array_read_argument_v1(
                    source,
                    builder
                        .function_state
                        .current_function
                        .as_ref()
                        .ok_or_else(|| freeze("no-function"))?,
                    value,
                )
            })
            .transpose()?;
        arguments.push(EmittedNewArgumentV1::new_v1(
            row.clone(),
            BirthArgumentV1::Value(value),
            read,
            None,
        ));
    }
    Ok(arguments)
}

fn validate_argument_rows_v1(
    owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
    new_site: &crate::mir::resolved_semantics::OwnedExprSiteV1,
    arity: usize,
    rows: &[OrdinaryNewTrivialArgumentV1],
) -> Result<(), String> {
    if rows.len() != arity {
        return Err(freeze("argument-row-count"));
    }
    let mut sites = std::collections::BTreeSet::new();
    for (index, row) in rows.iter().enumerate() {
        let ordinal = u32::try_from(index).map_err(|_| freeze("argument-ordinal-overflow"))?;
        if row.owner() != owner
            || row.new_site() != new_site
            || row.ordinal() != ordinal
            || !sites.insert(row.site().clone())
        {
            return Err(freeze("argument-row-drift"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::resolved_semantics::{
        FunctionOwnerIssuerV1, SourceExprSiteV1, SourceNodeSiteV1, SourcePathSegmentV1,
    };
    use crate::mir::ValueId;

    fn site(segments: Vec<SourcePathSegmentV1>) -> crate::mir::resolved_semantics::OwnedExprSiteV1 {
        let mut issuer = FunctionOwnerIssuerV1::new_for_compilation().expect("owner issuer");
        crate::mir::resolved_semantics::OwnedExprSiteV1::new(
            issuer.issue().expect("owner"),
            SourceExprSiteV1::from_node(SourceNodeSiteV1::from_segments(segments)),
        )
    }

    fn integer_row(
        new_site: &crate::mir::resolved_semantics::OwnedExprSiteV1,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
        ordinal: u32,
        argument: SourceExprSiteV1,
    ) -> OrdinaryNewTrivialArgumentV1 {
        OrdinaryNewTrivialArgumentV1::new(
            owner,
            new_site.clone(),
            ordinal,
            argument,
            SelectedNewArgumentKindV1::Integer(1),
        )
    }

    #[test]
    fn selected_new_argument_rows_reject_malformed_source_relations() {
        let new_site = site(vec![SourcePathSegmentV1::Body(0)]);
        let argument = SourceExprSiteV1::from_node(SourceNodeSiteV1::from_segments(vec![
            SourcePathSegmentV1::Body(0),
            SourcePathSegmentV1::Argument(0),
        ]));
        let valid = integer_row(&new_site, new_site.owner(), 0, argument.clone());
        assert!(
            validate_argument_rows_v1(new_site.owner(), &new_site, 1, &[])
                .unwrap_err()
                .contains("argument-row-count")
        );
        assert!(validate_argument_rows_v1(
            new_site.owner(),
            &new_site,
            2,
            &[
                valid.clone(),
                integer_row(&new_site, new_site.owner(), 1, argument)
            ],
        )
        .unwrap_err()
        .contains("argument-row-drift"));
        let foreign_site = site(vec![SourcePathSegmentV1::Body(1)]);
        assert!(validate_argument_rows_v1(
            new_site.owner(),
            &new_site,
            1,
            &[integer_row(
                &new_site,
                foreign_site.owner(),
                0,
                valid.site().clone()
            )],
        )
        .unwrap_err()
        .contains("argument-row-drift"));
        assert!(validate_argument_rows_v1(
            new_site.owner(),
            &new_site,
            1,
            &[integer_row(
                &new_site,
                new_site.owner(),
                1,
                valid.site().clone()
            )],
        )
        .unwrap_err()
        .contains("argument-row-drift"));
    }

}
