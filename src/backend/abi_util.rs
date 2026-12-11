/*!
 * Backend ABI/utility consolidation (minimal)
 *
 * Shared helpers for handle/ptr/to_bool/compare/tag/invoke scaffolding.
 * Initial scope focuses on value coercions used by the MIR interpreter and JIT.
 */

use crate::backend::runtime_type_tag::{tag_from_vmvalue, tag_to_str};
use crate::backend::VMValue;
use hakorune_runtime::box_trait::{BoolBox, IntegerBox, StringBox};
use hakorune_runtime::boxes::null_box::NullBox;
use std::sync::Arc;

/// Convert a VMValue to boolean using unified, fail-fast semantics (Phase 275 A1).
/// SSOT: docs/reference/language/types.md (Section 3: Boolean Context)
pub fn to_bool_vm(v: &VMValue) -> Result<bool, String> {
    match v {
        VMValue::Bool(b) => Ok(*b),
        VMValue::Integer(i) => Ok(*i != 0),
        VMValue::ExactNumeric(v) => Ok(v.value != 0),
        VMValue::Void => Err("Void in boolean context".to_string()),
        VMValue::String(s) => Ok(!s.is_empty()),
        VMValue::Float(f) => Ok(*f != 0.0),
        VMValue::BoxRef(b) => {
            // Bridge boxes: allow unboxing to primitive for truthiness
            if let Some(bb) = b.as_any().downcast_ref::<BoolBox>() {
                return Ok(bb.value);
            }
            if let Some(ib) = b.as_any().downcast_ref::<IntegerBox>() {
                return Ok(ib.value != 0);
            }
            if let Some(sb) = b.as_any().downcast_ref::<StringBox>() {
                return Ok(!sb.value.is_empty());
            }
            // Null/Void surface aliases share one runtime no-value meaning.
            if NullBox::check_null(b.as_ref()) {
                return Err("Null/Void box in boolean context".to_string());
            }
            Err(format!("cannot coerce BoxRef({}) to bool", b.type_name()))
        }
        VMValue::Future(_) => Err("cannot coerce Future to bool".to_string()),
        // Phase 285A0: WeakRef in boolean context is TypeError
        VMValue::WeakBox(_) => Err("WeakRef in boolean context - use upgrade() first".to_string()),
    }
}

/// Nyash-style equality on VMValue with precise number-only coercion (Phase 275 B2).
pub fn eq_vm(a: &VMValue, b: &VMValue) -> bool {
    use VMValue::*;
    match (a, b) {
        (Integer(x), Integer(y)) => x == y,
        (ExactNumeric(x), ExactNumeric(y)) => x == y,
        (ExactNumeric(x), Integer(y)) | (Integer(y), ExactNumeric(x)) => x.value == i128::from(*y),
        (Float(x), Float(y)) => x == y,
        (Bool(x), Bool(y)) => x == y,
        (String(x), String(y)) => x == y,
        (Void, Void) => true,
        (Integer(x), Float(y)) | (Float(y), Integer(x)) => {
            hakorune_runtime::runtime::semantics::int_float_eq(*x, *y)
        }
        (BoxRef(ax), BoxRef(by)) => Arc::ptr_eq(ax, by),
        // Treat BoxRef(NullBox/VoidBox/MissingBox) as equal to runtime Void for compatibility.
        (BoxRef(bx), Void) => {
            NullBox::check_null(bx.as_ref())
                || bx
                    .as_any()
                    .downcast_ref::<hakorune_runtime::boxes::missing_box::MissingBox>()
                    .is_some()
        }
        (Void, BoxRef(bx)) => {
            NullBox::check_null(bx.as_ref())
                || bx
                    .as_any()
                    .downcast_ref::<hakorune_runtime::boxes::missing_box::MissingBox>()
                    .is_some()
        }
        (WeakBox(wa), WeakBox(wb)) => hakorune_runtime::runtime::weak_ref_value::target_token_eq(wa, wb),
        _ => false,
    }
}

/// Obtain a human-readable tag/type name for a VMValue.
/// (Delegates to runtime_type_tag.rs for SSOT consolidation)
pub fn tag_of_vm(v: &VMValue) -> &'static str {
    tag_to_str(tag_from_vmvalue(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::vm_types::ExactNumericRuntimeValue;
    use hakorune_runtime::box_trait::NyashBox;

    #[test]
    fn eq_vm_accepts_exact_numeric_and_dynamic_integer_same_value() {
        let exact = VMValue::ExactNumeric(ExactNumericRuntimeValue::new("usize", 64));
        let dynamic = VMValue::Integer(64);

        assert!(eq_vm(&exact, &dynamic));
        assert!(eq_vm(&dynamic, &exact));
        assert!(!eq_vm(&exact, &VMValue::Integer(63)));
    }

    #[test]
    fn eq_vm_checks_float_representability_before_integer_cast() {
        for (integer, float, expected) in [
            (i64::MAX, 9_223_372_036_854_775_808.0, false),
            (i64::MIN, -9_223_372_036_854_775_808.0, true),
            (3, f64::NAN, false),
            (3, 3.0, true),
        ] {
            let integer = VMValue::Integer(integer);
            let float = VMValue::Float(float);
            assert_eq!(eq_vm(&integer, &float), expected);
            assert_eq!(eq_vm(&float, &integer), expected);
        }
    }

    #[test]
    fn eq_vm_uses_weak_target_tokens_after_drop() {
        let first: Arc<dyn NyashBox> = Arc::new(IntegerBox::new(1));
        let second: Arc<dyn NyashBox> = Arc::new(IntegerBox::new(2));
        let first_weak = Arc::downgrade(&first);
        let first_alias = Arc::downgrade(&first);
        let second_weak = Arc::downgrade(&second);
        drop(first);
        drop(second);

        let first = VMValue::WeakBox(first_weak);
        assert!(eq_vm(&first, &VMValue::WeakBox(first_alias)));
        assert!(!eq_vm(&first, &VMValue::WeakBox(second_weak)));
        assert!(!eq_vm(&first, &VMValue::Void));
    }
}
