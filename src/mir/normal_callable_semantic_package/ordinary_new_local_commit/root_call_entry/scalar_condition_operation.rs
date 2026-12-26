//! One source-derived scalar terminal plan for emission and independent validation.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::{
    ComparisonExecutionKindV1 as ComparisonKind, ComparisonExecutionPlanV1, SourceScalarKind,
};

/// Central terminal operation projection shared by the Bool writer and both
/// final source consumers. Bool results never enter an Integer/Text operand.
fn checked_scalar_base_operation_v1(
    frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
    node: usize,
    values: &[Option<EvaluatedExpressionValueV1>],
    receiver: Option<&crate::mir::builder::ExactLexicalReadV1>,
) -> Result<
    std::ops::ControlFlow<InvokeOperation, super::expression_projection::FrameFreeExpressionReadV1>,
    String,
> {
    use crate::mir::instruction::{
        StringInvokeOperand as Operand, StringInvokeOperation as Operation,
    };
    use std::ops::ControlFlow;
    if values.len() != frame.source().nodes().len() {
        return Err(freeze("bool-condition/text-comparison-source"));
    }
    if let Some(core) = frame.cores().get(&node) {
        if frame.scalar_invoke_input_order_v1(node).is_none() {
            return Err(freeze("bool-condition/text-comparison-source"));
        }
        let field = core
            .field_map()
            .ok_or_else(|| freeze("expression-core/source-identity"))?;
        let read = receiver.ok_or_else(|| freeze("expression-core/source-identity"))?;
        let base = read
            .value_for(
                frame.source().owner(),
                field.receiver_site().node(),
                field.receiver(),
            )
            .map_err(|error| error.to_string())?;
        let [argument] = core.source().source().arguments() else {
            return Err(freeze("expression-core/operand-domain"));
        };
        let key = frame
            .source()
            .nodes()
            .iter()
            .position(|row| row.site() == argument.site())
            .and_then(|node| values[node].as_ref())
            .map(|value| value.as_operand())
            .transpose()?
            .cloned()
            .filter(Operand::is_text)
            .ok_or_else(|| freeze("expression-core/operand-domain"))?;
        return Ok(ControlFlow::Break(InvokeOperation::Map(
            crate::mir::instruction::MapInvokeOperation::FieldHas {
                field: field.field(),
                base,
                key,
            },
        )));
    }
    if receiver.is_some() {
        return Err(freeze("expression-core/source-identity"));
    }
    let plan = frame
        .comparison_plan_v1(node)
        .map_err(freeze)?
        .filter(|plan| {
            matches!(
                plan.kind(),
                ComparisonKind::Text
                    | ComparisonKind::Checked {
                        integer_carrier_left: None
                    }
            )
        })
        .ok_or_else(|| freeze("bool-condition/text-comparison-source"))?;
    let operand = |index: usize| {
        use crate::mir::resolved_value_profile::{
            expression_class::ExpressionValueClassV1 as Class,
            expression_projection::ExpressionLeafClassV1 as Leaf,
        };
        let value = values[index]
            .as_ref()
            .map(|value| value.as_operand())
            .transpose()?
            .cloned()
            .ok_or_else(|| freeze("bool-condition/text-operand-order"))?;
        match (frame.class(index), &value) {
            (Some(Leaf::Value(Class::String)), operand) if operand.is_text() => Ok(value),
            (Some(Leaf::Value(Class::Dynamic)), Operand::Dynamic(value))
                if frame.dynamic_local_carrier_read_v1(index) =>
            {
                Ok(Operand::DynamicCarrier(*value))
            }
            (Some(Leaf::Value(Class::Dynamic)), Operand::Dynamic(_))
                if matches!(frame.references().get(&index), Some(
                    crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1::DynamicEntry(_)
                )) => Ok(value),
            // The evaluation frame already owns this result. Its producer
            // is checked against that frame by the expression projection.
            (Some(Leaf::Value(Class::Dynamic)), Operand::DynamicCarrier(_))
                if frame.owned_result_nodes().contains(&index) => Ok(value),
            _ => Err(freeze("bool-condition/text-operand-order")),
        }
    };
    let [left, right] = plan
        .operands()
        .ok_or_else(|| freeze("bool-condition/text-operand-order"))?;
    let (left, right) = (operand(left)?, operand(right)?);
    let op = plan.operator();
    if plan.kind() == ComparisonKind::Text {
        return Ok(ControlFlow::Continue(
            super::expression_projection::FrameFreeExpressionReadV1::text_comparison_v1(
                op, left, right,
            )?,
        ));
    }
    Ok(ControlFlow::Break(InvokeOperation::String(
        Operation::Compare { op, left, right },
    )))
}

