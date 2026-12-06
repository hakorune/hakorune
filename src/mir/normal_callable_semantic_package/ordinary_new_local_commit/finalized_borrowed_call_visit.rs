//! Existing retained call packets, lent without changing their source authority.
use super::*;
use crate::mir::normal_callable_semantic_package::{
    CallValidationContextV1, PreparedBorrowedFormalActualV1,
};
use crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1;
use crate::mir::MirModule;
use std::collections::{BTreeMap, BTreeSet};

/// Borrow the transport view of the retained original Call.
#[derive(Clone, Copy)]
pub(in crate::mir) enum FinalizedBorrowedCallPacketV1<'source> {
    Lexical(&'source EmittedLexicalCallProjectionV1),
    ProviderArgument(&'source crate::mir::normal_callable_semantic_package::PreparedProviderStaticArgumentV1),
}

/// Source origin for one ordinal of a retained call.
#[derive(Clone, Copy)]
pub(in crate::mir) enum BorrowedCallArgumentOriginV1 {
    Formal { binding: BindingRefV1, formal: BindingRefV1 },
    Rebound { producer: ValueId },
    CheckedNormal { producer: ValueId },
}

impl<'source> FinalizedBorrowedCallPacketV1<'source> {
    fn rebound_operand_v1(self, ordinal: u32) -> Result<ValueId, String> {
        let Self::Lexical(packet) = self else {
            return Err(freeze("borrowed-use/rebound-argument-source"));
        };
        let crate::mir::MirInstruction::Invoke {
            operation: crate::mir::instruction::InvokeOperation::Call { call, .. },
            ..
        } = &packet.invoke_binding().1 else {
            return Err(freeze("borrowed-use/rebound-argument-source"));
        };
        call.args.get(ordinal as usize).copied()
            .ok_or_else(|| freeze("borrowed-use/rebound-argument-source"))
    }

    pub(in crate::mir) fn call_site(self) -> &'source OwnedExprSiteV1 {
        match self {
            Self::Lexical(packet) => packet.call_site(),
            Self::ProviderArgument(packet) => packet.incoming().call_site(),
        }
    }

    pub(in crate::mir) fn target(self) -> &'source CanonicalSameModuleCallableKeyV1 {
        match self {
            Self::Lexical(packet) => packet.original_source().target(),
            Self::ProviderArgument(packet) => packet.incoming().target(),
        }
    }

    pub(in crate::mir) fn callee_owner(self) -> FunctionOwnerIdV1 {
        match self {
            Self::Lexical(packet) => packet.original_source().callee_owner(),
            Self::ProviderArgument(packet) => packet.incoming().callee_owner(),
        }
    }

    /// Result authority remains with the original checked call packet.
    pub(in crate::mir) fn result(self) -> Option<crate::mir::instruction::InvokeCallResultKind> {
        match self {
            Self::Lexical(packet) => packet.original_source().result(),
            Self::ProviderArgument(_) => Some(crate::mir::instruction::InvokeCallResultKind::I64),
        }
    }

    pub(in crate::mir) fn borrowed_computed_argument_operand_v1(
        self, ordinal: u32, context: CallValidationContextV1<'_>,
    ) -> Result<Option<crate::mir::instruction::StringInvokeOperand>, String> {
        match self {
            Self::Lexical(packet) => packet.borrowed_computed_argument_operand_v1(ordinal, context),
            Self::ProviderArgument(_) => Ok(None),
        }
    }

    pub(in crate::mir) fn selects_borrowed_source(self, arguments: &[LocalCallArgumentV1]) -> bool {
        match self {
            Self::Lexical(_) => arguments
                .iter()
                .any(|argument| matches!(argument, LocalCallArgumentV1::BorrowedActual { .. })),
            Self::ProviderArgument(_) => true,
        }
    }
}

