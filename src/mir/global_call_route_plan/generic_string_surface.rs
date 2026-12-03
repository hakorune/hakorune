use crate::mir::CompareOp;

use super::generic_string_facts::GenericPureValueClass;

pub(super) fn generic_pure_compare_proves_i64(op: CompareOp) -> bool {
    !matches!(op, CompareOp::Eq | CompareOp::Ne)
}

pub(super) fn generic_pure_string_accepts_string_compare(
    op: CompareOp,
    lhs_class: GenericPureValueClass,
    rhs_class: GenericPureValueClass,
) -> bool {
    match op {
        CompareOp::DynamicScalarEquality { .. } => false,
        CompareOp::Eq | CompareOp::Ne => true,
        CompareOp::Lt | CompareOp::Le | CompareOp::Gt | CompareOp::Ge => {
            lhs_class == GenericPureValueClass::String && rhs_class == GenericPureValueClass::String
        }
    }
}

pub(super) fn generic_pure_string_compare_can_infer_string(op: CompareOp) -> bool {
    matches!(
        op,
        CompareOp::Eq
            | CompareOp::Ne
            | CompareOp::Lt
            | CompareOp::Le
            | CompareOp::Gt
            | CompareOp::Ge
    )
}

pub(super) fn generic_pure_string_global_name_is_self(
    name: &str,
    current_function_name: &str,
) -> bool {
    name == current_function_name
        || crate::mir::naming::normalize_static_global_name(name) == current_function_name
}
