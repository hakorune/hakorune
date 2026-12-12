//! Fixture coordinates and provenance for the retired Loop artifact codec.

use super::ids::LoopNodeKeyV1;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LoopRecipeProducerIdV1 {
    DirectAccumV1,
    LoopTrueBreakContinueV1,
    LoopCondBreakContinueV1,
    NestedPredicateV1,
    GenericG0,
    CallableSingleLoopV1,
    VariableBoundMulV1,
    Main0ContinueV1,
    Main0InBodyStepV1,
    Main0DerivedPredicateV1,
    /// The S6C forward ScanWithInit cohort, whose product rides the V2
    /// wire. Names the claimed schema family only.
    ScanWithInitV2,
}

impl LoopRecipeProducerIdV1 {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::DirectAccumV1 => "direct_accum_v1",
            Self::LoopTrueBreakContinueV1 => "loop_true_break_continue_v1",
            Self::LoopCondBreakContinueV1 => "loop_cond_break_continue_v1",
            Self::NestedPredicateV1 => "nested_predicate_v1",
            Self::GenericG0 => "generic_g0",
            Self::CallableSingleLoopV1 => "callable_single_loop_v1",
            Self::VariableBoundMulV1 => "variable_bound_mul_v1",
            Self::Main0ContinueV1 => "main0_continue_v1",
            Self::Main0InBodyStepV1 => "main0_in_body_step_v1",
            Self::Main0DerivedPredicateV1 => "main0_derived_predicate_v1",
            Self::ScanWithInitV2 => "scan_with_init_v2",
        }
    }
}

impl std::fmt::Display for LoopRecipeProducerIdV1 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopRecipeProvenanceV1 {
    pub(crate) producer_id: LoopRecipeProducerIdV1,
}

impl LoopRecipeProvenanceV1 {
    pub(crate) const fn new(producer_id: LoopRecipeProducerIdV1) -> Self {
        Self { producer_id }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopRecipeSourceBindingV1 {
    pub(crate) owner: LoopRecipeSourceOwnerV1,
    pub(crate) loops: Vec<LoopNodeSourceBindingV1>,
}

impl LoopRecipeSourceBindingV1 {
    pub(crate) fn new(owner: LoopRecipeSourceOwnerV1, loops: Vec<LoopNodeSourceBindingV1>) -> Self {
        Self { owner, loops }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
/// Declared-function identity claimed by the wire artifact.
///
/// These ordinals are structural coordinates, not proof that the declaration
/// exists or owns the claimed source paths.
pub(crate) enum LoopRecipeSourceOwnerV1 {
    FunctionBody {
        compilation_unit_ordinal: u32,
        function_ordinal: u32,
    },
}

impl LoopRecipeSourceOwnerV1 {
    pub(crate) const fn function_body(
        compilation_unit_ordinal: u32,
        function_ordinal: u32,
    ) -> Self {
        Self::FunctionBody {
            compilation_unit_ordinal,
            function_ordinal,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopNodeSourceBindingV1 {
    pub(crate) loop_key: LoopNodeKeyV1,
    pub(crate) path: LoopSourcePathV1,
}

impl LoopNodeSourceBindingV1 {
    pub(crate) fn new(loop_key: LoopNodeKeyV1, path: LoopSourcePathV1) -> Self {
        Self { loop_key, path }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopSourcePathV1 {
    pub(crate) steps: Vec<LoopSourcePathStepV1>,
}

impl LoopSourcePathV1 {
    pub(crate) fn new(steps: Vec<LoopSourcePathStepV1>) -> Self {
        Self { steps }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum LoopSourcePathStepV1 {
    BodyItem { index: u32 },
    ScopeBodyItem { index: u32 },
    LoopBodyItem { index: u32 },
    IfThenItem { index: u32 },
    IfElseItem { index: u32 },
}

#[test]
fn producer_id_wire_keys_roundtrip_without_legacy_route_names() {
    for producer_id in [
        LoopRecipeProducerIdV1::DirectAccumV1,
        LoopRecipeProducerIdV1::LoopTrueBreakContinueV1,
        LoopRecipeProducerIdV1::LoopCondBreakContinueV1,
        LoopRecipeProducerIdV1::NestedPredicateV1,
        LoopRecipeProducerIdV1::GenericG0,
        LoopRecipeProducerIdV1::CallableSingleLoopV1,
        LoopRecipeProducerIdV1::Main0ContinueV1,
        LoopRecipeProducerIdV1::Main0InBodyStepV1,
        LoopRecipeProducerIdV1::Main0DerivedPredicateV1,
        LoopRecipeProducerIdV1::ScanWithInitV2,
    ] {
        let json = serde_json::to_string(&producer_id).expect("producer id encodes");
        let decoded: LoopRecipeProducerIdV1 =
            serde_json::from_str(&json).expect("producer id decodes");
        assert_eq!(decoded, producer_id);
        assert!(!json.contains("route"));
    }
}
