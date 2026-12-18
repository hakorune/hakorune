pub(super) fn parse_binop(op: &str) -> Result<crate::mir::types::BinaryOp, String> {
    use crate::mir::types::BinaryOp;
    BinaryOp::from_legacy_wire_word(op)
        .or_else(|| BinaryOp::from_wire_symbol(op))
        .ok_or_else(|| format!("unsupported binop '{}'", op))
}

pub(super) fn parse_compare(op: &str) -> Result<crate::mir::types::CompareOp, String> {
    use crate::mir::types::CompareOp;
    CompareOp::from_wire_symbol(op).ok_or_else(|| format!("unsupported compare op '{}'", op))
}
