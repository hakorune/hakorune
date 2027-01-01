//! Pure original expression-class transfer, shared by source consumers.
//! These are source classes only. They grant no checked operation, range,
//! receiver, Home, result ABI or execution permission. Consumers retain those
//! separate proofs, original operand sites and their complete dependencies.
use crate::mir::dynamic_operator_contract::{
    operator_law_v1, OperandKindV1, OperatorLawV1, OperatorUseV1,
};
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

impl ExpressionValueClassV1 {
    /// The kind the operator law is asked about; `Opaque` has none.
    pub(crate) fn operand_kind_v1(self) -> Option<OperandKindV1> {
        Some(match self {
            Self::I64 => OperandKindV1::I64,
            Self::F64 => OperandKindV1::Float,
            Self::String => OperandKindV1::String,
            Self::Bool => OperandKindV1::Bool,
            Self::Null => OperandKindV1::Null,
            Self::Dynamic => OperandKindV1::Dynamic,
            Self::BoxReference => OperandKindV1::Reference,
            Self::Opaque => return None,
        })
    }

    fn of_kind(kind: OperandKindV1) -> Self {
        match kind {
            OperandKindV1::I64 => Self::I64,
            OperandKindV1::Float => Self::F64,
            OperandKindV1::String => Self::String,
            OperandKindV1::Bool => Self::Bool,
            OperandKindV1::Null => Self::Null,
            OperandKindV1::Dynamic => Self::Dynamic,
            OperandKindV1::Reference => Self::BoxReference,
        }
    }
}

/// The operator law's result as a source class: a type error proves none, and a
/// Float result waits for Float computation.
fn law_result_class_v1(used: OperatorUseV1) -> Result<ExpressionValueClassV1, ExpressionClassIssueV1> {
    match operator_law_v1(used) {
        OperatorLawV1::TypeError => Err(ExpressionClassIssueV1::Unproven),
        OperatorLawV1::Allowed(OperandKindV1::Float) => {
            Err(ExpressionClassIssueV1::FloatExecutionUnavailable)
        }
        OperatorLawV1::Allowed(kind) | OperatorLawV1::RuntimeCheck(kind) => {
            Ok(ExpressionValueClassV1::of_kind(kind))
        }
    }
}

pub(crate) fn unary_expression_class_v1(
    op: crate::mir::UnaryOp,
    operand: ExpressionValueClassV1,
) -> Result<ExpressionValueClassV1, ExpressionClassIssueV1> {
    use crate::mir::UnaryOp;
    use ExpressionValueClassV1 as Class;
    // Today's road, not the language: `not` reads the truth of a Bool, Integer
    // or Dynamic only, and neither `~` nor a Dynamic `-` has a source class.
    let reads = match op {
        UnaryOp::Not => matches!(operand, Class::Bool | Class::I64 | Class::Dynamic),
        UnaryOp::Neg => operand != Class::Dynamic,
        UnaryOp::BitNot => false,
    };
    let kind = operand.operand_kind_v1().filter(|_| reads);
    law_result_class_v1(OperatorUseV1::Unary(op, kind.ok_or(ExpressionClassIssueV1::Unproven)?))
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

/// The operator law narrowed to what today's road reads. Preserve the
/// source-result issuer's original transfer laws: String Add's source class
/// alone does not satisfy the stricter checked String envelope, and
/// Divide/Modulo's class is not a proof of a normal/non-Fault result.
pub(crate) fn binary_expression_class_v1(
    operator: ResolvedBinaryOperatorV1,
    lhs: ExpressionValueClassV1,
    rhs: ExpressionValueClassV1,
) -> Result<ExpressionValueClassV1, ExpressionClassIssueV1> {
    use ExpressionValueClassV1 as Class;
    use ResolvedBinaryOperatorV1 as Op;
    // Today's road, not the language. Equality reads any pair, known or not, and
    // a String left side concatenates an operand of unproven class too.
    match operator {
        Op::Equal | Op::NotEqual => return Ok(Class::Bool),
        Op::Add if lhs == Class::String && rhs == Class::Opaque => return Ok(Class::String),
        _ => {}
    }
    // A Dynamic operand needs a checked contract; these are the ones there are.
    let dynamic = lhs == Class::Dynamic || rhs == Class::Dynamic;
    let float = lhs == Class::F64 || rhs == Class::F64;
    let reads = match operator {
        Op::Add => {
            lhs == Class::String
                || !dynamic
                || matches!((lhs, rhs), (Class::Dynamic, Class::I64 | Class::String | Class::Dynamic)
                    | (Class::I64, Class::Dynamic))
        }
        Op::Subtract => !dynamic || (lhs, rhs) == (Class::Dynamic, Class::I64),
        // Classifying an ordering's result does not grant the operand loan.
        Op::Less | Op::Greater | Op::LessEqual | Op::GreaterEqual => {
            !float && (lhs, rhs) != (Class::Dynamic, Class::Dynamic)
        }
        // A condition reads each operand's truth; other uses are refused by
        // the operation walk.
        Op::And | Op::Or => [lhs, rhs]
            .iter()
            .all(|side| matches!(side, Class::Bool | Class::I64 | Class::Dynamic)),
        _ => !dynamic,
    };
    let (Some(left), Some(right), true) = (lhs.operand_kind_v1(), rhs.operand_kind_v1(), reads) else {
        return Err(ExpressionClassIssueV1::Unproven);
    };
    let result = law_result_class_v1(OperatorUseV1::Binary(operator.rule_v1(), left, right))?;
    // A `+` with a Dynamic left side returns the tagged carrier it produces.
    Ok(if operator == Op::Add && lhs == Class::Dynamic { Class::Dynamic } else { result })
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