pub(crate) struct CheckedScalarConditionOperationV1 {
    /// `None` for a comparison of two exact i64 operand values: that is one `Compare`
    /// with no Invoke, and `direct_integer` is its left operand.
    direct_observation: Option<(
        crate::mir::resolved_semantics::home_new_prefix::ComparisonExecutionPlanV1,
        ValueId,
        ValueId,
    )>,
    operation: Option<InvokeOperation>,
    read: Option<super::expression_projection::FrameFreeExpressionReadV1>,
    direct_integer: Option<ValueId>,
    comparison: Option<(crate::mir::CompareOp, ValueId, bool)>,
    /// The Integer a Boolean context tests as `value != 0`.
    integer_truth: Option<ValueId>,
}
impl CheckedScalarConditionOperationV1 {
    pub(crate) fn direct_observation_v1(
        &self,
    ) -> Option<(
        crate::mir::resolved_semantics::home_new_prefix::ComparisonExecutionPlanV1,
        ValueId,
        ValueId,
    )> {
        self.direct_observation
    }
    pub(crate) fn integer_truth_v1(&self) -> Option<ValueId> {
        self.integer_truth
    }
    pub(crate) fn read(&self) -> Option<&super::expression_projection::FrameFreeExpressionReadV1> {
        self.read.as_ref()
    }
    pub(crate) fn operation(&self) -> Option<&InvokeOperation> {
        self.operation.as_ref()
    }
    /// The left operand a direct integer comparison compares; absent when an Invoke supplies it.
    pub(crate) fn direct_integer(&self) -> Option<ValueId> {
        self.direct_integer
    }
    pub(crate) fn is_integer_comparison(&self) -> bool {
        self.comparison.is_some()
    }
    pub(crate) fn comparison_instruction(
        &self,
        integer: ValueId,
        result: ValueId,
    ) -> Option<MirInstruction> {
        self.comparison
            .map(|(op, other, carrier_left)| MirInstruction::Compare {
                dst: result,
                op,
                lhs: if carrier_left { integer } else { other },
                rhs: if carrier_left { other } else { integer },
            })
    }
}

