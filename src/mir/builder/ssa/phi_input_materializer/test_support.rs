use crate::mir::{FunctionSignature, MirType};

pub(super) fn test_signature(name: &str) -> FunctionSignature {
    crate::mir::test_support::signature(
        name.to_string(),
        vec![],
        MirType::Void,
        crate::mir::EffectMask::PURE,
    )
}
