//! Live raw/default associated-input boundary for ordinary Binary expressions.
//!
//! This box owns only the one-time operator observation and ordered child
//! demand. Operator conversion, arithmetic/comparison semantics, destination
//! allocation, and representation facts remain in the existing completion
//! owner. Logical `And` / `Or` remain owned by SC0 and reject before children.

use crate::ast::{ASTNode, BinaryOperator};
use crate::mir::{MirBuilder, ValueId};

use super::super::recursive_child_lowering::{
    drive_legacy_expression_v1, RawAstChildLoweringPortV1, RecursiveChildLoweringPortV1,
};

pub(in crate::mir::builder) struct RawLegacyBinaryInputV1 {
    left: ASTNode,
    operator: BinaryOperator,
    right: ASTNode,
}

impl RawLegacyBinaryInputV1 {
    pub(in crate::mir::builder) const fn new(
        left: ASTNode,
        operator: BinaryOperator,
        right: ASTNode,
    ) -> Self {
        Self {
            left,
            operator,
            right,
        }
    }
}

pub(in crate::mir::builder) struct BinarySyntaxViewV1<'input> {
    operator: &'input BinaryOperator,
}

impl<'input> BinarySyntaxViewV1<'input> {
    pub(in crate::mir::builder) const fn new(operator: &'input BinaryOperator) -> Self {
        Self { operator }
    }

    pub(in crate::mir::builder) const fn operator(&self) -> &'input BinaryOperator {
        self.operator
    }
}

pub(in crate::mir::builder) trait BinaryExpressionDescentPortV1:
    RecursiveChildLoweringPortV1
{
    type BinaryInput;

    fn binary_syntax<'input>(
        &self,
        input: &'input Self::BinaryInput,
    ) -> Result<BinarySyntaxViewV1<'input>, String>;

    fn binary_left_input(&self, input: &Self::BinaryInput)
        -> Result<Self::ExpressionInput, String>;

    fn binary_right_input(
        &self,
        input: &Self::BinaryInput,
    ) -> Result<Self::ExpressionInput, String>;

    fn prepare_binary_source_v1(
        &mut self,
        _operator: &BinaryOperator,
    ) -> Result<
        Option<crate::mir::normal_callable_semantic_package::BorrowedCompareSourceLoanV1>,
        String,
    > {
        Ok(None)
    }

    fn prepare_binary_operands_v1(
        &mut self,
        _builder: &mut MirBuilder,
        _source: &crate::mir::normal_callable_semantic_package::BorrowedCompareSourceLoanV1,
        _children: (ValueId, ValueId),
    ) -> Result<crate::mir::normal_callable_semantic_package::BorrowedCompareCarriers, String> {
        Ok([None, None])
    }

    fn complete_binary_source_v1(
        &mut self,
        _loan: crate::mir::normal_callable_semantic_package::BorrowedCompareSourceLoanV1,
        _completed: &super::CompletedOrdinaryBinaryV1,
    ) -> Result<
        std::rc::Rc<crate::mir::normal_callable_semantic_package::BorrowedCompareMaterializationV1>,
        String,
    > {
        Err("[freeze:contract][borrowed-compare/consumer-unavailable]".into())
    }

    fn prepare_binary_mul_source_v1(
        &mut self,
        _operator: &BinaryOperator,
    ) -> Result<Option<crate::mir::normal_callable_semantic_package::BorrowedMulSourceLoanV1>, String>
    {
        Ok(None)
    }

    fn complete_binary_mul_source_v1(
        &mut self,
        _loan: crate::mir::normal_callable_semantic_package::BorrowedMulSourceLoanV1,
        _children: (ValueId, ValueId),
        _completed: &super::CompletedOrdinaryBinaryV1,
    ) -> Result<
        std::rc::Rc<crate::mir::normal_callable_semantic_package::BorrowedMulMaterializationV1>,
        String,
    > {
        Err("[freeze:contract][borrowed-mul/consumer-unavailable]".into())
    }

    /// Observation of the same finalized append; the default issues no source
    /// proof. Source-scoped consumers must corroborate their retained loan.
    fn complete_binary_expression_v1(
        &mut self,
        _completed: &super::CompletedOrdinaryBinaryV1,
    ) -> Result<(), String> {
        Ok(())
    }
}

