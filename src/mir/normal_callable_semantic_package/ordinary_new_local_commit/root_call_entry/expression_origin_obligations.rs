//! Borrow existing read obligations; source/operand/effect checks stay with
//! their original preflight, and no second inventory is stored here.
use super::*;
impl ExpressionPhysicalProjectionRefV1<'_> {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn visit_tagged_read_operands_v1(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: &super::super::super::physical_boundary::FinishedBindings,
        mut visit: impl FnMut(&Binding, usize, BindingRefV1) -> Result<(), String>,
    ) -> Result<(), String> {
        use crate::mir::dynamic_operator_contract::DynamicOperatorNormalResultV1 as Normal;
        use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Reference;
        let frame = self.frame;
        for loan in frame.operations() {
            let index = loan.node();
            if !self.node_selected(index) || frame.transfers_node(index) {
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
                        let comparison = self.require_unique(|row| matches!(row,
                            MirInstruction::Compare { dst, op: crate::mir::CompareOp::DynamicScalarEquality { .. }, .. }
                                if dst == result
                        ))?;
                        visit(comparison, side, read.requirement().formal().1)?;
                    }
                    continue;
                }
            }
            if binary.operator() != crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::Add
                || !matches!(loan.normal_result_v1(), Some(Normal::OwnedStringValue
                    | Normal::SelfContainedNonAliasingDynamicCarrier))
            {
                continue;
            }
            if !Rc::ptr_eq(loan.source(), frame.source()) {
                return Err(freeze("print-expression/add-source"));
            }
            let Some(EvaluatedExpressionValueV1::Operand(
                Operand::OwnedString(result) | Operand::DynamicCarrier(result),
            )) = self.values.get(index).and_then(Option::as_ref)
            else {
                return Err(freeze("print-expression/add-values"));
            };
            let normal = self.require_unique(|row| {
                matches!(row,
                MirInstruction::InvokeNormalResult { dst, .. } if dst == result)
            })?;
            let MirInstruction::InvokeNormalResult { invoke_block, .. } = normal.1 else {
                unreachable!()
            };
            let invoke = self.require_unique(|row| matches!(row,
                MirInstruction::Invoke { operation, normal_landing, .. }
                    if *normal_landing == normal.0 && operation.borrowed_text_operation_v1().is_some_and(|operation|
                        matches!(*operation, crate::mir::instruction::StringInvokeOperation::Add { .. }))))?;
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
                        if read.uses_tagged_string_add_operand_v1()
                            || read.tagged_string_integer_only_v1(exclusion.as_deref()) =>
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
    pub(in crate::mir) fn visit_i64_origins_v1(
        &self,
        visit: &mut crate::mir::normal_callable_semantic_package::I64OriginVisitorV1<'_>,
    ) -> Result<(), String> {
        if !self.frame.reference_coverage_is_exact()
            || self.values.len() != self.frame.source().nodes().len()
        {
            return Err(freeze("print-expression/source-coverage"));
        }
        self.validate_reference_census_v1()?;
        for (&node, read) in self.reference_reads {
            let source = self
                .frame
                .references()
                .get(&node)
                .ok_or_else(|| freeze("expression/reference-read-census"))?;
            read.visit_i64_origin_v1(self.frame.source(), node, source, visit)?;
        }
        for packet in self.calls {
            packet.visit_i64_origins_v1(visit)?;
        }
        for packet in self.dynamic_calls {
            packet.visit_i64_origins_v1(visit)?;
        }
        Ok(())
    }
}
