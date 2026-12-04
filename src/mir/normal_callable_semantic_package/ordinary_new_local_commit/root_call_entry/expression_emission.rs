//! Completed expression observations, separate from the emitter's working state.
use super::*;
use crate::mir::instruction::StringInvokeOperand as Operand;
use crate::mir::normal_callable_semantic_package::EvaluatedExpressionValueV1;
use crate::mir::resolved_semantics::home_new_prefix::{
    CheckedExpressionEvaluationV1, CheckedPrintExpressionFrameV1,
};
use std::rc::Rc;
type Binding = (BasicBlockId, MirInstruction);

#[derive(Debug)]
pub(crate) struct ExpressionEmissionV1<C> {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) contract:
        C,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) values:
        Box<[Option<EvaluatedExpressionValueV1>]>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) calls:
        Box<[Rc<EmittedLexicalCallProjectionV1>]>,
    dynamic_calls: Box<[Rc<crate::mir::normal_callable_semantic_package::EmittedDynamicInvocationCallProjectionV1>]>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) path_reads:
        Box<[Rc<crate::mir::builder::ExactLexicalReadV1>]>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) reference_reads:
        std::collections::BTreeMap<usize, super::expression_projection::ExpressionReferenceReadV1>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) original:
        Vec<Binding>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) entry:
        Option<Binding>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) inline_range:
        Option<(BasicBlockId, usize, usize, bool)>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) terminal:
        Option<Binding>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) continuation:
        Option<Binding>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) root_fault:
        Option<BasicBlockId>,
}

