//! Explicit V2 wire types for the typed Loop vocabulary.
//!
//! V2 is intentionally a separate wire.  The source-coordinate and
//! provenance records are unchanged structural records from V1; the logical
//! value/operation family is not widened in place.

use serde::{Deserialize, Serialize};

use super::ids::{
    LoopBindingKeyV1, LoopBlockKeyV1, LoopCarrierKeyV1, LoopExitKeyV1, LoopItemKeyV1,
    LoopNodeKeyV1, LoopValueKeyV1,
};
#[cfg(test)]
use super::schema::{LoopRecipeProvenanceV1, LoopRecipeSourceBindingV1};

pub(crate) const LOOP_RECIPE_SCHEMA_VERSION_V2: u16 = 2;

/// Same readonly relation as V1, with the explicit V2 value class.
pub(crate) type LoopRecipeReadOnlyInputV2 = super::schema::LoopRecipeReadOnlyInputV1<LoopValueClassV2>;

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopRecipeArtifactV2 {
    pub(crate) schema_version: u16,
    pub(crate) provenance: LoopRecipeProvenanceV1,
    pub(crate) source_binding: LoopRecipeSourceBindingV1,
    pub(crate) recipe: LoopRecipeV2,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopRecipeV2 {
    pub(crate) root_loop: LoopNodeKeyV1,
    pub(crate) loops: Vec<LoopNodeV2>,
    pub(crate) blocks: Vec<LoopRecipeBlockV2>,
    pub(crate) items: Vec<LoopRecipeItemRowV2>,
    pub(crate) bindings: Vec<LoopRecipeBindingV2>,
    pub(crate) values: Vec<LoopRecipeValueV2>,
    pub(crate) inputs: Vec<LoopValueKeyV1>,
    pub(crate) carriers: Vec<LoopRecipeCarrierV2>,
    /// Immutable root bindings; never Header/Step/After carriers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) read_only_inputs: Vec<LoopRecipeReadOnlyInputV2>,
    pub(crate) exits: Vec<LoopRecipeExitV2>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopNodeV2 {
    pub(crate) key: LoopNodeKeyV1,
    pub(crate) parent: Option<LoopNodeKeyV1>,
    pub(crate) condition: LoopConditionV2,
    pub(crate) body: LoopBlockKeyV1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum LoopConditionV2 {
    Always,
    Predicate {
        block: LoopBlockKeyV1,
        value: LoopValueKeyV1,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopRecipeBlockV2 {
    pub(crate) key: LoopBlockKeyV1,
    pub(crate) owner_loop: LoopNodeKeyV1,
    pub(crate) items: Vec<LoopItemKeyV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopRecipeItemRowV2 {
    pub(crate) key: LoopItemKeyV1,
    pub(crate) item: LoopRecipeItemV2,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum LoopRecipeItemV2 {
    Operation {
        operation: LoopOperationV2,
    },
    If {
        condition: LoopValueKeyV1,
        then_block: LoopBlockKeyV1,
        else_block: Option<LoopBlockKeyV1>,
    },
    Loop {
        loop_key: LoopNodeKeyV1,
    },
    Exit {
        exit: LoopExitKeyV1,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum LoopOperationV2 {
    /// SSA value selected by the two Normal arms of a preceding If in this block.
    BranchPhi {
        source_if: LoopItemKeyV1,
        then_value: LoopValueKeyV1,
        else_value: LoopValueKeyV1,
        result: LoopValueKeyV1,
    },
    ReadBinding {
        binding: LoopBindingKeyV1,
        result: LoopValueKeyV1,
    },
    ConstI64 {
        result: LoopValueKeyV1,
        value: i64,
    },
    /// Exact UTF-8 text; source authority is attached by the common Core co-seal.
    ConstText {
        result: LoopValueKeyV1,
        value: String,
    },
    /// The language `null`, only as an explicit Return value; no other use.
    ConstNull {
        result: LoopValueKeyV1,
    },
    BinaryI64 {
        op: LoopBinaryI64OpV2,
        left: LoopValueKeyV1,
        right: LoopValueKeyV1,
        result: LoopValueKeyV1,
    },
    /// Language String addition. Its source loan fixes the operand domain and
    /// its Normal result owns a fresh Text residence.
    TextAdd {
        left: LoopValueKeyV1,
        right: LoopValueKeyV1,
        result: LoopValueKeyV1,
    },
    CompareI64 {
        op: LoopCompareI64OpV2,
        left: LoopValueKeyV1,
        right: LoopValueKeyV1,
        result: LoopValueKeyV1,
    },
    DynamicAdd {
        left: LoopValueKeyV1,
        right: LoopValueKeyV1,
        result: LoopValueKeyV1,
    },
    DynamicSub {
        left: LoopValueKeyV1,
        right: LoopValueKeyV1,
        result: LoopValueKeyV1,
    },
    DynamicLess {
        left: LoopValueKeyV1,
        right: LoopValueKeyV1,
        result: LoopValueKeyV1,
    },
    WriteBinding {
        binding: LoopBindingKeyV1,
        value: LoopValueKeyV1,
    },
    CallSlot {
        receiver: Option<LoopValueKeyV1>,
        args: Vec<LoopValueKeyV1>,
        result: Option<LoopValueKeyV1>,
    },
    TextEq {
        left: LoopValueKeyV1,
        right: LoopValueKeyV1,
        result: LoopValueKeyV1,
    },
    /// One closed expression with genuine conditional RHS reach and no binding writes.
    BoolExpression {
        inputs: Vec<LoopValueKeyV1>,
        region: super::bool_region::LoopBoolRegionV1,
        result: LoopValueKeyV1,
    },
    /// The After value of one binding updated by a child source Loop. The
    /// child's own verified product owns its iteration; `inputs` are this
    /// Loop's values at the child entry, shared by every result of that child.
    ChildLoopAfter {
        inputs: Vec<LoopValueKeyV1>,
        class: LoopValueClassV2,
        result: LoopValueKeyV1,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoopOperationFaultFamilyV2 {
    DynamicAdd,
    DynamicSub,
    DynamicLess,
    TextAdd,
    BoolExpression,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoopOperationExecutionClassV2 {
    NonFaulting,
    FaultBeforeNormalResult {
        family: LoopOperationFaultFamilyV2,
        normal_result: LoopValueKeyV1,
    },
    ExternallyBoundOutcome {
        normal_result: Option<LoopValueKeyV1>,
    },
}

impl LoopOperationV2 {
    pub(super) fn result_v2(&self) -> Option<LoopValueKeyV1> {
        match self {
            Self::BranchPhi { result, .. }
            | Self::ReadBinding { result, .. }
            | Self::ConstI64 { result, .. }
            | Self::ConstText { result, .. }
            | Self::ConstNull { result }
            | Self::BinaryI64 { result, .. }
            | Self::TextAdd { result, .. }
            | Self::CompareI64 { result, .. }
            | Self::DynamicAdd { result, .. }
            | Self::DynamicSub { result, .. }
            | Self::DynamicLess { result, .. }
            | Self::TextEq { result, .. }
            | Self::BoolExpression { result, .. }
            | Self::ChildLoopAfter { result, .. } => Some(*result),
            Self::CallSlot { result, .. } => *result,
            Self::WriteBinding { .. } => None,
        }
    }

    /// Exhaustive semantic execution-family projection.
    ///
    /// Adding an operation variant must update this match. Runtime/provider
    /// behavior is never consulted here.
    pub(crate) fn execution_class_v2(&self) -> LoopOperationExecutionClassV2 {
        match self {
            Self::BranchPhi { .. }
            | Self::ReadBinding { .. }
            | Self::ConstI64 { .. }
            | Self::ConstText { .. }
            | Self::ConstNull { .. }
            | Self::BinaryI64 { .. }
            | Self::CompareI64 { .. }
            | Self::WriteBinding { .. }
            | Self::TextEq { .. }
            // The source projection admits only a child whose own operations
            // are all NonFaulting; its exits stay inside the child.
            | Self::ChildLoopAfter { .. } => LoopOperationExecutionClassV2::NonFaulting,
            Self::TextAdd { result, .. } => LoopOperationExecutionClassV2::FaultBeforeNormalResult {
                family: LoopOperationFaultFamilyV2::TextAdd,
                normal_result: *result,
            },
            Self::DynamicAdd { result, .. } => {
                LoopOperationExecutionClassV2::FaultBeforeNormalResult {
                    family: LoopOperationFaultFamilyV2::DynamicAdd,
                    normal_result: *result,
                }
            }
            Self::DynamicSub { result, .. } => {
                LoopOperationExecutionClassV2::FaultBeforeNormalResult {
                    family: LoopOperationFaultFamilyV2::DynamicSub,
                    normal_result: *result,
                }
            }
            Self::DynamicLess { result, .. } => {
                LoopOperationExecutionClassV2::FaultBeforeNormalResult {
                    family: LoopOperationFaultFamilyV2::DynamicLess,
                    normal_result: *result,
                }
            }
            Self::CallSlot { result, .. } => {
                LoopOperationExecutionClassV2::ExternallyBoundOutcome {
                    normal_result: *result,
                }
            }
            Self::BoolExpression { region, result, .. } if region.may_fault() =>
                LoopOperationExecutionClassV2::FaultBeforeNormalResult {
                    family: LoopOperationFaultFamilyV2::BoolExpression, normal_result: *result,
                },
            Self::BoolExpression { .. } => LoopOperationExecutionClassV2::NonFaulting,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LoopBinaryI64OpV2 {
    Add,
    Sub,
    Mul,
    /// NonFaulting only with an independently verified positive ConstI64 RHS.
    Div,
    /// Same positive constant divisor law; no zero or MIN % -1 case.
    Mod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LoopCompareI64OpV2 {
    Less,
    LessEqual,
    Equal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LoopValueClassV2 {
    I64,
    Bool,
    Unit,
    Text,
    Dynamic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopRecipeBindingV2 {
    pub(crate) key: LoopBindingKeyV1,
    pub(crate) label: String,
    pub(crate) class: LoopValueClassV2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopRecipeValueV2 {
    pub(crate) key: LoopValueKeyV1,
    pub(crate) class: LoopValueClassV2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopRecipeCarrierV2 {
    pub(crate) key: LoopCarrierKeyV1,
    pub(crate) owner_loop: LoopNodeKeyV1,
    pub(crate) binding: LoopBindingKeyV1,
    pub(crate) class: LoopValueClassV2,
    pub(crate) entry_value: LoopValueKeyV1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopRecipeExitV2 {
    pub(crate) key: LoopExitKeyV1,
    pub(crate) owner_loop: LoopNodeKeyV1,
    pub(crate) kind: LoopExitKindV2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum LoopExitKindV2 {
    Break { target_loop: LoopNodeKeyV1 },
    Continue { target_loop: LoopNodeKeyV1 },
    Return { value: Option<LoopValueKeyV1> },
}

#[cfg(test)]
mod test_fixtures {
    use super::*;

    impl LoopRecipeArtifactV2 {
        pub(crate) fn new(
            provenance: LoopRecipeProvenanceV1,
            source_binding: LoopRecipeSourceBindingV1,
            recipe: LoopRecipeV2,
        ) -> Self {
            Self {
                schema_version: LOOP_RECIPE_SCHEMA_VERSION_V2,
                provenance,
                source_binding,
                recipe,
            }
        }
    }
}
