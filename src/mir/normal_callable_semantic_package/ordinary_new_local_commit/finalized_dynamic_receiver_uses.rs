//! Finished Dynamic receiver uses from the original retained expression packets.
use super::*;

impl FinalizedRootSourceHandoffV1 {
    pub(in crate::mir) fn with_finished_dynamic_receiver_uses_v1(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        mut visit: impl FnMut(
            Option<BindingRefV1>,
            Vec<Option<BindingRefV1>>,
            (BasicBlockId, usize),
            MirInstruction,
            Vec<((BasicBlockId, MirInstruction), (BasicBlockId, usize))>,
            Option<(BasicBlockId, usize)>,
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        self.ledger.with_finished_projection(owner, |symbol, projection| {
            if symbol != function.signature.name {
                return Err(freeze("finished-terminal-call/owner"));
            }
            let context = CallValidationContextV1::Finalized(self);
            let mut visit_packet = |
                packet: &EmittedDynamicInvocationCallProjectionV1,
                checked_scalar,
            | -> Result<(), String> {
                let loan = packet.source().dynamic_invocation_source_v1()
                    .ok_or_else(|| freeze("dynamic-expression/source-loan"))?;
                let finished = projection.required_effect_binding(function, packet.invoke_binding())?;
                let coordinate = super::finalized_source_projection::find_finished_producer(symbol, &finished, function)?;
                let mut copies = Vec::new();
                for original in packet.scope_bindings_in_context_v1(context)?.1.iter() {
                    if let Some(row) = projection.relation_binding(function, original)? {
                        // A source binding Phi remains an exact physical
                        // dependency. It never lends a borrowed-formal Copy.
                        if matches!(row.1, MirInstruction::Phi { .. }) {
                            if &row != original {
                                return Err(freeze("finished-dynamic-receiver/branch-transport"));
                            }
                        } else {
                            let at = super::finalized_source_projection::find_finished_producer(symbol, &row, function)?;
                            copies.push((row, at));
                        }
                    }
                }
                visit(loan.target().dynamic_origin(), packet.original_argument_formals_v1()?,
                    coordinate, finished.1, copies, checked_scalar)
            };
            let exits = self.ledger.root_exits.borrow();
            for ((exit_owner, key), progress) in exits.iter().filter(|((exit_owner, _), _)| *exit_owner == owner) {
                let order = match progress {
                    RootHomeExitProgress::Emitted { order, .. }
                    | RootHomeExitProgress::Finalized(order) => order,
                    _ => continue,
                };
                let Some(expression) = order.return_expression_v1() else { continue; };
                let mut direct = expression.dynamic_calls_v1().peekable();
                let expression_packet = expression.expression();
                let computed = expression_packet.computed_argument_dynamic_calls_v1();
                if direct.peek().is_none() && computed.is_empty() {
                    continue;
                }
                let exit = key.explicit_site().ok_or_else(|| freeze("finished-terminal-call/exit-missing"))?;
                expression.require_source_v1(*exit_owner, exit)?;
                expression.validate(context, function, Some(projection))?;
                let checked_scalar = expression.checked_scalar_operation_v1().map(|original| {
                    let row = projection.required_effect_binding(function, original)?;
                    super::finalized_source_projection::find_finished_producer(symbol, &row, function)
                }).transpose()?;
                for packet in direct {
                    let mut tree = Vec::new();
                    packet.collect_dynamic_call_tree_v1(&mut tree);
                    for (index, call) in tree.into_iter().enumerate() {
                        visit_packet(call, if index == 0 { checked_scalar } else { None })?;
                    }
                }
                for packet in computed {
                    visit_packet(packet, None)?;
                }
            }
            drop(exits);
            context.with_local_call_group_tree_v2(owner, |groups| {
                for group in groups {
                    let mut direct = group.initializer().into_iter()
                        .flat_map(|initializer| initializer.dynamic_calls_v1())
                        .chain(group.rebind().into_iter().flat_map(|rebind| rebind.dynamic_calls_v1()))
                        .chain(group.owned_array_append().into_iter().flat_map(|append| {
                            append.expressions_v1().flat_map(|expression| expression.dynamic_calls_v1())
                        }))
                        .peekable();
                    let mut computed = Vec::new();
                    for packet in group.lexical_packets() {
                        packet.collect_computed_argument_dynamic_calls_v1(&mut computed);
                    }
                    group.collect_condition_dynamic_calls_v1(&mut computed);
                    if direct.peek().is_none() && computed.is_empty() {
                        continue;
                    }
                    group.validate_recorded_in_context(context, function, Some(projection))?;
                    for packet in direct {
                        packet.collect_dynamic_call_tree_v1(&mut computed);
                    }
                    for packet in computed {
                        visit_packet(packet, None)?;
                    }
                }
                Ok(())
            })?;
            Ok(())
        })
    }
}
