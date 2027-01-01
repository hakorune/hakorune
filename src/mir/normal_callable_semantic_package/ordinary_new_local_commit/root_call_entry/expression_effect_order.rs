//! Normal-path ordering, complete scope and recorded finishing correspondence.
use super::*;
use crate::mir::resolved_semantics::OperationSiteV1;

impl<'a> ExpressionPhysicalProjectionRefV1<'a> {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn assignment_operation_binding(&self, context: CallValidationContextV1<'_>) -> Result<Option<&Binding>, String> {
        let Some((operator, old)) = self.frame.source().assignment_operation() else { return Ok(None) };
        let operand = |index: usize| self.values.get(index).and_then(Option::as_ref).and_then(EvaluatedExpressionValueV1::value);
        let (Some(left), Some(right)) = (operand(old), operand(0)) else { return Err(freeze("rebind-expression/operands")); };
        if let Some(scalar) = &self.frame.assignment_scalar {
            let original = context.ledger().scalar_emissions.original_v1(scalar)?;
            let row = self.require_unique(|row| row == &original.original().1)?;
            let dst = row.1.dst_value().ok_or_else(|| freeze("rebind-expression/assignment-result"))?;
            original.validate_expression_operands_v1((left, right), dst, self.original)?;
            return Ok(Some(row));
        }
        self.require_unique(|row| matches!(row, MirInstruction::BinOp { op, lhs, rhs, .. }
            if (*op, *lhs, *rhs) == (operator, left, right))).map(Some)
    }
    pub(in crate::mir) fn ordered_bindings_in_context(
        &self,
        context: CallValidationContextV1<'_>,
    ) -> Result<Vec<Binding>, String> {
        Ok(self.node_bindings_in_context(context)?.into_iter().flat_map(|(_, rows)| rows).collect())
    }

