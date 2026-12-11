use crate::mir::definitions::call_unified::{CalleeBoxKind, TypeCertainty};
use crate::mir::{BasicBlock, BasicBlockId, Callee, EffectMask, MirFunction, MirInstruction, MirType, ValueId};

pub(crate) fn runtime_data_method(
    dst: Option<ValueId>,
    box_name: &str,
    method: &str,
    receiver: ValueId,
    args: Vec<ValueId>,
) -> MirInstruction {
    MirInstruction::call(
        dst,
        Callee::Method {
            box_name: box_name.to_string(),
            method: method.to_string(),
            receiver: Some(receiver),
            certainty: TypeCertainty::Known,
            box_kind: CalleeBoxKind::RuntimeData,
        },
        args,
        EffectMask::PURE,
    )
}

pub(crate) fn method_call(
    dst: Option<u32>,
    box_name: &str,
    method: &str,
    receiver: u32,
    args: Vec<u32>,
) -> MirInstruction {
    runtime_data_method(
        dst.map(ValueId::new),
        box_name,
        method,
        ValueId::new(receiver),
        args.into_iter().map(ValueId::new).collect(),
    )
}

pub(crate) fn method_call_with_values(
    dst: ValueId,
    receiver: ValueId,
    box_name: &str,
    method: &str,
    args: Vec<ValueId>,
) -> MirInstruction {
    runtime_data_method(Some(dst), box_name, method, receiver, args)
}

pub(crate) fn block(id: u32) -> BasicBlockId {
    BasicBlockId::new(id)
}

pub(crate) fn entry_block(function: &mut MirFunction) -> &mut BasicBlock {
    function.blocks.get_mut(&BasicBlockId(0)).expect("entry block")
}

pub(crate) fn empty_i64_function(name: &str) -> MirFunction {
    super::function(
        name.into(),
        vec![],
        MirType::Integer,
        EffectMask::PURE,
        BasicBlockId(0),
    )
}

pub(crate) fn make_function() -> MirFunction {
    empty_i64_function("main")
}
