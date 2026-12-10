//! Compose exact scalar operand evidence into the original expression result.
use super::*;

/// R4/R13: a comparison or logic result is Bool. It keeps the exact-i64 operand
/// requirements when every operand is a scalar proof; an operand that is not
/// (a String, an unknown) means the operands are not compared as exact i64, so
/// no requirement is kept. A pending operand keeps the result pending.
pub(super) fn bool_result(operands: &[I64ExpressionFactV1]) -> I64ExpressionFactV1 {
    if operands.iter().any(|fact| {
        matches!(
            fact.admission_fact(),
            I64ExpressionFactV1::PendingDependency
        )
    }) {
        return I64ExpressionFactV1::PendingDependency;
    }
    let requirements = operands
        .iter()
        .map(super::super::call_substitution::scalar_requirements)
        .collect::<Option<Vec<_>>>()
        .map(|all| {
            all.into_iter()
                .fold(BTreeSet::new(), |acc, next| union_requirements(&acc, next))
        });
    I64ExpressionFactV1::ExactBool(requirements.unwrap_or_default())
}

pub(super) fn combine_arithmetic(
    left: I64ExpressionFactV1,
    right: I64ExpressionFactV1,
) -> I64ExpressionFactV1 {
    match (
        left.admission_fact().clone(),
        right.admission_fact().clone(),
    ) {
        (I64ExpressionFactV1::PendingDependency, _)
        | (_, I64ExpressionFactV1::PendingDependency) => I64ExpressionFactV1::PendingDependency,
        (I64ExpressionFactV1::Exact(left), I64ExpressionFactV1::Exact(right)) => {
            I64ExpressionFactV1::Exact(union_requirements(&left, &right))
        }
        _ => I64ExpressionFactV1::Unknown(CallableResultUnavailableReasonV1::UnknownExpression),
    }
}