impl<Port> BinaryExpressionDescentPortV1 for Port
where
    Port: RawAstChildLoweringPortV1,
{
    type BinaryInput = RawLegacyBinaryInputV1;

    fn prepare_binary_source_v1(
        &mut self,
        operator: &BinaryOperator,
    ) -> Result<
        Option<crate::mir::normal_callable_semantic_package::BorrowedCompareSourceLoanV1>,
        String,
    > {
        self.prepare_borrowed_compare_source_v1(operator)
    }

    fn prepare_binary_operands_v1(
        &mut self,
        builder: &mut MirBuilder,
        source: &crate::mir::normal_callable_semantic_package::BorrowedCompareSourceLoanV1,
        children: (ValueId, ValueId),
    ) -> Result<crate::mir::normal_callable_semantic_package::BorrowedCompareCarriers, String> {
        self.prepare_borrowed_compare_operands_v1(builder, source, children)
    }

    fn complete_binary_source_v1(
        &mut self,
        loan: crate::mir::normal_callable_semantic_package::BorrowedCompareSourceLoanV1,
        completed: &super::CompletedOrdinaryBinaryV1,
    ) -> Result<
        std::rc::Rc<crate::mir::normal_callable_semantic_package::BorrowedCompareMaterializationV1>,
        String,
    > {
        self.complete_borrowed_compare_source_v1(loan, completed)
    }

    fn prepare_binary_mul_source_v1(
        &mut self,
        operator: &BinaryOperator,
    ) -> Result<Option<crate::mir::normal_callable_semantic_package::BorrowedMulSourceLoanV1>, String>
    {
        self.prepare_borrowed_mul_source_v1(operator)
    }

    fn complete_binary_mul_source_v1(
        &mut self,
        loan: crate::mir::normal_callable_semantic_package::BorrowedMulSourceLoanV1,
        children: (ValueId, ValueId),
        completed: &super::CompletedOrdinaryBinaryV1,
    ) -> Result<
        std::rc::Rc<crate::mir::normal_callable_semantic_package::BorrowedMulMaterializationV1>,
        String,
    > {
        self.complete_borrowed_mul_source_v1(loan, children, completed)
    }

    fn complete_binary_expression_v1(
        &mut self,
        completed: &super::CompletedOrdinaryBinaryV1,
    ) -> Result<(), String> {
        self.complete_ordinary_binary_expression_v1(completed)
    }

    fn binary_syntax<'input>(
        &self,
        input: &'input Self::BinaryInput,
    ) -> Result<BinarySyntaxViewV1<'input>, String> {
        Ok(BinarySyntaxViewV1::new(&input.operator))
    }

    fn binary_left_input(
        &self,
        input: &Self::BinaryInput,
    ) -> Result<Self::ExpressionInput, String> {
        Ok(input.left.clone())
    }

    fn binary_right_input(
        &self,
        input: &Self::BinaryInput,
    ) -> Result<Self::ExpressionInput, String> {
        Ok(input.right.clone())
    }
}

enum SelectedBinarySourceV1 {
    Compare(crate::mir::normal_callable_semantic_package::BorrowedCompareSourceLoanV1),
    Mul(crate::mir::normal_callable_semantic_package::BorrowedMulSourceLoanV1),
    Scalar(std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::ExpressionScalarOperationLoanV1>),
}