pub(crate) fn checked_scalar_invoke_operation_v1(
    frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
    node: usize,
    values: &[Option<EvaluatedExpressionValueV1>],
    receiver: Option<&crate::mir::builder::ExactLexicalReadV1>,
) -> Result<CheckedScalarConditionOperationV1, String> {
    if frame.truth_node_v1(node) {
        use crate::mir::instruction::StringInvokeOperand as Operand;
        if receiver.is_some() || values.len() != frame.source().nodes().len() {
            return Err(freeze("bool-condition/truth-source"));
        }
        // The one choice of a truth test: a tagged value asks the runtime,
        // an Integer is compared with zero; a Bool is never a truth node.
        let (operation, integer_truth) = match values[node]
            .as_ref().map(|value| value.as_operand()).transpose()? {
            Some(Operand::Dynamic(carrier) | Operand::DynamicCarrier(carrier)) =>
                (Some(InvokeOperation::DynamicTruthy { carrier: *carrier }), None),
            Some(Operand::NormalInteger(value)) => (None, Some(*value)),
            _ => return Err(freeze("bool-condition/truth-operand")),
        };
        return Ok(CheckedScalarConditionOperationV1 {
            direct_observation: None,
            read: None,
            operation,
            direct_integer: None,
            comparison: None,
            integer_truth,
        });
    }
    let comparison = frame.comparison_plan_v1(node).map_err(freeze)?;
    // Both operands are already evaluated; neither value is read.
    if let Some(plan) = comparison.filter(|plan| matches!(plan.kind(), ComparisonKind::KnownEquality { .. })) {
        if receiver.is_some() || values.len() != frame.source().nodes().len() {
            return Err(freeze("bool-condition/text-comparison-source"));
        }
        return Ok(CheckedScalarConditionOperationV1 {
            direct_observation: Some((plan, ValueId::INVALID, ValueId::INVALID)),
            operation: None,
            read: None,
            direct_integer: None,
            comparison: None,
            integer_truth: None,
        });
    }
    if let Some(plan) = comparison.filter(|plan| {
        matches!(
            plan.kind(),
            ComparisonKind::Null | ComparisonKind::ObjectIdentity | ComparisonKind::Scalar(SourceScalarKind::Bool) | ComparisonKind::DynamicScalarEquality { .. }
        )
    }) {
        if receiver.is_some() || values.len() != frame.source().nodes().len() {
            return Err(freeze("bool-condition/text-comparison-source"));
        }
        let [left, right] = plan
            .operands()
            .ok_or_else(|| freeze("bool-condition/text-operand-order"))?;
        let value = |node: usize| {
            values
                .get(node)
                .and_then(Option::as_ref)
                .and_then(|value| value.value())
                .ok_or_else(|| freeze("bool-condition/text-operand-order"))
        };
        return Ok(CheckedScalarConditionOperationV1 {
            direct_observation: Some((plan, value(left)?, value(right)?)),
            operation: None,
            read: None,
            direct_integer: None,
            comparison: None,
            integer_truth: None,
        });
    }
    if let Some(plan) = comparison.filter(|plan| {
        matches!(
            plan.kind(),
            ComparisonKind::Scalar(SourceScalarKind::Integer)
                | ComparisonKind::Checked {
                    integer_carrier_left: Some(_)
                }
        )
    }) {
        use crate::mir::instruction::StringInvokeOperand as Operand;
        if receiver.is_some() || values.len() != frame.source().nodes().len() {
            return Err(freeze("bool-condition/text-comparison-source"));
        }
        let operand = |node: usize| {
            values
                .get(node)
                .and_then(Option::as_ref)
                .and_then(|value| value.as_operand().ok())
                .ok_or_else(|| freeze("bool-condition/text-operand-order"))
        };
        let [left, right] = plan
            .operands()
            .ok_or_else(|| freeze("bool-condition/text-operand-order"))?;
        let integer = |node| match operand(node)? {
            Operand::NormalInteger(value) => Ok(*value),
            _ => Err(freeze("bool-condition/text-operand-order")),
        };
        let (operation, direct_integer, other, carrier_left) = match plan.kind() {
            ComparisonKind::Checked {
                integer_carrier_left: Some(carrier_left),
            } => {
                let (carrier, other) = if carrier_left {
                    (left, right)
                } else {
                    (right, left)
                };
                let (Operand::Dynamic(carrier) | Operand::DynamicCarrier(carrier)) = operand(carrier)? else {
                    return Err(freeze("bool-condition/text-operand-order"));
                };
                (
                    Some(InvokeOperation::DynamicCarrierInteger { carrier: *carrier }),
                    None,
                    integer(other)?,
                    carrier_left,
                )
            }
            _ => (None, Some(integer(left)?), integer(right)?, true),
        };
        return Ok(CheckedScalarConditionOperationV1 {
            direct_observation: None,
            read: None,
            operation,
            direct_integer,
            comparison: Some((plan.operator(), other, carrier_left)),
            integer_truth: None,
        });
    }
    let (operation, read) = match checked_scalar_base_operation_v1(frame, node, values, receiver)? {
        std::ops::ControlFlow::Break(operation) => (Some(operation), None),
        std::ops::ControlFlow::Continue(read) => (None, Some(read)),
    };
    Ok(CheckedScalarConditionOperationV1 {
        direct_observation: None,
        operation,
        read,
        direct_integer: None,
        comparison: None,
        integer_truth: None,
    })
}

