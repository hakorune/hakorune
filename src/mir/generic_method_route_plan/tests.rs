use super::*;
use crate::mir::definitions::call_unified::{CalleeBoxKind, TypeCertainty};
use crate::mir::{BasicBlock, BasicBlockId, ConstValue, EffectMask, FunctionSignature, MirType};

fn method_call(
    dst: Option<u32>,
    box_name: &str,
    method: &str,
    receiver: u32,
    args: Vec<u32>,
) -> MirInstruction {
    MirInstruction::LegacyCallV0 {
        dst: dst.map(ValueId::new),
        func: ValueId::INVALID,
        callee: Some(Callee::Method {
            box_name: box_name.to_string(),
            method: method.to_string(),
            receiver: Some(ValueId::new(receiver)),
            certainty: TypeCertainty::Known,
            box_kind: CalleeBoxKind::RuntimeData,
        }),
        args: args.into_iter().map(ValueId::new).collect(),
        effects: EffectMask::PURE,
    }
}

fn array_write(
    site: u32,
    dst: Option<u32>,
    kind: crate::mir::ArrayElementWriteKind,
    receiver: u32,
    index: Option<u32>,
    value: u32,
) -> MirInstruction {
    MirInstruction::ArrayElementWrite {
        site_id: crate::mir::ArrayWriteSiteId::new(site),
        dst: dst.map(ValueId::new),
        kind,
        producer: crate::mir::ArrayWriteProducerKind::LegacyCanonicalized,
        receiver: ValueId::new(receiver),
        index: index.map(ValueId::new),
        value: ValueId::new(value),
    }
}

fn make_function() -> MirFunction {
    MirFunction::new(
        FunctionSignature {
            name: "main".to_string(),
            params: vec![],
            return_type: MirType::Integer,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    )
}

mod core_routes;
mod map_set_routes;
mod tail;
