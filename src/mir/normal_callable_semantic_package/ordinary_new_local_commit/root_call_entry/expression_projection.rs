//! Borrowed physical correspondence for one checked original expression body.
//! Purpose wrappers retain source identity, terminal effects and lifetime policy.
use super::*;
use crate::mir::instruction::{StringInvokeOperand as Operand, StringInvokeOperation as Operation};
use crate::mir::normal_callable_semantic_package::CallValidationContextV1;
use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1;
use crate::mir::resolved_semantics::ResolvedLiteralSourceV1 as Literal;
use crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1 as Node;
use std::rc::Rc;
type Binding = (BasicBlockId, MirInstruction);

pub(super) fn materialize_pair_matches(
    original: &[Binding],
    invoke: &Binding,
    normal: &Binding,
    result: ValueId,
    input: Option<&Operand>,
) -> bool {
    matches!(&invoke.1, MirInstruction::Invoke {
        operation: InvokeOperation::String(Operation::Materialize { value }),
        normal_landing,
        ..
    } if input.is_none_or(|input| value == input) && *normal_landing == normal.0)
        && matches!(normal.1, MirInstruction::InvokeNormalResult { invoke_block, dst }
            if invoke_block == invoke.0 && dst == result)
        && original.contains(invoke)
        && original.contains(normal)
}
#[path = "expression_reference_read.rs"]
mod reference_read;
pub(in crate::mir) use reference_read::{
    BranchDynamicAcquisitionV1, BranchDynamicPhiObservationV1, BranchEmissionTableV1,
    BranchPointRoleV1, BranchReadPhiObservationV1, BranchScalarPhiObservationV1,
    BranchTextPhiObservationV1, ExpressionReferenceReadV1, ReferenceProducerV1,
    ScalarBindingReadProofV1,
};
#[path = "expression_terminal_paths.rs"]
mod terminal_paths;
pub(in crate::mir) use terminal_paths::{
    ExpressionCallArgumentSourceV1, ExpressionCallTransientPrefixV1, ExpressionOwnedTemporaryV1,
};

#[path = "expression_read_value.rs"]
mod read_value;
pub(crate) use read_value::EvaluatedExpressionValueV1;

#[path = "expression_source_values.rs"]
mod source_values;
pub(super) use source_values::{original_const_matches_v1, original_scalar_copy_matches_v1};
pub(crate) use source_values::{checked_expression_core_operation_v1, checked_expression_core_with_index_v1, FrameFreeExpressionReadV1};
#[path = "expression_effect_order.rs"]
mod effect_order;
#[path = "expression_origin_obligations.rs"]
mod origin_obligations;