    /// The recorded rows in source order, grouped by the node that emitted them;
    /// a condition's own comparison follows under no node.
    pub(super) fn node_bindings_in_context(
        &self,
        context: CallValidationContextV1<'_>,
    ) -> Result<Vec<(Option<OperationSiteV1>, Vec<Binding>)>, String> {
        let mut groups: Vec<(Option<OperationSiteV1>, Vec<Binding>)> = Vec::new();
        let source = self.frame.source();
        for &index in self
            .frame
            .ordered_nodes()
            .iter()
            .filter(|node| self.node_selected(**node))
        {
            if self.frame.transfers_node(index)
                && !self
                    .frame
                    .direct_array_receiver_v1(index)
                    .is_some_and(|core| self.node_selected(core.node()))
            {
                continue;
            }
            let at = groups.len();
            groups.push((Some(source.expression_operation_site_v1(index)), Vec::new()));
            let (earlier, current) = groups.split_at_mut(at);
            let ordered = &mut current[0].1;
            if self.frame.node_is_identity(index)
                && matches!(
                    source.nodes()[index].source(),
                    Node::Shape(
                        crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { .. }
                    )
                )
            {
                ordered.extend(context.ledger().expression_field_read_bindings_v1(
                    &OwnedExprSiteV1::new(source.owner(), source.nodes()[index].site().clone()),
                    source,
                    context,
                )?);
                continue;
            }
            if self.frame.cores().contains_key(&index) {
                let value = self.values[index]
                    .as_ref()
                    .and_then(EvaluatedExpressionValueV1::value)
                    .ok_or_else(|| freeze("expression-core/result-missing"))?;
                let result = self.require_unique(|row| row.dst_value() == Some(value))?;
                let (operation, conversion) = self.core_operation_v1(&self.frame.cores()[&index])?;
                if matches!(operation, std::ops::ControlFlow::Continue(_)) {
                    ordered.push(result.clone());
                    continue;
                }
                let MirInstruction::InvokeNormalResult { invoke_block, .. } = result.1 else {
                    return Err(freeze("expression-core/projection"));
                };
                // The read is the one the source and its checked operands name.
                let invoke = self.original.iter()
                    .find(|(block, row)| *block == invoke_block && matches!(row, MirInstruction::Invoke { operation: actual, normal_landing, .. }
                        if operation == std::ops::ControlFlow::Break(actual.clone()) && *normal_landing == result.0))
                    .ok_or_else(|| freeze("expression-core/invoke"))?;
                ordered.extend(conversion.into_iter().flatten());
                ordered.extend([invoke.clone(), result.clone()]);
                continue;
            }
            if source.transparent_tail_node_v1(index).is_some() {
                continue;
            }
            if matches!(source.nodes()[index].source(), Node::Reference(_)) {
                continue;
            }
            if let Some(packet) = self
                .calls()
                .find(|packet| packet.call_site().site() == source.nodes()[index].site())
            {
                let call = self
                    .frame
                    .calls()
                    .iter()
                    .find(|call| call.site() == packet.call_site())
                    .ok_or_else(|| freeze("print-expression/call-source"))?;
                ordered.extend(packet.ordered_call_bindings_in_context_v1(
                    source.owner(),
                    call.arguments(),
                    context,
                )?);
                continue;
            }
            if let Some(packet) = self
                .dynamic_calls()
                .find(|packet| packet.source().site().site() == source.nodes()[index].site())
            {
                ordered.extend(packet.scope_bindings_in_context_v1(context)?.0);
                continue;
            }
            if let (
                Node::Literal(crate::mir::resolved_semantics::ResolvedLiteralSourceV1::Null),
                Some(EvaluatedExpressionValueV1::Null(value)),
            ) = (source.nodes()[index].source(), self.values[index].as_ref())
            {
                ordered.push(self.require_unique(|row| matches!(row,MirInstruction::Const {dst,value:crate::mir::ConstValue::Null} if dst==value))?.clone());
                continue;
            }
            if let (
                Node::Literal(literal @ crate::mir::resolved_semantics::ResolvedLiteralSourceV1::Float(_)),
                Some(EvaluatedExpressionValueV1::Float(value)),
            ) = (source.nodes()[index].source(), self.values[index].as_ref())
            {
                ordered.push(self.require_unique(|row| original_const_matches_v1(literal, *value, row))?.clone());
                continue;
            }
            if let Some((op, operand)) = source.unary_operand_node_v1(index) {
                let result = self.values[index].as_ref().and_then(EvaluatedExpressionValueV1::value)
                    .ok_or_else(|| freeze("expression/not-operand"))?;
                ordered.extend(self.unary_bindings_v1(op, operand, result)?);
                continue;
            }
            if let Some(EvaluatedExpressionValueV1::Bool(value)) = self.values[index].as_ref() {
                if source.nodes()[index].binary().is_some() {
                    ordered.extend(scalar_condition_bindings_v1(
                        self.frame,
                        index,
                        self.values,
                        None,
                        *value,
                        self.original,
                    )?);
                } else {
                    ordered.push(
                        self.require_unique(|row| row.dst_value() == Some(*value))?
                            .clone(),
                    );
                }
                continue;
            }
            if self.frame.records_root_literal_v1() {
                // The carried literal is a recorded constant of its own.
                let value = self.values[index].as_ref().and_then(EvaluatedExpressionValueV1::value)
                    .ok_or_else(|| freeze("expression/return-carrier-origin"))?;
                ordered.push(self.require_unique(|row| row.dst_value() == Some(value))?.clone());
                continue;
            }
            match self.values[index]
                .as_ref()
                .map(|value| value.as_operand())
                .transpose()?
            {
                Some(Operand::NormalInteger(value)) => {
                    if matches!(
                        source.nodes()[index].source(),
                        Node::Shape(
                            crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { .. }
                        )
                    ) {
                        ordered.extend(context.ledger().expression_field_read_bindings_v1(
                            &OwnedExprSiteV1::new(
                                source.owner(),
                                source.nodes()[index].site().clone(),
                            ),
                            source,
                            context,
                        )?);
                    } else {
                        let scalar = self
                            .frame
                            .operations()
                            .iter()
                            .find(|loan| loan.node() == index)
                            .and_then(|loan| loan.scalar_source_v1());
                        if let Some(scalar) = scalar {
                            let original = context.ledger().scalar_emissions.original_v1(scalar)?;
                            let from = ordered.len();
                            for relation in original.operand_relations() {
                                relation.append_materialization_chain_v1(ordered);
                            }
                            // An operand shared with an earlier node is evaluated there.
                            let chain = ordered.split_off(from);
                            ordered.extend(chain.into_iter().filter(|row| !earlier.iter().any(|(_, rows)| rows.contains(row))));
                        }
                        ordered.push(
                            self.require_unique(|row| row.dst_value() == Some(*value))?
                                .clone(),
                        );
                    }
                }
                Some(Operand::TextOperand(value))
                    if index == 0
                        && source.root().initializer().is_some()
                        && matches!(
                            source.nodes()[index].source(),
                            Node::Literal(crate::mir::resolved_semantics::ResolvedLiteralSourceV1::String(_))
                        ) =>
                {
                    ordered.push(
                        self.require_unique(|row| row.dst_value() == Some(*value))?
                            .clone(),
                    );
                }
                Some(Operand::OwnedString(value)) => {
                    let result = self.require_unique(|row| row.dst_value() == Some(*value))?;
                    let MirInstruction::InvokeNormalResult { invoke_block, .. } = result.1 else {
                        return Err(freeze("print-expression/add-result"));
                    };
                    let invoke = self
                        .original
                        .iter()
                        .find(|(id, row)| {
                            *id == invoke_block && matches!(row, MirInstruction::Invoke { .. })
                        })
                        .ok_or_else(|| freeze("print-expression/add-invoke"))?;
                    ordered.extend([invoke.clone(), result.clone()]);
                }
                Some(Operand::DynamicCarrier(value)) => {
                    ordered.extend(self.dynamic_operator_original_v1(index, *value)?);
                }
                _ => {}
            }
        }
        if let Some(pair) = self.comparison_pair()? {
            groups.push((None, pair));
        }
        if let Some(row) = self.assignment_operation_binding(context)? {
            let mut rows = Vec::new();
            if let Some(scalar) = &self.frame.assignment_scalar {
                let original = context.ledger().scalar_emissions.original_v1(scalar)?;
                for relation in original.operand_relations() {
                    relation.append_materialization_chain_v1(&mut rows);
                }
                rows.retain(|row| !groups.iter().any(|(_, earlier)| earlier.contains(row)));
            }
            rows.push(row.clone());
            groups.push((Some(source.result_operation_site_v1()), rows));
        }
        Ok(groups)
    }

