use crate::mir::definitions::call_unified::{CalleeBoxKind, TypeCertainty};
use crate::mir::{
    BasicBlockId, Callee, EffectMask, MirFunction, MirInstruction, MirType,
    ValueId,
};

pub(super) fn method_call(
    dst: Option<u32>,
    box_name: &str,
    method: &str,
    receiver: u32,
    args: Vec<u32>,
) -> MirInstruction {
    MirInstruction::call(
        dst.map(ValueId::new),
        Callee::Method {
            box_name: box_name.to_string(),
            method: method.to_string(),
            receiver: Some(ValueId::new(receiver)),
            certainty: TypeCertainty::Known,
            box_kind: CalleeBoxKind::RuntimeData,
        },
        args.into_iter().map(ValueId::new).collect(),
        EffectMask::PURE,
    )
}

pub(super) fn make_function() -> MirFunction {
    crate::mir::test_support::function(
        "main".to_string(),
        vec![],
        MirType::Integer,
        EffectMask::PURE,
        BasicBlockId::new(0),
    )
}