/// Check the recorded Compare against source semantics. The final membership
/// and operand-provenance checks bind this row to the finished function.
fn matches_direct_comparison(
    plan: ComparisonExecutionPlanV1,
    result: ValueId,
    left: ValueId,
    right: ValueId,
    instruction: &MirInstruction,
) -> bool {
    use crate::mir::CompareOp;
    if let ComparisonKind::KnownEquality { equal } = plan.kind() {
        return matches!(instruction, MirInstruction::Const { dst, value: crate::mir::ConstValue::Bool(value) }
            if *dst == result && *value == (equal != (plan.operator() == CompareOp::Ne)));
    }
    let (dst, lhs, rhs, operator_matches) = match (plan.kind(), instruction) {
        (ComparisonKind::Null, MirInstruction::NullCompare { dst, lhs, rhs, op })
        | (ComparisonKind::Scalar(_) | ComparisonKind::ObjectIdentity, MirInstruction::Compare { dst, lhs, rhs, op }) => {
            (dst, lhs, rhs, *op == plan.operator())
        }
        (
            ComparisonKind::DynamicScalarEquality { dynamic_left },
            MirInstruction::Compare {
                dst, lhs, rhs,
                op: CompareOp::DynamicScalarEquality { negated, dynamic_left: actual_left },
            },
        ) => (dst, lhs, rhs, *actual_left == dynamic_left && *negated == (plan.operator() == CompareOp::Ne)),
        _ => return false,
    };
    operator_matches && (*dst, *lhs, *rhs) == (result, left, right)
}

/// The same source plan checks either a direct Bool Invoke or an Integer
/// extraction followed by the original comparison in that Normal landing.
pub(crate) fn scalar_condition_bindings_v1(
    frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
    node: usize,
    values: &[Option<EvaluatedExpressionValueV1>],
    receiver: Option<&crate::mir::builder::ExactLexicalReadV1>,
    result: ValueId,
    bindings: &[Binding],
) -> Result<Vec<Binding>, String> {
    let plan = checked_scalar_invoke_operation_v1(frame, node, values, receiver)?;
    let unique = |predicate: &dyn Fn(&Binding) -> bool| -> Result<&Binding, String> {
        let mut matching = bindings.iter().filter(|row| predicate(row));
        let row = matching
            .next()
            .ok_or_else(|| freeze("bool-condition/text-compare-invoke"))?;
        if matching.next().is_some() {
            return Err(freeze("bool-condition/text-compare-duplicate"));
        }
        Ok(row)
    };
    if let Some((plan, left, right)) = plan.direct_observation_v1() {
        return Ok(vec![unique(&|(_, row)| {
            matches_direct_comparison(plan, result, left, right, row)
        })?
        .clone()]);
    }
    if let Some(integer) = plan.integer_truth_v1() {
        let test = unique(&|(_, row)| matches!(row, MirInstruction::Compare {
            dst, op: crate::mir::CompareOp::Ne, lhs, .. } if *dst == result && *lhs == integer))?;
        let MirInstruction::Compare { rhs, .. } = test.1 else { unreachable!() };
        let zero = unique(&|(_, row)| matches!(row, MirInstruction::Const {
            dst, value: crate::mir::ConstValue::Integer(0) } if *dst == rhs))?;
        return Ok(vec![zero.clone(), test.clone()]);
    }
    if let Some(read) = plan.read() {
        return Ok(vec![unique(&|(_, row)| {
            read.matches_instruction_v1(result, row)
        })?
        .clone()]);
    }
    if let Some(integer) = plan.direct_integer() {
        // A direct integer comparison is the single original `Compare`; no Invoke or projection exists.
        let expected = plan
            .comparison_instruction(integer, result)
            .ok_or_else(|| freeze("bool-condition/text-compare-projection"))?;
        return Ok(vec![unique(&|(_, row)| row == &expected)?.clone()]);
    }
    let operation = plan
        .operation()
        .ok_or_else(|| freeze("bool-condition/text-compare-invoke"))?;
    let invoke = unique(
        &|(_, row)| matches!(row, MirInstruction::Invoke { operation: actual, .. } if actual == operation),
    )?;
    let MirInstruction::Invoke { normal_landing, .. } = invoke.1 else {
        unreachable!()
    };
    let normal = unique(
        &|(_, row)| matches!(row, MirInstruction::InvokeNormalResult { invoke_block, .. } if *invoke_block == invoke.0),
    )?;
    let MirInstruction::InvokeNormalResult { dst, .. } = normal.1 else {
        unreachable!()
    };
    if normal.0 != normal_landing || normal.0 == invoke.0 {
        return Err(freeze("bool-condition/text-compare-projection"));
    }
    let mut ordered = vec![invoke.clone(), normal.clone()];
    if let Some(expected) = plan.comparison_instruction(dst, result) {
        let comparison = unique(&|(_, row)| row == &expected)?;
        if comparison.0 != normal.0 {
            return Err(freeze("bool-condition/text-compare-projection"));
        }
        ordered.push(comparison.clone());
    } else if dst != result {
        return Err(freeze("bool-condition/text-compare-projection"));
    }
    Ok(ordered)
}