    /// The original unary row and the truth test required by a Boolean operand.
    pub(super) fn unary_bindings_v1(&self, op: crate::mir::UnaryOp, operand: usize, result: ValueId) -> Result<Vec<Binding>, String> {
        let row = self.require_unique(|row| matches!(row, MirInstruction::UnaryOp {
            dst, op: emitted, .. } if *dst == result && *emitted == op))?;
        let MirInstruction::UnaryOp { operand: input, .. } = row.1 else { unreachable!() };
        let mut rows = if op == crate::mir::UnaryOp::Not && self.frame.truth_node_v1(operand) {
            scalar_condition_bindings_v1(self.frame, operand, self.values, None, input, self.original)?
        } else if self.values[operand].as_ref().and_then(|value| value.value()) == Some(input) {
            Vec::new()
        } else {
            return Err(freeze("expression/not-operand"));
        };
        rows.push(row.clone());
        Ok(rows)
    }

    /// One source-owned scope checker. The source query chooses an original
    /// inline interval or CFG boundaries; dependency and membership laws agree.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_original_scope(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        covered: &std::collections::BTreeSet<BasicBlockId>,
        entry_binding: &Option<Binding>,
        terminal: &Option<Binding>,
        continuation: &Option<Binding>,
        ordered: &[Binding],
        finishing: Option<&super::super::super::super::physical_boundary::FinishedBindings>,
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        use std::collections::BTreeSet;
        let ledger = context.ledger();
        let fault_path = BodyFaultPath::projected(ledger, function, self.frame.source().owner(), finishing)?;
        self.validate_source(context)?;
        self.validate_reference_dependencies(context, function, finishing)?;
        let mut calls = Vec::new();
        let mut copies = Vec::new();
        for (observation, packet) in self.source_calls().zip(self.calls()) {
            copies.extend(
                packet
                    .copy_dependencies_in_context(context)?
                    .into_iter()
                    .map(|(_, binding)| binding),
            );
            packet.visit_original_nodes_v1(
                self.frame.source().owner(),
                observation.arguments(),
                ledger,
                &mut |node, _| {
                    calls.extend(node.taken_argument_scope_bindings_v1(context)?);
                    calls.extend(
                        self.original
                            .iter()
                            .filter(|binding| {
                                node.has_original_scope_binding_at(node.call_site(), binding)
                            })
                            .cloned(),
                    );
                    Ok(())
                },
            )?;
        }
        for (_, node) in self
            .frame
            .source()
            .nodes()
            .iter()
            .enumerate()
            .filter(|(node, _)| self.node_selected(*node))
        {
            copies.extend(ledger.checked_field_copy_dependencies_v1(
                &OwnedExprSiteV1::new(self.frame.source().owner(), node.site().clone()),
                context,
            )?);
        }
        copies.extend(self.scalar_copy_dependencies_v1(context)?);
        for packet in self.dynamic_calls() {
            copies.extend(packet.scope_bindings_in_context_v1(context)?.1);
        }
        for read in self.path_reads {
            copies.extend_from_slice(read.original_copy_dependencies_v1()?);
        }
        for read in self.reference_reads.values() {
            copies.extend(read.dependencies()?);
        }