/// A view of the purpose's original observations, never a second packet pool.
/// Successful correspondence grants no terminal, residence or cleanup rights.
pub(in crate::mir) struct ExpressionPhysicalProjectionRefV1<'a> {
    frame: &'a CheckedExpressionEvaluationV1,
    values: &'a [Option<EvaluatedExpressionValueV1>],
    calls: &'a [Rc<EmittedLexicalCallProjectionV1>],
    dynamic_calls: &'a [Rc<EmittedDynamicInvocationCallProjectionV1>],
    path_reads: &'a [std::rc::Rc<crate::mir::builder::ExactLexicalReadV1>],
    reference_reads: &'a std::collections::BTreeMap<usize, ExpressionReferenceReadV1>,
    original: &'a [Binding],
    inline_range: Option<(BasicBlockId, usize, usize, bool)>,
    comparison: Option<(usize, ValueId)>,
    root_fault: Option<BasicBlockId>,
    scalar_receiver: Option<&'a crate::mir::builder::ExactLexicalReadV1>,
}
impl<'a> ExpressionPhysicalProjectionRefV1<'a> {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn with_root_fault_v1(
        mut self,
        root_fault: Option<BasicBlockId>,
    ) -> Self {
        self.root_fault = root_fault;
        self
    }
    /// Borrow destination-specific calls without storing them in the shared record.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn with_dynamic_calls_v1(
        mut self,
        calls: &'a [Rc<EmittedDynamicInvocationCallProjectionV1>],
    ) -> Self {
        self.dynamic_calls = calls;
        self
    }
    pub(super) fn permits_empty_bindings_v1(&self, ledger: &OrdinaryNewClaimLedgerV1) -> Result<bool, String> {
        Ok(self.original.is_empty()
            && self.inline_range.is_some()
            && !ledger.expression_requires_fault_frame_v1(self.frame)?)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_normal_order_v1(
        function: &MirFunction,
        ordered: &[Binding],
    ) -> Result<(), String> {
        normal_order(function, ordered)
    }
    pub(in crate::mir) fn new(
        frame: &'a CheckedExpressionEvaluationV1,
        values: &'a [Option<EvaluatedExpressionValueV1>],
        calls: &'a [Rc<EmittedLexicalCallProjectionV1>],
        path_reads: &'a [std::rc::Rc<crate::mir::builder::ExactLexicalReadV1>],
        reference_reads: &'a std::collections::BTreeMap<usize, ExpressionReferenceReadV1>,
        original: &'a [Binding],
    ) -> Self {
        Self::new_with_dynamic(
            frame,
            values,
            calls,
            &[],
            path_reads,
            reference_reads,
            original,
        )
    }

    pub(in crate::mir) fn new_with_dynamic(
        frame: &'a CheckedExpressionEvaluationV1,
        values: &'a [Option<EvaluatedExpressionValueV1>],
        calls: &'a [Rc<EmittedLexicalCallProjectionV1>],
        dynamic_calls: &'a [Rc<EmittedDynamicInvocationCallProjectionV1>],
        path_reads: &'a [std::rc::Rc<crate::mir::builder::ExactLexicalReadV1>],
        reference_reads: &'a std::collections::BTreeMap<usize, ExpressionReferenceReadV1>,
        original: &'a [Binding],
    ) -> Self {
        Self {
            frame,
            values,
            calls,
            dynamic_calls,
            path_reads,
            reference_reads,
            original,
            inline_range: None,
            comparison: None,
            root_fault: None,
            scalar_receiver: None,
        }
    }

    pub(super) fn corroborate_outer_scope_v1(
        &self,
        ledger: &OrdinaryNewClaimLedgerV1,
        entry: &Option<Binding>,
        continuation: &Option<Binding>,
        start: BasicBlockId,
        end: BasicBlockId,
    ) -> Result<(), String> {
        let matches = if ledger.expression_requires_fault_frame_v1(self.frame)? {
            self.inline_range.is_none()
                && entry.as_ref().is_some_and(|row| row.0 == start)
                && matches!(continuation.as_ref(), Some((_, MirInstruction::Jump { target, edge_args: None })) if *target == end)
        } else {
            entry.is_none()
                && continuation.is_none()
                && start == end
                && self
                    .inline_range
                    .is_some_and(|(block, _, _, _)| block == start)
        };
        if !matches {
            return Err(freeze("source-loop/binding-frame-correspondence"));
        }
        Ok(())
    }

    pub(in crate::mir) fn with_inline_range_v1(
        mut self,
        range: Option<(BasicBlockId, usize, usize, bool)>,
    ) -> Self {
        self.inline_range = range;
        self
    }


    pub(in crate::mir) fn for_comparison_inputs(
        mut self,
        node: usize,
        result: ValueId,
        receiver: Option<&'a crate::mir::builder::ExactLexicalReadV1>,
    ) -> Result<Self, String> {
        self.frame
            .scalar_invoke_input_order_v1(node)
            .ok_or_else(|| freeze("bool-condition/text-comparison-source"))?;
        self.comparison = Some((node, result));
        self.scalar_receiver = receiver;
        Ok(self)
    }
    /// Shared purpose-acquisition correspondence. The source evaluation's root
    /// remains unchanged when a destination materializes its independent Text.

    fn node_selected(&self, node: usize) -> bool {
        self.comparison.is_none_or(|(root, _)| {
            (node != root || self.frame.truth_node_v1(root))
                && self.frame.source().nodes()[node]
                    .site()
                    .node()
                    .segments()
                    .starts_with(self.frame.source().nodes()[root].site().node().segments())
        })
    }
    fn source_calls(
        &self,
    ) -> impl Iterator<Item = &crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1>
    {
        self.frame.calls().iter().filter(|call| {
            self.frame
                .source()
                .nodes()
                .iter()
                .position(|node| node.site() == call.site().site())
                .is_some_and(|node| self.node_selected(node))
                && call.dynamic_invocation_source_v1().is_none()
        })
    }
    fn source_dynamic_calls(
        &self,
    ) -> impl Iterator<Item = &crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1>
    {
        self.frame.calls().iter().filter(|call| {
            self.frame
                .source()
                .nodes()
                .iter()
                .position(|node| node.site() == call.site().site())
                .is_some_and(|node| self.node_selected(node))
                && call.dynamic_invocation_source_v1().is_some()
        })
    }
    /// Connect the original index carrier to the Integer acquired on the edge
    /// which enters Get. Validation reconstructs the pair from the recorded MIR.
    pub(super) fn core_operation_v1(
        &self,
        core: &crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1,
    ) -> Result<(
        std::ops::ControlFlow<InvokeOperation, FrameFreeExpressionReadV1>,
        Option<[Binding; 2]>,
    ), String> {
        let mut conversion = None;
        let operation = checked_expression_core_with_index_v1(core, self.values, |carrier| {
            let drift = || freeze("expression-core/array-index-projection");
            let result = self.values.get(core.node()).and_then(Option::as_ref)
                .and_then(EvaluatedExpressionValueV1::value).ok_or_else(drift)?;
            let result = self.require_unique(|row| row.dst_value() == Some(result))?;
            let MirInstruction::InvokeNormalResult { invoke_block, .. } = result.1 else {
                return Err(drift());
            };
            let mut gets = self.original.iter().filter_map(|(block, row)| match row {
                MirInstruction::Invoke {
                    operation: InvokeOperation::DynamicArrayGet { index, .. }, ..
                } if *block == invoke_block => Some(*index),
                _ => None,
            });
            let index = gets.next().ok_or_else(drift)?;
            if gets.next().is_some() {
                return Err(drift());
            }
            let index_result = self.require_unique(|row| row.dst_value() == Some(index))?;
            let MirInstruction::InvokeNormalResult { invoke_block: index_block, .. } =
                index_result.1 else { return Err(drift()); };
            let integer = self.require_unique(|row| matches!(
                row, MirInstruction::Invoke {
                    operation: InvokeOperation::DynamicCarrierInteger { carrier: input },
                    normal_landing, ..
                } if *input == carrier && *normal_landing == index_result.0
            ))?;
            if integer.0 != index_block || index_result.0 != invoke_block {
                return Err(drift());
            }
            conversion = Some([integer.clone(), index_result.clone()]);
            Ok(index)
        })?;
        Ok((operation, conversion))
    }

    pub(super) fn core_normal_binding_v1(
        &self,
        expected: &InvokeOperation,
        value: ValueId,
    ) -> Result<&'a Binding, String> {
        let result = self.require_unique(|row| matches!(
            row, MirInstruction::InvokeNormalResult { dst, .. } if *dst == value
        ))?;
        let MirInstruction::InvokeNormalResult { invoke_block, .. } = result.1 else {
            unreachable!()
        };
        let invoke = self.require_unique(|row| matches!(
            row, MirInstruction::Invoke { operation, normal_landing, .. }
                if operation == expected && *normal_landing == result.0
        ))?;
        if invoke.0 != invoke_block || invoke.0 == result.0 {
            return Err(freeze("expression-core/producer"));
        }
        Ok(result)
    }

    /// Project local Count from the exact checked expression's result/receiver.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn local_array_counts_v1(
        &self,
    ) -> Result<Vec<Binding>, String> {
        let mut counts = Vec::new();
        for core in self.frame.cores().values().filter(|core| {
            self.node_selected(core.node())
                && !self.frame.transfers_node(core.node())
                && core.counts_named_array_v1()
        }) {
            let std::ops::ControlFlow::Continue(read) = checked_expression_core_operation_v1(core, self.values)? else {
                return Err(freeze("local-array-count/source"));
            };
            let dst = self.values[core.node()].as_ref().and_then(EvaluatedExpressionValueV1::value)
                .ok_or_else(|| freeze("local-array-count/results"))?;
            counts.push(self.require_unique(|row| read.matches_instruction_v1(dst, row))?.clone());
        }
        Ok(counts)
    }

    /// Borrow original Array field/operation pairs from the same complete body.
    /// Purpose owners must validate their full continuation before publishing it.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn array_operation_bindings_v1(
        &self,
        operation: &Rc<
            crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1,
        >,
        context: CallValidationContextV1<'_>,
    ) -> Result<Option<(Binding, Binding)>, String> {
        let mut cores = self.frame.cores().values().filter(|core| {
            self.node_selected(core.node())
                && !self.frame.transfers_node(core.node())
                && core
                    .field_array_access_v1()
                    .is_some_and(|source| source.as_ref() == operation.as_ref())
        });
        let Some(core) = cores.next() else {
            return Ok(None);
        };
        if cores.next().is_some() {
            return Err(freeze("finished-array-field/source-membership"));
        }
        let (array, binding) = if operation.is_count() {
            let std::ops::ControlFlow::Continue(read) =
                checked_expression_core_operation_v1(core, self.values)?
            else {
                return Err(freeze("finished-array-field/source-membership"));
            };
            let array = read
                .array_receiver_v1()
                .ok_or_else(|| freeze("finished-array-field/source-membership"))?;
            let Some(Some(EvaluatedExpressionValueV1::Operand(Operand::NormalInteger(value)))) =
                self.values.get(core.node())
            else {
                return Err(freeze("finished-array-field/source-membership"));
            };
            (array, self.require_unique(|row| matches!(row, MirInstruction::ArrayRead {
                dst: Some(dst), receiver, operation: crate::mir::instruction::ArrayReadOperationV1::Count, ..
            } if dst == value && *receiver == array))?.clone())
        } else {
            let expected = checked_expression_core_operation_v1(core, self.values)?;
            let std::ops::ControlFlow::Break(InvokeOperation::DynamicArrayGet { array, .. }) =
                expected
            else {
                return Err(freeze("finished-array-field/source-membership"));
            };
            let Some(Some(EvaluatedExpressionValueV1::Operand(Operand::DynamicCarrier(value)))) =
                self.values.get(core.node())
            else {
                return Err(freeze("finished-array-field/source-membership"));
            };
            let normal = self.require_unique(
                |row| matches!(row, MirInstruction::InvokeNormalResult { dst, .. } if dst == value),
            )?;
            let MirInstruction::InvokeNormalResult { invoke_block, .. } = normal.1 else {
                unreachable!()
            };
            let invoke = self.require_unique(|row| matches!(row, MirInstruction::Invoke { operation, normal_landing, .. }
                if std::ops::ControlFlow::Break(operation.clone()) == expected && *normal_landing == normal.0))?;
            if invoke.0 != invoke_block {
                return Err(freeze("finished-array-field/source-membership"));
            }
            (array, invoke.clone())
        };
        let field = if operation.receiver_alias_v1().is_some() {
            let mut reads = self
                .path_reads
                .iter()
                .filter(|read| read.source_value().0 == *operation.receiver());
            let read = reads
                .next()
                .ok_or_else(|| freeze("finished-array-field/source-membership"))?;
            if reads.next().is_some() {
                return Err(freeze("finished-array-field/source-membership"));
            }
            let (value, original) = context
                .ledger()
                .array_alias_operation_read_v1(operation, read, context)?;
            if value != array {
                return Err(freeze("finished-array-field/source-membership"));
            }
            original
        } else {
            let original = context.ledger().expression_field_read_emission_v1(
                operation.receiver(),
                self.frame.source(),
                context,
            )?;
            if original.1.dst_value() != Some(array) {
                return Err(freeze("finished-array-field/source-membership"));
            }
            original
        };
        Ok(Some((field, binding)))
    }

    fn comparison_pair(&self) -> Result<Option<Vec<Binding>>, String> {
        let Some((node, result)) = self.comparison else {
            return Ok(None);
        };
        scalar_condition_bindings_v1(
            self.frame,
            node,
            self.values,
            self.scalar_receiver,
            result,
            self.original,
        )
        .map(Some)
    }

    /// Borrow the same selected source/physical call pairs; nested argument
    /// packets remain owned by their enclosing call rather than a second pool.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn visit_calls_v1(
        &self,
        mut visit: impl FnMut(
            &EmittedLexicalCallProjectionV1,
            &[crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1],
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        let sources: Vec<_> = self.source_calls().collect();
        if sources.len() != self.calls.len() {
            return Err(freeze("print-expression/source-coverage"));
        }
        for (source, packet) in sources.into_iter().zip(self.calls()) {
            if source.site() != packet.call_site() {
                return Err(freeze("print-expression/call-source"));
            }
            visit(packet, source.arguments())?;
        }
        Ok(())
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit)
    fn computed_argument_dynamic_calls_v1(&self) -> Vec<&EmittedDynamicInvocationCallProjectionV1> {
        let mut dynamic_calls = Vec::new();
        for call in self.calls() {
            call.collect_computed_argument_dynamic_calls_v1(&mut dynamic_calls);
        }
        dynamic_calls
    }

    fn calls(&self) -> impl Iterator<Item = &EmittedLexicalCallProjectionV1> {
        self.calls.iter().map(Rc::as_ref)
    }
    fn dynamic_calls(&self) -> impl Iterator<Item = &EmittedDynamicInvocationCallProjectionV1> {
        self.dynamic_calls.iter().map(Rc::as_ref)
    }

    /// One transient census of original field geometry, shared by source and
    /// physical dependencies. It grants no receiver or nonnull permission.
    fn original_field_roots_v1(
        &self,
        context: CallValidationContextV1<'_>,
    ) -> Result<
        std::collections::BTreeMap<
            OwnedExprSiteV1,
            (
                crate::mir::resolved_semantics::BindingRefV1,
                OwnedExprSiteV1,
            ),
        >,
        String,
    > {
        let source = self.frame.source();
        let ledger = context.ledger();
        let mut roots = std::collections::BTreeMap::new();
        for (_, node) in source
            .nodes()
            .iter()
            .enumerate()
            .filter(|(node, _)| self.node_selected(*node))
        {
            let site = OwnedExprSiteV1::new(source.owner(), node.site().clone());
            if let Some(path) = ledger.statement_field_path_v1(&site, context)? {
                let root_site = OwnedExprSiteV1::new(source.owner(), path.root_site().clone());
                let expected = (
                    path.root(),
                    OwnedExprSiteV1::new(source.owner(), path.first_site().clone()),
                );
                if roots
                    .insert(root_site, expected.clone())
                    .is_some_and(|prior| prior != expected)
                {
                    return Err(freeze("print-expression/path-root-source"));
                }
            }
        }
        // Named-local receivers are original roots read by their Core calls.
        for core in self
            .frame
            .cores()
            .values()
            .filter(|core| self.node_selected(core.node()))
        {
            let Some(binding) = core.local_receiver_v1() else {
                continue;
            };
            let receiver = OwnedExprSiteV1::new(
                source.owner(),
                core.source().source().receiver_site().clone(),
            );
            roots.insert(receiver.clone(), (binding, receiver));
        }
        for (index, _) in source
            .nodes()
            .iter()
            .enumerate()
            .filter(|(index, _)| self.node_selected(*index))
        {
            let Some(core) = self
                .frame
                .direct_array_receiver_v1(index)
                .filter(|core| self.node_selected(core.node()))
            else {
                continue;
            };
            let access = core
                .field_array_access_v1()
                .ok_or_else(|| freeze("print-expression/path-root-source"))?;
            let required = ledger
                .source_field_requirement_v1(access.receiver())?
                .ok_or_else(|| freeze("print-expression/path-root-source"))?;
            if !Rc::ptr_eq(required.plan(), source)
                || required.request().node_in_plan(source) != Some(index)
            {
                return Err(freeze("print-expression/path-root-source"));
            }
            let root =
                OwnedExprSiteV1::new(source.owner(), required.request().receiver_site.clone());
            let expected = (required.request().receiver, access.receiver().clone());
            if roots
                .insert(root, expected.clone())
                .is_some_and(|previous| previous != expected)
            {
                return Err(freeze("print-expression/path-root-source"));
            }
        }
        for access in self
            .frame
            .cores()
            .values()
            .filter(|core| self.node_selected(core.node()))
            .filter_map(|core| core.field_array_access_v1())
        {
            let Some(alias) = access.receiver_alias_v1() else {
                continue;
            };
            let (field, _) = alias
                .fixed_source_v1()
                .ok_or_else(|| freeze("print-expression/path-root-source"))?;
            let expected = (alias.binding(), field.site().clone());
            if roots
                .insert(access.receiver().clone(), expected.clone())
                .is_some_and(|previous| previous != expected)
            {
                return Err(freeze("print-expression/path-root-source"));
            }
        }
        Ok(roots)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn require_unique(
        &self,
        matches: impl Fn(&MirInstruction) -> bool,
    ) -> Result<&'a Binding, String> {
        let mut rows = self.original.iter().filter(|(_, row)| matches(row));
        let result = rows
            .next()
            .ok_or_else(|| freeze("print-expression/producer-missing"))?;
        if rows.next().is_some() {
            return Err(freeze("print-expression/producer-duplicate"));
        }
        Ok(result)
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

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn assignment_operation_binding(&self, context: CallValidationContextV1<'_>) -> Result<Option<&Binding>, String> {
        let Some((operator, old)) = self.frame.source().assignment_operation() else { return Ok(None) };
        if let Some(pair) = self.assignment_invoke_bindings_v1()? {
            return Ok(Some(pair[1]));
        }
        let operand = |index: usize| self.values.get(index).and_then(Option::as_ref).and_then(EvaluatedExpressionValueV1::value);
        let (Some(left), Some(right)) = (operand(old), operand(0)) else { return Err(freeze("rebind-expression/operands")); };
        if let Some(scalar) = self.frame.assignment_scalar_v1() {
            let original = context.ledger().scalar_emissions.original_v1(scalar)?;
            let row = self.require_unique(|row| row == &original.original().1)?;
            let dst = row.1.dst_value().ok_or_else(|| freeze("rebind-expression/assignment-result"))?;
            original.validate_expression_operands_v1((left, right), dst, self.original)?;
            return Ok(Some(row));
        }
        self.require_unique(|row| matches!(row, MirInstruction::BinOp { op, lhs, rhs, .. }
            if (*op, *lhs, *rhs) == (operator, left, right))).map(Some)
    }
    pub(super) fn assignment_invoke_bindings_v1(&self) -> Result<Option<[&Binding; 2]>, String> {
        let Some(envelope) = self.frame.assignment_envelope_v1() else { return Ok(None) };
        let source = self.frame.source();
        let (_, old) = source.assignment_operation().ok_or_else(|| freeze("rebind-expression/operands"))?;
        let operand = |index: usize| self.values[index].as_ref()
            .ok_or_else(|| freeze("rebind-expression/operands"))?.binary_operand_v1();
        let invocation = self.frame.owned_add_v1(envelope.normal_result(),
            [source.nodes()[old].site(), source.nodes()[0].site()], operand(old)?, operand(0)?)?;
        self.owned_invoke_bindings_v1(invocation, None).map(Some)
    }

    pub(super) fn dynamic_operator_original_v1(
        &self,
        index: usize,
        result: ValueId,
    ) -> Result<[Binding; 2], String> {
        use crate::mir::dynamic_operator_contract::{
            DynamicOperatorFamilyV1 as Family, DynamicOperatorNormalResultV1 as Normal,
        };
        let source = self.frame.source();
        let node = source
            .nodes()
            .get(index)
            .ok_or_else(|| freeze("print-expression/dynamic-operator-node"))?;
        let Node::Binary(binary) = node.source() else {
            return Err(freeze("print-expression/dynamic-operator-node"));
        };
        let operand = |site| -> Result<Operand, String> {
            let value = source
                .nodes()
                .iter()
                .position(|node| node.site() == site)
                .and_then(|node| self.values[node].as_ref())
                .ok_or_else(|| freeze("print-expression/dynamic-operator-operand"))?;
            Ok(value.as_operand()?.clone())
        };
        let (left, right) = (operand(binary.lhs())?, operand(binary.rhs())?);
        if self
                .values
                .get(index)
                .and_then(Option::as_ref)
                .and_then(|value| value.as_operand().ok())
                != Some(&Operand::DynamicCarrier(result))
        {
            return Err(freeze("print-expression/dynamic-operator-operands"));
        }
        let loan = self
            .frame
            .operations()
            .iter()
            .find(|loan| loan.node() == index && Rc::ptr_eq(loan.source(), source))
            .ok_or_else(|| freeze("print-expression/dynamic-operator-source"))?;
        let envelope = loan
            .single_envelope()
            .ok_or_else(|| freeze("print-expression/dynamic-operator-envelope"))?;
        if loan.normal_result_v1() != Some(Normal::SelfContainedNonAliasingDynamicCarrier)
            || !self.frame.owned_result_nodes().contains(&index)
        {
            return Err(freeze("print-expression/dynamic-operator-contract"));
        }
        let expected = match envelope.domain().family() {
            Family::Add => {
                let [left, right] = self.frame.dynamic_add_operands_v1([binary.lhs(), binary.rhs()], left, right);
                InvokeOperation::DynamicAdd { left, right }
            }
            Family::Sub => {
                let (Operand::Dynamic(carrier) | Operand::DynamicCarrier(carrier), Operand::NormalInteger(rhs)) =
                    (left, right)
                else {
                    return Err(freeze("print-expression/dynamic-operator-operands"));
                };
                InvokeOperation::DynamicCarrierSubI64 { carrier, rhs }
            }
            _ => return Err(freeze("print-expression/dynamic-operator-contract")),
        };
        self.owned_invoke_bindings_v1(expected, Some(result)).map(|rows| rows.map(Clone::clone))
    }

    pub(super) fn owned_invoke_bindings_v1(
        &self, expected: InvokeOperation, result: Option<ValueId>,
    ) -> Result<[&Binding; 2], String> {
        let result = match result {
            Some(result) => result,
            None => {
                let invoke = self.require_unique(|row| matches!(row, MirInstruction::Invoke { operation, .. } if *operation == expected))?;
                self.require_unique(|row| matches!(row, MirInstruction::InvokeNormalResult { invoke_block, .. } if *invoke_block == invoke.0))?
                    .1.dst_value().ok_or_else(|| freeze("print-expression/dynamic-operator-projection"))?
            }
        };
        let projection = self.require_unique(|row|
            matches!(row, MirInstruction::InvokeNormalResult { dst, .. } if *dst == result))?;
        let MirInstruction::InvokeNormalResult { invoke_block, .. } = projection.1 else {
            return Err(freeze("print-expression/dynamic-operator-projection"));
        };
        let invoke = self.require_unique(|row|
            matches!(row, MirInstruction::Invoke { operation, normal_landing, .. }
                if *operation == expected && *normal_landing == projection.0))?;
        if invoke.0 != invoke_block || invoke.0 == projection.0 {
            return Err(freeze("print-expression/dynamic-operator-invoke"));
        }
        Ok([invoke, projection])
    }

    /// LocalSSA operand materializations are dependencies of the checked
    /// scalar operation. Keep them in the enclosing scope inventory without
    /// treating earlier source definitions as expression evaluation steps.
    pub(in crate::mir) fn scalar_copy_dependencies_v1(
        &self,
        context: CallValidationContextV1<'_>,
    ) -> Result<Vec<(BasicBlockId, MirInstruction)>, String> {
        let mut copies = Vec::new();
        for (index, _) in self
            .frame
            .source()
            .nodes()
            .iter()
            .enumerate()
            .filter(|(index, _)| self.node_selected(*index))
        {
            let Some(scalar) = self
                .frame
                .operations()
                .iter()
                .find(|loan| loan.node() == index)
                .and_then(|loan| loan.scalar_source_v1())
            else {
                continue;
            };
            let original = context.ledger().scalar_emissions.original_v1(scalar)?;
            for relation in original.operand_relations() {
                let mut observed = Vec::new();
                relation.append_observed_bindings_v1(&mut observed);
                for binding in observed
                    .into_iter()
                    .filter(|(_, instruction)| matches!(instruction, MirInstruction::Copy { .. }))
                {
                    if !copies.contains(&binding) {
                        copies.push(binding);
                    }
                }
            }
        }
        Ok(copies)
    }
}

pub(super) use effect_order::normal_order;
pub(in crate::mir) use effect_order::{
    validate_expression_acquisition_prefix_v1, validate_expression_acquisition_scope_v1,
};

#[cfg(test)]
#[path = "expression_observation_mutation_tests.rs"]
pub(super) mod mutation_evidence;