pub(crate) trait ExpressionEmissionSourceV1 {
    fn evaluation(&self) -> &CheckedExpressionEvaluationV1;
}
impl ExpressionEmissionSourceV1 for Rc<CheckedPrintExpressionFrameV1> {
    fn evaluation(&self) -> &CheckedExpressionEvaluationV1 {
        self.as_ref().evaluation()
    }
}
impl ExpressionEmissionSourceV1 for Rc<CheckedExpressionEvaluationV1> {
    fn evaluation(&self) -> &CheckedExpressionEvaluationV1 { self }
}
impl<C: ExpressionEmissionSourceV1> ExpressionEmissionV1<C> {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn from_body(
        contract: C,
        body: crate::mir::builder::EmittedExpressionBodyV1,
        terminal: Option<Binding>,
        continuation: Option<Binding>,
    ) -> Self {
        Self {
            contract,
            values: body.values.into_boxed_slice(),
            calls: body.calls.into_boxed_slice(),
            dynamic_calls: body.dynamic_calls.into_boxed_slice(),
            path_reads: body.path_reads.into_boxed_slice(),
            reference_reads: body.reference_reads,
            original: body.bindings,
            entry: body.entry,
            inline_range: body.inline_range,
            terminal,
            continuation,
            root_fault: body.root_cleanup.and_then(|(_, fault)| fault),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn dynamic_calls_v1(
        &self,
    ) -> impl Iterator<Item = &crate::mir::normal_callable_semantic_package::EmittedDynamicInvocationCallProjectionV1> {
        self.dynamic_calls.iter().map(Rc::as_ref)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn expression(
        &self,
    ) -> super::expression_projection::ExpressionPhysicalProjectionRefV1<'_> {
        super::expression_projection::ExpressionPhysicalProjectionRefV1::new(
            self.contract.evaluation(),
            &self.values,
            &self.calls,
            &self.path_reads,
            &self.reference_reads,
            &self.original,
        )
        .with_dynamic_calls_v1(&self.dynamic_calls)
        .with_inline_range_v1(self.inline_range)
        .with_root_fault_v1(self.root_fault)
    }

    /// Lend original tagged inputs of source-checked operations.
    /// The caller first validates this SAME packet and its finished group.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn visit_tagged_read_operands_v1(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: &super::super::physical_boundary::FinishedBindings,
        mut visit: impl FnMut(&Binding, usize, BindingRefV1) -> Result<(), String>,
    ) -> Result<(), String> {
        use crate::mir::dynamic_operator_contract::DynamicOperatorNormalResultV1 as Normal;
        use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Reference;
        let frame = self.contract.evaluation();
        let expression = self.expression();
        for loan in frame.operations() {
            let index = loan.node();
            if frame.transfers_node(index) {
                continue;
            }
            let Some(binary) = frame
                .source()
                .nodes()
                .get(index)
                .and_then(|node| node.binary())
            else {
                continue;
            };
            if let Some(plan) = frame.comparison_plan_v1(index).map_err(freeze)? {
                if let crate::mir::resolved_semantics::home_new_prefix::ComparisonExecutionKindV1::DynamicScalarEquality { dynamic_left } = plan.kind() {
                    let side = usize::from(!dynamic_left);
                    let operands = plan.operands().ok_or_else(|| freeze("expression/comparison-operands"))?;
                    if let Some(Reference::DynamicEntry(read)) = frame.references().get(&operands[side]) {
                        let Some(EvaluatedExpressionValueV1::Bool(result)) =
                            self.values.get(index).and_then(Option::as_ref)
                        else {
                            return Err(freeze("expression/comparison-result"));
                        };
                        let comparison = expression.require_unique(|row| matches!(row,
                            MirInstruction::Compare { dst, op: crate::mir::CompareOp::DynamicScalarEquality { .. }, .. }
                                if dst == result
                        ))?;
                        visit(comparison, side, read.requirement().formal().1)?;
                    }
                    continue;
                }
            }
            if binary.operator() != crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::Add
                || loan.normal_result_v1() != Some(Normal::OwnedStringValue)
            {
                continue;
            }
            if !Rc::ptr_eq(loan.source(), frame.source()) {
                return Err(freeze("print-expression/add-source"));
            }
            let Some(EvaluatedExpressionValueV1::Operand(Operand::OwnedString(result))) =
                self.values.get(index).and_then(Option::as_ref)
            else {
                return Err(freeze("print-expression/add-values"));
            };
            let normal = expression.require_unique(|row| {
                matches!(row,
                MirInstruction::InvokeNormalResult { dst, .. } if dst == result)
            })?;
            let MirInstruction::InvokeNormalResult { invoke_block, .. } = normal.1 else {
                unreachable!()
            };
            let invoke = expression.require_unique(|row| matches!(row,
                MirInstruction::Invoke { operation: InvokeOperation::String(crate::mir::instruction::StringInvokeOperation::Add { .. }), normal_landing, .. }
                    if *normal_landing == normal.0))?;
            if invoke.0 != invoke_block {
                return Err(freeze("print-expression/add-producer"));
            }
            for (side, site) in [binary.lhs(), binary.rhs()].into_iter().enumerate() {
                let node = frame
                    .source()
                    .nodes()
                    .iter()
                    .position(|node| node.site() == site)
                    .ok_or_else(|| freeze("print-expression/dynamic-add-operand"))?;
                let Some(EvaluatedExpressionValueV1::Operand(Operand::Dynamic(value))) =
                    self.values.get(node).and_then(Option::as_ref)
                else {
                    continue;
                };
                let formal = match frame.references().get(&node) {
                    Some(Reference::FiniteEntry { read, exclusion })
                        if read.tagged_string_integer_only_v1(exclusion.as_deref()) =>
                    {
                        if let Some(exclusion) = exclusion {
                            context.validate_finite_entry_nonnull_use_v1(
                                read, exclusion, function, finishing, invoke,
                            )?;
                        }
                        read.requirement().formal().1
                    }
                    Some(Reference::DynamicEntry(read)) => read.requirement().formal().1,
                    _ => continue,
                };
                let read = self
                    .reference_reads
                    .get(&node)
                    .ok_or_else(|| freeze("expression/reference-read-missing"))?;
                if read.operand(frame, node, context)? != Operand::Dynamic(*value) {
                    return Err(freeze("expression/reference-source-value"));
                }
                visit(invoke, side, formal)?;
            }
        }
        Ok(())
    }
    pub(super) fn validate_binding_write_scope_v1(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        covered: &std::collections::BTreeSet<BasicBlockId>,
        acquisition: Option<&[Binding; 2]>,
        install: Option<&Binding>,
    ) -> Result<(), String> {
        // The inline path validator already checks the same source scope.
        if self.inline_range.is_some() && self.entry.is_none()
            && self.terminal.is_none() && self.continuation.is_none()
            && acquisition.is_none() && install.is_none()
        {
            return Ok(());
        }
        let expression = self.expression();
        let mut ordered = expression.ordered_bindings_in_context(context)?;
        ordered.extend(acquisition.into_iter().flatten().cloned());
        ordered.extend(install.cloned());
        ordered.extend(self.terminal.iter().cloned());
        expression.validate_original_scope(
            context, function, covered, &self.entry, &self.terminal, &self.continuation,
            &ordered, None,
        )?;
        Ok(())
    }

    pub(super) fn corroborate_binding_write_loop_v2(
        &self,
        ledger: &OrdinaryNewClaimLedgerV1,
        entry: BasicBlockId,
        end: BasicBlockId,
        value: ValueId,
        observed: ValueId,
    ) -> Result<(), String> {
        if value != observed {
            return Err(freeze("source-loop/binding-frame-correspondence"));
        }
        self.expression().corroborate_outer_scope_v1(
            ledger, &self.entry, &self.continuation, entry, end,
        )
    }
}