impl FinalizedRootSourceHandoffV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn require_finished_map_birth_v1(
        &self, module: &MirModule, key: &hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
        owner: FunctionOwnerIdV1, store: &crate::mir::normal_callable_semantic_package::ConstructionStoreV1,
    ) -> Result<(), String> {
        let mut rows = self.construction.iter().filter(|(actual, _)| actual == key);
        let (_, validation) = rows.next().ok_or_else(|| freeze("final-provider/definition-missing"))?;
        if rows.next().is_some() { return Err(freeze("final-provider/definition-missing")); }
        let function = module.canonical_callable_definition_symbol(key).and_then(|symbol| module.functions.get(symbol))
            .ok_or_else(|| freeze("final-provider/function-missing"))?;
        validation.require_map_field_source_v1(owner, store, function)
    }

    /// Borrow mapped original presence/get producers, after the same group replay
    /// used for Calls. This is an ephemeral verifier image, not a source index.
    pub(in crate::mir) fn visit_finished_map_field_reads_v1(
        &self, module: &MirModule,
        mut visit: impl FnMut(&MirFunction, (BasicBlockId, MirInstruction)) -> Result<(), String>,
    ) -> Result<(), String> {
        for owner in self.local_calls.keys() {
            self.ledger.with_finished_projection(*owner, |symbol, projection| {
                let function = module.functions.get(symbol).ok_or_else(|| freeze("final-provider/function-missing"))?;
                self.ledger.visit_map_presence_groups_v1(*owner, CallValidationContextV1::Finalized(self), function,
                    projection, module, |row| visit(function, row))?;
                self.ledger.visit_stored_map_get_groups_v1(*owner, CallValidationContextV1::Finalized(self), function,
                    projection, module, |row| visit(function, row))
            })?;
        }
        // A `keys().length()` read needs no Local Call group, so its owner may
        // be absent from the Call census above.
        let owners: Vec<_> = self.ledger.map_read_bindings.borrow().keys().copied().collect();
        for owner in owners {
            self.ledger.with_finished_projection(owner, |symbol, projection| {
                let function = module.functions.get(symbol).ok_or_else(|| freeze("final-provider/function-missing"))?;
                self.ledger.visit_keys_count_reads_v1(owner, projection, |row| visit(function, row))
            })?;
        }
        Ok(())
    }

    /// Exact installed-field writes retain their own source and finished graph.
    pub(in crate::mir) fn visit_finished_map_field_installs_v1(
        &self, module: &MirModule,
        mut visit: impl FnMut(&MirFunction, (BasicBlockId, MirInstruction)) -> Result<(), String>,
    ) -> Result<(), String> {
        for owner in self.local_calls.keys() {
            self.ledger.with_finished_projection(*owner, |symbol, projection| {
                let function = module.functions.get(symbol).ok_or_else(|| freeze("final-provider/function-missing"))?;
                let context = CallValidationContextV1::Finalized(self);
                context.with_local_call_group_tree_v2(*owner, |groups| {
                    for group in groups {
                        let Some(packet) = group.map_field_install() else { continue; };
                        group.validate_recorded_in_context(context, function, Some(projection))?;
                        packet.frame().source().receiver_v1().require_finished_birth_v1(self, module)?;
                        let row = packet.invoke();
                        visit(function, projection.binding(row.0, &row.1)?.ok_or_else(|| freeze("map-get-binding-missing"))?)?;
                    }
                    Ok(())
                })
            })?;
        }
        Ok(())
    }

    /// Finished condition correspondence for one original entry owner. No new
    /// source classification or executable operand is issued by this visitor.
    pub(in crate::mir) fn with_finished_bool_bindings_v1(
        &self, owner: FunctionOwnerIdV1, function: &MirFunction,
        mut visit: impl FnMut((BasicBlockId, usize), MirInstruction) -> Result<(), String>,
    ) -> Result<(), String> {
        self.ledger.with_finished_projection(owner, |symbol, projection| {
            if symbol != function.signature.name { return Err(freeze("finished-local-call/function")); }
            self.ledger.visit_finished_bool_bindings_v1(owner, CallValidationContextV1::Finalized(self),
                function, projection, |binding| {
                    let coordinate = super::finalized_source_projection::find_finished_producer(symbol, &binding, function)?;
                    visit(coordinate, binding.1)
                })
        })
    }

    /// Original Uses Loop-purpose rows admit only their exact final Compare
    /// operand occurrence. They are not ordinary Greater guard capabilities.
    pub(in crate::mir) fn with_finished_loop_compare_uses_v1(
        &self, owner: FunctionOwnerIdV1, function: &MirFunction,
        mut visit: impl FnMut(BindingRefV1, (BasicBlockId, usize), MirInstruction, usize,
            Vec<((BasicBlockId, MirInstruction), (BasicBlockId, usize))>) -> Result<(), String>,
    ) -> Result<(), String> {
        let entry = self.borrowed_ordinary_entry_source_for_function_v1(owner, function)?;
        let uses = entry.completed_loop_condition_uses_v1()
            .map_err(|issue| format!("{issue} function={} phase=loop-source-domain", function.signature.name))?;
        for (loop_site, binary, read, binding, domain) in uses {
            let expected = if binding == domain.binding() {
                self.borrowed_ordinary_entry_values_v1(owner)?.iter()
                    .find(|(ordinal, formal, _)| *ordinal == domain.ordinal() && *formal == domain.binding())
                    .map(|(_, _, value)| *value).ok_or_else(|| freeze("finished-copy/owner"))?
            } else {
                let mut value = None;
                self.with_borrowed_ordinary_alias_copies_v1(owner, function, |_, _, alias, formal, original, _| {
                    if alias == binding && (formal != domain.binding() || value.replace(original).is_some()) {
                        return Err(freeze("finished-copy/owner"));
                    }
                    Ok(())
                })?;
                value.ok_or_else(|| freeze("finished-copy/owner"))?
            };
            self.ledger.with_finished_projection(owner, |symbol, projection| {
                if symbol != function.signature.name { return Err(freeze("finished-copy/owner")); }
                self.ledger.visit_finished_loop_compare_operand_v1(owner, CallValidationContextV1::Finalized(self),
                    function, projection, &loop_site, &binary, &read, binding, expected, |compare, side, copies| {
                        let coordinate = super::finalized_source_projection::find_finished_producer(symbol, &compare, function)?;
                        let copies = copies.into_iter().map(|row| {
                            let at = super::finalized_source_projection::find_finished_producer(symbol, &row, function)?;
                            Ok((row, at))
                        }).collect::<Result<Vec<_>, String>>()?;
                        visit(domain.binding(), coordinate, compare.1, side, copies)
                    }).map_err(|issue| format!("{issue} function={} loop={loop_site:?} read={read:?} phase=loop-source-packet", function.signature.name))
            })?;
        }
        Ok(())
    }

    /// Exact scalar Local, Loop and checked carrier entry Return bindings.
    /// This lends SSA definitions only, not a mutable binding's formal origin.
    pub(in crate::mir) fn with_finished_scalar_bindings_v1(
        &self, owner: FunctionOwnerIdV1, function: &MirFunction,
        checked_carrier_entry: bool,
        mut visit: impl FnMut(&(BasicBlockId, MirInstruction), (BasicBlockId, usize)) -> Result<(), String>,
    ) -> Result<(), String> {
        self.ledger.with_finished_projection(owner, |symbol, projection| {
            if symbol != function.signature.name { return Err(freeze("finished-copy/owner")); }
            let context = CallValidationContextV1::Finalized(self);
            context.with_local_call_group_tree_v2(owner, |groups| {
                for group in groups {
                    if let Some(packet) = group.source_loop_rc() {
                        group.validate_recorded_in_context(context, function, Some(projection))?;
                        for original in packet.incoming_copy_bindings_v2(function, projection)? {
                            if let Some(finished) = projection.relation_binding(function, &original)? {
                                let coordinate = super::finalized_source_projection::find_finished_producer(symbol, &finished, function)?;
                                visit(&finished, coordinate)?;
                            }
                        }
                    }
                    let Some(packet) = group.initializer().filter(|packet| packet.frame().is_i64() || packet.frame().is_bool()) else { continue; };
                    group.validate_recorded_in_context(context, function, Some(projection))?;
                    for original in packet.scalar_source_bindings_v1(context)? {
                        if let Some(finished) = projection.relation_binding(function, &original)? {
                            let coordinate = super::finalized_source_projection::find_finished_producer(symbol, &finished, function)?;
                            visit(&finished, coordinate)?;
                        }
                    }
                }
                Ok(())
            })?;
            if checked_carrier_entry {
                use crate::mir::resolved_value_profile::{
                    expression_class::ExpressionValueClassV1 as Class,
                    expression_projection::ExpressionLeafClassV1 as Leaf,
                };
                for ((_, exit), progress) in self.ledger.root_exits.borrow().iter()
                    .filter(|((found, _), _)| *found == owner)
                {
                    let order = match progress {
                        RootHomeExitProgress::Emitted { order, .. } | RootHomeExitProgress::Finalized(order) => order,
                        _ => continue,
                    };
                    let Some(expression) = order.return_expression_v1() else { continue };
                    if expression.contract.source.root_class() != Leaf::Value(Class::I64) { continue; }
                    let exit = exit.explicit_site().ok_or_else(|| freeze("finished-terminal-call/exit-missing"))?;
                    expression.require_source_v1(owner, exit)?;
                    expression.validate(context, function, Some(projection))?;
                    for original in order.return_value_bindings_v1(context)?.into_iter().filter(|(_, row)| {
                        match row {
                            MirInstruction::Copy { .. }
                            | MirInstruction::Phi { .. }
                            | MirInstruction::BinOp { .. }
                            | MirInstruction::Compare { .. } => true,
                            _ => false,
                        }
                    }) {
                        if let Some(finished) = projection.relation_binding(function, &original)? {
                            let coordinate = super::finalized_source_projection::find_finished_producer(symbol, &finished, function)?;
                            visit(&finished, coordinate)?;
                        }
                    }
                }
            }
            Ok(())
        })
    }

    /// Lend the original checked receiver and its finalized operation to the
    /// borrowed-formal verifier. The expression already owns source identity.
    pub(in crate::mir) fn with_finished_dynamic_receiver_uses_v1(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        mut visit: impl FnMut(
            BindingRefV1,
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
                        let at = super::finalized_source_projection::find_finished_producer(symbol, &row, function)?;
                        copies.push((row, at));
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
                let mut packets = expression.dynamic_calls_v1().peekable();
                if packets.peek().is_none() { continue; }
                let exit = key.explicit_site().ok_or_else(|| freeze("finished-terminal-call/exit-missing"))?;
                expression.require_source_v1(*exit_owner, exit)?;
                expression.validate(context, function, Some(projection))?;
                let checked_scalar = expression.checked_scalar_operation_v1().map(|original| {
                    let row = projection.required_effect_binding(function, original)?;
                    super::finalized_source_projection::find_finished_producer(symbol, &row, function)
                }).transpose()?;
                for packet in packets {
                    visit_packet(packet, checked_scalar)?;
                }
            }
            drop(exits);
            context.with_local_call_group_tree_v2(owner, |groups| {
                for group in groups {
                    let Some(initializer) = group.initializer() else { continue; };
                    let mut packets = initializer.dynamic_calls_v1().peekable();
                    if packets.peek().is_none() { continue; }
                    group.validate_recorded_in_context(context, function, Some(projection))?;
                    for packet in packets {
                        visit_packet(packet, None)?;
                    }
                }
                Ok(())
            })?;
            Ok(())
        })
    }

    /// Lend the finished image of a source-checked Return acquisition.
    pub(in crate::mir) fn with_finished_carrier_materializations_v1(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        mut visit: impl FnMut(
            &crate::mir::normal_callable_semantic_package::FiniteEntryReadV1,
            (BasicBlockId, usize),
            MirInstruction,
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        self.ledger.with_finished_projection(owner, |symbol, projection| {
            if symbol != function.signature.name { return Err(freeze("finished-terminal-call/owner")); }
            let context = CallValidationContextV1::Finalized(self);
            for ((_, exit), progress) in self.ledger.root_exits.borrow().iter().filter(|((found, _), _)| *found == owner) {
                let order = match progress {
                    RootHomeExitProgress::Emitted { order, .. } | RootHomeExitProgress::Finalized(order) => order,
                    _ => continue,
                };
                let Some(expression) = order.return_expression_v1() else { continue; };
                let Some((read, original)) = expression.carrier_materialization_v1() else { continue; };
                let exit = exit.explicit_site().ok_or_else(|| freeze("finished-terminal-call/exit-missing"))?;
                expression.require_source_v1(owner, exit)?;
                expression.validate(context, function, Some(projection))?;
                let finished = projection.required_effect_binding(function, original)?;
                let coordinate = super::finalized_source_projection::find_finished_producer(symbol, &finished, function)?;
                visit(read, coordinate, finished.1)?;
            }
            Ok(())
        })
    }

    /// Original tagged operands remain tied to their selected operation and side.
    pub(in crate::mir) fn with_finished_tagged_read_operands_v1(
        &self, owner: FunctionOwnerIdV1, function: &MirFunction,
        mut visit: impl FnMut(BindingRefV1, ValueId, usize, (BasicBlockId, usize)) -> Result<(), String>,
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
                    _ => None,
                }.ok_or_else(|| freeze("bool-condition/finished-compare"))?;
                let coordinate = super::finalized_source_projection::find_finished_producer(symbol, &finished, function)?;
                visit(formal, value, side, coordinate)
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
                    } else if let Some(packet) = group.owned_array_append()
                        .and_then(|append| append.text_expression_v1())
                    {
                        group.validate_recorded_in_context(context, function, Some(projection))?;
                        packet.visit_tagged_read_operands_v1(
                            context, function, projection, &mut project_operand,
                        )?;
                    }
                }
                Ok(())
            })
        })
    }

    pub(in crate::mir) fn visit_finished_construction_writes_v1(
        &self, module: &MirModule,
        mut visit: impl FnMut(&MirFunction, (BasicBlockId, MirInstruction)) -> Result<(), String>,
    ) -> Result<(), String> {
        for (key, validation) in &self.construction {
            let symbol = module.canonical_callable_definition_symbol(key)
                .ok_or_else(|| freeze("final-provider/definition-missing"))?;
            let function = module.functions.get(symbol)
                .ok_or_else(|| freeze("final-provider/function-missing"))?;
            validation.visit_finished_field_writes_v1(key, function, |row| visit(function, row))?;
        }
        Ok(())
    }

    /// Return loans tied to the retained pool, not the visitor's callback borrow.
    pub(in crate::mir) fn borrowed_finalized_call_actuals_v1(
        &self,
        packet: FinalizedBorrowedCallPacketV1<'_>,
    ) -> Result<Option<&[PreparedBorrowedFormalActualV1]>, String> {
        match packet {
            FinalizedBorrowedCallPacketV1::Lexical(packet) => {
                self.borrowed_packet_actuals_v1(packet)
            }
            FinalizedBorrowedCallPacketV1::ProviderArgument(packet) => {
                self.ledger.borrowed_provider_packet_actuals_v1(packet).map(Some)
            }
        }
    }

    /// Both coverage consumers inspect the same original pools and final producers.
    /// Project the SAME checked stored receiver already corroborated by the
    /// original node visitor; no opcode scan can manufacture this source loan.
    pub(in crate::mir) fn finished_stored_receiver_read_v1(
        &self, packet: FinalizedBorrowedCallPacketV1<'_>, function: &MirFunction,
    ) -> Result<Option<(BasicBlockId, MirInstruction)>, String> {
        let FinalizedBorrowedCallPacketV1::Lexical(packet) = packet else { return Ok(None); };
        let Some(read) = packet.stored_receiver_read_v1() else { return Ok(None); };
        if !matches!(read.1, MirInstruction::Invoke { operation: crate::mir::instruction::InvokeOperation::ObjectFieldBorrow { .. }, .. }) {
            return Ok(None);
        }
        let (symbol, read) = self.ledger.finished_binding_for_owner(packet.call_site().owner(), read)?;
        if symbol != function.signature.name || !super::physical_boundary::check_binding(function, None, read.0, &read.1)? {
            return Err(freeze("final-call-visit/function-missing"));
        }
        Ok(Some(read))
    }

    /// Keep the original reaching definition when accounting for borrowed
    /// entry uses. A reassigned formal's scalar read belongs to its producer.
    pub(in crate::mir) fn borrowed_call_entry_origins_v1(
        &self,
        packet: FinalizedBorrowedCallPacketV1<'_>,
        actuals: &[PreparedBorrowedFormalActualV1],
        caller: &MirFunction,
        caller_entry: &[(u32, BindingRefV1, ValueId)],
    ) -> Result<BTreeMap<u32, BorrowedCallArgumentOriginV1>, String> {
        use crate::mir::normal_callable_semantic_package::BorrowedFormalActualSourceV1 as Source;
        use BorrowedCallArgumentOriginV1::{CheckedNormal, Formal, Rebound};
        let call = packet.call_site();
        let mut origins = BTreeMap::new();
        for actual in actuals {
            let origin = match &actual.source {
                Source::Scalar { binding, .. } => {
                    if let Some(read) = self.ledger.static_checked_join_actual_v1(call, actual, *binding)? {
                        let FinalizedBorrowedCallPacketV1::Lexical(packet) = packet else {
                            return Err(freeze("borrowed-use/checked-integer-argument-source"));
                        };
                        let producer = self.ledger.with_finished_projection(call.owner(), |symbol, finishing| {
                            if symbol != caller.signature.name {
                                return Err(freeze("borrowed-use/checked-integer-argument-source"));
                            }
                            packet.check_finished_integer_join_argument(actual.ordinal, read, caller,
                                CallValidationContextV1::Finalized(self), finishing)
                        })?;
                        Some(CheckedNormal { producer })
                    } else if caller_entry.iter().any(|(_, root, _)| root == binding) {
                        if self.ledger.static_scalar_actual_rebound_v1(call, actual, *binding)? {
                            Some(Rebound { producer: packet.rebound_operand_v1(actual.ordinal)? })
                        } else {
                            Some(Formal { binding: *binding, formal: *binding })
                        }
                    } else {
                        None
                    }
                }
                Source::DeclaredFormal { root, .. }
                    if !caller_entry.iter().any(|(_, formal, _)| formal == root) => None,
                other => other.caller_formal_origin_v1().map(|(binding, formal)| Formal { binding, formal }),
            };
            if let Some(origin) = origin {
                if origins.insert(actual.ordinal, origin).is_some() {
                    return Err(freeze("borrowed-use/guarded-actual-duplicate"));
                }
            }
        }
        Ok(origins)
    }

    pub(in crate::mir) fn visit_finalized_borrowed_call_nodes_v1(
        &self,
        module: &MirModule,
        mut visit: impl FnMut(
            FinalizedBorrowedCallPacketV1<'_>,
            &[LocalCallArgumentV1],
            &MirFunction,
            (BasicBlockId, usize),
            &[((BasicBlockId, MirInstruction), (BasicBlockId, usize))],
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut sites = BTreeSet::new();
        let mut coordinates = BTreeSet::new();
        self.visit_finalized_lexical_call_nodes_v1(
            module,
            |_, _, packet, arguments, caller, coordinate, copies| {
                if !sites.insert(packet.call_site().clone())
                    || !coordinates.insert((caller.signature.name.clone(), coordinate))
                {
                    return Err(freeze("final-borrowed-call/duplicate"));
                }
                visit(
                    FinalizedBorrowedCallPacketV1::Lexical(packet),
                    arguments,
                    caller,
                    coordinate,
                    copies,
                )
            },
        )?;
        for (key, validation) in &self.construction {
            let symbol = module.canonical_callable_definition_symbol(key)
                .ok_or_else(|| freeze("final-provider/definition-missing"))?;
            let caller = module.functions.get(symbol)
                .ok_or_else(|| freeze("final-provider/function-missing"))?;
            validation.visit_constructor_unit_packets_v1(key, caller, |packet, coordinate| {
                self.validate_constructor_unit_packet_source_v1(packet)?;
                if !sites.insert(packet.call_site().clone())
                    || !coordinates.insert((caller.signature.name.clone(), coordinate)) {
                    return Err(freeze("final-borrowed-call/duplicate"));
                }
                visit(FinalizedBorrowedCallPacketV1::Lexical(packet), &[], caller, coordinate, &[])
            })?;
            validation.visit_provider_packets_v1(key, caller, |emission, packet| {
                self.ledger.borrowed_provider_packet_actuals_v1(packet)?;
                let coordinate = emission.coordinate_v1(caller)?;
                if !sites.insert(packet.incoming().call_site().clone())
                    || !coordinates.insert((caller.signature.name.clone(), coordinate)) {
                    return Err(freeze("final-borrowed-call/duplicate"));
                }
                visit(FinalizedBorrowedCallPacketV1::ProviderArgument(packet),
                    packet.arguments(), caller, coordinate, &[])
            })?;
        }
        Ok(())
    }

    fn validate_constructor_unit_packet_source_v1(
        &self, packet: &EmittedLexicalCallProjectionV1,
    ) -> Result<(), String> {
        let row = packet.original_row()?;
        let loan = self.ledger.constructor_unit_call_source_v1(row)?
            .ok_or_else(|| freeze("final-constructor-call/source-missing"))?;
        if loan.call().site() != packet.call_site()
            || row.result() != Some(crate::mir::instruction::InvokeCallResultKind::Unit)
            || !row.argument_sites().is_empty() {
            return Err(freeze("final-constructor-call/source-drift"));
        }
        packet.call_in_context(packet.call_site().owner(), &[], CallValidationContextV1::Finalized(self))?;
        Ok(())
    }

    /// Exact source-backed Birth caller result witness, separate from generic
    /// borrowed-argument coverage. Only the original constructor pool selects it.
    pub(in crate::mir) fn corroborate_constructor_unit_call_v1(
        &self, module: &MirModule, key: &CanonicalSameModuleCallableKeyV1,
        caller: &MirFunction, coordinate: (BasicBlockId, usize), instruction: &MirInstruction,
    ) -> Result<(), String> {
        let symbol = module.canonical_callable_definition_symbol(key)
            .ok_or_else(|| freeze("final-constructor-call/birth-definition"))?;
        if module.functions.get(symbol).is_none_or(|original| !std::ptr::eq(original, caller)) {
            return Err(freeze("final-constructor-call/caller-identity"));
        }
        let mut originals = self.construction.iter().filter(|(original, _)| original == key);
        let (_, retained) = originals.next()
            .ok_or_else(|| freeze("final-constructor-call/birth-source-missing"))?;
        if originals.next().is_some() { return Err(freeze("final-constructor-call/birth-source-duplicate")); }
        let mut matching = 0;
        retained.visit_constructor_unit_packets_v1(key, caller, |packet, actual| {
            if actual != coordinate { return Ok(()); }
            self.validate_constructor_unit_packet_source_v1(packet)?;
            if &packet.invoke_binding().1 != instruction {
                return Err(freeze("final-constructor-call/instruction"));
            }
            matching += 1;
            Ok(())
        })?;
        if matching != 1 { return Err(freeze("final-constructor-call/coordinate-membership")); }
        Ok(())
    }
}