impl CallValidationContextV1<'_> {
    /// Lend the original has Invoke, Normal and sealed true/false Branch.
    /// Matching source identity selects the group; MIR never discovers it.
    pub(in crate::mir::normal_callable_semantic_package) fn finished_map_presence_v1(
        self,
        source: &std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>,
        function: &MirFunction,
        finishing: &Finished,
    ) -> Result<Vec<Binding>, String> {
        self.with_local_call_group_tree_v2(source.owner(), |groups| {
            let mut found = None;
            for group in groups {
                let Some(packet) = group.bool_condition() else { continue };
                for node in &packet.nodes {
                    let Some(core) = packet.frame.evaluation().cores().get(&node.node) else { continue };
                    if !std::sync::Arc::ptr_eq(core.source().source(), source) { continue }
                    if found.is_some() || core.field_map().is_none()
                        || !core.matches_plan(packet.frame.source(), node.node)
                        || !matches!(packet.materialization, BoolConditionOuterV2::If(_)) {
                        return Err(freeze("bool-condition/reference-source"));
                    }
                    group.validate_recorded_in_context(self, function, Some(finishing))?;
                    let BoolConditionValueProofV1::ScalarInvocation {
                        input_values, receiver, bindings, ..
                    } = &node.proof else { return Err(freeze("bool-condition/source-proof-kind")) };
                    let (invoke, normal) = packet.text_comparison_producers_v1(
                        node, input_values, receiver.as_ref(), bindings,
                    )?;
                    let outer = packet.outer.borrow();
                    let outer = outer.as_ref().ok_or_else(|| freeze("bool-condition/required-producer-removed"))?;
                    packet.verify_outer(function, outer, Some(finishing))?;
                    let project = |row: &Binding| mapped(row, Some(finishing))?
                        .ok_or_else(|| freeze("bool-condition/required-producer-removed"));
                    let materialization = packet.materialization.physical();
                    if materialization.values().0 != node.value {
                        return Err(freeze("bool-condition/outer-branch-source"));
                    }
                    materialization.relation().require_completed_v1()?;
                    materialization.relation().verify_projected(function,
                        &mut |binding| mapped(binding, Some(finishing)))?;
                    let mut rows = vec![project(invoke)?, project(normal)?];
                    let mut value = rows[1].1.dst_value()
                        .ok_or_else(|| freeze("bool-condition/outer-branch-source"))?;
                    for original in materialization.bindings() {
                        if let Some(actual) = mapped(original, Some(finishing))? {
                            let MirInstruction::Copy { src, dst } = actual.1 else {
                                return Err(freeze("bool-condition/outer-branch-source"));
                            };
                            if src != value { return Err(freeze("bool-condition/outer-branch-source")); }
                            value = dst;
                            rows.push(actual);
                        }
                    }
                    let branch = project(outer)?;
                    if !matches!(&branch.1, MirInstruction::Branch { condition, .. } if *condition == value) {
                        return Err(freeze("bool-condition/outer-branch-source"));
                    }
                    rows.push(branch);
                    found = Some(rows);
                }
            }
            found.ok_or_else(|| freeze("bool-condition/reference-source"))
        })
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn visit_map_presence_groups_v1(
        &self,
        owner: FunctionOwnerIdV1,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        projection: &Finished,
        module: &crate::mir::MirModule,
        mut visit: impl FnMut(Binding) -> Result<(), String>,
    ) -> Result<(), String> {
        self.visit_verified_condition_groups_v1(owner, context, function, projection, |packet| {
            for node in &packet.nodes {
                let Some(core) = packet.frame.evaluation().cores().get(&node.node) else {
                    continue;
                };
                let Some(field) = core.field_map() else {
                    continue;
                };
                if let Some(source) = context.finalized_source() {
                    field.require_finished_birth_v1(source, module)?;
                }
                let BoolConditionValueProofV1::ScalarInvocation {
                    input_values,
                    receiver,
                    bindings,
                    ..
                } = &node.proof
                else {
                    return Err(freeze("bool-condition/source-proof-kind"));
                };
                let (invoke, _) = packet.text_comparison_producers_v1(
                    node,
                    input_values,
                    receiver.as_ref(),
                    bindings,
                )?;
                visit(
                    projection.required_binding(&invoke, || freeze("bool-condition/required-producer-removed"))?,
                )?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::compiler::{MirCompiler, NormalCompileRequestV1};
    use crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog;
    use crate::mir::verification::geometry::FunctionVerificationGeometry;
    use crate::mir::CompareOp;

    #[test]
    fn completed_bool_compare_rejects_wrong_operator_and_operand_order() {
        let source = "box Flag { n: i64 = 1 birth() {} }
            static box Main { main() {
                local flag = new Flag()
                local a = flag.n == 1
                local b = flag.n == 2
                if a == b { return 1 }
                return 2
            } }";
        hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
        let package = issue_with_brand_catalog(source).expect("source package");
        hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
            let frames: Vec<_> = package.batch().declarations()
                .filter_map(|declaration| package.ordinary_new_claim_ledger
                    .completion_for_owner(declaration.owner()))
                .filter_map(|completion| completion.cleanup().root_flow())
                .flat_map(|flow| flow.expression_plans())
                .filter_map(|plan| plan.condition_frame())
                .collect();
            let [frame] = frames.as_slice() else {
                panic!("expected the original Bool condition");
            };
            let evaluation = frame.evaluation();
            let plan = evaluation.comparison_plan_v1(0).unwrap().unwrap();
            assert_eq!(plan.kind(), ComparisonKind::Scalar(SourceScalarKind::Bool));
            assert_eq!(plan.operator(), CompareOp::Eq);
            let [left, right] = plan.operands().unwrap();

            let source = crate::mir::test_support::callable_source(
                source,
                crate::parser::ParserBuildConfig::default(),
            );
            let request = NormalCompileRequestV1::for_mir_mode_callable_source(
                source, None, Default::default(),
            );
            let mut module = MirCompiler::with_options(false).compile_normal(request)
                .expect("unmodified source compiles").module;
            let function = module.functions.get_mut("main").unwrap();
            let result = function.blocks.values().find_map(|block| {
                match &block.terminator {
                    Some(MirInstruction::Branch { condition, .. }) => Some(*condition),
                    _ => None,
                }
            }).expect("source branch");
            let (block, index, compare) = FunctionVerificationGeometry::new(function)
                .definition(result).expect("finished branch condition");
            let MirInstruction::Compare { lhs, rhs, .. } = compare else {
                panic!("the branch must use the finished Bool Compare");
            };
            assert_ne!(lhs, rhs);
            let mut inputs = vec![None; evaluation.source().nodes().len()];
            inputs[left] = Some(EvaluatedExpressionValueV1::Bool(*lhs));
            inputs[right] = Some(EvaluatedExpressionValueV1::Bool(*rhs));

            let instruction = &mut function.blocks.get_mut(&block).unwrap().instructions[index];
            let check = |row: &MirInstruction| {
                scalar_condition_bindings_v1(
                    evaluation, 0, &inputs, None, result, &[(block, row.clone())],
                )
            };
            check(instruction).expect("the original comparison satisfies the source");
            if let MirInstruction::Compare { op, .. } = instruction {
                *op = CompareOp::Ne;
            }
            assert!(check(instruction).unwrap_err().ends_with("bool-condition/text-compare-invoke]"));

            if let MirInstruction::Compare { lhs, rhs, op, .. } = instruction {
                *op = CompareOp::Eq;
                std::mem::swap(lhs, rhs);
            }
            assert!(check(instruction).unwrap_err().ends_with("bool-condition/text-compare-invoke]"));
        });
    }
}
