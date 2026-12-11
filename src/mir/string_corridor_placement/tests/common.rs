pub(super) use super::super::{build_value_def_map, infer_candidates};
pub(super) use crate::mir::string_corridor::{
    StringCorridorCarrier, StringCorridorFact, StringPublishReason, StringPublishReprPolicy,
};
pub(super) use crate::mir::string_corridor_placement::{
    refresh_function_string_corridor_candidates, StringCorridorCandidateKind,
    StringCorridorCandidateProof, StringCorridorCandidateState, StringCorridorPublicationContract,
};
pub(super) use crate::mir::{
    BasicBlock, BasicBlockId, BinaryOp, Callee, ConstValue, EffectMask, FunctionSignature,
    MirFunction, MirInstruction, MirType, ValueId,
};

pub(super) use crate::mir::test_support::ir::method_call_with_values as method_call;

pub(super) fn make_signature(return_type: MirType) -> FunctionSignature {
    crate::mir::test_support::signature(
        "main".to_string(),
        vec![MirType::Box("StringBox".to_string())],
        return_type,
        EffectMask::PURE,
    )
}

pub(super) fn make_function(return_type: MirType) -> MirFunction {
    MirFunction::new(make_signature(return_type), BasicBlockId(0))
}

pub(super) use crate::mir::test_support::ir::entry_block;

pub(super) fn push_unknown_span(block: &mut BasicBlock, inst: MirInstruction) {
    block.add_instruction(inst);
}

pub(super) fn push_const(block: &mut BasicBlock, dst: u32, value: ConstValue) {
    push_unknown_span(
        block,
        MirInstruction::Const {
            dst: ValueId(dst),
            value,
        },
    );
}

pub(super) fn push_binop(block: &mut BasicBlock, dst: u32, op: BinaryOp, lhs: u32, rhs: u32) {
    push_unknown_span(
        block,
        MirInstruction::BinOp {
            dst: ValueId(dst),
            op,
            lhs: ValueId(lhs),
            rhs: ValueId(rhs),
        },
    );
}