        let mut scope = BTreeSet::new();
        let mut scope_bindings = Vec::new();
        let mut stopped = Vec::new();
        let framed = match (entry_binding, terminal, continuation) {
            (None, None, None) => {
                if ledger.expression_requires_fault_frame_v1(self.frame)? {
                    return Err(freeze("expression/fault-frame-required"));
                }
                let (block, start, end, had_entry_frame) = self
                    .inline_range
                    .ok_or_else(|| freeze("expression/inline-range-missing"))?;
                match finishing {
                    Some(boundary) => {
                        // Original byte indexes cannot describe contracted code.
                        // Preserve the complete captured final sequence instead.
                        scope_bindings.extend_from_slice(self.original);
                        scope.insert(
                            boundary
                                .destination(block)
                                .ok_or_else(|| freeze("print-expression/scope-disconnected"))?,
                        );
                    }
                    None => {
                        let body = function
                            .blocks
                            .get(&block)
                            .ok_or_else(|| freeze("print-expression/scope-block"))?;
                        let inserted_frame = if block == function.entry_block {
                            let expected_mode =
                                if ledger.root_owner() == Some(self.frame.source().owner()) {
                                    crate::mir::instruction::FaultFrameMode::RootOwned
                                } else {
                                    crate::mir::instruction::FaultFrameMode::Borrowed
                                };
                            let frames: Vec<_> = function
                                .blocks
                                .iter()
                                .flat_map(|(id, body)| {
                                    body.instructions.iter().enumerate().filter_map(
                                        move |(index, row)| {
                                            matches!(row, MirInstruction::FaultFrameEnter { .. })
                                                .then_some((*id, index, row))
                                        },
                                    )
                                })
                                .collect();
                            let has_frame = match frames.as_slice() {
                                [] => false,
                                [(id, index, MirInstruction::FaultFrameEnter { mode, .. })]
                                    if *id == block
                                        && *mode == expected_mode
                                        && body.instructions[..*index].iter().all(|row| {
                                            matches!(row, MirInstruction::Phi { .. })
                                        }) =>
                                {
                                    true
                                }
                                _ => return Err(freeze("print-expression/frame-mode")),
                            };
                            if had_entry_frame && !has_frame {
                                return Err(freeze("expression/inline-range-drift"));
                            }
                            usize::from(has_frame && !had_entry_frame)
                        } else {
                            0
                        };
                        let interval = body
                            .instructions
                            .get(start + inserted_frame..end + inserted_frame)
                            .ok_or_else(|| freeze("expression/inline-range-drift"))?;
                        if self.original.iter().any(|(id, instruction)| {
                            *id != block
                                || interval
                                    .iter()
                                    .filter(|actual| *actual == instruction)
                                    .count()
                                    != 1
                        }) {
                            return Err(freeze("print-expression/scope-disconnected"));
                        }
                        scope_bindings.extend(
                            interval
                                .iter()
                                .cloned()
                                .map(|instruction| (block, instruction)),
                        );
                        scope.insert(block);
                    }
                }
                None
            }
            (Some(entry_binding), Some(terminal), Some(continuation)) => {
                // Framed capture uses original CFG coordinates. Its final
                // acquisition/Fault and projection checks have their own owner.
                if finishing.is_some() {
                    return Err(freeze("expression/inline-delimiter-drift"));
                }
                if self.inline_range.is_some()
                    || !ledger.expression_requires_fault_frame_v1(self.frame)?
                {
                    return Err(freeze("expression/inline-delimiter-drift"));
                }
                let MirInstruction::Jump {
                    target: entry,
                    edge_args: None,
                } = entry_binding.1
                else {
                    return Err(freeze("print-expression/entry-shape"));
                };
                if entry == entry_binding.0 || entry_binding.0 == continuation.0 {
                    return Err(freeze("print-expression/entry-boundary"));
                }
                if !super::super::super::super::physical_boundary::check_binding(
                    function,
                    None,
                    entry_binding.0,
                    &entry_binding.1,
                )? {
                    return Err(freeze("print-expression/entry-missing"));
                }
                let mut pending = vec![entry];
                while let Some(id) = pending.pop() {
                    if !scope.insert(id) {
                        continue;
                    }
                    let block = function
                        .blocks
                        .get(&id)
                        .ok_or_else(|| freeze("print-expression/scope-block"))?;
                    if id == continuation.0 {
                        if block.terminator.as_ref() != Some(&continuation.1)
                            || !block.instructions.is_empty()
                        {
                            return Err(freeze("print-expression/continuation-body"));
                        }
                        continue;
                    }
                    scope_bindings.extend(
                        block
                            .all_instructions()
                            .map(|instruction| (id, instruction.clone())),
                    );
                    let terminal = block
                        .terminator
                        .as_ref()
                        .ok_or_else(|| freeze("print-expression/scope-terminal"))?;
                    match terminal {
                        MirInstruction::Jump {
                            target,
                            edge_args: None,
                        } => pending.push(*target),
                        MirInstruction::Invoke {
                            normal_landing,
                            fault_landing,
                            ..
                        } => {
                            pending.push(*normal_landing);
                            stopped.push((id, 1, *fault_landing));
                        }
                        MirInstruction::Branch {
                            then_bb,
                            else_bb,
                            then_edge_args: None,
                            else_edge_args: None,
                            ..
                        } if covered.contains(&id) => {
                            pending.extend([*then_bb, *else_bb]);
                        }
                        _ => return Err(freeze("print-expression/scope-escape")),
                    }
                }

                Some((entry_binding, terminal, continuation, entry))
            }
            _ => return Err(freeze("expression/inline-delimiter-drift")),
        };
        // Every operation and copy is authorized by the same complete source
        // inventories, regardless of the representation's structural boundary.
        for binding in &scope_bindings {
            let structural = framed.is_some()
                && matches!(
                    binding.1,
                    MirInstruction::Jump {
                        edge_args: None,
                        ..
                    }
                );
            let approved = structural
                || ordered.contains(binding)
                || copies.contains(binding)
                || calls.contains(binding)
                || framed.is_some()
                    && covered.contains(&binding.0)
                    && matches!(
                        binding.1,
                        MirInstruction::Invoke { .. }
                            | MirInstruction::ArrayResidenceRelease { .. }
                            | MirInstruction::Branch { .. }
                    );
            if !approved || !self.original.contains(binding) && !copies.contains(binding) {
                return Err(freeze("print-expression/unowned-scope-instruction"));
            }
        }
        let mut actual_order = Vec::new();
        for original in ordered {
            match finishing {
                Some(boundary) => {
                    if let Some(actual) = boundary.binding(original.0, &original.1)? {
                        actual_order.push(actual);
                    }
                }
                None => actual_order.push(original.clone()),
            }
        }
        normal_order(function, &actual_order)?;
        if let Some(boundary) = finishing {
            if context.is_finalized() {
                boundary.validate_finished_sequences_v1(function)?;
            }
        }
        if let Some((entry_binding, terminal, continuation, entry)) = framed {
            let fault_blocks = fault_path.stopped_blocks(function, &stopped)?;
            if !scope.contains(&terminal.0)
                || !scope.contains(&continuation.0)
                || ordered.iter().any(|(id, _)| !scope.contains(id))
                || covered.iter().any(|id| !scope.contains(id) && !fault_blocks.contains(id))
            {
                return Err(freeze("print-expression/scope-disconnected"));
            }
            if let Some(pair) = self.comparison_pair()? {
                // A fallible operand can retain a frame even when the
                // comparison itself is a normal read. The retained scope owns
                // that frame; only checked comparison rows also name it.
                let frame = self
                    .require_unique(|row| matches!(row, MirInstruction::FaultFrameEnter { .. }))?;
                let MirInstruction::FaultFrameEnter { dst, .. } = frame.1 else {
                    unreachable!()
                };
                if pair.iter().any(|(_, row)| matches!(row, MirInstruction::Invoke { fault_frame, .. } if *fault_frame != dst)) {
                    return Err(freeze("print-expression/scope-frame"));
                }
                for original in self.original {
                    if original == entry_binding || original == frame {
                        continue;
                    }
                    let projected;
                    let actual = match finishing {
                        Some(boundary) => {
                            projected = boundary.binding(original.0, &original.1)?;
                            let Some(actual) = projected.as_ref() else { continue };
                            actual
                        }
                        None => original,
                    };
                    if !scope.contains(&actual.0) && !fault_path.check_fault_binding(function, &fault_blocks, actual) {
                        return Err(freeze("print-expression/unowned-scope-instruction"));
                    }
                }
            }
            super::super::root_cleanup_graph::validate_private_incoming_v1(ledger, function, &scope, entry_binding, entry,
                "print-expression/scope-foreign-entry")?;
        }
        Ok(scope)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_recorded(
        &self,
        bindings: &[Binding],
        finishing: Option<&super::super::super::super::physical_boundary::FinishedBindings>,
    ) -> Result<(), String> {
        for original in self.original {
            let mapped = match finishing {
                Some(projection) => projection.binding(original.0, &original.1)?,
                None => Some(original.clone()),
            };
            // Constants may be removed only by the existing captured boundary.
            if let Some(mapped) = mapped {
                if bindings
                    .iter()
                    .filter(|binding| **binding == mapped)
                    .count()
                    != 1
                {
                    return Err(freeze("print-expression/binding-membership"));
                }
            } else if !matches!(
                original.1,
                MirInstruction::Const { .. }
                    | MirInstruction::Jump {
                        edge_args: None,
                        ..
                    }
            ) {
                return Err(freeze("print-expression/required-binding-removed"));
            }
        }
        for packet in self.calls() {
            packet.validate_recorded_projected(bindings, finishing)?;
        }
        for packet in self.dynamic_calls() {
            packet.validate_recorded_projected_v1(bindings, finishing)?;
        }
        Ok(())
    }
}

