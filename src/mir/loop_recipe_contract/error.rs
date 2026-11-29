//! Typed rejections for read-only loop inputs.

use super::ids::{LoopBindingKeyV1, LoopValueKeyV1};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LoopRecipeRejectReasonV1 {
    DanglingBinding {
        key: LoopBindingKeyV1,
    },
    DanglingValue {
        key: LoopValueKeyV1,
    },
    ReadOnlyInputNotRoot {
        binding: LoopBindingKeyV1,
    },
    DuplicateReadOnlyInput {
        binding: LoopBindingKeyV1,
    },
    DuplicateReadOnlyValue {
        value: LoopValueKeyV1,
    },
    ReadOnlyInputNotDeclared {
        value: LoopValueKeyV1,
    },
    ReadOnlyInputCarrierOverlap {
        binding: LoopBindingKeyV1,
    },
    ReadOnlyInputWritten {
        binding: LoopBindingKeyV1,
    },
    ReadOnlyInputUnused {
        binding: LoopBindingKeyV1,
    },
    ValueClassMismatch {
        key: LoopValueKeyV1,
    },
}