pub(in crate::mir::builder) fn drive_ordinary_binary_expression_v1<Port>(
    builder: &mut MirBuilder,
    port: &mut Port,
    input: &Port::BinaryInput,
) -> Result<ValueId, String>
where
    Port: BinaryExpressionDescentPortV1,
{
    let operator = port.binary_syntax(input)?.operator().clone();
    if matches!(operator, BinaryOperator::And | BinaryOperator::Or) {
        return Err(format!(
            "[binary-expression-descent/logical-short-circuit-owned-by-sc0] operator={operator}"
        ));
    }

    let borrowed_integer = port.borrowed_integer_comparison_source()?;
    let comparison = port.comparison_execution_plan_v1()?;
    let source = match (
        port.prepare_binary_source_v1(&operator)?,
        port.prepare_binary_mul_source_v1(&operator)?,
        port.prepare_ordinary_scalar_source_v1(&operator)?,
    ) {
        (Some(compare), None, None) => Some(SelectedBinarySourceV1::Compare(compare)),
        (None, Some(mul), None) => Some(SelectedBinarySourceV1::Mul(mul)),
        (None, None, Some(scalar)) => Some(SelectedBinarySourceV1::Scalar(scalar)),
        (None, None, None) => None,
        _ => return Err("[freeze:contract][borrowed-binary/source-overlap]".into()),
    };
    let left_input = port.binary_left_input(input)?;
    let left = drive_legacy_expression_v1(builder, port, left_input)?;
    let right_input = port.binary_right_input(input)?;
    let right = drive_legacy_expression_v1(builder, port, right_input)?;

    let carriers = if let Some(SelectedBinarySourceV1::Compare(source)) = &source {
        port.prepare_binary_operands_v1(builder, source, (left, right))?
    } else {
        [None, None]
    };
    let mut scalar_relations = None;
    let completed = if let Some(proof) = borrowed_integer {
        super::CompletedOrdinaryBinaryV1::Comparison(
            port.emit_borrowed_integer_comparison(builder, proof, (left, right))?,
        )
    } else if matches!(&source, Some(SelectedBinarySourceV1::Mul(_))) {
        if operator != BinaryOperator::Multiply {
            return Err("[freeze:contract][borrowed-mul/operator-drift]".into());
        }
        builder.build_borrowed_mul_from_values_recorded(left, right)?
    } else if matches!(&source, Some(SelectedBinarySourceV1::Scalar(_))) {
        let positive = match &source {
            Some(SelectedBinarySourceV1::Scalar(source)) => source.positive_divisor(),
            _ => None,
        };
        let (completed, relations) = builder.build_source_scalar_with_divisor_from_values_recorded(operator, left, right, positive)?;
        scalar_relations = Some(relations);
        completed
    } else if comparison.is_some() || matches!(&source, Some(SelectedBinarySourceV1::Compare(_))) {
        let op = match super::converters::convert_binary_operator(operator)? {
            super::converters::BinaryOpType::Comparison(op)
                if comparison.is_none_or(|plan| op == plan.operator()) => op,
            _ => return Err("[freeze:contract][bool-condition/operator-kind]".into()),
        };
        super::CompletedOrdinaryBinaryV1::Comparison(builder.build_comparison_op_recorded(op, left, right, comparison, carriers)?)
    } else {
        builder.build_binary_op_from_values_recorded(operator, left, right)?
    };
    if let Some(source) = source {
        match source {
            SelectedBinarySourceV1::Compare(source) => {
                port.complete_binary_source_v1(source, &completed)?;
            }
            SelectedBinarySourceV1::Scalar(source) => {
                let function = builder.function_state.current_function.as_ref()
                    .ok_or_else(|| "[freeze:contract][scalar-original/function-missing]".to_owned())?;
                let record = port.complete_ordinary_scalar_source_v1(source, (left, right),
                    scalar_relations.ok_or_else(|| "[freeze:contract][scalar-original/operand-correspondence]".to_owned())?,
                    &completed, builder.local_ssa_physical_correspondence_v1(), function)?;
                builder.function_state.local_ssa_correspondence.install_scalar_original(function, record)?;
            }
            SelectedBinarySourceV1::Mul(source) => {
                let record =
                    port.complete_binary_mul_source_v1(source, (left, right), &completed)?;
                super::super::ssa::local::checked_mul::install(builder, record)?;
            }
        }
    }
    port.complete_binary_expression_v1(&completed)?;
    port.observe_borrowed_field_write_guard_binary_v1(builder, (left, right), &completed)?;
    Ok(completed.value())
}
