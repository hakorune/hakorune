use crate::mir::definitions::call_unified::{CalleeBoxKind, TypeCertainty};
use crate::mir::{
    BasicBlockId, Callee, EffectMask, MirFunction, MirInstruction, MirType,
    ValueId,
};

pub(super) use crate::mir::test_support::ir::method_call;

pub(super) use crate::mir::test_support::ir::make_function;
