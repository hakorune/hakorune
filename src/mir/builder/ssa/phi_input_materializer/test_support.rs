use crate::mir::{FunctionSignature, MirType};

pub(super) fn test_signature(name: &str) -> FunctionSignature {
    crate::mir::test_support::pure_signature(name.to_string(), vec![], MirType::Void)
}
