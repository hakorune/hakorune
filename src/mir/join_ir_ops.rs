//! Evaluate the constant comparison fragment used by SimplifyCFG.

use crate::mir::{CompareOp, ConstValue};

#[derive(Debug, Clone)]
pub(in crate::mir) struct JoinIrOpError {
    pub message: String,
}

impl JoinIrOpError {
    pub fn new(msg: impl Into<String>) -> Self {
        Self {
            message: msg.into(),
        }
    }
}

pub(in crate::mir) fn eval_compare(
    op: CompareOp,
    lhs: &ConstValue,
    rhs: &ConstValue,
) -> Result<bool, JoinIrOpError> {
    match (lhs, rhs) {
        (ConstValue::Integer(a), ConstValue::Integer(b)) => {
            let result = match op {
                CompareOp::Lt => a < b,
                CompareOp::Le => a <= b,
                CompareOp::Gt => a > b,
                CompareOp::Ge => a >= b,
                CompareOp::Eq => a == b,
                CompareOp::Ne => a != b,
                CompareOp::DynamicScalarEquality { .. } => {
                    return Err(JoinIrOpError::new("Dynamic equality is not a constant comparison"));
                }
            };
            Ok(result)
        }
        (ConstValue::Bool(a), ConstValue::Bool(b)) => match op {
            CompareOp::Eq => Ok(a == b),
            CompareOp::Ne => Ok(a != b),
            _ => Err(JoinIrOpError::new("Bool comparison only supports Eq/Ne")),
        },
        (ConstValue::String(a), ConstValue::String(b)) => match op {
            CompareOp::Eq => Ok(a == b),
            CompareOp::Ne => Ok(a != b),
            _ => Err(JoinIrOpError::new("String comparison only supports Eq/Ne")),
        },
        _ => Err(JoinIrOpError::new(
            "Type mismatch in Compare (expected homogeneous operands)",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eval_compare_int_gt() {
        let result = eval_compare(CompareOp::Gt, &ConstValue::Integer(10), &ConstValue::Integer(5));
        assert!(result.unwrap());
    }

    #[test]
    fn test_eval_compare_int_eq() {
        let result = eval_compare(CompareOp::Eq, &ConstValue::Integer(5), &ConstValue::Integer(5));
        assert!(result.unwrap());
    }

    #[test]
    fn test_eval_compare_str_eq() {
        let result = eval_compare(
            CompareOp::Eq,
            &ConstValue::String("hello".to_string()),
            &ConstValue::String("hello".to_string()),
        );
        assert!(result.unwrap());
    }

    #[test]
    fn test_eval_compare_str_ne() {
        let result = eval_compare(
            CompareOp::Ne,
            &ConstValue::String("hello".to_string()),
            &ConstValue::String("world".to_string()),
        );
        assert!(result.unwrap());
    }

    #[test]
    fn test_eval_compare_bool_eq() {
        let result = eval_compare(
            CompareOp::Eq,
            &ConstValue::Bool(true),
            &ConstValue::Bool(true),
        );
        assert!(result.unwrap());
    }

    #[test]
    fn test_eval_compare_bool_lt_error() {
        let result = eval_compare(
            CompareOp::Lt,
            &ConstValue::Bool(true),
            &ConstValue::Bool(false),
        );
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().message,
            "Bool comparison only supports Eq/Ne"
        );
    }

    #[test]
    fn test_eval_compare_type_mismatch() {
        let result = eval_compare(CompareOp::Eq, &ConstValue::Integer(5), &ConstValue::Bool(true));
        assert!(result.is_err());
        assert!(result.unwrap_err().message.contains("Type mismatch"));
    }
}
