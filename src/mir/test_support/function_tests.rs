use crate::mir::{BasicBlockId, EffectMask, FunctionSignature, MirFunction, MirType};

pub(crate) fn signature(
    name: String,
    params: Vec<MirType>,
    return_type: MirType,
    effects: EffectMask,
) -> FunctionSignature {
    FunctionSignature {
        name,
        params,
        return_type,
        effects,
    }
}

pub(crate) fn function(
    name: String,
    params: Vec<MirType>,
    return_type: MirType,
    effects: EffectMask,
    entry_block: BasicBlockId,
) -> MirFunction {
    MirFunction::new(signature(name, params, return_type, effects), entry_block)
}

pub(crate) fn pure_signature(
    name: String,
    params: Vec<MirType>,
    return_type: MirType,
) -> FunctionSignature {
    signature(name, params, return_type, EffectMask::PURE)
}

pub(crate) fn pure_function(name: String, params: Vec<MirType>, return_type: MirType) -> MirFunction {
    MirFunction::new(pure_signature(name, params, return_type), BasicBlockId::new(0))
}
