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