/// Check actual instruction order along the single Normal expression path.
/// This does not infer evaluation order from block allocation or SSA numbers.
pub(in super::super) fn normal_order(
    function: &MirFunction,
    ordered: &[Binding],
) -> Result<(), String> {
    let mut previous = None;
    let mut closed = std::collections::BTreeSet::new();
    for (id, instruction) in ordered {
        let block = function
            .blocks
            .get(id)
            .ok_or_else(|| freeze("print-expression/ordered-block"))?;
        let index = crate::mir::verification::utils::unique_instruction_position(
            block.all_instructions(),
            instruction,
            || freeze("print-expression/ordered-instruction"),
            || freeze("print-expression/ordered-duplicate"),
        )?;
        if let Some((mut before, previous_index, previous_was_invoke)) = previous {
            if before == *id {
                if previous_index >= index {
                    return Err(freeze("print-expression/source-order"));
                }
            } else {
                let initial = before;
                if closed.contains(id) {
                    return Err(freeze("print-expression/normal-cycle"));
                }
                while before != *id {
                    if !closed.insert(before) {
                        return Err(freeze("print-expression/normal-cycle"));
                    }
                    before = match super::super::super::root_cleanup_graph::ordered_paths::terminal(
                        function, before,
                    )? {
                        MirInstruction::Jump {
                            target,
                            edge_args: None,
                        } => *target,
                        MirInstruction::Invoke { normal_landing, .. }
                            if before == initial && previous_was_invoke =>
                        {
                            *normal_landing
                        }
                        actual => {
                            if crate::config::env::builder_debug_enabled() {
                                eprintln!("[expression-normal-order] previous={initial:?}:{previous_index} next={id:?}:{index} expected={instruction:?} blocked_at={before:?} actual={actual:?}");
                            }
                            return Err(freeze("print-expression/source-order"));
                        }
                    };
                }
            }
        }
        previous = Some((
            *id,
            index,
            matches!(instruction, MirInstruction::Invoke { .. }),
        ));
    }
    Ok(())
}

