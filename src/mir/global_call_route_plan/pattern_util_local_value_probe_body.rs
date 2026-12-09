use crate::mir::{BinaryOp, ConstValue, MirFunction, MirInstruction, MirType};

use super::generic_string_abi::generic_pure_string_abi_type_is_handle_compatible;
use super::{
    GlobalCallProof, GlobalCallReturnContract, GlobalCallTargetClassification,
};

const PATTERN_UTIL_LOCAL_VALUE_PROBE_PROOF: GlobalCallProof =
    GlobalCallProof::PatternUtilLocalValueProbe;
const PATTERN_UTIL_LOCAL_VALUE_PROBE_RETURN_CONTRACT: GlobalCallReturnContract =
    GlobalCallReturnContract::MixedRuntimeI64OrHandle;

pub(super) fn pattern_util_probe_body_classification() -> GlobalCallTargetClassification {
    GlobalCallTargetClassification::direct_contract(
        PATTERN_UTIL_LOCAL_VALUE_PROBE_PROOF,
        PATTERN_UTIL_LOCAL_VALUE_PROBE_RETURN_CONTRACT,
    )
}

pub(super) fn is_pattern_util_local_value_probe_body_function(
    function: &MirFunction,
) -> bool {
    if function.params.len() != function.signature.params.len() {
        return false;
    }
    if function.signature.params.len() != 3 {
        return false;
    }
    if !pattern_util_local_value_probe_return_type_is_abi_compatible(
        &function.signature.return_type,
    ) {
        return false;
    }
    if !function
        .signature
        .params
        .iter()
        .all(generic_pure_string_abi_type_is_handle_compatible)
    {
        return false;
    }

    let mut facts = PatternUtilLocalValueProbeFacts::default();
    for block in function.blocks.values() {
        for instruction in block.instructions.iter().chain(block.terminator.iter()) {
            facts.observe(instruction);
        }
    }
    facts.is_local_value_probe_shape()
}

fn pattern_util_local_value_probe_return_type_is_abi_compatible(ty: &MirType) -> bool {
    matches!(
        ty,
        MirType::Integer | MirType::Bool | MirType::Unknown | MirType::Void
    )
}

#[derive(Default)]
struct PatternUtilLocalValueProbeFacts {
    local_marker: bool,
    name_marker: bool,
    value_marker: bool,
    int_marker: bool,
    bool_marker: bool,
    binary_marker: bool,
    compare_marker: bool,
    void_sentinel_const: bool,
    returns_value: bool,
    index_of_from_calls: usize,
    read_string_after_calls: usize,
    read_int_after_calls: usize,
    read_bool_after_calls: usize,
    self_probe_calls: usize,
    child_probe_calls: usize,
    scalar_coerce_calls: usize,
    arithmetic_ops: usize,
    compare_ops: usize,
}

impl PatternUtilLocalValueProbeFacts {
    fn observe(&mut self, instruction: &MirInstruction) {
        match instruction {
            MirInstruction::Const { value, .. } => self.observe_const(value),
            MirInstruction::BinOp { op, .. } => {
                if matches!(
                    op,
                    BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div
                ) {
                    self.arithmetic_ops += 1;
                }
            }
            MirInstruction::Compare { .. } => self.compare_ops += 1,

            MirInstruction::Return { value: Some(_), .. } => self.returns_value = true,
            _ => {}
        }
    }

    fn observe_const(&mut self, value: &ConstValue) {
        match value {
            ConstValue::String(text) => {
                self.local_marker |= text.contains("\"type\":\"Local\"");
                self.name_marker |= text.contains("\"name\":\"") || text.contains("\"name\":");
                self.value_marker |= text.contains("\"value\":");
                self.int_marker |= text.contains("\"expr\":{\"type\":\"Int\"")
                    || text.contains("\"type\":\"Int\"");
                self.bool_marker |= text.contains("\"expr\":{\"type\":\"Bool\"")
                    || text.contains("\"type\":\"Bool\"");
                self.binary_marker |= text.contains("\"expr\":{\"type\":\"Binary\"")
                    || text.contains("\"type\":\"Binary\"");
                self.compare_marker |= text.contains("\"expr\":{\"type\":\"Compare\"")
                    || text.contains("\"type\":\"Compare\"");
            }
            ConstValue::Null | ConstValue::Void => self.void_sentinel_const = true,
            _ => {}
        }
    }

    fn is_local_value_probe_shape(&self) -> bool {
        self.returns_value
            && self.void_sentinel_const
            && self.local_marker
            && self.name_marker
            && self.value_marker
            && self.index_of_from_calls >= 3
            && self.read_string_after_calls >= 1
            && self.read_int_after_calls >= 1
            && (self.is_int_value_probe_shape() || self.is_bool_value_probe_shape())
    }

    fn is_int_value_probe_shape(&self) -> bool {
        self.int_marker
            && self.binary_marker
            && self.self_probe_calls >= 1
            && self.scalar_coerce_calls >= 1
            && self.arithmetic_ops >= 1
    }

    fn is_bool_value_probe_shape(&self) -> bool {
        self.bool_marker
            && self.compare_marker
            && self.read_bool_after_calls >= 1
            && self.child_probe_calls >= 1
            && self.scalar_coerce_calls >= 1
            && self.compare_ops >= 1
    }
}
