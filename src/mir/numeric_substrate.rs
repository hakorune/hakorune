/*!
 * Numeric substrate vocabulary for allocator-grade MIR metadata.
 *
 * This module owns the fixed-width and pointer-sized integer type names used by
 * substrate rows. It is intentionally metadata-only today: values still execute
 * on the current dynamic Integer/i64 lane until a later row adds exact
 * width/range/overflow semantics.
 */

mod checked_ops;
use hakorune_runtime::numeric_contract::target::{classify_numeric_kind_for_target, NumericTarget};

#[cfg(test)]
mod tests;

// staged exact-op API; later verifier/backend rows consume the facade.
pub(crate) use checked_ops::{
    exact_numeric_checked_arithmetic, exact_numeric_compare, exact_numeric_logical_shr,
    ExactNumericArithmeticError, ExactNumericArithmeticOp, ExactNumericCompareError,
    ExactNumericCompareOp, ExactNumericShiftError,
};
pub(crate) fn is_numeric_integer_type_name(name: &str) -> bool {
    classify_numeric_kind_for_target(name, NumericTarget::host()).is_some()
}

pub(crate) fn is_inline_i64_storage_type_name(name: &str) -> bool {
    is_numeric_integer_type_name(name)
        || matches!(
            name,
            "IntegerBox" | "Integer" | "BoolBox" | "Bool" | "bool" | "i1"
        )
}
