//! Finished correspondence for original tagged String operands.
use super::*;

impl FinalizedRootSourceHandoffV1 {
    /// Original tagged operands remain tied to their selected operation and side.
    pub(in crate::mir) fn with_finished_tagged_read_operands_v1(
        &self, owner: FunctionOwnerIdV1, function: &MirFunction,
        mut visit: impl FnMut(BindingRefV1, ValueId, usize, (BasicBlockId, usize), bool) -> Result<(), String>,
    ) -> Result<(), String> {
        self.ledger.with_finished_projection(owner, |symbol, projection| {
            if symbol != function.signature.name { return Err(freeze("finished-copy/owner")); }
            let context = CallValidationContextV1::Finalized(self);
            let mut project_operand = |original: &(BasicBlockId, MirInstruction), side: usize, formal| {
                let finished = if original.1.dst_value().is_some() {
                    projection.relation_binding(function, original)?
                        .ok_or_else(|| freeze("bool-condition/finished-compare"))?
                } else {
                    projection.required_effect_binding(function, original)?
                };
                let value = match &finished.1 {
                    MirInstruction::Compare {
                        op: crate::mir::CompareOp::DynamicScalarEquality { .. }, lhs, rhs, ..
                    } => [*lhs, *rhs].get(side).copied(),
                    MirInstruction::Invoke { operation: InvokeOperation::String(operation), .. } =>
                        match operation.operands().into_iter().nth(side) {
                            Some(crate::mir::instruction::StringInvokeOperand::Dynamic(value)) => Some(*value),
                            _ => None,
                        },
                    MirInstruction::Invoke { operation: InvokeOperation::DynamicTruthy { carrier }, .. } =>
                        (side == 0).then_some(*carrier),
                    _ => None,
                }.ok_or_else(|| freeze("bool-condition/finished-compare"))?;
                let coordinate = super::super::finalized_source_projection::find_finished_producer(symbol, &finished, function)?;
                let checks_text = matches!(finished.1, MirInstruction::Invoke {
                    operation: InvokeOperation::String(crate::mir::instruction::StringInvokeOperation::Materialize { .. }), ..
                });
                visit(formal, value, side, coordinate, checks_text)
            };
            self.ledger.visit_finished_tagged_condition_operands_v1(
                owner, context, function, projection, &mut project_operand,
            )?;
            context.with_local_call_group_tree_v2(owner, |groups| {
                for group in groups {
                    if let Some(packet) = group.initializer() {
                        group.validate_recorded_in_context(context, function, Some(projection))?;
                        packet.visit_tagged_read_operands_v1(
                            context, function, projection, &mut project_operand,
                        )?;
                        if let Some((binding, formal)) = packet.checked_text_operand_v1()? {
                            project_operand(binding, 0, formal)?;
                        }
                    } else if let Some(append) = group.owned_array_append() {
                        for packet in append.expressions_v1() {
                            group.validate_recorded_in_context(context, function, Some(projection))?;
                            packet.visit_tagged_read_operands_v1(
                                context, function, projection, &mut project_operand,
                            )?;
                        }
                    }
                }
                Ok(())
            })
        })
    }

    pub(in crate::mir) fn visit_finished_checked_text_arguments_v1(
        &self, packet: FinalizedBorrowedCallPacketV1<'_>, caller: &MirFunction,
        mut visit: impl FnMut(BindingRefV1, ValueId, (BasicBlockId, usize)) -> Result<(), String>,
    ) -> Result<(), String> {
        let FinalizedBorrowedCallPacketV1::Lexical(packet) = packet else { return Ok(()) };
        self.ledger.with_finished_projection(packet.call_site().owner(), |symbol, projection| {
            if caller.signature.name != symbol {
                return Err(freeze("argument-expression/text-check-owner"));
            }
            packet.visit_checked_text_arguments_v1(|original, formal| {
                let finished = projection.required_effect_binding(caller, original)?;
                let MirInstruction::Invoke {
                    operation: InvokeOperation::String(crate::mir::instruction::StringInvokeOperation::Materialize {
                        value: crate::mir::instruction::StringInvokeOperand::Dynamic(value),
                    }), ..
                } = &finished.1 else {
                    return Err(freeze("argument-expression/text-check-operand"));
                };
                let coordinate = super::super::finalized_source_projection::find_finished_producer(symbol, &finished, caller)?;
                visit(formal, *value, coordinate)
            })
        })
    }
}
