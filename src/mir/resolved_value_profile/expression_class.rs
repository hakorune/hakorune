//! Pure original expression-class transfer, shared by source consumers.
//! These are source classes only. They grant no checked operation, range,
//! receiver, Home, result ABI or execution permission. Consumers retain those
//! separate proofs, original operand sites and their complete dependencies.
use crate::mir::resolved_semantics::ResolvedBinaryOperatorV1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExpressionValueClassV1 {
    I64,
    String,
    /// Original tag-preserving runtime carrier, issued only by an explicit
    /// untyped-formal source proof; never inferred from `Opaque`.
    Dynamic,
    Bool,
    Null,
    /// A double. Its source class does not grant Float execution.
    F64,
    /// Sealed rows exist but no source class is proven: unannotated
    /// parameters, unproven call results, or non-value bindings.
    Opaque,
    /// A source-qualified object reference, never an Integer operand.
    BoxReference,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExpressionClassIssueV1 {
    Unproven,
    /// The language defines a Float result; the checked route still has no Float computation.
    FloatExecutionUnavailable,
}

pub(crate) fn unary_expression_class_v1(
    op: crate::mir::UnaryOp,
    operand: ExpressionValueClassV1,
) -> Result<ExpressionValueClassV1, ExpressionClassIssueV1> {
    use crate::mir::UnaryOp;
    use ExpressionValueClassV1 as Class;
    match (op, operand) {
        (UnaryOp::Not, Class::Bool | Class::I64 | Class::Dynamic) => Ok(Class::Bool),
        (UnaryOp::Neg, Class::I64) => Ok(Class::I64),
        (UnaryOp::Neg, Class::F64) => Err(ExpressionClassIssueV1::FloatExecutionUnavailable),
        _ => Err(ExpressionClassIssueV1::Unproven),
    }
}

/// Whether the operator's I64 result exists on the Normal path alone: its value is
/// produced without a Fault exit. Divide/Modulo Fault on a zero divisor and the
/// shifts on an out-of-range count, so a class of I64 for them is not a Normal-only
/// result. Only the operators the checked-result lane emits are listed.
pub(crate) fn binary_operator_cannot_fault_v1(operator: ResolvedBinaryOperatorV1) -> bool {
    use ResolvedBinaryOperatorV1 as Op;
    matches!(operator, Op::Add | Op::Subtract | Op::Multiply)
}

/// R16: the one table from a comparison operator to its operator family; `None` for a
/// non-comparison operator. Every consumer that qualifies a comparison reads it.
pub(crate) fn comparison_operator_family_v1(
    operator: ResolvedBinaryOperatorV1,
) -> Option<crate::mir::dynamic_operator_contract::DynamicOperatorFamilyV1> {
    use crate::mir::dynamic_operator_contract::DynamicOperatorFamilyV1 as Family;
    Some(match operator {
        ResolvedBinaryOperatorV1::Equal => Family::Equal,
        ResolvedBinaryOperatorV1::NotEqual => Family::NotEqual,
        ResolvedBinaryOperatorV1::Less => Family::Less,
        ResolvedBinaryOperatorV1::Greater => Family::Greater,
        ResolvedBinaryOperatorV1::LessEqual => Family::LessEqual,
        ResolvedBinaryOperatorV1::GreaterEqual => Family::GreaterEqual,
        _ => return None,
    })
}

/// R16: the operator-level half of the table below. A comparison or logic operator
/// produces Bool whatever its operands; `binary_expression_class_v1` decides whether
/// the operand classes are admitted. Consumers ask this to name the result kind of a
/// root operator and never list operators themselves.
pub(crate) fn binary_operator_yields_bool_v1(operator: ResolvedBinaryOperatorV1) -> bool {
    use ResolvedBinaryOperatorV1 as Op;
    matches!(
        operator,
        Op::Equal | Op::NotEqual | Op::Less | Op::Greater | Op::LessEqual | Op::GreaterEqual
            | Op::And | Op::Or
    )
}

/// Preserve the source-result issuer's original transfer laws. In particular,
/// String Add's source class alone does not satisfy the stricter checked String
/// envelope; Divide/Modulo's class is not a proof of a normal/non-Fault result.
pub(crate) fn binary_expression_class_v1(
    operator: ResolvedBinaryOperatorV1,
    lhs: ExpressionValueClassV1,
    rhs: ExpressionValueClassV1,
) -> Result<ExpressionValueClassV1, ExpressionClassIssueV1> {
    use ExpressionValueClassV1 as Class;
    use ResolvedBinaryOperatorV1 as Op;
    match operator {
        // A String left side concatenates anything but `null` (types.md 4.1).
        // A Dynamic side defers the choice to the checked runtime `+`; any
        // other String right side is a type error.
        Op::Add if lhs == Class::String && rhs != Class::Null => Ok(Class::String),
        Op::Add if matches!((lhs, rhs), (Class::Dynamic, Class::I64 | Class::String | Class::Dynamic)
            | (Class::I64, Class::Dynamic)) => Ok(Class::Dynamic),
        // The Dynamic-left subtraction contract accepts only the exact
        // source I64 RHS; its checked result remains a tagged Dynamic value.
        Op::Subtract if lhs == Class::Dynamic && rhs == Class::I64 => Ok(Class::Dynamic),
        Op::Add | Op::Subtract | Op::Multiply | Op::Divide | Op::Modulo
        | Op::BitAnd | Op::BitOr | Op::BitXor | Op::Shl | Op::Shr
            if lhs == Class::I64 && rhs == Class::I64 => Ok(Class::I64),
        Op::Add | Op::Subtract | Op::Multiply | Op::Divide | Op::Modulo
            if matches!((lhs, rhs), (Class::F64, Class::I64 | Class::F64) | (Class::I64, Class::F64)) =>
            Err(ExpressionClassIssueV1::FloatExecutionUnavailable),
        Op::Equal | Op::NotEqual => Ok(Class::Bool),
        Op::Less | Op::Greater | Op::LessEqual | Op::GreaterEqual
            if (lhs == Class::I64 && rhs == Class::I64)
                || (lhs == Class::String && rhs == Class::String)
                || (lhs == Class::Dynamic && rhs == Class::String)
                || (lhs == Class::String && rhs == Class::Dynamic) => Ok(Class::Bool),
        // Keep mixed ordering aligned with the existing checked contract.
        // Classifying the result does not grant the operand loan.
        Op::Less | Op::Greater | Op::LessEqual | Op::GreaterEqual
            if matches!(
                (lhs, rhs),
                (Class::Dynamic, Class::I64) | (Class::I64, Class::Dynamic)
            ) =>
        {
            use crate::mir::dynamic_operator_contract::{
                issue_dynamic_operator_execution_envelope_v1, DynamicOperatorDomainV1,
                DynamicOperatorValueClassV1 as Operand,
            };

            let family = comparison_operator_family_v1(operator)
                .expect("ordering has an operator family");
            let (left, right) = if lhs == Class::Dynamic {
                (Operand::Dynamic, Operand::I64)
            } else {
                (Operand::I64, Operand::Dynamic)
            };
            issue_dynamic_operator_execution_envelope_v1(DynamicOperatorDomainV1::new(
                family, left, right,
            ))
                .map(|_| Class::Bool)
                .map_err(|_| ExpressionClassIssueV1::Unproven)
        }
        // A condition reads each operand's truth; other uses are refused by
        // the operation walk.
        Op::And | Op::Or if matches!(lhs, Class::Bool | Class::I64 | Class::Dynamic)
            && matches!(rhs, Class::Bool | Class::I64 | Class::Dynamic) => Ok(Class::Bool),
        _ => Err(ExpressionClassIssueV1::Unproven),
    }
}

pub(crate) const INDEX_NOT_INTEGER: &str = "[freeze:contract][array-element/index-not-integer]";

/// Whether an already classified Array index needs the checked Integer read.
pub(crate) fn require_integer_index(class: ExpressionValueClassV1) -> Result<bool, &'static str> {
    match class {
        ExpressionValueClassV1::I64 => Ok(false),
        ExpressionValueClassV1::Dynamic => Ok(true),
        _ => Err(INDEX_NOT_INTEGER),
    }
}
