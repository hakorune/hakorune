//! Original ReturnValue evaluates once and retains its result across cleanup.
use crate::mir::resolved_semantics::OperationSiteV1;
use super::expression_value;
use crate::mir::builder::ExpressionOwnedTemporaryV1;
use crate::mir::normal_callable_semantic_package::CarrierHandoffV1;
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1;
use std::rc::Rc;

pub(in crate::mir::builder) fn emit(
    builder: &mut MirBuilder,
    state: &RefCell<CallableSemanticLoweringState>,
    ledger: &OrdinaryNewClaimLedgerV1,
    source: Rc<CheckedExpressionEvaluationV1>,
    consume_receiver: &dyn Fn(
        &crate::mir::normal_callable_semantic_package::LexicalInstanceCallDispositionRowV1,
    ) -> Result<(), String>,
    static_source: Option<&dyn terminal_call::ExpressionSourceEmissionPortV1>,
) -> Result<ValueId, String> {
    let owner = source.source().owner();
    let site = source.source().root().statement().clone();
    use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
    // R16: a scalar root is an i64 or a Bool; only the operand spelling differs.
    let dynamic_root = matches!(source.root_class(),
        crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1::Value(Class::Dynamic));
    let (text, bool_root) = match source.root_class() {
        crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1::Value(
            Class::String,
        ) => (true, false),
        crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1::Value(
            Class::I64 | Class::Dynamic | Class::Null,
        ) => (false, false),
        crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1::Value(
            Class::Bool,
        ) => (false, true),
        _ => return Err(freeze("expression/residence-root")),
    };
    use crate::mir::normal_callable_semantic_package::ReturnValuePreparationV1 as Preparation;
    let owned_carrier = ledger.owned_carrier_materialization_v1(owner, &site).is_some();
    let preparation = ledger.return_value_preparation_v1(&source);
    let mut prepared_root = ledger
        .expression_root_cleanup_v1(&source)?
        .map(|(operations, faults)| {
            let graph = root_graph::prepare_root_cleanup_graph_v1(
                builder,
                &mut *state.borrow_mut(),
                &mut RawRootGraphWriterV1,
                operations,
                &faults,
                ledger.expression_requires_fault_frame_v1(&source)?,
            )?;
            Ok::<_, String>((graph, faults))
        })
        .transpose()?;
    let mut emit_call =
        |builder: &mut MirBuilder,
         state: &RefCell<CallableSemanticLoweringState>,
         call: &crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1,
         acquired: &[(OperationSiteV1, ExpressionOwnedTemporaryV1)],
         values: &[Option<
            crate::mir::normal_callable_semantic_package::EvaluatedExpressionValueV1,
        >],
         bindings: &mut Vec<(BasicBlockId, MirInstruction)>| {
            terminal_call::emit_expression_call(
                builder,
                state,
                ledger,
                &source,
                call,
                acquired,
                values,
                bindings,
                consume_receiver,
                static_source,
            )
        };
    let mut expression = if dynamic_root {
        expression_value::emit(
            builder, state, ledger, &source, None, None, None,
            &mut |builder, state, call, acquired, values, bindings| {
                terminal_call::emit_expression_call_with_dynamic_and_argument_frames(
                    builder, state, ledger, &source, call, acquired, values, bindings,
                    consume_receiver, static_source, &[], None, None,
                )
            },
        )?
    } else if let Some((root, _)) = &prepared_root {
        let continuation = root
            .bindings
            .iter()
            .find(|(block, instruction)| {
                *block == root.clean
                    && matches!(
                        instruction,
                        MirInstruction::Invoke { .. }
                            | MirInstruction::Branch { .. }
                            | MirInstruction::Return { .. }
                            | MirInstruction::Jump { .. }
                    )
            })
            .cloned()
            .ok_or_else(|| freeze("root-fault-sequence-shape"))?;
        expression_value::emit(
            builder,
            state,
            ledger,
            &source, None, None, Some((continuation, root.acquisition_fault)),
            &mut emit_call,
        )?
    } else {
        expression_value::emit(builder, state, ledger, &source, None, None, None, &mut emit_call)?
    };
    match preparation {
        Preparation::AcquireCarrier =>
            expression_value::materialize_carrier_return_v1(builder, &mut expression, &source)?,
        Preparation::CheckInteger =>
            expression_value::check_i64_destination_v1(builder, &mut expression)?,
        Preparation::SnapshotText =>
            expression_value::materialize_text_root(builder, &mut expression, true, &source)?,
        Preparation::None => {}
    }
    let (terminal, continuation) = if text {
        expression_value::finish_residence_with_displaced_continuation(
            builder,
            &mut expression,
            None,
        )?
    } else if owned_carrier {
        let crate::mir::instruction::StringInvokeOperand::DynamicCarrier(carrier) = expression.value.as_operand()? else {
            return Err(freeze("expression/return-carrier-origin"));
        };
        expression_value::finish_carrier_handoff(builder, &mut expression.body, *carrier, None, CarrierHandoffV1::Pending)?
    } else {
        expression_value::finish_scalar_continuation(builder, &mut expression)?
    };
    let value = if bool_root && !owned_carrier {
        // A Bool root is evaluated as its own value class, never as an operand.
        match &expression.value {
            crate::mir::normal_callable_semantic_package::EvaluatedExpressionValueV1::Bool(
                value,
            ) => *value,
            _ => return Err(freeze("expression/residence-root")),
        }
    } else {
        match expression.value.as_operand()? {
            crate::mir::instruction::StringInvokeOperand::OwnedString(value) if text => *value,
            crate::mir::instruction::StringInvokeOperand::DynamicCarrier(value) if owned_carrier => *value,
            crate::mir::instruction::StringInvokeOperand::NormalInteger(value) if !text && !owned_carrier => *value,
            _ => return Err(freeze("expression/residence-root")),
        }
    };
    if let Some((root, _)) = &mut prepared_root {
        RawRootGraphWriterV1.append_terminated(
            builder,
            root.return_block,
            MirInstruction::Return { value: Some(value) },
            &mut root.bindings,
        )?;
        root.bindings.rotate_right(1);
        let ingress = match &terminal {
            Some(terminal) => terminal.clone(),
            None => {
                root_graph::separate_plain_entry_v1(builder, &mut *state.borrow_mut())?;
                RawRootGraphWriterV1.emit_current(
                    builder,
                    MirInstruction::Jump {
                        target: root.clean,
                        edge_args: None,
                    },
                )?
            }
        };
        root.bindings.push(ingress);
    }
    ledger.retain_return_expression_v1(
        source,
        value,
        expression.body,
        terminal,
        continuation,
        expression.purpose_acquisition,
        builder
            .function_state
            .current_function
            .as_ref()
            .ok_or_else(|| freeze("no-function"))?,
    )?;
    emit_root_home_exit(builder, &mut state.borrow_mut(), ledger, owner, &site, value, prepared_root)
}