/// Corroborate the String acquisitions in a completed evaluation or its Call
/// prefix. Carrier lifetimes are checked independently on the emitted paths.
pub(in crate::mir) fn validate_expression_acquisition_prefix_v1(
    frame: &CheckedExpressionEvaluationV1,
    comparison: Option<usize>,
    before: Option<&crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1>,
    acquired: &[(OperationSiteV1, ExpressionOwnedTemporaryV1)],
    values: &[Option<EvaluatedExpressionValueV1>],
    function: &MirFunction,
) -> Result<(), String> {
    let strings: Vec<_> = acquired
        .iter()
        .filter_map(|(site, temporary)| match temporary {
            ExpressionOwnedTemporaryV1::String(value) => Some((site.clone(), *value)),
            ExpressionOwnedTemporaryV1::DynamicCarrier(_) => None,
        })
        .collect();
    validate_expression_acquisition_scope_v1(frame, comparison, before, &strings, values, function)
}

pub(in crate::mir) fn validate_expression_acquisition_scope_v1(
    frame: &CheckedExpressionEvaluationV1,
    comparison: Option<usize>,
    before: Option<&crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1>,
    acquired: &[(OperationSiteV1, ValueId)],
    values: &[Option<EvaluatedExpressionValueV1>],
    function: &MirFunction,
) -> Result<(), String> {
    if values.len() != frame.source().nodes().len() {
        return Err(freeze("expression-call/value-coverage"));
    }
    let order = match comparison {
        Some(node) => frame
            .scalar_invoke_input_order_v1(node)
            .ok_or_else(|| freeze("bool-condition/text-comparison-source"))?,
        None => frame.ordered_nodes().to_vec(),
    };
    let end = if let Some(call) = before {
        if !frame
            .calls()
            .iter()
            .any(|original| std::ptr::eq(original, call))
        {
            return Err(freeze("expression-call/original-observation"));
        }
        order
            .iter()
            .position(|node| frame.source().nodes()[*node].site() == call.site().site())
            .ok_or_else(|| freeze("expression-call/source-node"))?
    } else {
        order.len()
    };
    let expected = order[..end].iter().copied().filter(|node| {
        frame.owned_result_nodes().contains(node)
            // Text acquisitions and opaque carriers have distinct lifetime
            // pools. Dynamic results remain checked by the owned-flow owner.
            && !frame.cores().get(node).is_some_and(|core| core.is_array_dynamic_get_v1())
            && !frame.operations().iter().any(|operation| operation.node() == *node
                && operation.normal_result_v1() == Some(crate::mir::dynamic_operator_contract::DynamicOperatorNormalResultV1::SelfContainedNonAliasingDynamicCarrier))
            && !frame.calls().iter().any(|call| {
                call.site().site() == frame.source().nodes()[*node].site()
                    && call.dynamic_invocation_result_lifecycle_v1().is_some()
            })
    }).map(|node| frame.source().expression_operation_site_v1(node));
    if acquired.iter().map(|(site, _)| site.clone()).ne(expected.clone()) {
        if crate::config::env::builder_debug_enabled() {
            eprintln!(
                "[acquisition-prefix] function={} acquired={:?} expected={:?} owned_results={:?}",
                function.signature.name,
                acquired.iter().map(|(site, _)| site).collect::<Vec<_>>(),
                expected.collect::<Vec<_>>(),
                frame.owned_result_nodes()
            );
        }
        return Err(freeze("expression-call/acquisition-prefix"));
    }
    let mut seen_values = std::collections::BTreeSet::new();
    for (site, value) in acquired {
        let node = frame.source().operation_expression_node_v1(site)
            .ok_or_else(|| freeze("expression-call/acquisition-node-value"))?;
        if values.get(node) != Some(&Some(Operand::OwnedString(*value).into())) {
            return Err(freeze("expression-call/acquisition-node-value"));
        }
        if !seen_values.insert(*value) || function.params.contains(value) {
            return Err(freeze("expression-call/duplicate-acquisition"));
        }
        let mut producers = function
            .blocks
            .iter()
            .flat_map(|(id, block)| block.all_instructions().map(move |row| (*id, row)))
            .filter(|(_, row)| row.dst_value() == Some(*value));
        let Some((landing, MirInstruction::InvokeNormalResult { invoke_block, .. })) =
            producers.next()
        else {
            return Err(freeze("expression-call/acquisition-projection"));
        };
        if producers.next().is_some()
            || !matches!(function.blocks.get(invoke_block)
            .and_then(|block| block.terminator.as_ref()),
            Some(MirInstruction::Invoke { operation, normal_landing, .. })
                if operation.normal_result_kind() == Some(crate::mir::instruction::InvokeNormalResultKind::OwnedString) && *normal_landing == landing)
        {
            return Err(freeze("expression-call/acquisition-producer"));
        }
    }
    Ok(())
}