/// Ephemeral final view of one source carrier and its validated physical projection.
pub(in crate::mir) struct FinalizedTextCarrierViewV2 {
    pub(in crate::mir) slot: ValueId,
    pub(in crate::mir) edges: Vec<((BasicBlockId, MirInstruction), BasicBlockId, ValueId)>,
    pub(in crate::mir) dependencies: Vec<(BasicBlockId, MirInstruction)>,
    pub(in crate::mir) operations: Vec<(BasicBlockId, MirInstruction)>,
    pub(in crate::mir) normal_ends: Vec<((BasicBlockId, MirInstruction), ValueId)>,
}
impl FinalizedRootSourceHandoffV1 {
    pub(in crate::mir) fn visit_finished_text_carriers_v2(
        &self, module: &MirModule,
        mut visit: impl FnMut(&MirFunction, &FinalizedTextCarrierViewV2) -> Result<(), String>,
    ) -> Result<(), String> {
        self.validate_finalized_root_cleanup_v1(module)?;
        self.visit_finished_lexical_text_v1(module, &mut visit)?;
        for ((owner, _), role) in self.ledger.loop_cond_after_roles.borrow().iter() {
            let proof = role.source_proof_v2();
            if proof.product().source.source.owner() != *owner {
                return Err(freeze("source-loop/aggregate-correspondence"));
            }
            self.ledger.with_finished_projection(*owner, |symbol, projection| {
                let function = module.functions.get(symbol)
                    .filter(|function| function.signature.name == symbol)
                    .ok_or_else(|| freeze("finished-local-call/child-not-finished"))?;
                let mut views = std::collections::BTreeMap::<ValueId, FinalizedTextCarrierViewV2>::new();
                proof.visit_text_edges_v2(|slot, original_phi, predecessor, incoming, originals, normal_ends| {
                    let phi = projection.relation_binding(function, original_phi)?
                        .ok_or_else(|| freeze("source-loop/phi-removed"))?;
                    let predecessor = projection.destination(predecessor)
                        .ok_or_else(|| freeze("source-loop/aggregate-correspondence"))?;
                    if !matches!(&phi.1, MirInstruction::Phi { inputs, .. }
                        if inputs.iter().filter(|(pred, value)| *pred == predecessor && *value == incoming).count() == 1) {
                        return Err(freeze("source-loop/phi-kind"));
                    }
                    let view = views.entry(slot).or_insert_with(|| FinalizedTextCarrierViewV2 {
                        slot, edges: Vec::new(), dependencies: Vec::new(), operations: Vec::new(), normal_ends: Vec::new(),
                    });
                    view.edges.push((phi, predecessor, incoming));
                    // A port's normal suffix may End a local while retaining
                    // the current carrier. Fault has no such retention grant.
                    for original in normal_ends {
                        let finished = projection.binding(original.0, &original.1)?
                            .ok_or_else(|| freeze("finished-local-call/producer-removed"))?;
                        if !projection.recorded().contains(&finished) {
                            return Err(freeze("finished-local-call/producer-unrecorded"));
                        }
                        super::finalized_source_projection::find_finished_producer(symbol, &finished, function)?;
                        if !view.normal_ends.contains(&(finished.clone(), incoming)) {
                            view.normal_ends.push((finished, incoming));
                        }
                    }
                    for original in originals {
                        if let Some(finished) = projection.relation_binding(function, original)? {
                            if !view.dependencies.contains(&finished) { view.dependencies.push(finished); }
                        }
                    }
                    Ok(())
                })?;
                if views.is_empty() { return Ok(()); }
                let context = CallValidationContextV1::Finalized(self);
                let mut originals = proof.bindings().to_vec();
                context.with_local_call_groups_v1(*owner, |groups| {
                    for group in groups { originals.extend_from_slice(group.bindings()); }
                    Ok(())
                })?;
                // Return-expression packets keep their original scope even
                // when direct terminal entries have moved into this handoff.
                for ((exit_owner, _), progress) in self.ledger.root_exits.borrow().iter() {
                    if exit_owner != owner { continue; }
                    let order = match progress {
                        RootHomeExitProgress::Emitted { order, bindings, .. } => {
                            originals.extend_from_slice(bindings); order
                        }
                        RootHomeExitProgress::Finalized(order) => order,
                        _ => continue,
                    };
                    originals.extend(order.return_value_bindings_v1(context)?);
                }
                let operations = Self::project_text_operations_v1(function, symbol, projection, &originals)?;
                for mut view in views.into_values() {
                    view.operations.clone_from(&operations);
                    visit(function, &view)?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }
    fn visit_finished_lexical_text_v1(
        &self,
        module: &MirModule,
        visit: &mut impl FnMut(&MirFunction, &FinalizedTextCarrierViewV2) -> Result<(), String>,
    ) -> Result<(), String> {
        let phis = self.ledger.branch_text_phis.borrow();
        let mut owners = BTreeMap::<_, Vec<_>>::new();
        for proof in phis.values() {
            owners.entry(proof.source().binding().owner()).or_default().push(proof);
        }
        for (owner, proofs) in owners {
            self.ledger.with_finished_projection(owner, |symbol, projection| {
                let function = module.functions.get(symbol)
                    .filter(|function| function.signature.name == symbol)
                    .ok_or_else(|| freeze("finished-local-call/child-not-finished"))?;
                let context = CallValidationContextV1::Finalized(self);
                let mut originals = Vec::new();
                context.with_local_call_groups_v1(owner, |groups| {
                    for group in groups { originals.extend_from_slice(group.bindings()); }
                    Ok(())
                })?;
                context.visit_exit_bindings_v1(owner, |rows| originals.extend_from_slice(rows))?;
                if let Some(rows) = self.ledger.lexical_cleanup.borrow().get(&owner) {
                    for row in rows { originals.extend_from_slice(&row.bindings); }
                }
                let operations = Self::project_text_operations_v1(function, symbol, projection, &originals)?;
                let mut slots = BTreeMap::new();
                for proof in proofs {
                    proof.validate(context, function, Some(projection))?;
                    let original = proof.relation().identity_phi_binding_v1()?;
                    let phi = projection.relation_binding(function, original)?
                        .ok_or_else(|| freeze("source-loop/phi-removed"))?;
                    let MirInstruction::Phi { dst: slot, inputs, .. } = &phi.1 else {
                        return Err(freeze("source-loop/phi-kind"));
                    };
                    let slot = *slots.entry(proof.source().binding()).or_insert(*slot);
                    let mut view = FinalizedTextCarrierViewV2 {
                        slot, edges: Vec::new(), dependencies: Vec::new(),
                        operations: operations.clone(), normal_ends: Vec::new(),
                    };
                    for (predecessor, incoming) in proof.normal_inputs_v1() {
                        let predecessor = projection.destination(predecessor)
                            .ok_or_else(|| freeze("source-loop/aggregate-correspondence"))?;
                        let (predecessor, incoming) = inputs.iter().copied()
                            .find(|(actual, value)| *actual == predecessor && *value == incoming)
                            .ok_or_else(|| freeze("source-loop/phi-kind"))?;
                        view.edges.push((phi.clone(), predecessor, incoming));
                        // The original input has already been checked against its source
                        // producer. Follow only that input's captured writer and aliases.
                        let mut value = incoming;
                        let mut seen = BTreeSet::new();
                        while seen.insert(value) {
                            let original = projection.captured_definition(value)?;
                            let Some(finished) = projection.relation_binding(function, original)? else {
                                return Err(freeze("source-loop/phi-kind"));
                            };
                            let source = match &finished.1 {
                                MirInstruction::Copy { src, .. } => Some(*src),
                                _ => None,
                            };
                            if !view.dependencies.contains(&finished) {
                                view.dependencies.push(finished);
                            }
                            let Some(source) = source else { break };
                            value = source;
                        }
                    }
                    visit(function, &view)?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    fn project_text_operations_v1(
        function: &MirFunction, symbol: &str, projection: &physical_boundary::FinishedBindings,
        originals: &[(BasicBlockId, MirInstruction)],
    ) -> Result<Vec<(BasicBlockId, MirInstruction)>, String> {
        let mut operations = Vec::new();
        for original in originals {
            let selected = matches!(original.1,
                MirInstruction::StringResidenceInstall { .. } | MirInstruction::StringLength { .. }
                | MirInstruction::StringIndexOf { .. } | MirInstruction::StringCompare { .. }
                | MirInstruction::Invoke { .. });
            if !selected { continue; }
            let finished = projection.binding(original.0, &original.1)?
                .ok_or_else(|| freeze("finished-local-call/producer-removed"))?;
            if !projection.recorded().contains(&finished) {
                return Err(freeze("finished-local-call/producer-unrecorded"));
            }
            super::finalized_source_projection::find_finished_producer(symbol, &finished, function)?;
            if !operations.contains(&finished) { operations.push(finished); }
        }
        Ok(operations)
    }

}

impl FinalizedRootSourceHandoffV1 {
    /// Exact original receiver/entry/Call correspondence. Class alone is not
    /// executable receiver permission; the same checked packet remains owner.
    pub(in crate::mir) fn completed_call_receiver_v1(
        &self, packet: FinalizedBorrowedCallPacketV1<'_>, arguments: &[LocalCallArgumentV1],
        function: &MirFunction, coordinate: (BasicBlockId, usize),
    ) -> Result<Option<(crate::mir::normal_callable_semantic_package::BorrowedFormalDomainV1, ValueId, MirInstruction,
        Vec<((BasicBlockId, MirInstruction), (BasicBlockId, usize))>)>, String> {
        let FinalizedBorrowedCallPacketV1::Lexical(packet) = packet else { return Ok(None); };
        let Some(read) = packet.lexical_receiver_read_v1() else { return Ok(None); };
        let row = packet.original_row()?;
        let owner = row.call_site().owner();
        if !self.has_borrowed_ordinary_entry_v1(owner) { return Ok(None); }
        let binding = row.receiver_binding()?;
        let entry = self.borrowed_ordinary_entry_source_for_function_v1(owner, function)?;
        let Some(domain) = entry.completed_receiver_domain_v1(row.source_target())?
            else { return Ok(None); };
        let expected = if binding == domain.binding() {
            self.borrowed_ordinary_entry_values_v1(owner)?.iter()
                .find(|(ordinal, formal, _)| *ordinal == domain.ordinal() && *formal == domain.binding())
                .map(|(_, _, value)| *value).ok_or_else(|| freeze("finished-copy/owner"))?
        } else {
            let mut value = None;
            self.with_borrowed_ordinary_alias_copies_v1(owner, function, |_, _, alias, formal, original, _| {
                if alias == binding && (formal != domain.binding() || value.replace(original).is_some()) {
                    return Err(freeze("finished-copy/owner"));
                }
                Ok(())
            })?;
            value.ok_or_else(|| freeze("finished-copy/owner"))?
        };
        let copies = read.loan_forwarded_copies(binding, expected)?;
        let receiver = read.value_for(owner, row.receiver_site().node(), binding).map_err(|issue| issue.to_string())?;
        let call = packet.call_in_context(owner, arguments, CallValidationContextV1::Finalized(self))?;
        if !matches!(&call.callee, crate::mir::Callee::SameModuleInstance { key, receiver: actual }
            if key == row.target() && *actual == receiver) { return Err(freeze("finished-local-call/original-producer")); }
        let (symbol, finished) = self.ledger.finished_binding_for_owner(owner, packet.invoke_binding())?;
        if symbol != function.signature.name
            || super::finalized_source_projection::find_finished_producer(&symbol, &finished, function)? != coordinate
            || !matches!(&finished.1, MirInstruction::Invoke { operation: crate::mir::instruction::InvokeOperation::Call { call: actual, .. }, .. } if actual == &call) {
            return Err(freeze("finished-local-call/original-producer"));
        }
        let copies = self.ledger.with_finished_projection(owner, |symbol, projection| {
            copies.iter().map(|original| {
                let binding = projection.relation_binding(function, original)?
                    .ok_or_else(|| freeze("finished-copy/owner"))?;
                let coordinate = super::finalized_source_projection::find_finished_producer(symbol, &binding, function)?;
                Ok((binding, coordinate))
            }).collect::<Result<Vec<_>, String>>()
        })?;
        Ok(Some((domain, receiver, finished.1, copies)))
    }
}
